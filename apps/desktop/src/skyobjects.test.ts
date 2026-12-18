import { describe, expect, it } from "vitest";
import type { MoonSpecial } from "./api.ts";
import {
  DEFAULT_SKY_OBJECT_OPTIONS,
  ISS_NORAD,
  ageText,
  moonSpecialLabel,
  moonSpecialObservable,
  parseMagnitude,
  parseSkyObjectOptions,
  sceneSkyObjects,
  transitText,
} from "./skyobjects.ts";

describe("Einstellungen Satelliten/Kometen/Radianten", () => {
  it("Vorgabe: ISS ausgewählt, nichts im Sucher", () => {
    expect(parseSkyObjectOptions(null)).toEqual(DEFAULT_SKY_OBJECT_OPTIONS);
    expect(DEFAULT_SKY_OBJECT_OPTIONS.satellites).toEqual([ISS_NORAD]);
    expect(sceneSkyObjects(DEFAULT_SKY_OBJECT_OPTIONS)).toBeNull();
  });

  it("verwirft Unbekanntes und begrenzt die Listen", () => {
    const o = parseSkyObjectOptions(
      JSON.stringify({
        satellites: [25544, "x", 48274],
        trackSatellite: 25544,
        standardMagnitudes: { "25544": -1.8, abc: 1, "48274": 99 },
        comets: Array.from({ length: 12 }, (_, i) => `C/${i}`),
        radiants: true,
      }),
    );
    expect(o.satellites).toEqual([25544, 48274]);
    expect(o.standardMagnitudes).toEqual({ "25544": -1.8 });
    expect(o.comets).toHaveLength(10);
    expect(parseSkyObjectOptions("{kaputt")).toEqual(DEFAULT_SKY_OBJECT_OPTIONS);
  });

  it("Szenenanfrage mit Standardhelligkeit des gezeigten Satelliten", () => {
    const o = { ...DEFAULT_SKY_OBJECT_OPTIONS, trackSatellite: 25544, standardMagnitudes: { "25544": -1.8 } };
    expect(sceneSkyObjects(o)).toEqual({ satellite: 25544, standardMagnitude: -1.8, comets: [], radiants: false });
    expect(sceneSkyObjects({ ...DEFAULT_SKY_OBJECT_OPTIONS, radiants: true })).toEqual({ satellite: null, standardMagnitude: null, comets: [], radiants: true });
  });

  it("Standardhelligkeit lesen", () => {
    expect(parseMagnitude("−1,8")).toBe(-1.8);
    expect(parseMagnitude(" ")).toBeNull();
    expect(parseMagnitude("hell")).toBe("invalid");
    expect(parseMagnitude("20")).toBe("invalid");
  });
});

const n = (v: number, d: number) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });

describe("Beschriftungen", () => {
  it("Alter und Transit", () => {
    expect(ageText(0.5)).toBe("12 h");
    expect(ageText(3.25)).toBe(`${n(3.25, 1)} Tage`);
    const base = {
      body: "sun" as const,
      utc: "2026-12-20T08:58:37Z",
      separationDeg: 0.204,
      bodyRadiusDeg: 0.2708,
      rangeKm: 900,
      bodyAzimuthDeg: 140,
      bodyElevationDeg: 11,
      centerlineOffsetKm: 7.21,
      centerlineAzimuthDeg: 44,
    };
    expect(transitText({ ...base, durationS: 2.246 })).toBe(`Transit vor Sonne: ${n(2.246, 2)} s, ${n(7.21, 1)} km neben der Mittellinie`);
    expect(transitText({ ...base, body: "moon", separationDeg: 0.8 })).toBe(`knapp an Mond vorbei (${n(0.8, 2)}°); Mittellinie ${n(7.21, 1)} km Richtung 44°`);
  });

  it("Mondkonstellationen", () => {
    const m: MoonSpecial = {
      kind: "SUPERMOON",
      utc: "2027-01-22T12:17:17Z",
      distanceKm: 357644.3,
      moonElevationDeg: -20,
      moonAzimuthDeg: 10,
      sunElevationDeg: 20,
      illuminatedFraction: 1,
      elongationDeg: 179,
    };
    expect(moonSpecialLabel(m)).toBe(`Supermond, ${(357644).toLocaleString("de-CH")} km`);
    expect(moonSpecialObservable(m)).toBe(false);
    expect(moonSpecialLabel({ ...m, kind: "BLUE_MOON_MONTHLY" })).toBe("Blue Moon (2. Vollmond im Monat)");
    expect(moonSpecialLabel({ ...m, kind: "YOUNG_CRESCENT", ageH: 30.25 })).toBe(`Junge Mondsichel, ${n(30.25, 1)} h nach Neumond`);
    expect(moonSpecialLabel({ ...m, kind: "STAR_OCCULTATION", star: "Antares" })).toBe("Bedeckung durch den Mond: Antares");
    expect(moonSpecialObservable({ ...m, moonElevationDeg: 15, sunElevationDeg: -10 })).toBe(true);
  });
});
