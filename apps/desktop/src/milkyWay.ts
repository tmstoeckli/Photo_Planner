/**
 * Milchstrassenbogen im 360°-Horizont (UC-02, AST-004, P3 Etappe 10): Hilfen zum Zeichnen von Band, Äquator und
 * Panorama-Raster über den Nordsprung hinweg, Geländekante für den Kern, Verlauf in der Nacht. Gerechnet wird
 * im Kern (`pp_skyquality::arch`, `pp_calc::sky_grid`); hier wird nur aufbereitet.
 */
import type { ArchExtent, ArchSkyPoint, ArchStep, HorizonMask, MilkyWayArch, SkyGrid, SkyTile, TerrainEdge, TimeInterval } from "./api.ts";

/** Geländekante der Horizontmaske für den Kern (Fusspunkte am Gelände, Zentrum hinter dem Gelände). */
export function terrainEdge(mask: HorizonMask): TerrainEdge {
  return { stepDeg: mask.stepDeg, elevationDeg: mask.points.map((p) => p.elevationDeg) };
}

/** Teilt eine Linie am Nordsprung (Azimutsprung über 180°). */
export function wrapRuns<T extends { azimuthDeg: number }>(points: T[]): T[][] {
  const out: T[][] = [];
  let cur: T[] = [];
  let prev: T | null = null;
  for (const p of points) {
    if (prev && Math.abs(p.azimuthDeg - prev.azimuthDeg) > 180) {
      if (cur.length > 1) out.push(cur);
      cur = [];
    }
    cur.push(p);
    prev = p;
  }
  if (cur.length > 1) out.push(cur);
  return out;
}

/**
 * Fläche (Azimut, Höhe) für eine Karte von 0° bis 360°: Azimute stetig gemacht (ab dem ersten Punkt) und, wo die
 * Fläche über 0° oder 360° hinausragt, eine um 360° verschobene Kopie dazu. Flächen, die mehr als `maxSpanDeg`
 * Azimut überspannen (z. B. um den Zenit), werden weggelassen.
 */
export function wrappedPolygons(points: [number, number][], maxSpanDeg = 120): [number, number][][] {
  if (points.length < 3) return [];
  const out: [number, number][] = [];
  let prev = points[0]![0];
  for (const [az, el] of points) {
    let a = az;
    while (a - prev > 180) a -= 360;
    while (prev - a > 180) a += 360;
    out.push([a, el]);
    prev = a;
  }
  const azs = out.map((p) => p[0]);
  const min = Math.min(...azs);
  const max = Math.max(...azs);
  if (max - min > maxSpanDeg) return [];
  // in 0…360 schieben, dann Kopie für den Überhang
  const shift = Math.floor(min / 360) * 360;
  const base = out.map(([a, e]) => [a - shift, e] as [number, number]);
  const res = [base];
  if (max - shift > 360) res.push(base.map(([a, e]) => [a - 360, e] as [number, number]));
  return res;
}

/** Vierecke des Bands (Nordrand i, i+1, Südrand i+1, i); nur, wo das Band über `floorDeg` reicht. */
export function bandQuads(arch: MilkyWayArch, floorDeg: number): [number, number][][] {
  const n = Math.min(arch.northEdge.length, arch.southEdge.length);
  const out: [number, number][][] = [];
  const pt = (p: ArchSkyPoint): [number, number] => [p.azimuthDeg, p.elevationDeg];
  for (let i = 0; i + 1 < n; i++) {
    const q = [arch.northEdge[i]!, arch.northEdge[i + 1]!, arch.southEdge[i + 1]!, arch.southEdge[i]!];
    if (q.every((p) => p.elevationDeg < floorDeg)) continue;
    out.push(...wrappedPolygons(q.map(pt)));
  }
  return out;
}

/** Ausschnitt gleich? (Vorschlag oder eigene Werte) – auf 0,01° verglichen. */
export function sameExtent(a: ArchExtent, b: ArchExtent): boolean {
  const k = (e: ArchExtent) => [e.azimuthFromDeg, e.azimuthToDeg, e.elevationFromDeg, e.elevationToDeg].map((v) => Math.round(v * 100));
  return k(a).every((v, i) => v === k(b)[i]);
}

/** Ausschnitt auf 0,1° runden (Anzeige und Eingabefelder). */
export function roundExtent(e: ArchExtent): ArchExtent {
  const r = (v: number) => Math.round(v * 10) / 10;
  return {
    azimuthFromDeg: r(((e.azimuthFromDeg % 360) + 360) % 360),
    azimuthToDeg: r(((e.azimuthToDeg % 360) + 360) % 360),
    elevationFromDeg: r(e.elevationFromDeg),
    elevationToDeg: r(e.elevationToDeg),
  };
}

/** Azimutbreite im Uhrzeigersinn (0 < Breite ≤ 360°), wie im Kern. */
export function extentSpanDeg(e: ArchExtent): number {
  const w = (((e.azimuthToDeg - e.azimuthFromDeg) % 360) + 360) % 360;
  return w < 1e-9 ? 360 : w;
}

/**
 * Schritte des Verlaufs in der astronomischen Nacht, alle `everyMin` Minuten (volle Viertelstunden des Kerns
 * ausgedünnt). Ohne Nacht: leer.
 */
export function nightSteps(timeline: ArchStep[], dark: TimeInterval[], everyMin = 30): ArchStep[] {
  const inDark = (t: number) => dark.some((d) => t >= Date.parse(d.start) && t <= Date.parse(d.end));
  return timeline.filter((s) => {
    const t = Date.parse(s.utc);
    return inDark(t) && Math.round(t / 60000) % everyMin === 0;
  });
}

/** Kompassrichtung zu einem Azimut (8 Richtungen). */
export function compass(azDeg: number): string {
  const names = ["N", "NO", "O", "SO", "S", "SW", "W", "NW"];
  return names[Math.round((((azDeg % 360) + 360) % 360) / 45) % 8]!;
}

/** Wie steht der Bogen? Kurzbeschreibung aus der Neigung (0° = flach, 90° = senkrecht). */
export function tiltText(tiltDeg: number): string {
  if (tiltDeg >= 75) return "fast senkrecht";
  if (tiltDeg >= 50) return "steil";
  if (tiltDeg >= 25) return "schräg";
  return "flach";
}

/**
 * Gerader Rahmen einer Aufnahme für die Karte (Azimut, Höhe), im Uhrzeigersinn ab oben links: Breite = schmalste
 * Azimutbreite des Bildes in seiner Zeile, Höhe = vertikaler Bildwinkel. Der tatsächliche Bildrand ist ein Trapez
 * (geneigte Bilder sind unten schmaler); der Rahmen liegt innerhalb dieser Breite.
 */
export function tileRect(grid: SkyGrid, t: SkyTile): [number, number][] {
  const w = (grid.rows.find((r) => r.row === t.row)?.effectiveWidthDeg ?? grid.frameDeg[0]) / 2;
  const h = grid.frameDeg[1] / 2;
  const top = Math.min(90, t.elevationDeg + h);
  const bottom = Math.max(-90, t.elevationDeg - h);
  return [
    [t.azimuthDeg - w, top],
    [t.azimuthDeg + w, top],
    [t.azimuthDeg + w, bottom],
    [t.azimuthDeg - w, bottom],
  ];
}

/** Hinweis zum Rahmen (Mauszeiger). */
export function tileTitle(grid: SkyGrid, t: SkyTile): string {
  const f = (v: number) => v.toLocaleString("de-CH", { minimumFractionDigits: 1, maximumFractionDigits: 1 });
  const row = grid.rows.find((r) => r.row === t.row);
  const az = (v: number) => f(((v % 360) + 360) % 360);
  const edge = t.outline.map((o) => o[1]);
  return (
    `Aufnahme ${t.index} (Zeile ${t.row}, Spalte ${t.column}) · Achse Az ${az(t.azimuthDeg)}°, Höhe ${f(t.elevationDeg)}°` +
    ` · Rahmen ${f(row?.effectiveWidthDeg ?? grid.frameDeg[0])}° × ${f(grid.frameDeg[1])}° (schmalste Stelle);` +
    ` tatsächlicher Bildrand trapezförmig, Höhe ${f(Math.min(...edge))}° bis ${f(Math.max(...edge))}°`
  );
}
