import { describe, expect, it } from "vitest";
import { centerHeight, direction, fanIndices, lighting, meshIndices, parseTerrainMesh, threePositions, twilightPhase, viewText, type TerrainMesh } from "./terrain3d.ts";

function binary(rings: number, steps: number, fill: (ring: number, step: number) => [number, number, number]): ArrayBuffer {
  const buf = new ArrayBuffer(16 + 4 * rings + 12 * rings * steps);
  const dv = new DataView(buf);
  dv.setUint32(0, rings, true);
  dv.setUint32(4, steps, true);
  dv.setUint32(8, 0, true);
  dv.setFloat32(12, 1500, true);
  for (let i = 0; i < rings; i++) dv.setFloat32(16 + 4 * i, 100 * (i + 1), true);
  let o = 16 + 4 * rings;
  for (let i = 0; i < rings; i++)
    for (let j = 0; j < steps; j++) for (const v of fill(i, j)) (dv.setFloat32(o, v, true), (o += 4));
  return buf;
}

/** Ebenes Gitter: Ring i im Abstand 100·(i+1), Schritt j bei Azimut 360·j/n, Höhe −50 m. */
const flat = (rings: number, steps: number) =>
  binary(rings, steps, (i, j) => {
    const d = 100 * (i + 1);
    const az = (2 * Math.PI * j) / steps;
    return [d * Math.sin(az), -50, d * Math.cos(az)];
  });

describe("Geländegitter lesen", () => {
  it("liest Kopf, Ringe und Ecken", () => {
    const m = parseTerrainMesh(flat(4, 12));
    expect(m.rings).toBe(4);
    expect(m.azimuthSteps).toBe(12);
    expect(m.cameraHeightM).toBe(1500);
    expect(Array.from(m.ringDistanceM)).toEqual([100, 200, 300, 400]);
    expect(m.positions.length).toBe(4 * 12 * 3);
    // Schritt 3 von 12 = 90° = Osten: x = Abstand, z ≈ 0
    const i = 3 * (0 * 12 + 3);
    expect(m.positions[i]).toBeCloseTo(100, 3);
    expect(m.positions[i + 2]).toBeCloseTo(0, 3);
  });

  it("weist falsche Längen ab", () => {
    expect(() => parseTerrainMesh(new ArrayBuffer(8))).toThrow(/zu kurz/);
    const bad = flat(4, 12).slice(0, 100);
    expect(() => parseTerrainMesh(bad)).toThrow(/Aufbau/);
  });

  it("Three-Rahmen: Norden liegt bei −z", () => {
    const m = parseTerrainMesh(flat(3, 8));
    const t = threePositions(m);
    expect(t[2]).toBeCloseTo(-100, 3); // Ring 0, Schritt 0 = Norden
    expect(m.positions[2]).toBeCloseTo(100, 3); // Original bleibt unverändert
  });
});

describe("Dreiecke", () => {
  it("bilden alle Vierecke inklusive Naht und zeigen nach oben", () => {
    const m = parseTerrainMesh(flat(3, 8));
    const idx = meshIndices(m);
    expect(idx.length).toBe(6 * 2 * 8); // 2 Ringbänder × 8 Schritte × 2 Dreiecke × 3
    const p = threePositions(m);
    const at = (v: number): [number, number, number] => [p[3 * v]!, p[3 * v + 1]!, p[3 * v + 2]!];
    for (let t = 0; t < idx.length; t += 3) {
      const a = at(idx[t]!);
      const b = at(idx[t + 1]!);
      const c = at(idx[t + 2]!);
      const u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]] as const;
      const w = [c[0] - a[0], c[1] - a[1], c[2] - a[2]] as const;
      const ny = u[2] * w[0] - u[0] * w[2];
      expect(ny).toBeGreaterThan(0);
    }
  });

  it("lässt Vierecke mit fehlenden Ecken aus", () => {
    const m: TerrainMesh = parseTerrainMesh(flat(3, 8));
    m.positions[3 * (1 * 8 + 2)] = NaN;
    const idx = meshIndices(m);
    // Die Ecke (1,2) gehört zu vier Vierecken.
    expect(idx.length).toBe(6 * (16 - 4));
    expect(Array.from(idx)).not.toContain(1 * 8 + 2);
  });
});

describe("Mitte unter der Kamera", () => {
  it("Fächer schliesst den innersten Ring, Normale nach oben, Mittelhöhe = Mittel des Rings", () => {
    const m = parseTerrainMesh(flat(3, 8));
    expect(centerHeight(m)).toBeCloseTo(-50, 5);
    const fan = fanIndices(m, 24);
    expect(fan.length).toBe(3 * 8);
    const p = threePositions(m);
    const at = (v: number): [number, number, number] => (v === 24 ? [0, -50, 0] : [p[3 * v]!, p[3 * v + 1]!, p[3 * v + 2]!]);
    for (let t = 0; t < fan.length; t += 3) {
      const a = at(fan[t]!);
      const b = at(fan[t + 1]!);
      const c = at(fan[t + 2]!);
      expect((b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2])).toBeGreaterThan(0);
    }
  });

  it("lässt Dreiecke mit fehlenden Ecken aus", () => {
    const m = parseTerrainMesh(flat(3, 8));
    m.positions[3 * 2] = NaN;
    expect(fanIndices(m, 24).length).toBe(3 * 6);
  });
});

describe("Richtungen und Licht", () => {
  it("Richtung: Norden, Osten, Zenit", () => {
    const n = direction(0, 0);
    expect(n[0]).toBeCloseTo(0, 9);
    expect(n[2]).toBeCloseTo(1, 9);
    const e = direction(90, 0);
    expect(e[0]).toBeCloseTo(1, 9);
    expect(direction(10, 90)[1]).toBeCloseTo(1, 9);
  });

  it("Dämmerungsstufen an den Grenzen", () => {
    expect(twilightPhase(5)).toBe("Tag");
    expect(twilightPhase(-0.9)).toBe("bürgerliche Dämmerung");
    expect(twilightPhase(-6.1)).toBe("nautische Dämmerung");
    expect(twilightPhase(-12.1)).toBe("astronomische Dämmerung");
    expect(twilightPhase(-18.1)).toBe("Nacht");
  });

  it("Tag hell, Nacht dunkel; Mondlicht nur bei Nacht und Mond über dem Horizont", () => {
    const day = lighting(40, -20);
    const night = lighting(-30, 30);
    const nightNoMoon = lighting(-30, -5);
    expect(day.sunIntensity).toBeGreaterThan(0.8);
    expect(day.moonIntensity).toBe(0);
    expect(night.sunIntensity).toBe(0);
    expect(night.moonIntensity).toBeGreaterThan(0.1);
    expect(nightNoMoon.moonIntensity).toBe(0);
    expect(day.ambient).toBeGreaterThan(night.ambient);
    expect(day.skyTop).not.toBe(night.skyTop);
    expect(lighting(-30, null).moonIntensity).toBe(0);
  });

  it("Farben sind gültige Hex-Werte", () => {
    for (const e of [-40, -18, -12, -6, -2, 0, 5, 30, 70]) {
      const l = lighting(e, 10);
      for (const c of [l.skyTop, l.skyHorizon, l.sunColor]) expect(c).toMatch(/^#[0-9a-f]{6}$/);
    }
  });

  it("Sucher-Zeile", () => {
    expect(viewText(144.2558, 14.3759, 8.2, 0)).toBe("Azimut 144.3°, Höhe 14.4°, Roll 0.0°, Bildwinkel vertikal 8.2°");
  });
});
