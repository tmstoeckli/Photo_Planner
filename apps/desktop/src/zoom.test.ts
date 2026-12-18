import { describe, expect, it } from "vitest";
import { MAX_ZOOM, NO_ZOOM, clampZoom, panBy, unzx, unzy, wheelFactor, zoomAt, zx, zy } from "./zoom.ts";

const W = 720;
const H = 480;

describe("Vergrössern und Verschieben (G1, nur Darstellung)", () => {
  it("der Punkt unter dem Mauszeiger bleibt beim Vergrössern stehen", () => {
    const z = zoomAt(NO_ZOOM, 2, 540, 120, W, H);
    expect(z.s).toBe(2);
    // Zeichnungspunkt (540, 120) liegt weiterhin bei (540, 120) am Bildschirm.
    expect(zx(z, 540)).toBeCloseTo(540, 9);
    expect(zy(z, 120)).toBeCloseTo(120, 9);
    expect(unzx(z, 540)).toBeCloseTo(540, 9);
    expect(unzy(z, 120)).toBeCloseTo(120, 9);
    // Ecke des Ausschnitts: 540 − 540/2 = 270, 120 − 120/2 = 60.
    expect(z.x).toBeCloseTo(270, 9);
    expect(z.y).toBeCloseTo(60, 9);
  });

  it("Ausschnitt bleibt in der Zeichnung; Massstab 1 … MAX_ZOOM", () => {
    expect(clampZoom({ s: 0.3, x: -50, y: 9e9 }, W, H)).toEqual(NO_ZOOM);
    const far = clampZoom({ s: 4, x: 9e9, y: -1 }, W, H);
    expect(far).toEqual({ s: 4, x: W - W / 4, y: 0 });
    expect(zoomAt(NO_ZOOM, 1e6, 10, 10, W, H).s).toBe(MAX_ZOOM);
    expect(zoomAt({ s: 2, x: 100, y: 100 }, 0.1, 10, 10, W, H)).toEqual(NO_ZOOM);
  });

  it("Ziehen verschiebt um die Strecke am Bildschirm, geteilt durch den Massstab", () => {
    const z = panBy({ s: 4, x: 200, y: 100 }, 40, -20, W, H);
    expect(z).toEqual({ s: 4, x: 190, y: 105 });
    // Ohne Vergrösserung bewegt sich nichts.
    expect(panBy(NO_ZOOM, 40, 40, W, H)).toEqual(NO_ZOOM);
  });

  it("Mausrad: nach vorn vergrössert, nach hinten verkleinert, Zeilen und Pixel gleichwertig", () => {
    expect(wheelFactor(-100, 0)).toBeCloseTo(1.25, 12);
    expect(wheelFactor(100, 0)).toBeCloseTo(0.8, 12);
    expect(wheelFactor(-3, 1)).toBeCloseTo(Math.pow(1.25, 0.99), 12);
  });
});
