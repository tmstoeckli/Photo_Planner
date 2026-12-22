import { describe, expect, it } from "vitest";
import type { SearchCandidate } from "./api.ts";
import { bestIndexes, calendarMonths, keepPicked, MAX_COMPARE, togglePicked } from "./searchViews.ts";

const hit = (rank: number, utc: string, score = 1 - rank / 10) => ({ rank, utc, score }) as SearchCandidate;

describe("Kalender der Suchtreffer (SRCH-003)", () => {
  it("zeigt nur Monate mit Treffern, ab Montag, mit den Treffern am lokalen Tag", () => {
    // 05.04.2034 23:41 Ortszeit (MESZ) = 21:41 UTC; 06.04.2034 00:30 Ortszeit = 05.04. 22:30 UTC.
    const months = calendarMonths([hit(2, "2034-04-05T22:30:00Z"), hit(1, "2034-04-05T21:41:00Z"), hit(3, "2036-01-02T10:00:00Z")]);
    expect(months.map((m) => m.key)).toEqual(["2034-04", "2036-01"]);
    const april = months[0]!;
    // 1. April 2034 ist ein Samstag: fünf leere Zellen davor.
    expect(april.weeks[0]!.slice(0, 5).every((d) => d === null)).toBe(true);
    expect(april.weeks[0]![5]!.day).toBe(1);
    expect(april.weeks.every((w) => w.length === 7)).toBe(true);
    const days = april.weeks.flat().filter((d) => d && d.candidates.length > 0);
    expect(days.map((d) => [d!.day, d!.candidates.map((c) => c.rank)])).toEqual([
      [5, [1]],
      [6, [2]],
    ]);
  });

  it("kennt Schaltjahr und Monatsende", () => {
    const [m] = calendarMonths([hit(1, "2028-02-10T12:00:00Z")]);
    expect(m!.weeks.flat().filter((d) => d).length).toBe(29);
  });
});

describe("Auswahl und Vergleich", () => {
  it("begrenzt die Auswahl und schaltet Ränge um", () => {
    let p: number[] = [];
    for (let r = 1; r <= MAX_COMPARE + 2; r++) p = togglePicked(p, r);
    expect(p).toEqual([1, 2, 3, 4]);
    expect(togglePicked(p, 2)).toEqual([1, 3, 4]);
  });

  it("lässt nur vorhandene Ränge in der Auswahl", () => {
    expect(keepPicked([1, 5, 2], [hit(1, "2034-04-05T21:41:00Z"), hit(2, "2034-04-06T21:41:00Z")])).toEqual([1, 2]);
  });

  it("findet beste Werte, auch bei Gleichstand", () => {
    expect(bestIndexes([0.2, 0.9, 0.9], true)).toEqual([1, 2]);
    expect(bestIndexes([3, 1, 2], false)).toEqual([1]);
    expect(bestIndexes([1], true)).toEqual([]);
  });
});
