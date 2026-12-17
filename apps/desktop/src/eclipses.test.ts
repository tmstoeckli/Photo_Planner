import { describe, expect, it } from "vitest";
import type { EclipseContact, EclipseReport } from "./api.ts";
import { clampTrailMinutes, trailFromAstro } from "./sky.ts";
import { durationText, eclipseRows } from "./eclipses.ts";

const c = (utc: string, el = 10): EclipseContact => ({ utc, azimuthDeg: 100, elevationAirlessDeg: el, elevationObservedDeg: el });

const report: EclipseReport = {
  solar: [
    {
      kind: "TOTAL",
      c1: c("2026-08-12T17:31:00Z"),
      c2: c("2026-08-12T18:27:00Z"),
      max: c("2026-08-12T18:28:00Z"),
      c3: c("2026-08-12T18:28:45Z"),
      c4: c("2026-08-12T19:20:00Z", -1),
      magnitude: 1.0142,
      obscuration: 1,
      centralDurationS: 105.3,
      visibility: "PARTLY_VISIBLE",
    },
  ],
  lunar: [
    {
      kind: "TOTAL",
      p1: c("2026-03-03T08:44:00Z", -20),
      u1: c("2026-03-03T09:49:00Z", -20),
      u2: c("2026-03-03T11:04:00Z", -20),
      max: c("2026-03-03T11:33:40Z", -20),
      u3: c("2026-03-03T12:03:00Z", -20),
      u4: c("2026-03-03T13:17:00Z", -20),
      p4: c("2026-03-03T14:23:00Z", -20),
      umbralMagnitude: 1.15095,
      penumbralMagnitude: 2.18368,
      visibility: "NOT_VISIBLE",
    },
  ],
  notes: [],
};

describe("Finsternisse (VIS-004)", () => {
  it("Zeilen nach Zeit, Bezeichnung, Grösse, Dauer", () => {
    const rows = eclipseRows(report);
    expect(rows.map((r) => [r.body, r.label, r.size, r.visibility])).toEqual([
      ["moon", "Totale Mondfinsternis", "Kernschatten 1.151", "NOT_VISIBLE"],
      ["sun", "Totale Sonnenfinsternis", "1.014 (bedeckt 100.0 %)", "PARTLY_VISIBLE"],
    ]);
    expect(rows[0]!.note).toBe("Totalität: 59 min 0 s (überall gleich).");
    expect(rows[1]!.note).toBe("Totalität am Standort: 1 min 45 s.");
  });

  it("Dauer und Sternspur-Eingabe", () => {
    expect(durationText(44.6)).toBe("45 s");
    expect(durationText(3540)).toBe("59 min 0 s");
    expect(clampTrailMinutes(30.4)).toBe(30);
    expect(clampTrailMinutes(-5)).toBe(0);
    expect(clampTrailMinutes(1000)).toBe(720);
    expect(clampTrailMinutes(Number.NaN)).toBe(0);
  });
});

describe("Sternspuren aus dem Astro-Rechner", () => {
  const astro = (tracker: boolean, totalS: number) =>
    ({
      tracker: tracker ? { label: "Star Adventurer", maxS: 120, driftArcsecS: 0.01 } : null,
      sequence: { frames: 20, exposureS: 30, totalS, integrationS: 600, rotationDeg: 0, trailArcDeg: 0, endUtc: null },
    }) as unknown as Parameters<typeof trailFromAstro>[0];
  it("Dauer der Sequenz, Startracker ohne Spuren", () => {
    expect(trailFromAstro(null)).toBeNull();
    expect(trailFromAstro(astro(false, 619))).toEqual({ minutes: 10, text: "Sequenz 20 × 30 s: 10 min" });
    expect(trailFromAstro(astro(false, 20))!.minutes).toBe(1);
    expect(trailFromAstro(astro(true, 619))).toEqual({ minutes: 0, text: "Startracker «Star Adventurer»: keine Spuren" });
  });
});
