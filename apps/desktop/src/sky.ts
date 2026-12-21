import type { PlanetBody, Scene } from "./api.ts";
/** Darstellung des Sternhimmels im Sucher (AST-005): Punktgrösse nach Helligkeit, Farbe nach B−V. */
import type { Astro } from "./photoCalc.ts";

/** Radius in px: hell = gross; −1,5 mag → 4,5 px, 6 mag → 0,7 px. */
export function starRadius(mag: number): number {
  return Math.min(4.5, Math.max(0.6, 3.6 - 0.48 * mag));
}

/** Farbe aus dem Farbindex B−V (blau-weiss bis orange); ohne Wert weiss. */
export function starColor(bv: number | null): string {
  if (bv === null || !Number.isFinite(bv)) return "#ffffff";
  const stops: [number, [number, number, number]][] = [
    [-0.3, [155, 176, 255]],
    [0.0, [202, 215, 255]],
    [0.3, [248, 247, 255]],
    [0.6, [255, 244, 234]],
    [1.0, [255, 221, 180]],
    [1.5, [255, 189, 111]],
    [2.0, [255, 160, 90]],
  ];
  const x = Math.min(2.0, Math.max(-0.3, bv));
  for (let i = 1; i < stops.length; i++) {
    const [b, c] = stops[i]!;
    const [a, d] = stops[i - 1]!;
    if (x <= b) {
      const t = (x - a) / (b - a);
      const mix = d.map((v, k) => Math.round(v + (c[k]! - v) * t));
      return `rgb(${mix.join(",")})`;
    }
  }
  return "rgb(255,160,90)";
}

/** Grenzhelligkeit prüfen und auf eine Stelle runden (−2 … 12 mag). */
export function clampLimitingMagnitude(v: number): number {
  if (!Number.isFinite(v)) return 6;
  return Math.round(Math.min(12, Math.max(-2, v)) * 10) / 10;
}

/** Schwenk-Versatz, der den Sucher auf Azimut/Höhe ausrichtet (relativ zur Grundausrichtung auf Ziel bzw. Mond). */
export function offsetFor(
  current: { azimuthDeg: number; elevationDeg: number },
  offset: { az: number; el: number },
  aim: { azimuthDeg: number; elevationDeg: number },
  digits = 3,
): { az: number; el: number } {
  const baseAz = current.azimuthDeg - offset.az;
  const baseEl = current.elevationDeg - offset.el;
  const az = ((((aim.azimuthDeg - baseAz) % 360) + 540) % 360) - 180;
  const el = Math.min(89, Math.max(-89, aim.elevationDeg)) - baseEl;
  const k = 10 ** digits;
  return { az: Math.round(az * k) / k, el: Math.round(el * k) / k };
}

/**
 * Datum der Nacht (lokal), zu der ein Zeitpunkt gehört: bis 12 Uhr mittags zählt er zur Nacht des Vortags.
 * Die Himmelsqualität untersucht die Nacht von 12 Uhr dieses Datums bis 12 Uhr am Folgetag.
 */
export function nightDate(utc: string, timeZone: string): string {
  const t = Date.parse(utc) - 12 * 3600 * 1000;
  const parts = new Intl.DateTimeFormat("en-CA", { timeZone, year: "numeric", month: "2-digit", day: "2-digit" }).formatToParts(t);
  const get = (k: string) => parts.find((p) => p.type === k)?.value ?? "";
  return `${get("year")}-${get("month")}-${get("day")}`;
}

/** Text und CSS-Klasse einer Bewertung. */
export const RATING_TEXT: Record<"GOOD" | "FAIR" | "POOR" | "UNKNOWN", [string, string]> = {
  GOOD: ["gut", "rating-good"],
  FAIR: ["mittel", "rating-fair"],
  POOR: ["schlecht", "rating-poor"],
  UNKNOWN: ["unbekannt", "rating-unknown"],
};

// ---- Deep-Sky (AST-006, P3 Etappe 4) ----

/** Grenzhelligkeit Deep-Sky prüfen und auf eine Stelle runden (−2 … 16 mag). */
/**
 * Sternspuren aus dem Astro-Rechner: Dauer der Sequenz (erste Aufnahme bis Ende der letzten) in ganzen Minuten,
 * mindestens 1; mit Startracker keine Spuren (0).
 */
export function trailFromAstro(a: Astro | null): { minutes: number; text: string } | null {
  if (!a) return null;
  if (a.tracker) return { minutes: 0, text: `Startracker «${a.tracker.label}»: keine Spuren` };
  const minutes = clampTrailMinutes(Math.max(1, a.sequence.totalS / 60));
  return { minutes, text: `Sequenz ${a.sequence.frames} × ${a.sequence.exposureS} s: ${minutes} min` };
}

/** Dauer der Sternspuren [min]: 0 … 720, ganze Minuten; ungültig → 0. */
export function clampTrailMinutes(v: number): number {
  if (!Number.isFinite(v)) return 0;
  return Math.round(Math.min(720, Math.max(0, v)));
}

export function clampDeepSkyMagnitude(v: number): number {
  if (!Number.isFinite(v)) return 10;
  return Math.round(Math.min(16, Math.max(-2, v)) * 10) / 10;
}

/** Mindesthöhe des Sichtbarkeitsfensters prüfen (−5 … 85°, ganze Grad). */
export function clampMinElevation(v: number): number {
  if (!Number.isFinite(v)) return 30;
  return Math.round(Math.min(85, Math.max(-5, v)));
}

/** Zeichenklasse nach OpenNGC-Typ: Galaxien, Nebel, Sternhaufen, Sonstiges. */
export function deepSkyClass(kind: string): "galaxy" | "nebula" | "cluster" | "other" {
  if (kind === "G" || kind === "GPair" || kind === "GTrpl" || kind === "GGroup") return "galaxy";
  if (["PN", "HII", "EmN", "Neb", "RfN", "SNR", "DrkN", "Cl+N"].includes(kind)) return "nebula";
  if (kind === "OCl" || kind === "GCl" || kind === "*Ass") return "cluster";
  return "other";
}

/** Grösse in Bogenminuten bzw. Grad als Text («178′ × 70′», «2,96° × 1,16°»). */
export function formatSize(majorArcmin: number | null | undefined, minorArcmin?: number | null): string {
  if (majorArcmin === null || majorArcmin === undefined) return "Grösse unbekannt";
  const one = (a: number) =>
    a >= 60
      ? `${(a / 60).toLocaleString("de-CH", { maximumFractionDigits: 2 })}°`
      : `${a.toLocaleString("de-CH", { maximumFractionDigits: a < 10 ? 1 : 0 })}′`;
  return minorArcmin && minorArcmin !== majorArcmin ? `${one(majorArcmin)} × ${one(minorArcmin)}` : one(majorArcmin);
}

/** Urteil zum Bildausschnitt: Anteil am Bild und ob das Objekt hineinpasst. */
export function framingText(f: {
  widthFraction: number;
  heightFraction: number;
  fits: boolean;
  focalForHalfHeightMm: number;
}): string {
  const pct = (x: number) => `${Math.round(x * 100).toLocaleString("de-CH")} %`;
  const share = `${pct(f.widthFraction)} der Bildbreite, ${pct(f.heightFraction)} der Bildhöhe`;
  const fill = Math.max(f.widthFraction, f.heightFraction);
  const verdict = !f.fits ? "passt nicht ins Bild" : fill < 0.1 ? "sehr klein im Bild" : fill < 0.3 ? "klein im Bild" : "passt ins Bild";
  return `${verdict} (${share}); grosse Achse = halbe Bildhöhe bei ${Math.round(f.focalForHalfHeightMm).toLocaleString("de-CH")} mm`;
}

/** Was der Sucher beim Ändern der Zeit im Bild hält (AST-005). */
export type FollowId = "sun" | "moon" | "object" | "satellite" | `comet:${string}` | PlanetBody;

/** Lage des verfolgten Körpers in der berechneten Szene (scheinbare Höhe), `null` = nicht vorhanden. */
export function followPosition(scene: Scene, id: FollowId): { azimuthDeg: number; elevationDeg: number } | null {
  if (id === "object") {
    const t = scene.sky?.target;
    return t ? { azimuthDeg: t.azimuthDeg, elevationDeg: t.elevationDeg } : null;
  }
  if (id === "satellite") return scene.skyObjects?.satellite?.now ?? null;
  if (id.startsWith("comet:")) {
    const c = scene.skyObjects?.comets.find((x) => x.label === id.slice("comet:".length));
    return c ? { azimuthDeg: c.azimuthDeg, elevationDeg: c.elevationDeg } : null;
  }
  const b = id === "sun" || id === "moon" ? scene.bodies.find((x) => x.body === id) : scene.planets?.planets.find((x) => x.body === id);
  return b ? { azimuthDeg: b.azimuthDeg, elevationDeg: b.elevationApparentDeg } : null;
}
