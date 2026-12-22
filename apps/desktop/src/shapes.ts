/** Eigene Linien und Flächen (GEO-002): Aufrufe, Entwurf und Anzeige der Masse. Gerechnet wird im Kern. */
import { invoke } from "@tauri-apps/api/core";
import type { GeoExport } from "./api.ts";
import type { MapPoint, MapShape } from "./MapView.tsx";

export type ShapeKind = "line" | "area";

export interface Shape {
  id: string;
  name: string;
  kind: ShapeKind;
  points: MapPoint[];
  /** Projekt, dem die Form gehört; ohne Angabe gilt sie für alle Projekte. */
  projectId?: string | null;
}

export interface ShapeMeasure {
  lengthM: number;
  segments: { distanceM: number; azimuthDeg: number }[];
  areaM2: number | null;
  selfIntersecting: boolean;
}

export const MAX_SHAPE_POINTS = 500;

export const listShapes = () => invoke<Shape[]>("list_shapes");
export const saveShape = (shape: Shape) => invoke<Shape>("save_shape", { shape });
export const deleteShape = (id: string) => invoke<void>("delete_shape", { id });
export const measureShape = (points: MapPoint[], closed: boolean) => invoke<ShapeMeasure>("measure_shape", { points, closed });

/** Formen, die im geöffneten Projekt gelten: die für alle Projekte und die dieses Projekts. */
export const shapesOfProject = (shapes: Shape[], projectId: string): Shape[] =>
  shapes.filter((s) => !s.projectId || s.projectId === projectId);

/** Wem die Form gehört, für die Liste. */
export function shapeOwner(s: Shape, projectId: string, projects: { id: string; title: string }[]): string {
  if (!s.projectId) return "Alle Projekte";
  if (s.projectId === projectId) return "Dieses Projekt";
  return projects.find((p) => p.id === s.projectId)?.title ?? "Anderes Projekt";
}

export const minimumPoints = (kind: ShapeKind) => (kind === "area" ? 3 : 2);

/** Fügt dem Entwurf einen Punkt an (auf etwa 10 cm gerundet). */
export function addPoint(draft: Shape, p: MapPoint): Shape {
  if (draft.points.length >= MAX_SHAPE_POINTS) return draft;
  const r = (v: number) => Math.round(v * 1e6) / 1e6;
  return { ...draft, points: [...draft.points, { latitudeDeg: r(p.latitudeDeg), longitudeDeg: r(p.longitudeDeg) }] };
}

/** Verschiebt einen Punkt des Entwurfs (auf der Karte gezogen). */
export function movePointOfShape(draft: Shape, index: number, p: MapPoint): Shape {
  if (!draft.points[index]) return draft;
  const r = (v: number) => Math.round(v * 1e6) / 1e6;
  const at = { latitudeDeg: r(p.latitudeDeg), longitudeDeg: r(p.longitudeDeg) };
  return { ...draft, points: draft.points.map((old, i) => (i === index ? at : old)) };
}

/** Inhalt eines GPX- oder KML-Exports der Formen; die Masse stehen in der Beschreibung. */
export function shapesExport(shapes: Shape[], measures: Record<string, ShapeMeasure>, exportedUtc: string): GeoExport {
  return {
    title: shapes.length === 1 ? shapes[0]!.name : "Linien und Flächen",
    description: null,
    exportedUtc,
    points: [],
    lines: [],
    fans: [],
    shapes: shapes.map((s) => {
      const m = measures[s.id];
      return {
        label: s.name,
        closed: s.kind === "area",
        points: s.points.map((p) => [p.latitudeDeg, p.longitudeDeg]),
        description: m ? measureText(s.kind, m) : null,
      };
    }),
  };
}

/** Gespeicherte Formen und Entwurf für die Karte; der Entwurf ersetzt seine gespeicherte Fassung. */
export function mapShapes(saved: Shape[], draft: Shape | null): MapShape[] {
  const shown: MapShape[] = saved.filter((s) => s.id !== draft?.id).map((s) => ({ name: s.name, kind: s.kind, points: s.points, draft: false }));
  if (draft) shown.push({ name: draft.name, kind: draft.kind, points: draft.points, draft: true });
  return shown;
}

const num = (v: number, digits: number) => v.toLocaleString("de-CH", { minimumFractionDigits: digits, maximumFractionDigits: digits });

export const formatLength = (m: number) => (m < 1000 ? `${num(m, 0)} m` : `${num(m / 1000, 2)} km`);

export const formatArea = (m2: number) => (m2 < 10_000 ? `${num(m2, 0)} m²` : m2 < 1_000_000 ? `${num(m2 / 10_000, 2)} ha` : `${num(m2 / 1_000_000, 2)} km²`);

/** Kurze Angabe zu den Massen. */
export function measureText(kind: ShapeKind, m: ShapeMeasure): string {
  if (kind === "line") return `Länge ${formatLength(m.lengthM)}`;
  const area = m.selfIntersecting ? "Seiten kreuzen sich, keine Fläche" : m.areaM2 === null ? "noch keine Fläche" : `Fläche ${formatArea(m.areaM2)}`;
  return `${area} · Umfang ${formatLength(m.lengthM)}`;
}
