import { describe, expect, it } from "vitest";
import { parseObstacleMesh } from "./obstacle3d.ts";

/** Ein Gebäude mit quadratischem Grundriss (10 m) und ein Bewuchsdreieck, im Format des Kerns (Ost, oben, Nord). */
function sample(): ArrayBuffer {
  const square = (up: number) => [0, up, 100, 10, up, 100, 10, up, 110, 0, up, 110];
  const veg = [0, 5, 20, 1, 5, 20, 1, 5, 21];
  const surf = [2, 7, 30, 3, 7, 30, 3, 7, 31];
  const words: [number, boolean][] = [
    [1, false],
    [3, false],
    [3, false],
    [4, false],
    [1, false],
    ...square(0).map((v): [number, boolean] => [v, true]),
    ...square(12).map((v): [number, boolean] => [v, true]),
    ...veg.map((v): [number, boolean] => [v, true]),
    ...surf.map((v): [number, boolean] => [v, true]),
  ];
  const buffer = new ArrayBuffer(4 * words.length);
  const view = new DataView(buffer);
  words.forEach(([v, float], i) => (float ? view.setFloat32(4 * i, v, true) : view.setUint32(4 * i, v, true)));
  return buffer;
}

describe("Hindernisse der 3D-Szene", () => {
  it("baut Wände und Dach und dreht Norden nach -z", () => {
    const m = parseObstacleMesh(sample());
    expect(m.buildingCount).toBe(1);
    expect(m.estimatedCount).toBe(1);
    // 4 Wände × 2 + 2 Dachdreiecke, je 9 Zahlen.
    expect(m.buildings.length).toBe(10 * 9);
    const z = Array.from(m.buildings).filter((_, i) => i % 3 === 2);
    expect(Math.max(...z)).toBe(-100);
    expect(Math.min(...z)).toBe(-110);
    expect(Array.from(m.vegetation)).toEqual([0, 5, -20, 1, 5, -20, 1, 5, -21]);
    expect(Array.from(m.surface)).toEqual([2, 7, -30, 3, 7, -30, 3, 7, -31]);
  });

  it("weist eine abgeschnittene Antwort ab", () => {
    expect(() => parseObstacleMesh(sample().slice(0, 40))).toThrow();
  });
});
