/**
 * Ziehen gesetzter Standorte, Ziele und Formpunkte auf der Karte (Gestaltungs-Etappe G1, GEO-002): vorläufige Lage während des Ziehens,
 * nur Darstellung. Erst beim Loslassen übernimmt die App die neue Lage (Geländehöhe neu).
 */
import { aimedAzimuthDeg, type MapCone } from "./mapGeometry.ts";

/** Lage in Grad (wie `MapPoint` der Karte). */
export interface MapPoint {
  latitudeDeg: number;
  longitudeDeg: number;
}

/** Was die Karte für die Darstellung braucht. */
export interface DragProps {
  observers: (MapPoint & { id: string })[];
  targets: (MapPoint & { id: string })[];
  sightLines: { from: MapPoint; to: MapPoint }[];
  shapes?: { points: MapPoint[]; draft: boolean }[];
  /** Sichtkegel am aktiven Standort; sein Griff lässt sich ziehen (Blickrichtung). */
  cone?: MapCone | null;
}

/** Punkt, der gerade gezogen wird. */
export interface DragState {
  kind: "observer" | "target" | "shape" | "aim";
  /** Bei `shape` die Nummer des Punkts im Entwurf. */
  id: string;
  from: MapPoint;
  to: MapPoint;
}

export const same = (a: MapPoint, b: MapPoint) => a.latitudeDeg === b.latitudeDeg && a.longitudeDeg === b.longitudeDeg;

/** Eigenschaften mit dem gezogenen Punkt an seiner vorläufigen Lage (nur Darstellung). */
export function withDrag<P extends DragProps>(props: P, d: DragState | null): P {
  if (!d) return props;
  if (d.kind === "aim")
    return props.cone ? { ...props, cone: { ...props.cone, azimuthDeg: aimedAzimuthDeg(props.cone, d.from, d.to) } } : props;
  if (d.kind === "shape")
    return {
      ...props,
      shapes: props.shapes?.map((s) => (s.draft ? { ...s, points: s.points.map((p, i) => (String(i) === d.id ? d.to : p)) } : s)),
    };
  const move = <T extends MapPoint & { id: string }>(l: T[]) => l.map((m) => (m.id === d.id ? { ...m, latitudeDeg: d.to.latitudeDeg, longitudeDeg: d.to.longitudeDeg } : m));
  const end = (p: MapPoint) => (same(p, d.from) ? { latitudeDeg: d.to.latitudeDeg, longitudeDeg: d.to.longitudeDeg } : p);
  return {
    ...props,
    observers: d.kind === "observer" ? move(props.observers) : props.observers,
    targets: d.kind === "target" ? move(props.targets) : props.targets,
    sightLines: props.sightLines.map((l) => (d.kind === "observer" ? { ...l, from: end(l.from) } : { ...l, to: end(l.to) })),
  };
}
