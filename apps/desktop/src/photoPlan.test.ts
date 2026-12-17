/**
 * CAM-003 (P3 Etappe 9): Korrekturprofile, Objektivkonflikt EXIF ↔ Profil und Planung aus einem Foto.
 * Abnahme: «importiertes Foto erstellt eine bearbeitbare Planung ohne stilles Überschreiben».
 */
import { readFileSync } from "node:fs";
import { CorrectionProfile, EquipmentLibrary, Project, type SessionCorrection, type SessionPhoto } from "@photoplanner/contracts";
import { describe, expect, it } from "vitest";
import type { PhotoFile } from "./api.ts";
import { choiceFromRig, composeRig, lookupIn, type CameraBodyProfile, type LensProfile, type TeleconverterProfile } from "./equipment.ts";
import { buildProject, fromProjectJson, newPlan, type PlanState } from "./project.ts";
import {
  bearingDeg,
  correctedPhoto,
  correctionApplies,
  correctionFromProfile,
  lensConflicts,
  nameMatches,
  newSession,
  parseCorrectionProfiles,
  photoDeviation,
  photoFromFile,
  planFromPhoto,
} from "./sessions.ts";

const builtin = EquipmentLibrary.parse(
  JSON.parse(readFileSync(new URL("../../../tests/contracts/valid/equipment-library.builtin.v1.json", import.meta.url), "utf8")),
).profiles;
const find = lookupIn(builtin);
const byLabel = <T>(start: string) => builtin.find((p) => p.label.startsWith(start)) as T;
const a7rv = byLabel<CameraBodyProfile>("Sony α7R V");
const sel200600 = byLabel<LensProfile>("Sony FE 200–600");
const tc14 = byLabel<TeleconverterProfile>("Sony Telekonverter 1,4");
const fullFrame = byLabel<CameraBodyProfile>("Vollformat generisch");
const genericLens = byLabel<LensProfile>("Objektiv generisch");

const EIGER = { latitudeDeg: 46.5776, longitudeDeg: 8.0053 };
const PHOTO_POS = { latitudeDeg: 46.585017, longitudeDeg: 7.9614 };

/** Testfoto A aus `cargo run -p pp-photo --example testfotos` (gleiche EXIF-Werte). */
const fileA: PhotoFile = {
  fileName: "A_versatz_gps.jpg",
  path: "C:/Projekte/Photo_Planner/data/testfotos/A_versatz_gps.jpg",
  sizeBytes: 900,
  exif: {
    make: "SONY",
    model: "ILCE-7RM5",
    lensModel: "FE 200-600mm F5.6-6.3 G OSS",
    focalLengthMm: 560,
    focalLength35mmMm: null,
    fNumber: 8,
    exposureTimeS: 0.004,
    iso: 400,
    dateTimeOriginal: "2026-12-24T17:12:30",
    offsetTimeOriginal: "+01:00",
    widthPx: null,
    heightPx: null,
    orientation: null,
    gps: { ...PHOTO_POS, altitudeM: 2061.4, imgDirectionDeg: 105.2, directionRef: "TRUE", gpsUtc: "2026-12-24T16:12:29Z" },
  },
  captureUtc: "2026-12-24T16:12:30Z",
  captureTimeSource: "EXIF_OFFSET",
  notes: [],
};

/** Projekt: Kleine Scheidegg → Eiger, 24.12.2026 17:10, α7R V + 200–600 bei 600 mm, ein Einsatz mit Foto A. */
function setup(file: PhotoFile = fileA, correction?: SessionCorrection): { plan: PlanState; project: Project; photo: SessionPhoto } {
  const o = { id: crypto.randomUUID(), label: "Kleine Scheidegg", latitudeDeg: 46.585, longitudeDeg: 7.9614, cameraHeightM: 1.6, groundM: 2061 };
  const t = { id: crypto.randomUUID(), label: "Eiger", ...EIGER, groundM: 3967 };
  const base = newPlan();
  const { rig } = composeRig(base.rig, { ...choiceFromRig(base.rig, find), body: a7rv, lens: sel200600, lensFocalMm: 600 });
  let plan: PlanState = {
    ...base,
    title: "Mond am Eiger",
    observers: [o],
    targets: [t],
    activeObserverId: o.id,
    viewTargetId: t.id,
    offset: { az: 0, el: 1.5 },
    rig,
    equipment: [a7rv, sel200600],
    utc: "2026-12-24T16:10:00Z",
  };
  const proj = buildProject(plan);
  const s = newSession("Einsatz 1", proj.scenarios[0]!, null);
  const photo = photoFromFile(file, s);
  plan = { ...plan, sessions: [{ ...s, photos: [photo], ...(correction ? { correction } : {}) }] };
  return { plan, project: buildProject(plan), photo };
}

const profile = (patch: Partial<CorrectionProfile> = {}): CorrectionProfile =>
  CorrectionProfile.parse({
    schemaVersion: 1,
    id: "7c2d4e6f-0000-4000-8000-0000000000c1",
    label: "α7R V",
    cameraModel: "ILCE-7RM5",
    clockOffsetS: 120,
    compassOffsetDeg: 2.5,
    magneticToTrue: true,
    ...patch,
  });

describe("Korrekturprofile (CAM-003)", () => {
  it("Zeit: Kamerauhr −120 s nur für Kamerazeiten; Richtung +2,5°; EXIF bleibt unverändert", () => {
    const { photo } = setup();
    const c = correctionFromProfile(profile());
    expect(c).toEqual({
      profileId: "7c2d4e6f-0000-4000-8000-0000000000c1",
      label: "α7R V",
      cameraModel: "ILCE-7RM5",
      clockOffsetS: 120,
      compassOffsetDeg: 2.5,
      magneticToTrue: true,
    });
    const r = correctedPhoto(photo, c);
    expect(r).toEqual({ captureUtc: "2026-12-24T16:10:30Z", timeCorrected: true, directionDeg: 107.7, directionRef: "TRUE", directionCorrected: true });
    expect(photo.captureUtc).toBe("2026-12-24T16:12:30Z");
    expect(photo.exif.gps!.imgDirectionDeg).toBe(105.2);
    // GPS- und Handzeiten werden nicht verschoben
    expect(correctedPhoto({ ...photo, captureTimeSource: "GPS" }, c).captureUtc).toBe("2026-12-24T16:12:30Z");
    expect(correctedPhoto({ ...photo, captureTimeSource: "MANUAL" }, c).timeCorrected).toBe(false);
    // Zeitzone wird verschoben
    expect(correctedPhoto({ ...photo, captureTimeSource: "TIME_ZONE" }, c).captureUtc).toBe("2026-12-24T16:10:30Z");
    // anderes Kameramodell: keine Korrektur
    const other = { ...photo, exif: { ...photo.exif, model: "ILCE-1" } };
    expect(correctionApplies(c, other)).toBe(false);
    expect(correctedPhoto(other, c)).toEqual({ captureUtc: "2026-12-24T16:12:30Z", timeCorrected: false, directionDeg: 105.2, directionRef: "TRUE", directionCorrected: false });
    // ohne Kameramodell: alle Fotos; Gross-/Kleinschreibung egal
    expect(correctionApplies({ ...c, cameraModel: undefined }, other)).toBe(true);
    expect(correctionApplies({ ...c, cameraModel: " ilce-7rm5 " }, photo)).toBe(true);
    // Rundung über 360°
    expect(correctedPhoto(photo, { ...c, compassOffsetDeg: 180 }).directionDeg).toBe(285.2);
    expect(correctedPhoto(photo, { ...c, compassOffsetDeg: -110 }).directionDeg).toBe(355.2);
  });

  it("magnetische Richtung gilt nur mit Missweisung im Profil als geografisch", () => {
    const { photo } = setup();
    const mag = { ...photo, exif: { ...photo.exif, gps: { ...photo.exif.gps!, directionRef: "MAGNETIC" as const } } };
    expect(correctedPhoto(mag, correctionFromProfile(profile({ compassOffsetDeg: 3 }))).directionRef).toBe("TRUE");
    expect(correctedPhoto(mag, correctionFromProfile(profile({ magneticToTrue: false }))).directionRef).toBe("MAGNETIC");
    expect(correctedPhoto(mag, undefined).directionRef).toBe("MAGNETIC");
  });

  it("Abweichung zur Variante mit korrigierten Werten", () => {
    const { project, photo } = setup();
    const c = correctionFromProfile(profile());
    const raw = photoDeviation(photo, project)!;
    const cor = photoDeviation(photo, project, c)!;
    expect(raw.timeMin).toBeCloseTo(2.5, 9);
    expect(cor.timeMin).toBeCloseTo(0.5, 9);
    expect(cor.directionDeg! - raw.directionDeg!).toBeCloseTo(2.5, 9);
  });

  it("Profile aus der Datenbank: Ungültiges fällt weg", () => {
    const ok = JSON.stringify(profile());
    expect(parseCorrectionProfiles([ok, "{", JSON.stringify({ ...profile(), compassOffsetDeg: 200 })])).toHaveLength(1);
  });
});

describe("Objektivkonflikt EXIF ↔ Profil (CAM-003)", () => {
  it("Namen: EXIF-Kurzname im Profilnamen, Gedankenstrich und Leerzeichen egal", () => {
    expect(nameMatches("FE 200-600mm F5.6-6.3 G OSS", sel200600)).toBe(true);
    expect(nameMatches("ILCE-7RM5", a7rv)).toBe(true);
    expect(nameMatches("FE 100-400mm F4.5-5.6 GM OSS", sel200600)).toBe(false);
    expect(nameMatches("ILCE-1", a7rv)).toBe(false);
  });

  it("passendes Foto ohne Konflikt; anderes Objektiv, andere Kamera, Brennweite ausserhalb", () => {
    const { project, photo } = setup();
    expect(lensConflicts(photo, project, find)).toEqual([]);
    const other = { ...photo, exif: { ...photo.exif, model: "ILCE-1", lensModel: "FE 100-400mm F4.5-5.6 GM OSS", focalLengthMm: 100 } };
    expect(lensConflicts(other, project, find)).toEqual([
      { kind: "CAMERA", text: "Kamera laut EXIF «ILCE-1», Profil «Sony α7R V (ILCE-7RM5)»" },
      { kind: "LENS", text: "Objektiv laut EXIF «FE 100-400mm F4.5-5.6 GM OSS», Profil «Sony FE 200–600 mm F5.6–6.3 G OSS (SEL200600G)»" },
      { kind: "FOCAL_RANGE", text: "Brennweite laut EXIF 100 mm ausserhalb von «Sony FE 200–600 mm F5.6–6.3 G OSS (SEL200600G)» (200–600 mm)" },
    ]);
    // 700 mm: ausserhalb ohne Konverter, innerhalb mit 1,4×
    const tele = { ...photo, exif: { ...photo.exif, focalLengthMm: 700 } };
    expect(lensConflicts(tele, project, find).map((c) => c.kind)).toEqual(["FOCAL_RANGE"]);
    const withTc = { ...project, cameraRigs: project.cameraRigs.map((r) => ({ ...r, teleconverterId: tc14.id, focalLengthMm: 840 })) };
    expect(lensConflicts(tele, withTc, lookupIn(builtin))).toEqual([]);
    // generische Profile werden nicht verglichen; ohne Variante kein Vergleich
    const generic = composeRig(project.cameraRigs[0]!, { ...choiceFromRig(project.cameraRigs[0]!, find), body: fullFrame, lens: genericLens, lensFocalMm: 600 }).rig;
    expect(lensConflicts(other, { ...project, cameraRigs: [generic] }, find)).toEqual([]);
    expect(lensConflicts({ ...photo, scenarioId: null }, project, find)).toEqual([]);
  });
});

describe("Planung aus einem Foto (CAM-003, Abnahme)", () => {
  it("Foto A erzeugt eine neue, aktive Variante; Grundlage, Foto-EXIF und andere Einträge bleiben", () => {
    const c = correctionFromProfile(profile());
    const { plan, project, photo } = setup(fileA, c);
    const before = structuredClone(project);
    const r = planFromPhoto(project, plan.sessions[0]!.id, photo.id, builtin, find);
    if ("error" in r) throw new Error(r.error);
    // nichts still überschrieben: alte Variante, Standort, Kombination, Ziel unverändert
    expect(project).toEqual(before);
    for (const s of before.scenarios) expect(r.project.scenarios.find((x) => x.id === s.id)).toEqual(s);
    for (const o of before.observers) expect(r.project.observers).toContainEqual(o);
    for (const k of before.cameraRigs) expect(r.project.cameraRigs).toContainEqual(k);
    expect(r.project.targets).toEqual(before.targets);
    const sc = r.project.scenarios.find((s) => s.id === r.scenarioId)!;
    expect(r.project.activeScenarioId).toBe(r.scenarioId);
    expect(sc.label).toBe("Aus Foto A_versatz_gps.jpg");
    // Standort aus GPS, Zeit korrigiert, Kombination 560 mm, Schwenk aus korrigierter Richtung
    const obs = r.project.observers.find((o) => o.id === sc.observerId)!;
    expect([obs.label, obs.latitudeDeg, obs.longitudeDeg, obs.verticalReference, obs.cameraHeightAboveGroundM]).toEqual([
      "Foto A_versatz_gps.jpg",
      46.585017,
      7.9614,
      "UNKNOWN",
      1.6,
    ]);
    expect(sc.timeWindow.startUtc).toBe("2026-12-24T16:10:30Z");
    const rig = r.project.cameraRigs.find((x) => x.id === sc.cameraRigId)!;
    expect([rig.focalLengthMm, rig.cameraBodyId, rig.lensId, rig.orientation]).toEqual([560, a7rv.id, sel200600.id, "LANDSCAPE"]);
    const expectedAz = Math.round((107.7 - bearingDeg(PHOTO_POS, EIGER)) * 1e6) / 1e6;
    expect(sc.viewfinder).toEqual({ targetId: project.targets[0]!.id, azimuthOffsetDeg: expectedAz, elevationOffsetDeg: 1.5 });
    // unabhängig (Python, Kugelformel): Richtung zum Eiger 103,794203°, Schwenk 107,7° − 103,794203° = 3,905797°
    expect(expectedAz).toBeCloseTo(3.905797, 6);
    // Einsatz kennt die Variante; das Foto gehört dazu; EXIF unverändert
    const s = r.project.sessions![0]!;
    expect(s.scenarioIds).toEqual([before.scenarios[0]!.id, r.scenarioId]);
    expect(s.photos[0]!.scenarioId).toBe(r.scenarioId);
    expect(s.photos[0]!.exif).toEqual(photo.exif);
    expect(s.photos[0]!.captureUtc).toBe(photo.captureUtc);
    // Herkunft jedes Felds sichtbar
    expect(r.fields.map((f) => [f.field, f.source])).toEqual([
      ["Standort", "EXIF"],
      ["Zeit", "KORRIGIERT"],
      ["Kamera", "PROFIL"],
      ["Objektiv", "PROFIL"],
      ["Brennweite", "EXIF"],
      ["Format", "VARIANTE"],
      ["Richtung", "KORRIGIERT"],
      ["Neigung", "VARIANTE"],
    ]);
    expect(r.fields[1]!.value).toBe("2026-12-24 17:10:30 (Europe/Zurich)");
    expect(sc.composition?.notes).toContain("Aus Foto A_versatz_gps.jpg:");
    // bearbeitbar: der Arbeitszustand lädt die neue Variante, Speichern bleibt gültig
    const back = fromProjectJson(JSON.stringify(r.project));
    expect([back.scenarioId, back.utc, back.rig.focalLengthMm]).toEqual([r.scenarioId, "2026-12-24T16:10:30Z", 560]);
    expect(Project.safeParse(buildProject({ ...back, utc: "2026-12-24T16:20:00Z" })).success).toBe(true);
  });

  it("fehlende Felder kommen aus der Grundlage und sind gekennzeichnet", () => {
    const bare: PhotoFile = {
      ...fileA,
      fileName: "E_ohne_exif.jpg",
      path: "C:/x/E_ohne_exif.jpg",
      exif: { ...fileA.exif, make: null, model: null, lensModel: null, focalLengthMm: null, fNumber: null, exposureTimeS: null, iso: null, dateTimeOriginal: null, offsetTimeOriginal: null, gps: null },
      captureUtc: null,
      captureTimeSource: "NONE",
    };
    const { plan, project, photo } = setup(bare);
    const r = planFromPhoto(project, plan.sessions[0]!.id, photo.id, builtin, find);
    if ("error" in r) throw new Error(r.error);
    expect(r.fields.every((f) => f.source === "VARIANTE")).toBe(true);
    expect(r.fields.find((f) => f.field === "Standort")!.note).toBe("kein Ort im Foto; aus «Variante 1» übernommen – bitte von Hand prüfen");
    const sc = r.project.scenarios.find((s) => s.id === r.scenarioId)!;
    const base = project.scenarios[0]!;
    // keine neue Kombination und kein neuer Standort, wenn nichts davon aus dem Foto kommt
    expect([sc.observerId, sc.cameraRigId, sc.timeWindow.startUtc]).toEqual([base.observerId, base.cameraRigId, base.timeWindow.startUtc]);
    expect(r.project.observers).toHaveLength(1);
    expect(r.project.cameraRigs).toHaveLength(1);
  });

  it("magnetische Richtung ohne Missweisung wird nicht übernommen; Hochformat aus EXIF", () => {
    const mag: PhotoFile = {
      ...fileA,
      exif: { ...fileA.exif, orientation: 6, gps: { ...fileA.exif.gps!, directionRef: "MAGNETIC" } },
    };
    const { plan, project, photo } = setup(mag);
    const r = planFromPhoto(project, plan.sessions[0]!.id, photo.id, builtin, find);
    if ("error" in r) throw new Error(r.error);
    const dir = r.fields.find((f) => f.field === "Richtung")!;
    expect(dir.source).toBe("VARIANTE");
    expect(dir.note).toMatch(/^Richtung magnetisch/);
    const sc = r.project.scenarios.find((s) => s.id === r.scenarioId)!;
    expect(sc.viewfinder?.azimuthOffsetDeg).toBe(0);
    expect(r.project.cameraRigs.find((x) => x.id === sc.cameraRigId)!.orientation).toBe("PORTRAIT");
  });

  it("ohne Variante: Fehlermeldung statt erfundener Planung", () => {
    const { plan, photo } = setup();
    const p = buildProject(plan);
    const empty = { ...p, scenarios: [], activeScenarioId: null, sessions: p.sessions!.map((s) => ({ ...s, scenarioIds: [], photos: s.photos.map((x) => ({ ...x, scenarioId: null })) })) };
    expect(planFromPhoto(empty, plan.sessions[0]!.id, photo.id, builtin, find)).toEqual({
      error: "Für eine Planung aus dem Foto braucht das Projekt eine Variante (Standort setzen).",
    });
  });
});
