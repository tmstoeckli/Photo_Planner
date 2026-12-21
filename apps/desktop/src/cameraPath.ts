/**
 * Kamerafahrten der 3D-Szene (VIS-003, P8 Etappe V5, ADR-0053): Rundflug, Schwenk und Flug entlang einer Linie.
 * Die Bodenpunkte der Linie kommen im Rahmen der Szene aus dem Kern; hier wird nur die Kamera darauf geführt.
 * Rahmen wie in Three.js: x = Ost, y = oben, z = Süd.
 */

export type FlightKind = "orbit" | "pan" | "line";

/** Flughöhen über Grund zur Wahl [m]. */
export const FLIGHT_HEIGHTS_M = [20, 100, 500] as const;
export const ORBIT_SECONDS = 40;
export const PAN_SECONDS = 30;
/** Grundtempo entlang einer Linie [m/s], Dauer begrenzt auf [20 s, 180 s]. */
const LINE_SPEED = 150;
/** Fenster der Höhenglättung [m], damit die Kamera über Rinnen nicht springt. */
const SMOOTH_M = 250;

export type Vec = [number, number, number];

export interface FlightPath {
  positions: Vec[];
  /** Weg bis zum jeweiligen Punkt [m, waagrecht]. */
  distance: number[];
  lengthM: number;
  heightM: number;
}

/** Flugbahn über den Bodenpunkten (Ost, oben, Nord je Punkt); `null`, wenn zu wenig übrig bleibt. */
export function flightPath(ground: Float32Array, heightM: number): FlightPath | null {
  const points: Vec[] = [];
  const distance: number[] = [];
  for (let i = 0; i + 2 < ground.length; i += 3) {
    const p: Vec = [ground[i] ?? 0, ground[i + 1] ?? 0, -(ground[i + 2] ?? 0)];
    if (!p.every(Number.isFinite)) continue;
    const last = points[points.length - 1];
    const step = last ? Math.hypot(p[0] - last[0], p[2] - last[2]) : 0;
    if (last && step < 0.5) continue;
    points.push(p);
    distance.push((distance[distance.length - 1] ?? 0) + step);
  }
  if (points.length < 2) return null;
  const positions = points.map((p, i): Vec => {
    const s = distance[i] ?? 0;
    let sum = 0;
    let n = 0;
    for (let j = i; j >= 0 && s - (distance[j] ?? 0) <= SMOOTH_M / 2; j--) (sum += points[j]?.[1] ?? 0, n++);
    for (let j = i + 1; j < points.length && (distance[j] ?? 0) - s <= SMOOTH_M / 2; j++) (sum += points[j]?.[1] ?? 0, n++);
    // Geglättet, aber nie näher als die halbe Flughöhe über dem Boden.
    return [p[0], Math.max(sum / n + heightM, p[1] + heightM / 2), p[2]];
  });
  return { positions, distance, lengthM: distance[distance.length - 1] ?? 0, heightM };
}

/** Punkt der Bahn beim Weg `s` [m] (an den Enden festgehalten). */
export function pointAt(path: FlightPath, s: number): Vec {
  const { positions, distance } = path;
  let i = 1;
  while (i < positions.length - 1 && (distance[i] ?? 0) < s) i++;
  const a = positions[i - 1] as Vec;
  const b = positions[i] as Vec;
  const from = distance[i - 1] ?? 0;
  const span = (distance[i] ?? 0) - from;
  const t = span > 0 ? Math.min(1, Math.max(0, (s - from) / span)) : 0;
  return [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
}

/** Kamera beim Fortschritt `t` (0…1): Ort und Blick nach vorn (Azimut ab Nord, Neigung), in Grad. */
export function poseAt(path: FlightPath, t: number): { position: Vec; yawDeg: number; pitchDeg: number } {
  const ahead = Math.max(150, 3 * path.heightM);
  const s = Math.min(1, Math.max(0, t)) * path.lengthM;
  const position = pointAt(path, s);
  // Am Ende die letzte Richtung beibehalten.
  const from = Math.max(0, Math.min(s, path.lengthM - ahead));
  const a = pointAt(path, from);
  const b = pointAt(path, Math.min(path.lengthM, from + ahead));
  const east = b[0] - a[0];
  const north = a[2] - b[2];
  const flat = Math.max(1, Math.hypot(east, north));
  // Leicht nach unten: auf halber Flughöhe unter den Punkt voraus zielen.
  const pitch = Math.atan2(b[1] - a[1] - 0.5 * path.heightM, flat);
  return { position, yawDeg: (Math.atan2(east, north) * 180) / Math.PI, pitchDeg: Math.min(45, Math.max(-45, (pitch * 180) / Math.PI)) };
}

/** Dauer der Fahrt [s] beim Tempo 1. */
export function flightSeconds(kind: FlightKind, path: FlightPath | null): number {
  if (kind === "orbit") return ORBIT_SECONDS;
  if (kind === "pan") return PAN_SECONDS;
  return Math.min(180, Math.max(20, (path?.lengthM ?? 0) / LINE_SPEED));
}
