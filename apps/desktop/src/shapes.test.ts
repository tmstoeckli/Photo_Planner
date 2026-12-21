import { describe, expect, it } from "vitest";
import { addPoint, formatArea, formatLength, mapShapes, measureText, type Shape } from "./shapes.ts";

const draft: Shape = { id: "a", name: "Zustieg", kind: "line", points: [] };

describe("Linien und Flächen", () => {
  it("rundet neue Punkte und begrenzt die Zahl", () => {
    const one = addPoint(draft, { latitudeDeg: 46.50000049, longitudeDeg: 8.0000006 });
    expect(one.points).toEqual([{ latitudeDeg: 46.5, longitudeDeg: 8.000001 }]);
    const full = { ...draft, points: Array.from({ length: 500 }, () => ({ latitudeDeg: 0, longitudeDeg: 0 })) };
    expect(addPoint(full, { latitudeDeg: 1, longitudeDeg: 1 }).points).toHaveLength(500);
  });

  it("zeigt den Entwurf anstelle seiner gespeicherten Fassung", () => {
    const shown = mapShapes([draft, { ...draft, id: "b" }], { ...draft, name: "neu" });
    expect(shown.map((s) => [s.name, s.draft])).toEqual([
      ["Zustieg", false],
      ["neu", true],
    ]);
  });

  it("schreibt Masse in passenden Einheiten", () => {
    expect(formatLength(850.4)).toBe("850 m");
    expect(formatLength(1234)).toBe("1.23 km");
    expect(formatArea(9999)).toContain("m²");
    expect(formatArea(25_000)).toBe("2.50 ha");
    expect(formatArea(3_000_000)).toBe("3.00 km²");
    const m = { lengthM: 100, segments: [], areaM2: null, selfIntersecting: true };
    expect(measureText("area", m)).toBe("Seiten kreuzen sich, keine Fläche · Umfang 100 m");
    expect(measureText("line", m)).toBe("Länge 100 m");
  });
});
