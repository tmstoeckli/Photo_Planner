import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { defaultLayers, fromProjectJson, newPlan, toProjectJson, utcToLocalInput, type PlanState } from "./project.ts";

const fixture = (name: string) =>
  readFileSync(join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..", "tests", "contracts", "valid", name), "utf8");

function samplePlan(): PlanState {
  const obs = (label: string, lat: number, lon: number, ground: number) => ({
    id: crypto.randomUUID(),
    label,
    latitudeDeg: lat,
    longitudeDeg: lon,
    cameraHeightM: 1.6,
    groundM: ground,
  });
  const tgt = (label: string, lat: number, lon: number, ground: number | null) => ({
    id: crypto.randomUUID(),
    label,
    latitudeDeg: lat,
    longitudeDeg: lon,
    groundM: ground,
  });
  const observers = [obs("Männlichen", 46.6122, 7.9416, 2230.1), obs("Kleine Scheidegg", 46.585, 7.9614, 2061)];
  const targets = [tgt("Eiger", 46.5775, 8.0053, 3953.4), tgt("Mönch", 46.5589, 7.9972, 4095.6), tgt("Jungfrau", 46.5364, 7.9625, null)];
  return {
    ...newPlan(),
    title: "Drei Gipfel",
    observers,
    targets,
    activeObserverId: observers[1]!.id,
    viewTargetId: targets[1]!.id,
    offset: { az: -1.25, el: 0.4 },
    utc: "2027-06-23T23:52:00Z",
    demVersion: "GLO-30 (2 Kacheln)",
    map: { centerLatitudeDeg: 46.59, centerLongitudeDeg: 7.97, zoom: 11.5, bearingDeg: -12 },
    layers: { ...defaultLayers(), roads: false },
  };
}

describe("Projekt ↔ Arbeitszustand", () => {
  it("Roundtrip: zwei Standorte, drei Ziele, Sucher, Karte und Ebenen (GEO-002, FR-001)", () => {
    const plan = samplePlan();
    const back = fromProjectJson(toProjectJson(plan));
    expect(back.title).toBe(plan.title);
    expect(back.observers).toEqual(plan.observers);
    expect(back.targets).toEqual(plan.targets);
    expect(back.activeObserverId).toBe(plan.activeObserverId);
    expect(back.viewTargetId).toBe(plan.viewTargetId);
    expect(back.offset).toEqual(plan.offset);
    expect(back.rig).toEqual(plan.rig);
    expect(back.utc).toBe(plan.utc);
    expect(back.demVersion).toBe(plan.demVersion);
    expect(back.map).toEqual(plan.map);
    expect(back.layers).toEqual(plan.layers);
  });

  it("Mehrere Kombinationen und Rechner-Einstellungen werden gespeichert (CAM-002, CAL-005)", () => {
    const plan = samplePlan();
    const other = { ...plan.rig, id: crypto.randomUUID(), label: "Weitwinkel 14 mm", focalLengthMm: 14 };
    plan.otherRigs = [other];
    plan.photoCalc = { ...plan.photoCalc, shot: { ...plan.photoCalc.shot, shutterS: 20, apertureF: 2.8 }, storage: { cardGb: 64 } };
    const back = fromProjectJson(toProjectJson(plan));
    expect(back.rig).toEqual(plan.rig);
    expect(back.otherRigs).toEqual([other]);
    expect(back.photoCalc).toEqual(plan.photoCalc);
    // Entfernte Kombination: Varianten verlieren den Bezug statt ungültig zu werden.
    back.otherRigs = [];
    back.rig = other;
    expect(() => toProjectJson(back)).not.toThrow();
  });

  it("Projekt mit Zubehör und Rechner-Einstellungen aus dem Fixture lässt sich laden und speichern", () => {
    const plan = fromProjectJson(fixture("project.with-photo-calc.v1.json"));
    expect(plan.otherRigs).toHaveLength(1);
    expect(plan.otherRigs[0]!.accessoryIds).toHaveLength(4);
    const again = JSON.parse(toProjectJson(plan)) as { equipment: { kind: string }[] };
    expect(again.equipment.map((e) => e.kind).sort()).toEqual(
      ["CAMERA_BODY", "CAMERA_BODY", "FILTER", "FILTER_HOLDER", "LENS", "SHOOTING_PROFILE", "STAR_TRACKER", "SUPPORT", "TELECONVERTER"].sort(),
    );
  });

  it("Refraktionsmodell und eigene Sonnenhöhen werden gespeichert (TER-005, AST-002)", () => {
    const plan: PlanState = {
      ...samplePlan(),
      refraction: { kind: "MANUAL", pressureHpa: 780, temperatureC: -12.5, terrainK: 0.2 },
      sunLevels: [-2.5, 3, 10],
    };
    const json = toProjectJson(plan);
    const scenario = JSON.parse(json).scenarios[0];
    expect(scenario.refraction).toEqual(plan.refraction);
    expect(scenario.sunElevationsDeg).toEqual([-2.5, 3, 10]);
    const back = fromProjectJson(json);
    expect(back.refraction).toEqual(plan.refraction);
    expect(back.sunLevels).toEqual(plan.sunLevels);
  });

  it("verwendete Profile werden als Kopie im Projekt gespeichert (CAM-001)", () => {
    const lib = JSON.parse(fixture("equipment-library.v1.json"));
    const [cam, lens, tc] = lib.profiles;
    const plan: PlanState = {
      ...samplePlan(),
      rig: {
        ...samplePlan().rig,
        focalLengthMm: 560,
        cameraBodyId: cam.id,
        lensId: lens.id,
        teleconverterId: tc.id,
        aspectRatio: "16:9",
        focusDistanceM: 30,
        focusBreathing: lens.focusBreathing,
      },
      // Ein nicht verwendetes Profil wird nicht mitgespeichert.
      equipment: [cam, lens, tc, { ...tc, id: crypto.randomUUID(), label: "unbenutzt" }],
    };
    const json = toProjectJson(plan);
    const doc = JSON.parse(json);
    expect(doc.equipment.map((e: { id: string }) => e.id).sort()).toEqual([cam.id, lens.id, tc.id].sort());
    const back = fromProjectJson(json);
    expect(back.rig).toEqual(plan.rig);
    expect(back.equipment).toHaveLength(3);
    // Fehlt die Kopie, ist das Projekt ungültig.
    expect(() => toProjectJson({ ...plan, equipment: [cam, tc] })).toThrow();
  });

  it("P1-Projekt ohne Profile öffnet unverändert", () => {
    const back = fromProjectJson(fixture("project.v1.json"));
    expect(back.equipment).toEqual([]);
    expect(back.rig.cameraBodyId).toBeUndefined();
    expect(JSON.parse(toProjectJson(back)).equipment).toBeUndefined();
  });

  it("älteres Projekt ohne Refraktion öffnet mit Standardatmosphäre", () => {
    const old = JSON.parse(toProjectJson(samplePlan()));
    delete old.scenarios[0].refraction;
    const back = fromProjectJson(JSON.stringify(old));
    expect(back.refraction).toEqual({ kind: "STANDARD" });
    expect(back.sunLevels).toEqual([]);
  });

  it("ungültige Refraktionswerte werden vor dem Speichern abgewiesen", () => {
    const plan: PlanState = { ...samplePlan(), refraction: { kind: "MANUAL", pressureHpa: 2000, temperatureC: 10, terrainK: 0.13 } };
    expect(() => toProjectJson(plan)).toThrow();
  });

  it("zweites Speichern ändert ausser updatedAt nichts (verlustfrei)", () => {
    const first = toProjectJson(samplePlan());
    const second = toProjectJson(fromProjectJson(first));
    const strip = (s: string) => ({ ...JSON.parse(s), updatedAt: "x" });
    expect(strip(second)).toEqual(strip(first));
  });

  it("Felder ausserhalb der Oberfläche bleiben erhalten (Beschreibung, Tags, Varianten)", () => {
    const original = JSON.parse(fixture("project.with-view.v1.json"));
    const extra = { ...original.scenarios[0], id: "0d2b6a0e-5a7c-4f1e-8b3a-9c4d2e1f0b09", label: "Winter" };
    original.scenarios.push(extra);
    const back = JSON.parse(toProjectJson(fromProjectJson(JSON.stringify(original))));
    expect(back.description).toBe(original.description);
    expect(back.tags).toEqual(original.tags);
    expect(back.scenarios.map((s: { label: string }) => s.label)).toEqual(["Herbst 2027", "Winter"]);
    expect(back.scenarios[0].composition).toEqual(original.scenarios[0].composition);
    expect(back.view.map).toEqual(original.view.map);
    expect(back.view.layers).toMatchObject(original.view.layers);
  });

  it("Sucher auf den Mond (kein Ziel) wird gespeichert", () => {
    const plan = { ...samplePlan(), viewTargetId: null };
    expect(fromProjectJson(toProjectJson(plan)).viewTargetId).toBeNull();
  });

  it("Projekt ohne Standort ist gültig", () => {
    const json = toProjectJson(newPlan());
    expect(JSON.parse(json).scenarios).toEqual([]);
  });

  it("ungültige Brennweite wird vor dem Speichern abgewiesen", () => {
    const plan = newPlan();
    plan.rig = { ...plan.rig, focalLengthMm: 0 };
    expect(() => toProjectJson(plan)).toThrow();
  });

  it("lokale Anzeige in Europe/Zurich inkl. Sommerzeit", () => {
    expect(utcToLocalInput("2027-01-22T16:30:00Z")).toBe("2027-01-22T17:30");
    expect(utcToLocalInput("2027-07-22T16:30:00Z")).toBe("2027-07-22T18:30");
  });
});
