/** Wetter (MET-001, MET-004, P4 Etappe 6): Texte und Formate der Oberfläche; gerechnet wird im Kern. */
import type { WeatherAgreement, WeatherForecastInfo, WeatherModelStatus, WeatherRegimeKind, WeatherState } from "./api.ts";

/** Wert mit Nachkommastellen, «–» ohne Wert. */
export function weatherValue(v: number | null | undefined, decimals: number): string {
  if (v === null || v === undefined || !Number.isFinite(v)) return "–";
  return v.toLocaleString("de-CH", { minimumFractionDigits: decimals, maximumFractionDigits: decimals });
}

export const AGREEMENT_TEXT: Record<WeatherAgreement, string> = {
  AGREE: "Modelle einig",
  DIFFER: "Modelle uneinig",
  SINGLE: "nur ein Modell",
  NONE: "keine Angabe",
};

export const REGIME_TITLE: Record<WeatherRegimeKind, string> = {
  BEFORE: "Vor der Prognose",
  PAST: "Vergangenheit",
  SHORT: "Kurzfrist",
  MEDIUM: "Mittelfrist",
  BEYOND: "Keine Vorhersage",
};

export const STATE_TEXT: Partial<Record<WeatherState, string>> = {
  CURRENT: "aktuell",
  STALE: "veraltet",
  EXPIRED: "abgelaufen",
};

/** «vor 3 h», «vor 1 Tag 4 h» aus dem Alter in Stunden. */
export function ageHoursText(h: number | null | undefined): string {
  if (h === null || h === undefined || !Number.isFinite(h)) return "Alter unbekannt";
  if (h < 0) return "in der Zukunft";
  const total = Math.floor(h);
  if (total < 1) return "vor weniger als 1 h";
  if (total < 24) return `vor ${total} h`;
  const d = Math.floor(total / 24);
  const rest = total % 24;
  return `vor ${d} ${d === 1 ? "Tag" : "Tagen"}${rest > 0 ? ` ${rest} h` : ""}`;
}

/** Zeitschritt des Modells: «1 h», «3 h», sonst «–». */
export function resolutionText(m: Pick<WeatherModelStatus, "resolutionH">): string {
  return m.resolutionH === null ? "–" : `${weatherValue(m.resolutionH, m.resolutionH % 1 === 0 ? 0 : 1)} h`;
}

/** Eine Zeile zum Zustand der Prognose. */
export function forecastStateLine(f: Pick<WeatherForecastInfo, "state" | "ageH">): string {
  const s = STATE_TEXT[f.state] ?? f.state.toLowerCase();
  return `${s}, Modelllauf ${ageHoursText(f.ageH)}`;
}

/** Höhe als «689 m», ohne Wert «–». */
export const metres = (v: number | null | undefined) => (v === null || v === undefined ? "–" : `${weatherValue(v, 0)} m`);

/** Spanne der Nebelobergrenze: «689–1381 m», «ab 1480 m», «bodennah bis 656 m». */
export function fogRangeText(lowerM: number | null, upperM: number | null, groundM: number | null): string {
  if (lowerM === null) return "–";
  if (upperM === null) return `mindestens ${metres(lowerM)}`;
  if (groundM !== null && Math.abs(lowerM - groundM) < 0.5) return `bodennah, unter ${metres(upperM)}`;
  return `${weatherValue(lowerM, 0)}–${metres(upperM)}`;
}
