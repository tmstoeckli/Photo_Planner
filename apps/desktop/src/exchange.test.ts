import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { migrateProject, type Project } from "@photoplanner/contracts";
import type { Comparison, ImportedPoint, PlanetEvent } from "./api.ts";
import type { SearchCandidate } from "./api.ts";
import {
  buildReport,
  candidateReminder,
  remindersCalendar,
  geoExportFromPlan,
  importedToPlan,
  planetEventsCalendar,
  planetEventsTable,
  projectCopy,
  safeFileName,
  sessionsCalendar,
  type ReportInput,
} from "./exchange.ts";
import { buildProject, fromProjectJson, newPlan, type PlanState } from "./project.ts";
import { jobPercent, jobStatusText } from "./JobsPanel.tsx";
import { ageText, attentionText, parseQuota, providerSettingsFrom, usageText } from "./DataPanel.tsx";
import type { DataSet, ProviderView } from "./api.ts";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..");
const fixtures = join(root, "tests", "contracts", "valid");
const read = (p: string) => JSON.parse(readFileSync(p, "utf8")) as unknown;

describe("Projekt-Roundtrip (PRJ-002)", () => {
  const files = readdirSync(fixtures).filter((f) => f.startsWith("project.") && f.endsWith(".json"));

  /** Pfade, an denen `a` einen Wert hat, den `b` nicht gleich hat (b darf Ergänzungen haben, z. B. Standardwerte). */
  function lost(a: unknown, b: unknown, path = ""): string[] {
    if (Array.isArray(a)) {
      if (!Array.isArray(b) || a.length !== b.length) return [path];
      return a.flatMap((x, i) => lost(x, b[i], `${path}[${i}]`));
    }
    if (a !== null && typeof a === "object") {
      if (b === null || typeof b !== "object" || Array.isArray(b)) return [path];
      return Object.entries(a).flatMap(([k, v]) => lost(v, (b as Record<string, unknown>)[k], `${path}.${k}`));
    }
    return Object.is(a, b) ? [] : [path];
  }

  it.each(files)("%s: Datei → App-Zustand → Datei ohne Verlust", (file) => {
    const original = migrateProject(read(join(fixtures, file)));
    const once = migrateProject(JSON.parse(JSON.stringify(buildProject(fromProjectJson(JSON.stringify(original))))));
    // Kein Wert der Datei geht verloren; nur der Änderungszeitpunkt ist neu.
    expect(lost({ ...original, updatedAt: null }, { ...once, updatedAt: null })).toEqual([]);
    // Ein zweiter Durchgang ändert nichts mehr (stabil).
    const twice = migrateProject(JSON.parse(JSON.stringify(buildProject(fromProjectJson(JSON.stringify(once))))));
    expect({ ...twice, updatedAt: once.updatedAt }).toEqual(once);
  });

  it("liest den vom Kern geschriebenen Export (Hülle) und erhält das Projekt unverändert", () => {
    const doc = read(join(root, "tests", "reference", "golden", "P4-05_exchange", "sample.ppproj.json")) as {
      format: string;
      project: unknown;
    };
    expect(doc.format).toBe("photoplanner-pro/project-export");
    const fixture = migrateProject(read(join(fixtures, "project.with-sessions.v1.json")));
    expect(migrateProject(doc.project)).toEqual(fixture);
  });

  it("Kopie: neue ID, Titel mit «(Kopie)», Vertrag erfüllt", () => {
    const p = migrateProject(read(join(fixtures, "project.with-sessions.v1.json")));
    const c = projectCopy(p, "11111111-2222-4333-8444-555555555555", "2030-01-01T00:00:00Z");
    expect(c.id).not.toBe(p.id);
    expect(c.title).toBe(`${p.title} (Kopie)`);
    expect(() => migrateProject(c)).not.toThrow();
  });
});

describe("Dateinamen", () => {
  it("entfernt unzulässige Zeichen", () => {
    expect(safeFileName('Mond: «Eiger» / 20.2.', "pdf")).toBe("Mond «Eiger» 20.2.pdf");
    expect(safeFileName("  ", "csv")).toBe("PhotoPlanner.csv");
  });
});

function plan(): PlanState {
  const p = newPlan();
  return {
    ...p,
    title: "Test",
    observers: [{ id: "o1", label: "Gurten", latitudeDeg: 46.9188, longitudeDeg: 7.4396, cameraHeightM: 1.6, groundM: 858 }],
    targets: [
      { id: "t1", label: "Eiger", latitudeDeg: 46.5776, longitudeDeg: 8.0053, groundM: 3967 },
      { id: "t2", label: "Mönch", latitudeDeg: 46.5585, longitudeDeg: 7.9974, groundM: null },
    ],
    activeObserverId: "o1",
    viewTargetId: "t1",
  };
}

describe("GPX/KML", () => {
  it("Punkte mit Höhenbezug, Sichtlinien aus dem Vergleich, Bildwinkel normiert", () => {
    const comparison: Comparison = {
      cells: [
        {
          observerIndex: 0,
          targetIndex: 0,
          measurement: {
            geodesicDistanceM: 56300,
            azimuthDeg: 131.2,
            reverseAzimuthDeg: 311.6,
            heightDifferenceM: 3100,
            slantDistanceM: 56400,
            elevationGeometricDeg: 2.9,
            elevationApparentDeg: 3.0,
            refractionCoefficient: 0.13,
          },
          visible: false,
          firstObstructionDistanceM: 3200,
          minClearanceM: null,
          error: null,
        },
      ],
      refractionCoefficient: 0.13,
      sources: [],
    };
    const g = geoExportFromPlan(plan(), comparison, { label: "Bildwinkel", azimuthDeg: -10, horizontalFovDeg: 10, radiusM: 5 }, "2026-12-18T10:00:00Z");
    expect(g.points.map((p) => p.kind)).toEqual(["OBSERVER", "TARGET", "TARGET"]);
    expect(g.points[1]?.height).toEqual({ meters: 3967, reference: "EGM2008" });
    expect(g.points[2]?.height).toBeNull();
    expect(g.lines).toHaveLength(1);
    expect(g.lines[0]?.description).toContain("verdeckt ab 3.2 km");
    expect(g.fans[0]?.azimuthDeg).toBe(350);
    expect(g.fans[0]?.radiusM).toBe(10);
    // Ohne Vergleich: Linien vom aktiven Standort zu allen Zielen.
    expect(geoExportFromPlan(plan(), null, null, "2026-12-18T10:00:00Z").lines).toHaveLength(2);
  });

  it("importierte Punkte nach Wahl als Standort oder Ziel", () => {
    const pts: ImportedPoint[] = [
      { label: " A ", latitudeDeg: 46, longitudeDeg: 7, elevationM: 500, description: null, kind: "OBSERVER" },
      { label: "", latitudeDeg: 46.1, longitudeDeg: 7.1, elevationM: null, description: null, kind: null },
      { label: "C", latitudeDeg: 46.2, longitudeDeg: 7.2, elevationM: null, description: null, kind: null },
    ];
    let n = 0;
    const r = importedToPlan(pts, ["observer", "target", null], () => `id${++n}`);
    expect(r.observers).toEqual([{ id: "id1", label: "A", latitudeDeg: 46, longitudeDeg: 7, cameraHeightM: 1.6, groundM: null }]);
    expect(r.targets).toEqual([{ id: "id2", label: "Punkt 2", latitudeDeg: 46.1, longitudeDeg: 7.1, groundM: null }]);
  });
});

const event: PlanetEvent = {
  kind: "OPPOSITION",
  bodies: ["mars"],
  utc: "2027-02-19T15:49:31Z",
  valueDeg: 0.41,
  sights: [],
  sunElevationDeg: -20,
  timeUncertaintyS: 1740,
  angleUncertaintyArcsec: 30,
};

describe("CSV und ICS", () => {
  it("Planetenereignisse als Tabelle und Termine", () => {
    const cam = { latitudeDeg: 46.948, longitudeDeg: 7.4474 };
    const t = planetEventsTable([event], cam, null);
    expect(t.rows[0]).toHaveLength(t.columns.length);
    expect(t.rows[0]?.[1]).toBe("2027-02-19T15:49:31Z");
    const c = planetEventsCalendar([event], "Bern", cam, null, "2026-12-18T10:00:00Z");
    expect(c.events[0]?.uid).toBe("planet-OPPOSITION-mars-2027-02-19T15:49:31Z");
    expect(c.events[0]?.startUtc).toBe("2027-02-19T15:49:31Z");
    expect(c.events[0]?.description).toContain("16:49:31");
  });

  it("Fotoeinsätze: nur mit Beginn und nicht abgesagt", () => {
    const p = migrateProject(read(join(fixtures, "project.with-sessions.v1.json"))) as Project;
    const state = fromProjectJson(JSON.stringify(p));
    const { calendar, skipped } = sessionsCalendar(state.sessions, state, state.base, "2026-12-18T10:00:00Z");
    const expected = (p.sessions ?? []).filter((s) => s.startUtc && s.status !== "CANCELLED").length;
    expect(calendar.events).toHaveLength(expected);
    expect(skipped).toBe((p.sessions?.length ?? 0) - expected);
    for (const e of calendar.events) expect(e.uid.startsWith("session-")).toBe(true);
  });
});

describe("PDF-Bericht", () => {
  it("nennt Zeit in Ortszeit und UTC und lässt das Bild weg, wenn keines da ist", () => {
    const p = plan();
    const input: ReportInput = {
      plan: { ...p, utc: "2027-02-20T16:52:10Z" },
      scenarioLabel: "A",
      observer: p.observers[0] ?? null,
      target: p.targets[0] ?? null,
      measurement: null,
      rig: { label: "Z 8 + 200 mm", focalLengthMm: 200, hFovDeg: 10.29, vFovDeg: 6.87 },
      pointing: { azimuthDeg: 131.2, elevationDeg: 1.9, rollDeg: 0 },
      bodies: [],
      planets: [],
      sources: { "copernicus-dem": "GLO-30 2023" },
      createdUtc: "2026-12-18T10:00:00Z",
    };
    const r = buildReport(input, null);
    expect(r.blocks.some((b) => b.type === "IMAGE")).toBe(false);
    const kv = r.blocks.find((b) => b.type === "KEY_VALUES");
    const zeit = kv && kv.type === "KEY_VALUES" ? kv.rows.find(([k]) => k === "Zeit")?.[1] : undefined;
    expect(zeit).toContain("17:52:10");
    expect(zeit).toContain("16:52:10 UTC");
    expect(buildReport(input, "AAAA").blocks.some((b) => b.type === "IMAGE")).toBe(true);
  });

  it("übernimmt den Höhenbezug der Datei (LN02), solange die Höhe unverändert ist", () => {
    const state = fromProjectJson(JSON.stringify(migrateProject(read(join(fixtures, "project.v1.json")))));
    const g = geoExportFromPlan(state, null, null, "2026-12-18T10:00:00Z");
    expect(g.points[0]?.height).toEqual({ meters: 2061, reference: "LN02" });
    const moved = { ...state, observers: state.observers.map((o, i) => (i === 0 ? { ...o, groundM: 2000 } : o)) };
    expect(geoExportFromPlan(moved, null, null, "2026-12-18T10:00:00Z").points[0]?.height?.reference).toBe("EGM2008");
  });
});

/**
 * Brücke zum Rust-Kern: genau die Anfragen, die die Oberfläche an die Exportbefehle schickt. Die Datei liest
 * `crates/exchange/tests/desktop_requests.rs` mit den Rust-Typen (camelCase, keine unbekannten Felder).
 * Neu schreiben mit `PP_UPDATE_GOLDEN=1`.
 */
describe("Anfragen an den Kern (Brücke zu Rust)", () => {
  it("entsprechen der Datei tests/contracts/desktop/exchange-requests.json", () => {
    const p = plan();
    const state = fromProjectJson(JSON.stringify(migrateProject(read(join(fixtures, "project.with-sessions.v1.json")))));
    const cam = { latitudeDeg: 46.948, longitudeDeg: 7.4474 };
    const stamp = "2026-12-18T10:00:00Z";
    const input: ReportInput = {
      plan: { ...p, utc: "2027-02-20T16:52:10Z" },
      scenarioLabel: "A",
      observer: p.observers[0] ?? null,
      target: p.targets[0] ?? null,
      measurement: { distanceM: 56300, azimuthDeg: 131.2, elevationDeg: 3, visible: false },
      rig: { label: "Z 8 + 200 mm", focalLengthMm: 200, hFovDeg: 10.29, vFovDeg: 6.87 },
      pointing: { azimuthDeg: 131.2, elevationDeg: 1.9, rollDeg: 0 },
      bodies: [],
      planets: [],
      sources: { "copernicus-dem": "GLO-30 2023" },
      createdUtc: stamp,
    };
    const candidate: SearchCandidate = {
      rank: 1,
      score: 0.912,
      utc: "2027-02-20T16:52:10Z",
      windowUtc: ["2027-02-20T16:49:40Z", "2027-02-20T16:54:30Z"],
      observer: { latitudeDeg: 46.9188, longitudeDeg: 7.4396 },
      groundM: 858,
      distanceM: 56300,
      targetAzimuthDeg: 131.2,
      targetElevationDeg: 3,
      bodyAzimuthDeg: 131.3,
      bodyElevationDeg: 3.2,
      bodyDiameterDeg: 0.52,
      offsetDiameters: [0.1, 0.5],
      errorDiameters: 0.1,
      illumination: 0.99,
      sunElevationDeg: -4,
      sight: { visible: true, clearInBand: true, minClearanceM: 40 },
      bodyVisibility: "VISIBLE",
      terrainEdgeDeg: 2.9,
      fitsInFrame: null,
      scores: [],
    };
    const reminder = candidateReminder(candidate, 1440, {
      id: "44444444-4444-4444-8444-444444444444",
      jobId: "33333333-3333-4333-8333-333333333333",
      projectId: null,
      jobLabel: "Mond über Eiger (Termine)",
      place: "Gurten",
      mode: "DATES",
    });
    const requests = {
      report: buildReport(input, "AAAA"),
      geo: geoExportFromPlan(p, null, { label: "Bildwinkel", azimuthDeg: 131.2, horizontalFovDeg: 10.29, radiusM: 56300 }, stamp),
      planetTable: planetEventsTable([event], cam, null),
      planetCalendar: planetEventsCalendar([event], "Bern", cam, null, stamp),
      sessionsCalendar: sessionsCalendar(state.sessions, state, state.base, stamp).calendar,
      csvOptions: { separator: "SEMICOLON", timeZone: "Europe/Zurich" },
      reminder,
      remindersCalendar: remindersCalendar([{ ...reminder, createdAt: stamp, dismissedAt: null }], stamp),
      providerSettings: providerSettingsFrom(true, "1", "80"),
      lifecycleRules: { expiringDays: 30, basemapStaleDays: 2 },
    };
    const file = join(root, "tests", "contracts", "desktop", "exchange-requests.json");
    const text = JSON.stringify(requests, null, 2) + "\n";
    if (process.env["PP_UPDATE_GOLDEN"] === "1") {
      mkdirSync(dirname(file), { recursive: true });
      writeFileSync(file, text);
    }
    expect(JSON.parse(readFileSync(file, "utf8"))).toEqual(JSON.parse(text));
  });
});

describe("Suchaufträge und Erinnerungen (SRCH-004)", () => {
  const job = {
    id: "33333333-3333-4333-8333-333333333333",
    projectId: null,
    label: "Mond über Eiger (Termine)",
    chunksTotal: 121,
    chunksDone: 4,
    error: null,
    createdAt: "2026-12-18T10:00:00Z",
    updatedAt: "2026-12-18T10:05:00Z",
    hasResult: true,
  };
  it("Stand in Worten und Prozent", () => {
    expect(jobStatusText({ ...job, state: "PAUSED" }, null)).toContain("Zwischenstand nach 4 von 121 Monaten");
    expect(jobStatusText({ ...job, state: "RUNNING" }, { jobId: job.id, fraction: 0.04, chunkIndex: 4, phase: "Prüfung" })).toContain("Rechnet Monat 5 von 121");
    expect(jobPercent({ ...job, state: "INTERRUPTED" }, null)).toBeCloseTo((100 * 4) / 121, 6);
    expect(jobPercent({ ...job, state: "RUNNING" }, { jobId: job.id, fraction: 0.5, chunkIndex: 60, phase: "" })).toBe(50);
  });
  it("Erinnerung: Vorlauf, Ort und Alarm im Kalender", () => {
    const c = {
      rank: 2,
      score: 0.8,
      utc: "2027-02-20T16:52:10Z",
      windowUtc: ["2027-02-20T16:49:40Z", "2027-02-20T16:54:30Z"] as [string, string],
      observer: { latitudeDeg: 46.9188, longitudeDeg: 7.4396 },
      errorDiameters: 0.12,
    } as SearchCandidate;
    const r = candidateReminder(c, 1440, { id: "x", jobId: null, projectId: null, jobLabel: "Mond", place: "Gurten", mode: "DATES" });
    expect(r.remindUtc).toBe("2027-02-19T16:52:10Z");
    expect(r.location).toBe("Gurten");
    expect(r.title).toBe("Mond – Treffer 2");
    const cal = remindersCalendar(
      [
        { ...r, createdAt: "2026-12-18T10:00:00Z", dismissedAt: null },
        { ...r, id: "y", createdAt: "2026-12-18T10:00:00Z", dismissedAt: "2026-12-18T11:00:00Z" },
      ],
      "2026-12-18T10:00:00Z",
    );
    expect(cal.events).toHaveLength(1);
    expect(cal.events[0]?.alarmsMinutesBefore).toEqual([1440]);
    expect(cal.events[0]?.startUtc).toBe("2027-02-20T16:52:10Z");
  });
});

describe("Daten und Dienste (OFF-003, EXT-001)", () => {
  const set = (state: DataSet["state"]): DataSet => ({
    id: state,
    label: state,
    category: "PACKAGE",
    registerId: "x",
    version: "v",
    dataDate: null,
    ageDays: null,
    validUntil: null,
    state,
    reason: "",
    fallback: "",
    update: null,
    sizeBytes: null,
  });
  it("Hinweis nur bei abgelaufenen, veralteten oder bald ablaufenden Daten", () => {
    expect(attentionText([set("CURRENT"), set("UNLIMITED")])).toBeNull();
    expect(attentionText([set("EXPIRED"), set("STALE"), set("STALE"), set("EXPIRING")])).toBe("Daten: 1 abgelaufen, 2 veraltet, 1 läuft bald ab");
  });
  it("Alter in Worten", () => {
    expect(ageText(null)).toBe("–");
    expect(ageText(0)).toBe("heute");
    expect(ageText(3)).toBe("3 Tage");
    expect(ageText(400)).toBe("13 Monate");
    expect(ageText(3700)).toBe("10 Jahre");
  });
  it("Kontingent und Warnschwelle aus den Eingaben", () => {
    expect(parseQuota("")).toBeNull();
    expect(parseQuota(" 25 ")).toBe(25);
    expect(parseQuota("0")).toBe("invalid");
    expect(parseQuota("1.5")).toBe("invalid");
    expect(providerSettingsFrom(false, "", "50")).toEqual({ enabled: false, dailyQuota: null, warnAtFraction: 0.5 });
    expect(() => providerSettingsFrom(true, "x", "80")).toThrow();
    expect(() => providerSettingsFrom(true, "1", "0")).toThrow();
  });
  it("Zählung in Worten", () => {
    const p = { counted: true, usedToday: 1, settings: { enabled: true, dailyQuota: 1, warnAtFraction: 0.8 } } as ProviderView;
    expect(usageText(p)).toBe("1 von 1 Abrufen heute");
    expect(usageText({ ...p, settings: { ...p.settings, dailyQuota: null } })).toBe("1 Abruf heute (ohne Grenze)");
    expect(usageText({ ...p, usedToday: 3, settings: { ...p.settings, dailyQuota: null } })).toBe("3 Abrufe heute (ohne Grenze)");
    expect(usageText({ ...p, counted: false })).toContain("nicht gezählt");
  });
});
