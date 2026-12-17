/**
 * Finsternisse (VIS-004, P3 Etappe 7): Zeilen für die Liste aus dem Ergebnis des Kerns, nach Zeit sortiert.
 */
import type { EclipseReport, EclipseVisibility, LunarEclipse, SolarEclipse } from "./api.ts";

export interface EclipseRow {
  key: string;
  body: "sun" | "moon";
  maxUtc: string;
  label: string;
  /** Grösse (und Bedeckungsgrad) als Text. */
  size: string;
  visibility: EclipseVisibility;
  note: string | null;
  eclipse: SolarEclipse | LunarEclipse;
}

const fmt = (v: number, d: number) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });

const SOLAR_LABEL = { PARTIAL: "Partielle Sonnenfinsternis", ANNULAR: "Ringförmige Sonnenfinsternis", TOTAL: "Totale Sonnenfinsternis" } as const;
const LUNAR_LABEL = { PENUMBRAL: "Halbschatten-Mondfinsternis", PARTIAL: "Partielle Mondfinsternis", TOTAL: "Totale Mondfinsternis" } as const;

/** Dauer in Minuten und Sekunden, z. B. «1 min 45 s». */
export function durationText(s: number): string {
  const r = Math.round(s);
  const m = Math.floor(r / 60);
  return m > 0 ? `${m} min ${r % 60} s` : `${r} s`;
}

export function eclipseRows(r: EclipseReport): EclipseRow[] {
  const solar: EclipseRow[] = r.solar.map((e) => ({
    key: `s${e.max.utc}`,
    body: "sun",
    maxUtc: e.max.utc,
    label: SOLAR_LABEL[e.kind],
    size: `${fmt(e.magnitude, 3)} (bedeckt ${fmt(e.obscuration * 100, 1)} %)`,
    visibility: e.visibility,
    note:
      e.centralDurationS !== null
        ? `${e.kind === "TOTAL" ? "Totalität" : "Ringförmigkeit"} am Standort: ${durationText(e.centralDurationS)}.`
        : null,
    eclipse: e,
  }));
  const lunar: EclipseRow[] = r.lunar.map((e) => ({
    key: `m${e.max.utc}`,
    body: "moon",
    maxUtc: e.max.utc,
    label: LUNAR_LABEL[e.kind],
    size:
      e.kind === "PENUMBRAL"
        ? `Halbschatten ${fmt(e.penumbralMagnitude, 3)}`
        : `Kernschatten ${fmt(e.umbralMagnitude, 3)}`,
    visibility: e.visibility,
    note:
      e.u2 && e.u3
        ? `Totalität: ${durationText((Date.parse(e.u3.utc) - Date.parse(e.u2.utc)) / 1000)} (überall gleich).`
        : null,
    eclipse: e,
  }));
  return [...solar, ...lunar].sort((a, b) => a.maxUtc.localeCompare(b.maxUtc));
}
