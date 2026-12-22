import { describe, expect, it } from "vitest";
import { mapShapes, shapeOwner, shapesOfProject, type Shape } from "./shapes.ts";

const A = "0d2b6a0e-5a7c-4f1e-8b3a-9c4d2e1f0a01";
const B = "7a1c3e55-2b9d-4c60-8f21-5d6e7a8b9c02";
const projects = [
  { id: A, title: "Eiger im Winter" },
  { id: B, title: "Niesen" },
];
const shape = (id: string, projectId?: string | null): Shape => ({
  id,
  name: `Form ${id}`,
  kind: "line",
  points: [
    { latitudeDeg: 46.5, longitudeDeg: 8 },
    { latitudeDeg: 46.6, longitudeDeg: 8.1 },
  ],
  ...(projectId === undefined ? {} : { projectId }),
});

describe("Formen je Projekt", () => {
  const all = [shape("alle"), shape("leer", null), shape("a", A), shape("b", B)];

  it("zeigt im Projekt die Formen für alle Projekte und die eigenen", () => {
    expect(shapesOfProject(all, A).map((s) => s.id)).toEqual(["alle", "leer", "a"]);
    expect(shapesOfProject(all, B).map((s) => s.id)).toEqual(["alle", "leer", "b"]);
    // Ein Projekt ohne eigene Formen sieht nur die für alle.
    expect(shapesOfProject(all, "00000000-0000-4000-8000-000000000000").map((s) => s.id)).toEqual(["alle", "leer"]);
  });

  it("benennt, wem eine Form gehört", () => {
    expect(shapeOwner(all[0]!, A, projects)).toBe("Alle Projekte");
    expect(shapeOwner(all[2]!, A, projects)).toBe("Dieses Projekt");
    expect(shapeOwner(all[3]!, A, projects)).toBe("Niesen");
    expect(shapeOwner(shape("x", "00000000-0000-4000-8000-000000000009"), A, projects)).toBe("Anderes Projekt");
  });

  it("gibt der Karte nur die Formen des Projekts, der Entwurf ersetzt seine gespeicherte Fassung", () => {
    const draft = { ...all[2]!, name: "Neu" };
    const onMap = mapShapes(shapesOfProject(all, A), draft);
    expect(onMap.map((s) => s.name)).toEqual(["Form alle", "Form leer", "Neu"]);
    expect(onMap.at(-1)?.draft).toBe(true);
  });
});
