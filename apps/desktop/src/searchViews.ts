/** Kalender und Vergleich der Suchtreffer (SRCH-003): reine Aufbereitung der Treffer, gerechnet wird im Kern. */
import type { SearchCandidate } from "./api.ts";
import { utcToLocalSeconds } from "./timeline.ts";

/** Höchstzahl der Treffer im Vergleich. */
export const MAX_COMPARE = 4;

export interface CalendarDay {
  day: number;
  /** Treffer dieses (lokalen) Tages, nach Rang. */
  candidates: SearchCandidate[];
}

export interface CalendarMonth {
  /** `2034-04`. */
  key: string;
  year: number;
  month: number;
  /** Wochen ab Montag; `null` = Tag ausserhalb des Monats. */
  weeks: (CalendarDay | null)[][];
}

/** Lokales Datum `YYYY-MM-DD` eines Treffers (Anzeigezone). */
export const localDay = (utc: string) => utcToLocalSeconds(utc).slice(0, 10);

/** Monate mit mindestens einem Treffer, aufsteigend; die Tage tragen ihre Treffer. */
export function calendarMonths(candidates: SearchCandidate[]): CalendarMonth[] {
  const byDay = new Map<string, SearchCandidate[]>();
  for (const c of [...candidates].sort((a, b) => a.rank - b.rank)) {
    const d = localDay(c.utc);
    byDay.set(d, [...(byDay.get(d) ?? []), c]);
  }
  const keys = [...new Set([...byDay.keys()].map((d) => d.slice(0, 7)))].sort();
  return keys.map((key) => {
    const year = Number(key.slice(0, 4));
    const month = Number(key.slice(5, 7));
    const length = new Date(Date.UTC(year, month, 0)).getUTCDate();
    const lead = (new Date(Date.UTC(year, month - 1, 1)).getUTCDay() + 6) % 7; // Montag = 0
    const cells: (CalendarDay | null)[] = Array.from({ length: lead }, () => null);
    for (let day = 1; day <= length; day++) {
      cells.push({ day, candidates: byDay.get(`${key}-${String(day).padStart(2, "0")}`) ?? [] });
    }
    while (cells.length % 7 !== 0) cells.push(null);
    const weeks: (CalendarDay | null)[][] = [];
    for (let i = 0; i < cells.length; i += 7) weeks.push(cells.slice(i, i + 7));
    return { key, year, month, weeks };
  });
}

/** Ränge der Auswahl, die es noch gibt, höchstens `MAX_COMPARE`. */
export function keepPicked(picked: number[], candidates: SearchCandidate[]): number[] {
  const ranks = new Set(candidates.map((c) => c.rank));
  return picked.filter((r) => ranks.has(r)).slice(0, MAX_COMPARE);
}

/** Schaltet einen Rang in der Auswahl um; über `MAX_COMPARE` hinaus wird nichts hinzugefügt. */
export function togglePicked(picked: number[], rank: number): number[] {
  if (picked.includes(rank)) return picked.filter((r) => r !== rank);
  return picked.length >= MAX_COMPARE ? picked : [...picked, rank];
}

/** Stellen der besten Werte (gleiche Werte zählen alle); `higher` = grösser ist besser. */
export function bestIndexes(values: number[], higher: boolean): number[] {
  if (values.length < 2) return [];
  const best = higher ? Math.max(...values) : Math.min(...values);
  return values.flatMap((v, i) => (v === best ? [i] : []));
}
