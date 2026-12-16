import { describe, expect, it } from "vitest";
import { clampLimitingMagnitude, offsetFor, starColor, starRadius } from "./sky.ts";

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
