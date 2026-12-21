import { describe, expect, it } from "vitest";
import { flightPath, flightSeconds, pointAt, poseAt } from "./cameraPath.ts";

/** 1 km nach Norden, dann 1 km nach Osten; Boden auf −2 m. Je Punkt (Ost, oben, Nord). */
const corner = () => {
  const p: number[] = [];
  for (let n = 0; n <= 1000; n += 50) p.push(0, -2, n);
  for (let e = 50; e <= 1000; e += 50) p.push(e, -2, 1000);
  return Float32Array.from(p);
};

describe("Kamerafahrt entlang einer Linie", () => {
  it("fliegt in der Flughöhe und misst den Weg", () => {
    const path = flightPath(corner(), 100)!;
    expect(path.lengthM).toBeCloseTo(2000, 3);
    expect(pointAt(path, 500)).toEqual([0, 98, -500]);
  });

  it("schaut in Fahrtrichtung und leicht nach unten", () => {
    const path = flightPath(corner(), 100)!;
    const start = poseAt(path, 0);
    expect(start.yawDeg).toBeCloseTo(0, 3);
    expect(start.pitchDeg).toBeLessThan(0);
    expect(poseAt(path, 0.75).yawDeg).toBeCloseTo(90, 3);
    expect(poseAt(path, 1).yawDeg).toBeCloseTo(90, 3);
  });

  it("bleibt über einer Kuppe mindestens die halbe Höhe über Grund", () => {
    const ground = corner();
    ground[3 * 10 + 1] = 300;
    const path = flightPath(ground, 20)!;
    expect(path.positions[10]![1]).toBeGreaterThanOrEqual(310);
  });

  it("braucht zwei Punkte mit Höhe und begrenzt die Dauer", () => {
    expect(flightPath(Float32Array.from([0, 0, 0, Number.NaN, Number.NaN, Number.NaN]), 100)).toBeNull();
    expect(flightSeconds("line", flightPath(corner(), 100))).toBe(20);
    expect(flightSeconds("orbit", null)).toBe(40);
  });
});
