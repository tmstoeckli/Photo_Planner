import { describe, expect, it } from "vitest";
import { fromProjectJson, newPlan, toProjectJson, utcToLocalInput } from "./project.ts";

describe("Projekt ↔ Arbeitszustand", () => {
  it("Roundtrip mit Standort, Ziel, Kamera und Zeit", () => {
    const plan = {
      ...newPlan(),
      title: "Mond hinter Eiger",
      observer: { id: crypto.randomUUID(), latitudeDeg: 46.6122, longitudeDeg: 7.9416, cameraHeightM: 1.6, groundM: 2340.5 },
      target: { id: crypto.randomUUID(), label: "Eiger", latitudeDeg: 46.5776, longitudeDeg: 8.0053, groundM: 3953.2 },
      utc: "2027-01-22T16:30:00Z",
      demVersion: "GLO-30 (Kachel)",
    };
    const back = fromProjectJson(toProjectJson(plan));
    expect(back.title).toBe(plan.title);
    expect(back.observer).toEqual(plan.observer);
    expect(back.target).toEqual(plan.target);
    expect(back.rig).toEqual(plan.rig);
    expect(back.utc).toBe(plan.utc);
    expect(back.demVersion).toBe(plan.demVersion);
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
