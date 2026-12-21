/** Eigene Linien und Flächen (GEO-002): Aufrufe, Entwurf und Anzeige der Masse. Gerechnet wird im Kern. */
import { invoke } from "@tauri-apps/api/core";
import type { MapPoint, MapShape } from "./MapView.tsx";

export type ShapeKind = "line" | "area";

export interface Shape {
  id: string;
  name: string;
  kind: ShapeKind;
  points: MapPoint[];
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

export const minimumPoints = (kind: ShapeKind) => (kind === "area" ? 3 : 2);

/** Fügt dem Entwurf einen Punkt an (auf etwa 10 cm gerundet). */
export function addPoint(draft: Shape, p: MapPoint): Shape {
  if (draft.points.length >= MAX_SHAPE_POINTS) return draft;
  const r = (v: number) => Math.round(v * 1e6) / 1e6;
  return { ...draft, points: [...draft.points, { latitudeDeg: r(p.latitudeDeg), longitudeDeg: r(p.longitudeDeg) }] };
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
