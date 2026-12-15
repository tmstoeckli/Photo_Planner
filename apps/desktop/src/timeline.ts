/**
 * Zeitrechnung der Zeitleiste (AST-002): Schritte von Sekunden bis Jahren, Vor-/Rücklauf.
 *
 * Sekunden, Minuten und Stunden sind feste UTC-Dauern (über eine Zeitumstellung hinweg bleibt der
 * Abstand gleich). Tage, Monate und Jahre sind Kalenderschritte in der Anzeigezeitzone: Die lokale
 * Uhrzeit bleibt gleich, die Umrechnung nach UTC macht der Kern (`localToUtc`). Fällt der Tag auf ein
 * Monatsende, wird er begrenzt (31.01. + 1 Monat → 28./29.02.).
 */
import { DISPLAY_TIME_ZONE } from "./project.ts";

export type StepUnit = "second" | "minute" | "hour" | "day" | "month" | "year";

export const STEP_SECONDS: Partial<Record<StepUnit, number>> = { second: 1, minute: 60, hour: 3600 };

export interface Step {
  unit: StepUnit;
  n: number;
  label: string;
}

/** Schaltflächen der Zeitleiste, vom grössten zum kleinsten Schritt. */
export const STEPS: Step[] = [
  { unit: "year", n: 1, label: "1 J" },
  { unit: "month", n: 1, label: "1 Mt" },
  { unit: "day", n: 1, label: "1 T" },
  { unit: "hour", n: 1, label: "1 h" },
  { unit: "minute", n: 10, label: "10 min" },
  { unit: "minute", n: 1, label: "1 min" },
  { unit: "second", n: 1, label: "1 s" },
];

/** Geschwindigkeiten der Wiedergabe: Schritt je Takt. */
export const SPEEDS: Step[] = [
  { unit: "second", n: 10, label: "10 s" },
  { unit: "minute", n: 1, label: "1 min" },
  { unit: "minute", n: 10, label: "10 min" },
  { unit: "hour", n: 1, label: "1 h" },
  { unit: "day", n: 1, label: "1 Tag" },
  { unit: "month", n: 1, label: "1 Monat" },
];

/** Takt der Wiedergabe [ms]; länger als die Entprellung der Suchersszene (250 ms). */
export const PLAY_INTERVAL_MS = 600;

/** ISO-UTC ohne Millisekunden, wenn sie null sind (wie der Kern). */
function iso(ms: number): string {
  return new Date(ms).toISOString().replace(".000Z", "Z");
}

/** UTC um `seconds` verschieben. */
export function shiftUtc(utc: string, seconds: number): string {
  return iso(Date.parse(utc) + seconds * 1000);
}

/** Lokale Zeit `YYYY-MM-DDTHH:MM:SS` in der Zone. */
export function utcToLocalSeconds(utc: string, timeZone = DISPLAY_TIME_ZONE): string {
  const parts = new Intl.DateTimeFormat("sv-SE", {
    timeZone,
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hourCycle: "h23",
  }).formatToParts(new Date(utc));
  const get = (t: string) => parts.find((p) => p.type === t)?.value ?? "00";
  return `${get("year")}-${get("month")}-${get("day")}T${get("hour")}:${get("minute")}:${get("second")}`;
}

const pad = (v: number, w = 2) => String(v).padStart(w, "0");

/** Kalenderschritt auf einer lokalen Zeit `YYYY-MM-DDTHH:MM[:SS]`; Ergebnis mit Sekunden. */
export function shiftCalendar(local: string, unit: "day" | "month" | "year", n: number): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})(?::(\d{2}))?$/.exec(local);
  if (!m) throw new Error(`lokale Zeit nicht lesbar: ${local}`);
  let [y, mo, d] = [Number(m[1]), Number(m[2]), Number(m[3])];
  if (unit === "day") {
    const t = new Date(Date.UTC(y, mo - 1, d + n));
    [y, mo, d] = [t.getUTCFullYear(), t.getUTCMonth() + 1, t.getUTCDate()];
  } else {
    const months = y * 12 + (mo - 1) + (unit === "year" ? 12 * n : n);
    y = Math.floor(months / 12);
    mo = (months % 12) + 1;
    const last = new Date(Date.UTC(y, mo, 0)).getUTCDate();
    d = Math.min(d, last);
  }
  return `${pad(y, 4)}-${pad(mo)}-${pad(d)}T${m[4]}:${m[5]}:${m[6] ?? "00"}`;
}

/** Anteil (0…1) eines Zeitpunkts im Fenster; ausserhalb `null`. */
export function fractionOf(utc: string, from: string, to: string): number | null {
  const [t, a, b] = [Date.parse(utc), Date.parse(from), Date.parse(to)];
  if (!(b > a) || t < a || t > b) return null;
  return (t - a) / (b - a);
}

/** Zeitpunkt beim Anteil `f` des Fensters, auf ganze Sekunden gerundet. */
export function utcAtFraction(f: number, from: string, to: string): string {
  const [a, b] = [Date.parse(from), Date.parse(to)];
  const t = a + Math.min(1, Math.max(0, f)) * (b - a);
  return iso(Math.round(t / 1000) * 1000);
}

/** Frei gewählte Sonnenhöhen aus einer Eingabe wie «3, 10; -2,5»: Zahlen in [−90, 90], höchstens 16. */
export function parseLevels(text: string): { levels: number[]; error: string | null } {
  const parts = text
    .split(/[;\s]+|,(?=\s)|,$/)
    .map((p) => p.trim())
    .filter((p) => p !== "");
  const levels: number[] = [];
  for (const p of parts) {
    const v = Number(p.replace(",", ".").replace("−", "-"));
    if (!Number.isFinite(v) || Math.abs(v) > 90) return { levels: [], error: `«${p}» ist keine Höhe zwischen −90° und 90°` };
    if (!levels.includes(v)) levels.push(v);
  }
  if (levels.length > 16) return { levels: [], error: "höchstens 16 Sonnenhöhen" };
  return { levels: levels.sort((x, y) => x - y), error: null };
}
