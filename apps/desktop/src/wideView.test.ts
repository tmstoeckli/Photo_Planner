import { describe, expect, it } from "vitest";
import type { CameraRig } from "@photoplanner/contracts";
import { cropInView, frameFraction, minWideFocal, stepWideFocal, wideRig } from "./wideView.ts";

const RAD = Math.PI / 180;
/** Horizontaler Bildwinkel einer Lochkamera, Sensor 36 mm breit. */
const hfov = (f: number) => (2 * Math.atan(18 / f)) / RAD;
const vfov = (f: number) => (2 * Math.atan(12 / f)) / RAD;

describe("Umgebung im Sucher (G2)", () => {
  it("600 mm in der Umgebung wie 24 mm: Rahmen 1/25 der Breite und Höhe", () => {
    const fr = frameFraction({ horizontalDeg: hfov(600), verticalDeg: vfov(600) }, { horizontalDeg: hfov(24), verticalDeg: vfov(24) });
    expect(fr.w).toBeCloseTo(24 / 600, 12);
    expect(fr.h).toBeCloseTo(24 / 600, 12);
  });

  it("kürzeste Umgebungsbrennweite: 120° Bildwinkel (Kleinbild 10,39 mm)", () => {
    const m = minWideFocal(600, hfov(600));
    expect(m).toBeCloseTo(18 / Math.tan(60 * RAD), 9);
    expect(hfov(m)).toBeCloseTo(120, 9);
  });

  it("Mausrad: verkleinern bis zur Grenze, vergrössern zurück bis zur gewählten Brennweite", () => {
    expect(stepWideFocal(null, 0.8, 600, 10)).toBe(480);
    expect(stepWideFocal(480, 0.8, 600, 10)).toBeCloseTo(384, 9);
    expect(stepWideFocal(12, 0.5, 600, 10)).toBe(10);
    expect(stepWideFocal(500, 1.25, 600, 10)).toBeNull();
    expect(stepWideFocal(null, 1.25, 600, 10)).toBeNull();
  });

  it("Kamera der Umgebung ohne Verzeichnung und Breathing, sonst gleich", () => {
    const rig = {
      id: "r",
      focalLengthMm: 600,
      rollDeg: 12,
      distortion: { k1: -0.01 },
      focusDistanceM: 50,
      focusBreathing: { x: 1 },
    } as unknown as CameraRig;
    const w = wideRig(rig, 24);
    expect(w.focalLengthMm).toBe(24);
    expect(w.rollDeg).toBe(12);
    expect("distortion" in w || "focusDistanceM" in w || "focusBreathing" in w).toBe(false);
    expect(rig.focalLengthMm).toBe(600);
  });

  it("Beschnitt liegt im Rahmen der gewählten Brennweite", () => {
    const c = cropInView({ ratio: "free", x: 0, y: 0, w: 1, h: 1 }, { w: 0.04, h: 0.04 });
    expect(c.x).toBeCloseTo(0.48, 12);
    expect(c.w).toBeCloseTo(0.04, 12);
    const d = cropInView({ ratio: "free", x: 0.25, y: 0.5, w: 0.5, h: 0.5 }, { w: 0.5, h: 0.5 });
    expect([d.x, d.y, d.w, d.h]).toEqual([0.375, 0.5, 0.25, 0.25]);
  });
});
