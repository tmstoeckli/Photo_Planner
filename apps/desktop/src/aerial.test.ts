import { describe, expect, it } from "vitest";
import { AERIAL_SOURCE, coveringLayers } from "./aerial.ts";

describe("Luftbild", () => {
  it("fragt nur bei swisstopo und nur im Kartenfenster der Schweiz an", () => {
    expect(AERIAL_SOURCE.tiles.map((t) => new URL(t.replace(/[{}]/g, "")).host)).toEqual(["wmts.geo.admin.ch"]);
    expect(AERIAL_SOURCE.bounds).toEqual([5.140242, 45.398181, 11.47757, 48.230651]);
    expect(AERIAL_SOURCE.attribution).toBe("© swisstopo");
  });

  it("blendet nur Flächen und Linien über dem Luftbild aus, keine Beschriftungen", () => {
    const base = [
      { id: "land", type: "fill" },
      { id: "arrow", type: "symbol" },
      { id: "bridge", type: "line" },
      { id: "building-3d", type: "fill-extrusion" },
      { id: "city", type: "symbol" },
    ];
    expect(coveringLayers(base, "arrow")).toEqual(["bridge", "building-3d"]);
    expect(coveringLayers(base, undefined)).toEqual([]);
    expect(coveringLayers(base, "fehlt")).toEqual([]);
  });
});
