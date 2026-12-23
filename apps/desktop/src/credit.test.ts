import { describe, expect, it } from "vitest";
import { terrainCredit } from "./credit.ts";

describe("Quellenangabe der Höhendaten", () => {
  it("nennt swissALTI3D und swissSURFACE3D mit © swisstopo, nur wenn swisstopo-Daten im Ergebnis stecken", () => {
    const alti = { id: "swisstopo-geodata", version: "swissALTI3D 2 m, ©swisstopo; Höhen LN02" };
    const surf = { id: "swisstopo-geodata", version: "swissSURFACE3D Raster 2022, ©swisstopo" };
    expect(terrainCredit([alti])).toBe("Höhendaten: swissALTI3D © swisstopo");
    expect(terrainCredit([alti, surf, alti])).toBe("Höhendaten: swissALTI3D, swissSURFACE3D © swisstopo");
    expect(terrainCredit([{ id: "copernicus-dem", version: "GLO-30" }])).toBeNull();
    expect(terrainCredit(undefined)).toBeNull();
  });
});
