import { describe, expect, it } from "vitest";
import type { ArchStep, HorizonMask, MilkyWayArch, SkyGrid } from "./api.ts";
import { bandQuads, compass, tileRect, tileTitle, extentSpanDeg, nightSteps, roundExtent, sameExtent, terrainEdge, tiltText, wrappedPolygons, wrapRuns } from "./milkyWay.ts";

describe("Milchstrassenbogen im 360°-Horizont (UC-02)", () => {
  it("Linien werden am Nordsprung getrennt", () => {
    const pts = [350, 355, 359, 2, 6, 10].map((azimuthDeg) => ({ azimuthDeg }));
    expect(wrapRuns(pts).map((r) => r.map((p) => p.azimuthDeg))).toEqual([
      [350, 355, 359],
      [2, 6, 10],
    ]);
  });

  it("Flächen über den Nordsprung: stetig gemacht und als zweite Kopie um 360° verschoben", () => {
    const q: [number, number][] = [
      [355, 10],
      [5, 12],
      [6, 2],
      [354, 0],
    ];
    expect(wrappedPolygons(q)).toEqual([
      [
        [355, 10],
        [365, 12],
        [366, 2],
        [354, 0],
      ],
      [
        [-5, 10],
        [5, 12],
        [6, 2],
        [-6, 0],
      ],
    ]);
    // ohne Überhang: eine Fläche; um den Zenit (Spanne > 120°): keine
    expect(wrappedPolygons([[10, 1], [20, 1], [20, 5]])).toHaveLength(1);
    expect(wrappedPolygons([[0, 85], [130, 86], [260, 85]])).toEqual([]);
  });

  it("Band nur, wo es über die untere Grenze reicht", () => {
    const edge = (el: number) => [0, 10, 20].map((a, i) => ({ lDeg: i, azimuthDeg: a, elevationDeg: el + i * 30 }));
    const arch = { northEdge: edge(-20), southEdge: edge(-40) } as unknown as MilkyWayArch;
    // Vierecke: [−20,10,−40,−10] und [10,40,−10,20]; mit Grenze −15 bleiben beide, mit Grenze 15 nur das zweite
    expect(bandQuads(arch, -15)).toHaveLength(2);
    expect(bandQuads(arch, 15)).toHaveLength(1);
  });

  it("Verlauf: nur in der astronomischen Nacht, alle 30 min", () => {
    const step = (utc: string): ArchStep => ({ utc, apexAzimuthDeg: 0, apexElevationDeg: 0, tiltDeg: 0, centerAzimuthDeg: 0, centerElevationDeg: 0, centerVisible: true });
    const tl = ["2027-04-06T19:45:00Z", "2027-04-06T20:00:00Z", "2027-04-06T20:15:00Z", "2027-04-06T20:30:00Z", "2027-04-07T03:00:00Z", "2027-04-07T03:30:00Z"].map(step);
    const dark = [{ start: "2027-04-06T19:55:00Z", end: "2027-04-07T03:05:00Z" }];
    expect(nightSteps(tl, dark).map((s) => s.utc)).toEqual(["2027-04-06T20:00:00Z", "2027-04-06T20:30:00Z", "2027-04-07T03:00:00Z"]);
    expect(nightSteps(tl, [])).toEqual([]);
  });

  it("Ausschnitt: Breite im Uhrzeigersinn, Runden, Vergleich", () => {
    const e = { azimuthFromDeg: 334.137, azimuthToDeg: 184.083, elevationFromDeg: 2.04, elevationToDeg: 54.36 };
    expect(extentSpanDeg(e)).toBeCloseTo(209.946, 9);
    expect(extentSpanDeg({ ...e, azimuthToDeg: 334.137 })).toBe(360);
    expect(roundExtent({ ...e, azimuthFromDeg: -25.86 })).toEqual({ azimuthFromDeg: 334.1, azimuthToDeg: 184.1, elevationFromDeg: 2, elevationToDeg: 54.4 });
    expect(sameExtent(e, { ...e, elevationToDeg: 54.362 })).toBe(true);
    expect(sameExtent(e, { ...e, elevationToDeg: 54.5 })).toBe(false);
  });

  it("Geländekante aus der Horizontmaske; Texte", () => {
    const mask = { stepDeg: 90, points: [0, 90, 180, 270].map((a, i) => ({ azimuthDeg: a, elevationDeg: i - 90 * (i === 3 ? 1 : 0) })) } as unknown as HorizonMask;
    expect(terrainEdge(mask)).toEqual({ stepDeg: 90, elevationDeg: [0, 1, 2, -87] });
    expect([compass(0), compass(79.1), compass(156.8), compass(349)]).toEqual(["N", "O", "SO", "N"]);
    expect([tiltText(82), tiltText(60), tiltText(41.9), tiltText(10)]).toEqual(["fast senkrecht", "steil", "schräg", "flach"]);
  });

  it("Rahmen der Aufnahmen gerade: schmalste Breite der Zeile × vertikaler Bildwinkel, oben höchstens 90°", () => {
    const tile = { index: 3, row: 2, column: 1, azimuthDeg: 350, elevationDeg: 62.98, outline: [[0, 36], [10, 90], [20, 40]] as [number, number][] };
    const grid = {
      frameDeg: [37.556, 54.043],
      rows: [
        { row: 1, elevationDeg: 27.02, effectiveWidthDeg: 33.701, columns: 9, stepDeg: 23.287, overlap: 0.309 },
        { row: 2, elevationDeg: 62.98, effectiveWidthDeg: 41.03, columns: 8, stepDeg: 25.567, overlap: 0.377 },
      ],
    } as unknown as SkyGrid;
    const [tl, tr, br, bl] = tileRect(grid, tile) as [[number, number], [number, number], [number, number], [number, number]];
    expect(tl[0]).toBeCloseTo(329.485, 9);
    expect(tr[0]).toBeCloseTo(370.515, 9);
    expect(tl[1]).toBe(90);
    expect(br[1]).toBeCloseTo(62.98 - 27.0215, 9);
    expect(tr[1]).toBe(tl[1]);
    expect(br[1]).toBe(bl[1]);
    expect(tileTitle(grid, tile)).toBe(
      "Aufnahme 3 (Zeile 2, Spalte 1) · Achse Az 350.0°, Höhe 63.0° · Rahmen 41.0° × 54.0° (schmalste Stelle); tatsächlicher Bildrand trapezförmig, Höhe 36.0° bis 90.0°",
    );
  });
});
