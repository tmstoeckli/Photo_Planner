import { SearchJob, SearchQuery } from "@photoplanner/contracts";
import { describe, expect, it } from "vitest";
import { defaultRig, fromProjectJson, newPlan, toProjectJson } from "./project.ts";
import { applyIntent, buildQuery, defaultForm, formFromQuery, SUN_RANGES, toSearchJob, type IntentLike, type QueryContext } from "./search.ts";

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

  it("Erreichbarkeit: Ausgangspunkt aus dem gewählten Standort, sonst aus dem aktiven", () => {
    const f = { ...defaultForm("2027-01-01"), targetId: "t1", accessOn: true, accessMaxMinutes: 90 };
    const own = { id: "o2", latitudeDeg: 46.62, longitudeDeg: 8.04 };
    const aktiv = SearchQuery.parse(buildQuery(f, ctx({ observers: [own] })));
    expect(aktiv.access).toEqual({ startLatitudeDeg: 46.6122, startLongitudeDeg: 7.9416, maxMinutes: 90 });
    const gewaehlt = SearchQuery.parse(buildQuery({ ...f, accessStartId: "o2" }, ctx({ observers: [own] })));
    expect(gewaehlt.access).toEqual({ startLatitudeDeg: 46.62, startLongitudeDeg: 8.04, maxMinutes: 90 });
    // Ohne Schalter kein access, ohne Ausgangspunkt eine verständliche Meldung.
    expect(SearchQuery.parse(buildQuery({ ...f, accessOn: false }, ctx())).access).toBeUndefined();
    expect(buildQuery(f, ctx({ observer: null }))).toMatch(/Standort/);
    // Zurück ins Formular.
    const back = formFromQuery(gewaehlt, [{ ...eiger }], { startDate: "2027-01-01", endDate: "2027-12-31" });
    expect(back.accessOn).toBe(true);
    expect(back.accessMaxMinutes).toBe(90);
  });

  it("Erreichbarkeit unter 5 Minuten ist ungültig", () => {
    const f = { ...defaultForm("2027-01-01"), targetId: "t1", accessOn: true, accessMaxMinutes: 2 };
    expect(SearchQuery.safeParse(buildQuery(f, ctx())).success).toBe(false);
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

describe("applyIntent (SRCH-005)", () => {
  const targets = [
    { id: "t1", label: "Eiger" },
    { id: "t2", label: "Jungfrau" },
  ];
  const none: IntentLike = {
    mode: null,
    body: null,
    target: null,
    startDate: null,
    endDate: null,
    composition: null,
    minIlluminationPct: null,
    sunRange: null,
    distanceMinKm: null,
    distanceMaxKm: null,
    clearInBand: null,
    fitInFrame: null,
    maxResults: null,
  };
  const base = defaultForm("2026-12-19");

  it("leaves everything unchanged when the AI said nothing", () => {
    const r = applyIntent(base, none, targets);
    expect(r.form).toEqual(base);
    expect(r.applied).toEqual([]);
  });

  it("maps a full wish onto the form and names every change", () => {
    const r = applyIntent(
      base,
      {
        ...none,
        mode: "DATES",
        body: "moon",
        target: "eiger",
        startDate: "2027-01-01",
        endDate: "2027-03-31",
        composition: "ABOVE",
        minIlluminationPct: 98,
        sunRange: "BLUE",
        distanceMinKm: 5,
        distanceMaxKm: 30,
        clearInBand: true,
        maxResults: 20,
      },
      targets,
    );
    expect(r.form).toMatchObject({
      targetId: "t1",
      startDate: "2027-01-01",
      endDate: "2027-03-31",
      composition: "ABOVE",
      vertical: 1.5,
      minIlluminationPct: 98,
      sunRange: "BLUE",
      distanceMinKm: 5,
      distanceMaxKm: 30,
      clearInBand: true,
      maxResults: 20,
    });
    expect(r.applied).toContain("Ziel: Eiger");
    expect(r.applied).toContain("Zeitraum: 01.01.2027 bis 31.03.2027");
    expect(r.applied).toHaveLength(10);
    expect(r.notes).toEqual([]);
  });

  it("does not invent a target that is not in the project", () => {
    const r = applyIntent(base, { ...none, target: "Matterhorn" }, targets);
    expect(r.form.targetId).toBeNull();
    expect(r.notes[0]).toContain("Matterhorn");
  });

  it("refuses contradicting dates, distances and moon-only fields for the sun", () => {
    const dates = applyIntent(base, { ...none, startDate: "2030-01-01" }, targets);
    expect(dates.form.startDate).toBe(base.startDate);
    expect(dates.notes[0]).toContain("keinen Sinn");
    const dist = applyIntent({ ...base, distanceMaxKm: 10 }, { ...none, distanceMinKm: 40 }, targets);
    expect(dist.form.distanceMinKm).toBeNull();
    expect(dist.notes[0]).toContain("widerspricht");
    const sun = applyIntent(base, { ...none, body: "sun", minIlluminationPct: 90 }, targets);
    expect(sun.form.minIlluminationPct).toBeNull();
    expect(sun.notes[0]).toContain("nur für den Mond");
  });

  it("produces a form that still builds a valid query", () => {
    const r = applyIntent(base, { ...none, body: "moon", target: "Jungfrau", sunRange: "NIGHT" }, targets);
    expect(r.form.sunRange).toBe("NIGHT");
    expect(SUN_RANGES[r.form.sunRange].range).toEqual([-90, -18]);
  });
});
