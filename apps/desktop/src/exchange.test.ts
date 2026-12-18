import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { migrateProject, type Project } from "@photoplanner/contracts";
import type { Comparison, ImportedPoint, PlanetEvent } from "./api.ts";
import {
  buildReport,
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
    const requests = {
      report: buildReport(input, "AAAA"),
      geo: geoExportFromPlan(p, null, { label: "Bildwinkel", azimuthDeg: 131.2, horizontalFovDeg: 10.29, radiusM: 56300 }, stamp),
      planetTable: planetEventsTable([event], cam, null),
      planetCalendar: planetEventsCalendar([event], "Bern", cam, null, stamp),
      sessionsCalendar: sessionsCalendar(state.sessions, state, state.base, stamp).calendar,
      csvOptions: { separator: "SEMICOLON", timeZone: "Europe/Zurich" },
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
