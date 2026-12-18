/**
 * Satelliten, Kometen, Meteorströme und Mondkonstellationen (AST-007, P4 Etappe 5): Einstellungen (lokal
 * gespeichert), Beschriftungen und Hilfen für Tabellen und Sucher. Gerechnet wird im Kern.
 */
import type { AgeState, BodyTransit, MoonSpecial, MoonSpecialKind, SatellitePass, SceneSkyObjects } from "./api.ts";

export const ISS_NORAD = 25544;

/** Einstellungen der Ebene (lokal gespeichert). */
export interface SkyObjectOptions {
  /** Ausgewählte Satelliten für die Überflugsuche (NORAD). */
  satellites: number[];
  /** Satellit, dessen Bahn im Sucher gezeigt wird. */
  trackSatellite: number | null;
  /** Standardhelligkeiten je Satellit (NORAD als Text) [mag]. */
  standardMagnitudes: Record<string, number>;
  /** Kometen im Sucher (höchstens 10). */
  comets: string[];
  /** Aktive Meteor-Radianten im Sucher. */
  radiants: boolean;
}

export const DEFAULT_SKY_OBJECT_OPTIONS: SkyObjectOptions = {
  satellites: [ISS_NORAD],
  trackSatellite: null,
  standardMagnitudes: {},
  comets: [],
  radiants: false,
};

const isNum = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v);

/** Gespeicherte Einstellungen lesen; Unbekanntes fällt auf die Vorgabe zurück. */
export function parseSkyObjectOptions(text: string | null): SkyObjectOptions {
  try {
    const o = JSON.parse(text ?? "{}") as Record<string, unknown>;
    const sats = Array.isArray(o.satellites) ? o.satellites.filter(isNum).slice(0, 20) : DEFAULT_SKY_OBJECT_OPTIONS.satellites;
    const mags: Record<string, number> = {};
    if (o.standardMagnitudes && typeof o.standardMagnitudes === "object") {
      for (const [k, v] of Object.entries(o.standardMagnitudes as Record<string, unknown>)) {
        if (/^\d+$/.test(k) && isNum(v) && v > -5 && v < 15) mags[k] = v;
      }
    }
    return {
      satellites: sats.length > 0 ? sats : DEFAULT_SKY_OBJECT_OPTIONS.satellites,
      trackSatellite: isNum(o.trackSatellite) ? o.trackSatellite : null,
      standardMagnitudes: mags,
      comets: Array.isArray(o.comets) ? o.comets.filter((c): c is string => typeof c === "string").slice(0, 10) : [],
      radiants: typeof o.radiants === "boolean" ? o.radiants : false,
    };
  } catch {
    return DEFAULT_SKY_OBJECT_OPTIONS;
  }
}

/** Anfrage an die Szene; `null`, wenn nichts gezeigt wird. */
export function sceneSkyObjects(o: SkyObjectOptions): SceneSkyObjects | null {
  if (o.trackSatellite === null && o.comets.length === 0 && !o.radiants) return null;
  return {
    satellite: o.trackSatellite,
    standardMagnitude: o.trackSatellite !== null ? (o.standardMagnitudes[String(o.trackSatellite)] ?? null) : null,
    comets: o.comets,
    radiants: o.radiants,
  };
}

/** Standardhelligkeit aus einer Eingabe («−1,8», «-1.8», leer = keine). */
export function parseMagnitude(text: string): number | null | "invalid" {
  const t = text.trim().replace(",", ".").replace("−", "-");
  if (t === "") return null;
  const v = Number(t);
  return Number.isFinite(v) && v > -5 && v < 15 ? v : "invalid";
}

export const AGE_TEXT: Record<AgeState, string> = {
  CURRENT: "aktuell",
  STALE: "veraltet",
  EXPIRED: "abgelaufen",
};

const fmt = (v: number, d = 1) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });

/** Alter der Elemente als Text. */
export function ageText(days: number): string {
  if (days < 1) return `${fmt(days * 24, 0)} h`;
  return `${fmt(days, 1)} Tage`;
}

/** Beschriftung eines Transits. */
export function transitText(t: BodyTransit): string {
  const body = t.body === "sun" ? "Sonne" : "Mond";
  if (t.durationS !== undefined) {
    return `Transit vor ${body}: ${fmt(t.durationS, 2)} s, ${fmt(t.centerlineOffsetKm, 1)} km neben der Mittellinie`;
  }
  return `knapp an ${body} vorbei (${fmt(t.separationDeg, 2)}°); Mittellinie ${fmt(t.centerlineOffsetKm, 1)} km Richtung ${fmt(t.centerlineAzimuthDeg, 0)}°`;
}

/** Ist ein Überflug ganz oder teilweise sichtbar (Satellit im Sonnenlicht, Himmel dunkel)? */
export const passVisible = (p: SatellitePass) => p.visible.length > 0;

export const MOON_SPECIAL_TEXT: Record<MoonSpecialKind, string> = {
  SUPERMOON: "Supermond",
  MINIMOON: "Minimond",
  SUPER_NEW_MOON: "Super-Neumond",
  MINI_NEW_MOON: "Mini-Neumond",
  BLUE_MOON_MONTHLY: "Blue Moon (2. Vollmond im Monat)",
  BLUE_MOON_SEASONAL: "Blue Moon (3. von 4 Vollmonden der Jahreszeit)",
  YOUNG_CRESCENT: "Junge Mondsichel",
  OLD_CRESCENT: "Alte Mondsichel",
  STAR_APPROACH: "Mond nahe",
  STAR_OCCULTATION: "Bedeckung durch den Mond:",
};

/** Beschriftung einer Mondkonstellation. */
export function moonSpecialLabel(m: MoonSpecial): string {
  const base = MOON_SPECIAL_TEXT[m.kind];
  if (m.kind === "STAR_APPROACH") return `${base} ${m.star ?? ""} (${fmt(m.separationDeg ?? 0, 2)}°)`;
  if (m.kind === "STAR_OCCULTATION") return `${base} ${m.star ?? ""}`;
  if (m.kind === "YOUNG_CRESCENT" || m.kind === "OLD_CRESCENT") return `${base}, ${fmt(Math.abs(m.ageH ?? 0), 1)} h ${m.kind === "YOUNG_CRESCENT" ? "nach" : "vor"} Neumond`;
  if (m.kind.includes("MOON") && !m.kind.startsWith("BLUE")) return `${base}, ${Math.round(m.distanceKm).toLocaleString("de-CH")} km`;
  return base;
}

/** Ist das Ereignis am Standort zu sehen (Mond über dem Horizont, Himmel nicht taghell)? */
export function moonSpecialObservable(m: MoonSpecial): boolean {
  return m.moonElevationDeg > 0 && m.sunElevationDeg < -0.8;
}
