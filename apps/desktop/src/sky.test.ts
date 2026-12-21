import { describe, expect, it } from "vitest";
import {
  followPosition,
  clampDeepSkyMagnitude,
  clampLimitingMagnitude,
  clampMinElevation,
  deepSkyClass,
  formatSize,
  framingText,
  nightDate,
  offsetFor,
  RATING_TEXT,
  starColor,
  starRadius,
} from "./sky.ts";

describe("Sternhimmel im Sucher (AST-005)", () => {
  it("Punktgrösse nach Helligkeit, begrenzt", () => {
    expect(starRadius(-1.44)).toBeCloseTo(4.29, 2);
    expect(starRadius(6)).toBeCloseTo(0.72, 2);
    expect(starRadius(12)).toBe(0.6);
    expect(starRadius(-5)).toBe(4.5);
    expect(starRadius(1)).toBeGreaterThan(starRadius(2));
  });

  it("Farbe nach B−V: blau, weiss, orange; ohne Wert weiss", () => {
    expect(starColor(null)).toBe("#ffffff");
    expect(starColor(-0.3)).toBe("rgb(155,176,255)");
    expect(starColor(1.5)).toBe("rgb(255,189,111)");
    expect(starColor(9)).toBe("rgb(255,160,90)");
    expect(starColor(Number.NaN)).toBe("#ffffff");
  });

  it("Grenzhelligkeit wird auf −2 … 12 mag begrenzt", () => {
    expect(clampLimitingMagnitude(6.04)).toBe(6);
    expect(clampLimitingMagnitude(20)).toBe(12);
    expect(clampLimitingMagnitude(-9)).toBe(-2);
    expect(clampLimitingMagnitude(Number.NaN)).toBe(6);
  });

  it("Ausrichten: Versatz so, dass Grundausrichtung + Versatz das Objekt trifft", () => {
    // Grundausrichtung (Mond) 100°/20°, bisher um +10°/−5° geschwenkt → Sucher 110°/15°.
    const o = offsetFor({ azimuthDeg: 110, elevationDeg: 15 }, { az: 10, el: -5 }, { azimuthDeg: 250, elevationDeg: 40 });
    expect(o).toEqual({ az: 150, el: 20 });
    // Über Nord: kürzester Weg (−20° statt +340°)
    expect(offsetFor({ azimuthDeg: 10, elevationDeg: 0 }, { az: 0, el: 0 }, { azimuthDeg: 350, elevationDeg: 0 }).az).toBe(-20);
    // Zenit wird auf 89° begrenzt
    expect(offsetFor({ azimuthDeg: 0, elevationDeg: 0 }, { az: 0, el: 0 }, { azimuthDeg: 0, elevationDeg: 90 }).el).toBe(89);
  });
});

describe("Himmelsqualität (AST-008)", () => {
  it("Datum der Nacht: bis Mittag zählt der Zeitpunkt zur Nacht des Vortags", () => {
    // 23:00 MESZ am 10.08. → Nacht vom 10.08.
    expect(nightDate("2027-08-10T21:00:00Z", "Europe/Zurich")).toBe("2027-08-10");
    // 02:00 MESZ am 11.08. → immer noch Nacht vom 10.08.
    expect(nightDate("2027-08-11T00:00:00Z", "Europe/Zurich")).toBe("2027-08-10");
    // 13:00 MEZ am 20.12. → Nacht vom 20.12.
    expect(nightDate("2026-12-20T12:00:00Z", "Europe/Zurich")).toBe("2026-12-20");
    // 11:30 MEZ am 21.12. → Nacht vom 20.12.
    expect(nightDate("2026-12-21T10:30:00Z", "Europe/Zurich")).toBe("2026-12-20");
  });

  it("Bewertungen haben Text und Klasse", () => {
    expect(RATING_TEXT.GOOD[0]).toBe("gut");
    expect(RATING_TEXT.UNKNOWN[1]).toBe("rating-unknown");
  });
});

describe("Deep-Sky (AST-006)", () => {
  it("Grenzen der Eingaben", () => {
    expect(clampDeepSkyMagnitude(20)).toBe(16);
    expect(clampDeepSkyMagnitude(Number.NaN)).toBe(10);
    expect(clampDeepSkyMagnitude(9.96)).toBe(10);
    expect(clampMinElevation(30.4)).toBe(30);
    expect(clampMinElevation(-20)).toBe(-5);
    expect(clampMinElevation(Number.NaN)).toBe(30);
  });

  it("Zeichenklasse nach Typ", () => {
    expect(deepSkyClass("G")).toBe("galaxy");
    expect(deepSkyClass("Cl+N")).toBe("nebula");
    expect(deepSkyClass("PN")).toBe("nebula");
    expect(deepSkyClass("GCl")).toBe("cluster");
    expect(deepSkyClass("Other")).toBe("other");
  });

  it("Grösse als Text", () => {
    // Dezimaltrennzeichen nach Gebietsschema (de-CH: Punkt)
    expect(formatSize(177.83, 69.66)).toMatch(/^2[.,]96° × 1[.,]16°$/);
    expect(formatSize(6, 4)).toBe("6′ × 4′");
    expect(formatSize(13.71, 11.67)).toBe("14′ × 12′");
    expect(formatSize(1.27, 1.27)).toMatch(/^1[.,]3′$/);
    expect(formatSize(null)).toBe("Grösse unbekannt");
  });

  it("Urteil zum Bildausschnitt", () => {
    const base = { focalForHalfHeightMm: 231.9 };
    expect(framingText({ ...base, widthFraction: 0.25, heightFraction: 0.58, fits: true })).toBe(
      "passt ins Bild (25 % der Bildbreite, 58 % der Bildhöhe); grosse Achse = halbe Bildhöhe bei 232 mm",
    );
    expect(framingText({ ...base, widthFraction: 0.5, heightFraction: 1.17, fits: false })).toMatch(/^passt nicht ins Bild/);
    expect(framingText({ ...base, widthFraction: 0.04, heightFraction: 0.09, fits: true })).toMatch(/^sehr klein/);
  });
});

describe("Objekt folgen", () => {
  const scene = {
    bodies: [{ body: "sun", azimuthDeg: 100, elevationApparentDeg: 20 }],
    planets: { planets: [{ body: "jupiter", azimuthDeg: 200, elevationApparentDeg: -5 }] },
    sky: { target: { azimuthDeg: 300, elevationDeg: 40 } },
  } as unknown as Parameters<typeof followPosition>[0];

  it("findet Sonne, Planet und gewähltes Objekt", () => {
    expect(followPosition(scene, "sun")).toEqual({ azimuthDeg: 100, elevationDeg: 20 });
    expect(followPosition(scene, "jupiter")).toEqual({ azimuthDeg: 200, elevationDeg: -5 });
    expect(followPosition(scene, "object")).toEqual({ azimuthDeg: 300, elevationDeg: 40 });
    expect(followPosition(scene, "mars")).toBeNull();
  });

  it("findet Satellit und Komet, auch ohne Bildpunkt", () => {
    const with_ = {
      skyObjects: { satellite: { now: { azimuthDeg: 10, elevationDeg: -20 }, points: [] }, comets: [{ label: "2P/Encke", azimuthDeg: 40, elevationDeg: 5, image: null }], radiants: [] },
    } as unknown as Parameters<typeof followPosition>[0];
    expect(followPosition(with_, "satellite")).toEqual({ azimuthDeg: 10, elevationDeg: -20 });
    expect(followPosition(with_, "comet:2P/Encke")).toEqual({ azimuthDeg: 40, elevationDeg: 5 });
    expect(followPosition(with_, "comet:1P/Halley")).toBeNull();
  });

  it("ergibt einen Schwenk, der bei unveränderter Grundrichtung stabil bleibt", () => {
    const base = { azimuthDeg: 350, elevationDeg: 2 };
    const offset = offsetFor(base, { az: 0, el: 0 }, followPosition(scene, "sun")!);
    expect(offset).toEqual({ az: 110, el: 18 });
  });
});
