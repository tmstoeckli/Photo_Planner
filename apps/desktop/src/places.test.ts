import { describe, expect, it } from "vitest";
import { asSavedPlace, filterPlaces, samePlace } from "./places.ts";

const eiger = { name: "Eiger", latitudeDeg: 46.5776, longitudeDeg: 8.0053, elevationM: 3967 };

describe("gemerkte Orte", () => {
  it("übernimmt Punkt und Höhe und kürzt den Namen", () => {
    const p = asSavedPlace({ ...eiger, name: ` ${"x".repeat(130)} ` });
    expect(p.name).toHaveLength(120);
    expect(p.note).toBe("");
    expect(p.elevationM).toBe(3967);
    expect(p.id).toMatch(/^[0-9a-f-]{36}$/);
    expect(asSavedPlace({ ...eiger, name: "  " }).name).toBe("Ort ohne Namen");
  });

  it("erkennt denselben Ort an der Lage", () => {
    expect(samePlace(eiger, { ...eiger, name: "anders", latitudeDeg: 46.577601 })).toBe(true);
    expect(samePlace(eiger, { ...eiger, latitudeDeg: 46.5778 })).toBe(false);
  });

  it("filtert nach Name und Notiz", () => {
    const places = [
      { ...asSavedPlace(eiger), note: "Alpenglühen" },
      asSavedPlace({ ...eiger, name: "Niesen" }),
    ];
    expect(filterPlaces(places, "glüh").map((p) => p.name)).toEqual(["Eiger"]);
    expect(filterPlaces(places, "NIE").map((p) => p.name)).toEqual(["Niesen"]);
    expect(filterPlaces(places, " ")).toHaveLength(2);
  });
});
