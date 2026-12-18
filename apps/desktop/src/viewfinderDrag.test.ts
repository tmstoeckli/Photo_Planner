import { describe, expect, it } from "vitest";
import { panTilt, previewShift, rollDelta, wrap180, type DragView } from "./viewfinderDrag.ts";

const view: DragView = { w: 720, h: 480, hFovDeg: 54.43, rollDeg: 0, elevationDeg: 0 };
const C: [number, number] = [360, 240];

describe("Kamera mit der Maus ausrichten (G2)", () => {
  it("Ziehen von der Mitte zum rechten Rand schwenkt um den halben Bildwinkel nach links", () => {
    const { dAzDeg, dElDeg } = panTilt(view, C, [720, 240]);
    expect(dAzDeg).toBeCloseTo(-54.43 / 2, 9);
    expect(dElDeg).toBeCloseTo(0, 12);
  });

  it("Ziehen nach unten neigt die Kamera nach oben", () => {
    const f = 360 / Math.tan((54.43 / 2) * (Math.PI / 180));
    const { dAzDeg, dElDeg } = panTilt(view, C, [360, 340]);
    expect(dAzDeg).toBeCloseTo(0, 12);
    expect(dElDeg).toBeCloseTo((Math.atan(100 / f) * 180) / Math.PI, 9);
  });

  it("bei 60° Höhe zählt ein waagrechter Bildwinkel doppelt im Azimut", () => {
    const a = panTilt({ ...view, elevationDeg: 60 }, C, [400, 240]).dAzDeg;
    const b = panTilt(view, C, [400, 240]).dAzDeg;
    expect(a / b).toBeCloseTo(2, 9);
  });

  it("mit Roll 90° wird senkrechtes Ziehen zum Schwenk", () => {
    const { dAzDeg, dElDeg } = panTilt({ ...view, rollDeg: 90 }, C, [360, 300]);
    expect(Math.abs(dAzDeg)).toBeGreaterThan(1);
    expect(dElDeg).toBeCloseTo(0, 9);
  });

  it("Drehen im Uhrzeigersinn um die Mitte verkleinert den Roll", () => {
    // Von rechts (0°) nach unten (90° am Bildschirm, im Uhrzeigersinn).
    expect(rollDelta(view, [460, 240], [360, 340])).toBeCloseTo(-90, 9);
    expect(wrap180(270)).toBe(-90);
  });

  it("Vorschau ist die Umkehrung: der Inhalt wandert genau mit der Maus", () => {
    const v = { ...view, rollDeg: 25, elevationDeg: 30 };
    const a: [number, number] = [300, 200];
    const b: [number, number] = [380, 250];
    const { dAzDeg, dElDeg } = panTilt(v, C, b);
    const sh = previewShift(v, dAzDeg, dElDeg, 0);
    // Ein Punkt in der Mitte landet unter der Maus.
    expect(C[0] + sh.dx).toBeCloseTo(b[0], 6);
    expect(C[1] + sh.dy).toBeCloseTo(b[1], 6);
    expect(previewShift(v, 0, 0, 12).rotateDeg).toBe(-12);
    expect(a).toEqual([300, 200]);
  });
});
