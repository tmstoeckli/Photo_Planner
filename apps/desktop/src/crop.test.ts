import { describe, expect, it } from "vitest";
import { centeredCrop, cropInfo, dragCrop, fitCrop, parseCrop, ratioValue } from "./crop.ts";

const A = 3 / 2; // Bildfeld quer 36 × 24

describe("Beschnittrahmen (G2)", () => {
  it("festes Seitenverhältnis: 4:5 hoch in 3:2 quer", () => {
    expect(ratioValue("4:5")).toBe(0.8);
    const c = centeredCrop("4:5", A, 0.4);
    // h = w · 1,5 / 0,8 = 0,75
    expect(c.w).toBeCloseTo(0.4, 12);
    expect(c.h).toBeCloseTo(0.75, 12);
    expect(c.x).toBeCloseTo(0.3, 12);
    expect(c.y).toBeCloseTo(0.125, 12);
    // In Pixeln: 0,4 · 36 / (0,75 · 24) = 0,8.
    expect((c.w * 36) / (c.h * 24)).toBeCloseTo(0.8, 12);
  });

  it("zu hoch: Höhe 1, Breite aus dem Verhältnis; bleibt im Bild", () => {
    const c = fitCrop({ ratio: "9:16", x: 0.9, y: 0.5, w: 0.9, h: 0.1 }, A);
    expect(c.h).toBe(1);
    expect(c.w).toBeCloseTo(0.5625 / 1.5, 12);
    expect(c.x).toBeCloseTo(1 - c.w, 12);
    expect(c.y).toBe(0);
  });

  it("Ecke ziehen: gegenüberliegende Ecke bleibt stehen", () => {
    const c = { ratio: "free" as const, x: 0.2, y: 0.2, w: 0.5, h: 0.5 };
    const d = dragCrop(c, "nw", 0.1, 0.05, A);
    expect(d.x + d.w).toBeCloseTo(0.7, 12);
    expect(d.y + d.h).toBeCloseTo(0.7, 12);
    expect(d.w).toBeCloseTo(0.4, 12);
    expect(d.h).toBeCloseTo(0.45, 12);
    const m = dragCrop(c, "move", 0.5, -0.5, A);
    expect(m).toEqual({ ...c, x: 0.5, y: 0 });
  });

  it("Kennzahlen: halbe Breite = doppelte Brennweite, Pixel aus dem Kameraprofil", () => {
    const i = cropInfo({ ratio: "free", x: 0.25, y: 0.25, w: 0.5, h: 0.5 }, 24, { horizontalDeg: 73.74, verticalDeg: 53.13 }, { wide: 9504, high: 6336 });
    expect(i.equivalentFocalMm).toBe(48);
    // 2·atan(0,5·tan(36,87°)) = 2·atan(0,375) = 41,11°
    expect(i.horizontalDeg).toBeCloseTo((2 * Math.atan(0.5 * Math.tan((36.87 * Math.PI) / 180)) * 180) / Math.PI, 9);
    expect(i.pixels).toEqual({ wide: 4752, high: 3168, megapixels: (4752 * 3168) / 1e6 });
    expect(cropInfo({ ratio: "1:1", x: 0, y: 0, w: 1, h: 1 }, 24, { horizontalDeg: 1, verticalDeg: 1 }, null).pixels).toBeNull();
  });

  it("gespeicherten Rahmen lesen, Unsinn verwerfen", () => {
    expect(parseCrop(JSON.stringify({ ratio: "1:1", x: 0.1, y: 0.2, w: 0.3, h: 0.45 }))).toEqual({ ratio: "1:1", x: 0.1, y: 0.2, w: 0.3, h: 0.45 });
    expect(parseCrop(JSON.stringify({ ratio: "7:3", x: 0, y: 0, w: 1, h: 1 }))).toBeNull();
    expect(parseCrop("{kaputt")).toBeNull();
    expect(parseCrop(null)).toBeNull();
  });
});
