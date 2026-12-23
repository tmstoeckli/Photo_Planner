/** Geometrie der Karte, ohne Karte testbar. */

export interface MapPoint {
  latitudeDeg: number;
  longitudeDeg: number;
}

/** Sichtkegel der Kamera am aktiven Standort (GEO-004): Blickrichtung, waagrechter Bildwinkel und Reichweite. */
export interface MapCone {
  origin: MapPoint;
  azimuthDeg: number;
  horizontalFovDeg: number;
  radiusM: number;
}

/** Umriss des Sichtkegels: Standort, Bogen von Rand zu Rand (alle 2°), zurück zum Standort. */
export function coneRing(c: MapCone): [number, number][] {
  const half = Math.min(Math.max(c.horizontalFovDeg, 0.1), 359) / 2;
  const steps = Math.max(2, Math.ceil((half * 2) / 2));
  const ring: [number, number][] = [[c.origin.longitudeDeg, c.origin.latitudeDeg]];
  for (let i = 0; i <= steps; i++) ring.push(destination(c.origin, c.azimuthDeg - half + (2 * half * i) / steps, c.radiusM));
  ring.push([c.origin.longitudeDeg, c.origin.latitudeDeg]);
  return ring;
}

/** Richtung von `from` nach `to` in Grad ab Nord (0…360), Anfangsrichtung auf der Kugel (nur für die Kartenbedienung). */
export function bearingDeg(from: MapPoint, to: MapPoint): number {
  const p1 = (from.latitudeDeg * Math.PI) / 180;
  const p2 = (to.latitudeDeg * Math.PI) / 180;
  const dl = ((to.longitudeDeg - from.longitudeDeg) * Math.PI) / 180;
  const b = Math.atan2(Math.sin(dl) * Math.cos(p2), Math.cos(p1) * Math.sin(p2) - Math.sin(p1) * Math.cos(p2) * Math.cos(dl));
  return (((b * 180) / Math.PI) % 360 + 360) % 360;
}

/**
 * Blickrichtung nach dem Ziehen des Sichtkegels: die Richtung dreht sich um den Winkel, um den der Zeiger um den Standort
 * gewandert ist (`from` = Greifpunkt, `to` = Zeigerlage). Am Griff am Ende der Achse ist das die Richtung zum Zeiger selbst.
 */
export function aimedAzimuthDeg(cone: MapCone, from: MapPoint, to: MapPoint): number {
  const turn = bearingDeg(cone.origin, to) - bearingDeg(cone.origin, from);
  return (((cone.azimuthDeg + turn) % 360) + 360) % 360;
}

/** Punkt in `distanceM` Entfernung entlang `azimuthDeg` (Kugelnäherung, nur für die Kartendarstellung). */
export function destination(p: MapPoint, azimuthDeg: number, distanceM: number): [number, number] {
  const r = 6_371_000;
  const d = distanceM / r;
  const az = (azimuthDeg * Math.PI) / 180;
  const lat1 = (p.latitudeDeg * Math.PI) / 180;
  const lon1 = (p.longitudeDeg * Math.PI) / 180;
  const lat2 = Math.asin(Math.sin(lat1) * Math.cos(d) + Math.cos(lat1) * Math.sin(d) * Math.cos(az));
  const lon2 = lon1 + Math.atan2(Math.sin(az) * Math.sin(d) * Math.cos(lat1), Math.cos(d) - Math.sin(lat1) * Math.sin(lat2));
  return [(lon2 * 180) / Math.PI, (lat2 * 180) / Math.PI];
}
