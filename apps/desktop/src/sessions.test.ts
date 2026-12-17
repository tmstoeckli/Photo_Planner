import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { Project, type SessionPhoto } from "@photoplanner/contracts";
import { describe, expect, it } from "vitest";
import type { PhotoFile, ProjectSummary } from "./api.ts";
import {
  deleteScenario,
  duplicateScenario,
  fromProjectJson,
  newPlan,
  renameScenario,
  switchScenario,
  toProjectJson,
  type PlanState,
} from "./project.ts";
import {
  addPhotos,
  bearingDeg,
  BUILTIN_TEMPLATES,
  checklistFromTemplate,
  checklistProgress,
  distanceM,
  exposureText,
  filterProjects,
  folderTree,
  newSession,
  parseFolder,
  parseTags,
  photoDeviation,
  photoFromFile,
  scenarioRows,
  templateFromChecklist,
} from "./sessions.ts";

const fixture = (name: string) =>
  readFileSync(join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..", "tests", "contracts", "valid", name), "utf8");

function plan(): PlanState {
  const o = { id: crypto.randomUUID(), label: "Kleine Scheidegg", latitudeDeg: 46.585, longitudeDeg: 7.9614, cameraHeightM: 1.6, groundM: 2061 };
  const t = { id: crypto.randomUUID(), label: "Eiger", latitudeDeg: 46.5776, longitudeDeg: 8.0053, groundM: 3967 };
  return {
    ...newPlan(),
    title: "Mond am Eiger",
    observers: [o],
    targets: [t],
    activeObserverId: o.id,
    viewTargetId: t.id,
    utc: "2026-12-24T16:10:00Z",
  };
}

const summary = (title: string, extra: Partial<ProjectSummary> = {}): ProjectSummary => ({
  id: crypto.randomUUID(),
  title,
  schemaVersion: 1,
  updatedAt: "2026-12-17T10:00:00Z",
  ...extra,
});

describe("Projektorganisation (PRJ-001)", () => {
  it("Ordner und Tags aus Eingaben", () => {
    expect(parseFolder(" Landschaft / Berner Oberland /")).toEqual({ folder: "Landschaft/Berner Oberland", error: null });
    expect(parseFolder("  ")).toEqual({ folder: null, error: null });
    expect(parseFolder("a/".repeat(11)).error).toMatch(/höchstens 10 Stufen/);
    expect(parseFolder("x".repeat(65)).error).not.toBeNull();
    expect(parseTags("Mond, eiger, mond,, Tele ")).toEqual(["Mond", "eiger", "Tele"]);
  });

  it("Ordnerbaum: Ordner alphabetisch, Favoriten zuerst, Zähler je Stufe", () => {
    const list = [
      summary("A", { folder: "Landschaft/Berner Oberland", updatedAt: "2026-12-17T09:00:00Z" }),
      summary("B", { folder: "Landschaft/Berner Oberland", favorite: true, updatedAt: "2026-12-16T09:00:00Z" }),
      summary("C", { folder: "Astro" }),
      summary("D"),
    ];
    const root = folderTree(list);
    expect(root.count).toBe(4);
    expect(root.projects.map((p) => p.title)).toEqual(["D"]);
    expect(root.folders.map((f) => f.name)).toEqual(["Astro", "Landschaft"]);
    const bo = root.folders[1]!.folders[0]!;
    expect(bo.path).toBe("Landschaft/Berner Oberland");
    expect(bo.projects.map((p) => p.title)).toEqual(["B", "A"]);
    expect(root.folders[1]!.count).toBe(2);
  });

  it("Suchfilter über Titel, Ordner, Kategorie, Tags; nur Favoriten", () => {
    const list = [
      summary("Vollmond Eiger", { folder: "Landschaft", category: "Mond", tags: ["tele"] }),
      summary("Milchstrasse Grimsel", { category: "Astro", favorite: true }),
    ];
    expect(filterProjects(list, "mond tele", false).map((p) => p.title)).toEqual(["Vollmond Eiger"]);
    expect(filterProjects(list, "astro", false).map((p) => p.title)).toEqual(["Milchstrasse Grimsel"]);
    expect(filterProjects(list, "", true).map((p) => p.title)).toEqual(["Milchstrasse Grimsel"]);
  });

  it("Ordner, Kategorie, Favorit, Tags und Notizen werden gespeichert", () => {
    const p = { ...plan(), folder: "Landschaft/Berner Oberland", category: "Mond", favorite: true, tags: ["mond"], description: "Notiz" };
    const back = fromProjectJson(toProjectJson(p));
    expect([back.folder, back.category, back.favorite, back.tags, back.description]).toEqual([
      "Landschaft/Berner Oberland",
      "Mond",
      true,
      ["mond"],
      "Notiz",
    ]);
    // Leere Werte erscheinen nicht im Dokument
    const doc = JSON.parse(toProjectJson(plan())) as Record<string, unknown>;
    expect(["folder", "category", "favorite", "sessions", "description"].filter((k) => k in doc)).toEqual([]);
  });

  it("älteres Projekt ohne die neuen Felder lädt unverändert", () => {
    const p = fromProjectJson(fixture("project.v1.json"));
    expect([p.folder, p.category, p.favorite, p.sessions]).toEqual([null, null, false, []]);
  });
});

describe("Varianten (PRJ-001 Variantenvergleich)", () => {
  it("duplizieren, umbenennen, wechseln, löschen; Einsätze behalten gültige Bezüge", () => {
    let p = plan();
    const first = p.scenarioId;
    p = duplicateScenario(p, "Variante 2 · 400 mm");
    const second = p.scenarioId;
    expect(second).not.toBe(first);
    p = { ...p, rig: { ...p.rig, focalLengthMm: 400 }, utc: "2026-12-24T16:40:00Z" };
    // Einsatz mit beiden Varianten und einem Foto zur ersten
    const session = { ...newSession("Einsatz 24.12.", null, null), scenarioIds: [first, second] };
    p = { ...p, sessions: [session] };
    p = switchScenario(p, first);
    expect(p.scenarioId).toBe(first);
    expect(p.utc).toBe("2026-12-24T16:10:00Z");
    expect(p.rig.focalLengthMm).toBe(400); // gleiche Kombination, deren Brennweite geändert wurde
    p = switchScenario(p, second);
    expect(p.utc).toBe("2026-12-24T16:40:00Z");
    p = renameScenario(p, first, "Variante 1 · früh");
    const rows = scenarioRows(Project.parse(JSON.parse(toProjectJson(p))));
    expect(rows.map((r) => [r.label, r.active, r.sessions])).toEqual([
      ["Variante 2 · 400 mm", true, ["Einsatz 24.12."]],
      ["Variante 1 · früh", false, ["Einsatz 24.12."]],
    ]);
    expect(deleteScenario(p, second)).toBe(p); // aktive nicht löschbar
    p = deleteScenario(p, first);
    expect(p.sessions[0]!.scenarioIds).toEqual([second]);
    expect(fromProjectJson(toProjectJson(p)).sessions[0]!.scenarioIds).toEqual([second]);
  });
});

describe("Einsätze, Checklisten, Fotos (PRJ-001)", () => {
  const file: PhotoFile = {
    fileName: "DSC01234.ARW",
    path: "D:/Fotos/DSC01234.ARW",
    sizeBytes: 61234567,
    exif: {
      make: "SONY",
      model: "ILCE-7RM5",
      lensModel: "FE 200-600mm F5.6-6.3 G OSS",
      focalLengthMm: 560,
      focalLength35mmMm: 560,
      fNumber: 8,
      exposureTimeS: 0.004,
      iso: 400,
      dateTimeOriginal: "2026-12-24T17:12:30",
      offsetTimeOriginal: "+01:00",
      widthPx: 9504,
      heightPx: 6336,
      orientation: 1,
      gps: { latitudeDeg: 46.586, longitudeDeg: 7.9614, altitudeM: 2061, imgDirectionDeg: 110, directionRef: "TRUE", gpsUtc: null },
    },
    captureUtc: "2026-12-24T16:12:30Z",
    captureTimeSource: "EXIF_OFFSET",
    notes: [],
  };

  it("Einsatz mit Vorlage; Checkliste, Varianten und EXIF bleiben pro Einsatz zugeordnet (Abnahme PRJ-001)", () => {
    let p = plan();
    const proj = Project.parse(JSON.parse(toProjectJson(p)));
    const s1 = newSession("Einsatz 1", proj.scenarios[0]!, BUILTIN_TEMPLATES[0]!);
    expect(s1.startUtc).toBe("2026-12-24T16:10:00Z");
    expect(s1.scenarioIds).toEqual([p.scenarioId]);
    expect(checklistProgress(s1.checklist)).toEqual({ done: 0, total: 9 });
    const s1done = { ...s1, status: "DONE" as const, checklist: s1.checklist.map((c, i) => (i < 3 ? { ...c, done: true } : c)) };
    const { session: s1photo, skipped } = addPhotos(s1done, [photoFromFile(file, s1done), photoFromFile(file, s1done)]);
    expect(skipped).toEqual(["DSC01234.ARW"]);
    const s2 = newSession("Einsatz 2", null, BUILTIN_TEMPLATES[1]!);
    p = { ...p, sessions: [s1photo, s2] };
    const back = fromProjectJson(toProjectJson(p));
    expect(back.sessions.map((s) => [s.label, s.status, checklistProgress(s.checklist).done, s.photos.length, s.scenarioIds.length])).toEqual([
      ["Einsatz 1", "DONE", 3, 1, 1],
      ["Einsatz 2", "PLANNED", 0, 0, 0],
    ]);
    const ph = back.sessions[0]!.photos[0]!;
    expect(ph.scenarioId).toBe(p.scenarioId);
    expect(ph.exif).toEqual(file.exif);
    expect(ph.captureUtc).toBe("2026-12-24T16:12:30Z");
  });

  it("Abweichung Foto ↔ Variante: Ort, Zeit, Brennweite, Richtung", () => {
    const p = plan();
    const proj = Project.parse(JSON.parse(toProjectJson(p)));
    const s = newSession("E", proj.scenarios[0]!, null);
    const photo: SessionPhoto = photoFromFile(file, s);
    const d = photoDeviation(photo, proj)!;
    // 0,001° Breite ≈ 111,2 m
    expect(d.distanceM).toBeCloseTo(111.19, 1);
    expect(d.timeMin).toBeCloseTo(2.5, 6);
    expect(d.focalMm).toBe(560 - p.rig.focalLengthMm);
    const toEiger = bearingDeg({ latitudeDeg: 46.586, longitudeDeg: 7.9614 }, { latitudeDeg: 46.5776, longitudeDeg: 8.0053 });
    expect(toEiger).toBeGreaterThan(105);
    expect(toEiger).toBeLessThan(110);
    expect(d.directionDeg).toBeCloseTo(110 - toEiger, 6);
    // Ohne Variante keine Abweichung; magnetische Richtung wird nicht verglichen
    expect(photoDeviation({ ...photo, scenarioId: null }, proj)).toBeNull();
    const mag = { ...photo, exif: { ...photo.exif, gps: { ...photo.exif.gps!, directionRef: "MAGNETIC" as const } } };
    expect(photoDeviation(mag, proj)!.directionDeg).toBeNull();
  });

  it("Hilfen: Distanz, Richtung, Belichtungstext, Vorlage aus Checkliste", () => {
    expect(distanceM({ latitudeDeg: 0, longitudeDeg: 0 }, { latitudeDeg: 0, longitudeDeg: 1 })).toBeCloseTo(111_195.08, 1);
    expect(bearingDeg({ latitudeDeg: 0, longitudeDeg: 0 }, { latitudeDeg: 0, longitudeDeg: 1 })).toBeCloseTo(90, 9);
    expect(bearingDeg({ latitudeDeg: 0, longitudeDeg: 0 }, { latitudeDeg: -1, longitudeDeg: 0 })).toBeCloseTo(180, 9);
    const s = newSession("E", null, null);
    expect(exposureText(photoFromFile(file, s))).toBe("ILCE-7RM5 · FE 200-600mm F5.6-6.3 G OSS · 560 mm · f/8 · 1/250 s · ISO 400");
    const items = checklistFromTemplate(BUILTIN_TEMPLATES[1]!).map((c) => ({ ...c, done: true }));
    const t = templateFromChecklist("Meine Astro-Liste", items);
    expect(t.items).toEqual(BUILTIN_TEMPLATES[1]!.items);
    // Foto ohne Zeit
    const none = photoFromFile({ ...file, captureUtc: null, captureTimeSource: "NONE" }, s);
    expect([none.captureUtc, none.captureTimeSource, none.scenarioId]).toEqual([null, "NONE", null]);
  });
});
