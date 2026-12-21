import { describe, expect, it } from "vitest";
import { buildProject, duplicateScenario, fromProjectJson, newPlan, toProjectJson, type PlanState } from "./project.ts";

const object = { kind: "DEEP_SKY" as const, id: "DSO NGC0224", label: "M 31", mag: 3.4, constellation: "And", inCatalog: true };
const plan = (): PlanState => ({
  ...newPlan(),
  observers: [{ id: crypto.randomUUID(), label: "A", latitudeDeg: 46.6, longitudeDeg: 8, cameraHeightM: 1.6, groundM: 1000 }],
  skyTarget: object,
});

describe("Himmelsobjekt im Projekt (AST-006)", () => {
  it("speichert Kennung und Name und lädt sie wieder", () => {
    const loaded = fromProjectJson(toProjectJson(plan()));
    expect(loaded.skyTarget).toEqual({ ...object, mag: null, constellation: null });
  });

  it("lässt das Feld ohne Objekt weg", () => {
    const p = buildProject({ ...plan(), skyTarget: null });
    expect(p.scenarios[0]).not.toHaveProperty("skyObject");
    expect(fromProjectJson(JSON.stringify(p)).skyTarget).toBeNull();
  });

  it("übernimmt das Objekt in eine kopierte Variante", () => {
    expect(duplicateScenario(plan(), "Variante 2").skyTarget?.id).toBe("DSO NGC0224");
  });
});
