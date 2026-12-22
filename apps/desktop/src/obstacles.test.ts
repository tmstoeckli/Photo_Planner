import { describe, expect, it } from "vitest";
import type { ObstaclePoint } from "./api.ts";
import { COVERAGE_TEXT, edgeText, obstacleAt, obstacleRuns, parseObstacleOptions } from "./obstacles.ts";

const pt = (azimuthDeg: number, elevationDeg: number): ObstaclePoint => ({
  azimuthDeg,
  elevationDeg,
  distanceM: 100,
  heightM: 20,
  estimated: false,
});

describe("Hindernis-Ebenen (TER-004)", () => {
  it("Optionen: Vorgabe beide Ebenen, ungültige Werte fallen zurück", () => {
    expect(parseObstacleOptions(null)).toEqual({ buildings: true, vegetation: true, surface: true });
    expect(parseObstacleOptions('{"buildings":false}')).toEqual({ buildings: false, vegetation: true, surface: true });
    expect(parseObstacleOptions('{"vegetation":"ja"}')).toEqual({ buildings: true, vegetation: true, surface: true });
    expect(parseObstacleOptions('{"surface":false}')).toEqual({ buildings: true, vegetation: true, surface: false });
    expect(parseObstacleOptions("kaputt")).toEqual({ buildings: true, vegetation: true, surface: true });
  });

  it("Linienzüge: Lücken ohne Hindernis und Azimutsprünge trennen", () => {
    const pts = [pt(0, 5), pt(0.1, 6), pt(0.2, -90), pt(0.3, 4), pt(0.4, 4), pt(1.0, 3)];
    const runs = obstacleRuns(pts, 0.1);
    expect(runs.map((r) => r.map((p) => p.azimuthDeg))).toEqual([[0, 0.1], [0.3, 0.4], [1.0]]);
    // über Nord hinweg zusammenhängend
    expect(obstacleRuns([pt(359.9, 2), pt(0, 2)], 0.1)).toHaveLength(1);
    expect(obstacleRuns([], 0.1)).toEqual([]);
  });

  it("Kante bei einem Azimut, rund um 360°", () => {
    const pts = [pt(0, 5), pt(90, -90), pt(180, 7), pt(270, 1)];
    expect(obstacleAt(pts, 90, 181)?.elevationDeg).toBe(7);
    expect(obstacleAt(pts, 90, 359)?.elevationDeg).toBe(5);
    expect(obstacleAt(pts, 90, -91)?.elevationDeg).toBe(1);
    expect(obstacleAt(pts, 90, 95)).toBeNull();
    expect(obstacleAt([], 1, 10)).toBeNull();
  });

  it("Texte", () => {
    expect(COVERAGE_TEXT.NONE).toBe("keine Daten");
    expect(edgeText("Gebäude", null)).toBe("Gebäude: keine Kante");
    expect(edgeText("Gebäude", { ...pt(10, 12.44), distanceM: 230.4, heightM: 25, estimated: true })).toMatch(
      /^Gebäude 12.4° \(230 m, 25 m hoch, geschätzt\)$/,
    );
    expect(edgeText("Bewuchs", { ...pt(10, 30), distanceM: 30, heightM: 20, estimated: true }, "Lage unsicher")).toMatch(
      /Lage unsicher\)$/,
    );
  });
});
