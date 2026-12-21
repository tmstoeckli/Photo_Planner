import { describe, expect, it } from "vitest";
import { withDrag, type DragState } from "./mapDrag.ts";
import { movePointOfShape, shapesExport, type Shape } from "./shapes.ts";

const p = (latitudeDeg: number, longitudeDeg: number) => ({ latitudeDeg, longitudeDeg });
const area: Shape = { id: "a", name: "Wiese", kind: "area", points: [p(46, 7), p(46.1, 7), p(46.1, 7.1)] };

describe("Formpunkte verschieben und exportieren (GEO-002)", () => {
  it("verschiebt nur den gezogenen Punkt", () => {
    expect(movePointOfShape(area, 1, p(46.2000004, 7.2)).points).toEqual([p(46, 7), p(46.2, 7.2), p(46.1, 7.1)]);
    expect(movePointOfShape(area, 9, p(0, 0))).toBe(area);
  });

  it("zeigt beim Ziehen nur den Entwurf verschoben, Sichtlinien bleiben", () => {
    const props = {
      observers: [],
      targets: [],
      sightLines: [{ from: p(46, 7), to: p(46, 7) }],
      shapes: [
        { points: [p(46, 7)], draft: false },
        { points: [p(46, 7), p(46.1, 7)], draft: true },
      ],
    };
    const d: DragState = { kind: "shape", id: "0", from: p(46, 7), to: p(45, 6) };
    const shown = withDrag(props, d);
    expect(shown.shapes.map((s) => s.points[0])).toEqual([p(46, 7), p(45, 6)]);
    expect(shown.sightLines).toEqual(props.sightLines);
  });

  it("gibt Formen mit Massen in den Export", () => {
    const data = shapesExport([area], { a: { lengthM: 30_000, segments: [], areaM2: 2_000_000, selfIntersecting: false } }, "2026-12-21T10:00:00Z");
    expect(data.title).toBe("Wiese");
    expect(data.shapes).toEqual([
      { label: "Wiese", closed: true, points: [[46, 7], [46.1, 7], [46.1, 7.1]], description: "Fläche 2.00 km² · Umfang 30.00 km" },
    ]);
  });
});
