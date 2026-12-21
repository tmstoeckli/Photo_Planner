import { describe, expect, it } from "vitest";
import { MAX_TILES_PER_SIDE, splitIndices, textureUv, tilePlan, tilesToLoad, tileX, tileY } from "./terrainTexture.ts";

const eiger = { latitudeDeg: 46.6244, longitudeDeg: 8.0414 };

describe("Luftbild auf dem Gelände", () => {
  it("wählt den feinsten Zoom, der das Gebiet mit wenigen Kacheln deckt", () => {
    const far = tilePlan(eiger.latitudeDeg, eiger.longitudeDeg, 20_000);
    const near = tilePlan(eiger.latitudeDeg, eiger.longitudeDeg, 2_500);
    expect(Math.max(far.nx, far.ny)).toBeLessThanOrEqual(MAX_TILES_PER_SIDE);
    expect(near.z).toBeGreaterThan(far.z);
    // Eine Stufe feiner passte nicht mehr.
    const span = (z: number) => tileX(eiger.longitudeDeg + 0.262, z) - tileX(eiger.longitudeDeg - 0.262, z);
    expect(span(far.z + 1)).toBeGreaterThan(MAX_TILES_PER_SIDE - 1);
  });

  it("fragt nur Kacheln im Gebiet von swisstopo an", () => {
    const plan = tilePlan(eiger.latitudeDeg, eiger.longitudeDeg, 5_000);
    const tiles = tilesToLoad(plan);
    expect(tiles).toHaveLength(plan.nx * plan.ny);
    expect(tiles.every((t) => new URL(t.url).host === "wmts.geo.admin.ch")).toBe(true);
    expect(tiles[0]?.url).toContain(`/3857/${plan.z}/${plan.x0}/${plan.y0}.jpeg`);
    expect(tilesToLoad(tilePlan(64.1, -21.9, 5_000))).toHaveLength(0);
  });

  it("legt Norden oben und Osten rechts ins Bild", () => {
    const plan = tilePlan(eiger.latitudeDeg, eiger.longitudeDeg, 5_000);
    const geo = Float32Array.from([46.66, 8.0414, 46.6244, 8.09]);
    const [nu, nv, eu, ev, cu, cv] = textureUv(geo, eiger, plan);
    expect(nv).toBeGreaterThan(cv ?? 0);
    expect(eu).toBeGreaterThan(cu ?? 0);
    expect(nu).toBeCloseTo(cu ?? 0, 4);
    expect(ev).toBeCloseTo(cv ?? 0, 4);
    expect(cu).toBeCloseTo((tileX(eiger.longitudeDeg, plan.z) - plan.x0) / plan.nx, 6);
    expect(cv).toBeCloseTo(1 - (tileY(eiger.latitudeDeg, plan.z) - plan.y0) / plan.ny, 6);
  });

  it("trennt nahe und ferne Dreiecke", () => {
    // 3 Ringe × 3 Schritte, Mittelecke 9.
    const indices = Uint32Array.from([9, 0, 1, 0, 3, 1, 3, 6, 4]);
    const { near, far } = splitIndices(indices, 3, Float32Array.from([100, 1000, 5000]), 2500);
    expect(Array.from(near)).toEqual([9, 0, 1, 0, 3, 1]);
    expect(Array.from(far)).toEqual([3, 6, 4]);
  });
});
