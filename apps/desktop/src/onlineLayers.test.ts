import { describe, expect, it } from "vitest";
import { coveringLayers, isShown, loadOnlineLayers, ONLINE_LAYER_IDS, ONLINE_LAYERS, setOnlineLayer } from "./onlineLayers.ts";

const memory = () => {
  const m = new Map<string, string>();
  return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) };
};

describe("Online-Ebenen", () => {
  it("fragen nur beim genannten Anbieter an", () => {
    for (const id of ONLINE_LAYER_IDS) {
      const l = ONLINE_LAYERS[id];
      const hosts = l.sources.flatMap((s) => s.tiles.map((t) => new URL(t.replace(/[{}]/g, "")).host));
      expect(new Set(hosts)).toEqual(new Set([l.consent.host]));
    }
    expect(ONLINE_LAYERS.aerial.sources[0]?.bounds).toEqual([5.140242, 45.398181, 11.47757, 48.230651]);
    // Landeskarte: Pixelkarte farbig als JPEG, nur im Gebiet der Schweiz, flächendeckend, unter dem Luftbild gezeichnet.
    const land = ONLINE_LAYERS.landmap;
    expect(land.sources[0]?.tiles[0]).toBe(
      "https://wmts.geo.admin.ch/1.0.0/ch.swisstopo.pixelkarte-farbe/default/current/3857/{z}/{x}/{y}.jpeg",
    );
    expect(land.sources[0]?.bounds).toEqual(ONLINE_LAYERS.aerial.sources[0]?.bounds);
    expect(land.covers).toBe(true);
    expect(land.key).not.toBe(ONLINE_LAYERS.aerial.key);
    expect(ONLINE_LAYER_IDS.indexOf("landmap")).toBeLessThan(ONLINE_LAYER_IDS.indexOf("aerial"));
    expect(ONLINE_LAYERS.nightlights.sources[0]?.tiles[0]).toContain("/{z}/{y}/{x}.png");
    expect(ONLINE_LAYERS.nightlights.sources[0]?.maxzoom).toBe(8);
    expect(ONLINE_LAYERS.protected.sources).toHaveLength(ONLINE_LAYERS.protected.legend?.length ?? 0);
    expect(ONLINE_LAYERS.protected.covers).toBe(false);
  });

  it("sind ohne Zustimmung aus und merken Wahl und Zustimmung je Ebene", () => {
    const storage = memory();
    const start = loadOnlineLayers(storage);
    expect(ONLINE_LAYER_IDS.some((id) => isShown(start[id]))).toBe(false);
    const on = setOnlineLayer(storage, start, "nightlights", true);
    expect(isShown(on.nightlights)).toBe(true);
    expect(isShown(on.aerial)).toBe(false);
    const off = setOnlineLayer(storage, on, "nightlights", false);
    expect(off.nightlights).toEqual({ on: false, consent: true });
    expect(loadOnlineLayers(storage)).toEqual(off);
  });

  it("blenden nur Flächen und Linien über der Bildebene aus, keine Beschriftungen", () => {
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
