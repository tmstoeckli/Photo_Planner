import { SearchJob, SearchQuery } from "@photoplanner/contracts";
import { describe, expect, it } from "vitest";
import { defaultRig, fromProjectJson, newPlan, toProjectJson } from "./project.ts";
import { buildQuery, defaultForm, formFromQuery, toSearchJob, type QueryContext } from "./search.ts";

const eiger = { id: "t1", latitudeDeg: 46.5776, longitudeDeg: 8.0053, groundM: 3953 };
const ctx = (over: Partial<QueryContext> = {}): QueryContext => ({
  target: eiger,
  observer: { latitudeDeg: 46.6122, longitudeDeg: 7.9416, cameraHeightM: 1.6 },
  startUtc: "2026-12-31T23:00:00Z",
  endUtc: "2027-12-31T23:00:00Z",
  refraction: { kind: "STANDARD" },
  rig: defaultRig(),
  ...over,
});

describe("Suchformular → SearchQuery", () => {
  it("Terminsuche ergibt einen gültigen Vertrag", () => {
    const f = { ...defaultForm("2027-01-01"), targetId: "t1", minIlluminationPct: 95, sunRange: "NIGHT" as const };
    const q = buildQuery(f, ctx());
    expect(typeof q).not.toBe("string");
    const parsed = SearchQuery.parse(q);
    expect(parsed.observer?.heightAboveGroundM).toBe(1.6);
    expect(parsed.constraints?.minIllumination).toBeCloseTo(0.95);
    expect(parsed.constraints?.sunElevationDeg).toEqual([-90, -18]);
    expect(parsed.composition.verticalDiameters).toBe(0.5);
    expect(parsed.searchArea).toBeUndefined();
  });

  it("Standortsuche braucht ein Suchgebiet; Ausschlusszonen unter 3 Ecken fallen weg", () => {
    const f = { ...defaultForm("2027-01-01"), mode: "LOCATIONS" as const };
    expect(buildQuery(f, ctx())).toMatch(/Suchgebiet/);
    const area = [
      { latitudeDeg: 46.59, longitudeDeg: 7.9 },
      { latitudeDeg: 46.63, longitudeDeg: 7.9 },
      { latitudeDeg: 46.63, longitudeDeg: 7.97 },
    ];
    const q = SearchQuery.parse(buildQuery({ ...f, area, exclusions: [area, area.slice(0, 2)] }, ctx({ observer: null })));
    expect(q.searchArea).toHaveLength(3);
    expect(q.exclusionAreas).toHaveLength(1);
    expect(q.observer).toBeUndefined();
  });

  it("Terminsuche ohne Standort wird verständlich abgelehnt", () => {
    expect(buildQuery(defaultForm("2027-01-01"), ctx({ observer: null }))).toMatch(/Standort/);
  });

  it("Sonne: keine Mondbeleuchtung; Bildfeld nimmt die Kamera mit", () => {
    const f = { ...defaultForm("2027-01-01"), body: "sun" as const, minIlluminationPct: 90, fitInFrame: true };
    const q = SearchQuery.parse(buildQuery(f, ctx()));
    expect(q.constraints?.minIllumination).toBeUndefined();
    expect(q.cameraRig?.focalLengthMm).toBe(600);
  });

  it("Formular lässt sich aus der Anfrage wiederherstellen", () => {
    const f = { ...defaultForm("2027-01-01"), targetId: "t1", composition: "CUSTOM" as const, horizontal: 1, vertical: -0.5, sunRange: "CUSTOM" as const, sunMin: -3, sunMax: 2, distanceMinKm: 2, distanceMaxKm: 20 };
    const q = SearchQuery.parse(buildQuery(f, ctx()));
    const back = formFromQuery(q, [eiger], { startDate: f.startDate, endDate: f.endDate });
    expect(back).toEqual({ ...f });
  });
});

describe("Suchauftrag im Projekt", () => {
  it("wird gespeichert und wieder geladen", () => {
    const q = SearchQuery.parse(buildQuery({ ...defaultForm("2027-01-01"), targetId: "t1" }, ctx()));
    const job = toSearchJob(q, crypto.randomUUID(), "Mond über Eiger", "COMPLETED");
    expect(SearchJob.parse(job).query).toEqual(q);
    const plan = { ...newPlan(), searchJob: job };
    const loaded = fromProjectJson(toProjectJson(plan));
    expect(loaded.searchJob).toEqual(job);
    // Erneut speichern ersetzt den Auftrag gleicher ID, statt ihn zu verdoppeln.
    const again = JSON.parse(toProjectJson({ ...loaded, searchJob: { ...job, state: "CANCELLED" } })) as { searchJobs: SearchJob[] };
    expect(again.searchJobs).toHaveLength(1);
    expect(again.searchJobs[0]?.state).toBe("CANCELLED");
  });
});
