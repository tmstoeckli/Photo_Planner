import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { CameraRig, EquipmentLibrary } from "@photoplanner/contracts";
import { defaultRig } from "./project.ts";
import {
  choiceFromRig,
  composeRig,
  cornerPercent,
  distortionAt,
  distortionFromText,
  distortionSummary,
  duplicateProfile,
  lookupIn,
  usedProfiles,
  type CameraBodyProfile,
  type LensProfile,
  type TeleconverterProfile,
} from "./equipment.ts";

// Dieselben mitgelieferten Profile, die der Kern liefert (Fixture, Drift-Schutz im Rust-Test).
const builtin = EquipmentLibrary.parse(
  JSON.parse(readFileSync(new URL("../../../tests/contracts/valid/equipment-library.builtin.v1.json", import.meta.url), "utf8")),
).profiles;
const find = lookupIn(builtin);
const byLabel = <T>(start: string) => builtin.find((p) => p.label.startsWith(start)) as T;
const a7rv = byLabel<CameraBodyProfile>("Sony α7R V");
const sel200600 = byLabel<LensProfile>("Sony FE 200–600");
const tc14 = byLabel<TeleconverterProfile>("Sony Telekonverter 1,4");
const apsc16 = byLabel<CameraBodyProfile>("APS-C generisch, Faktor 1,6");

describe("composeRig (CAM-001)", () => {
  const prev = defaultRig();
  const base = choiceFromRig(prev, find);

  it("UC-01: α7R V + 200–600 bei 600 mm + 1,4× = 840 mm", () => {
    const { rig, notes } = composeRig(prev, { ...base, body: a7rv, lens: sel200600, tc: tc14, lensFocalMm: 600 });
    expect(notes).toEqual([]);
    expect(rig.focalLengthMm).toBe(840);
    expect([rig.sensorWidthMm, rig.sensorHeightMm]).toEqual([35.7, 23.8]);
    expect([rig.cameraBodyId, rig.lensId, rig.teleconverterId]).toEqual([a7rv.id, sel200600.id, tc14.id]);
    expect(rig.label).toMatch(/× 1[.,]4 = 840 mm$/);
    expect(CameraRig.safeParse(rig).success).toBe(true);
    // Rückweg: Auswahl aus dem gespeicherten Rig.
    const back = choiceFromRig(rig, find);
    expect(back.lensFocalMm).toBeCloseTo(600, 9);
    expect([back.body?.id, back.lens?.id, back.tc?.id]).toEqual([a7rv.id, sel200600.id, tc14.id]);
    expect(usedProfiles(rig, find).map((p) => p.id)).toEqual([a7rv.id, sel200600.id, tc14.id]);
  });

  it("gleicht unpassende Werte an und meldet es", () => {
    const fixedLens: LensProfile = { ...sel200600, id: crypto.randomUUID(), teleconverterCompatible: false };
    const { rig, notes } = composeRig(prev, {
      ...base,
      body: apsc16,
      lens: fixedLens,
      tc: tc14,
      lensFocalMm: 1000,
      crop: true,
      aspectRatio: "3:2",
      focusDistanceM: 1,
    });
    expect(rig.focalLengthMm).toBe(600);
    expect(rig.teleconverterId).toBeUndefined();
    expect(rig.cropMode).toBe("FULL_SENSOR");
    expect(rig.aspectRatio).toBeUndefined();
    expect(rig.focusDistanceM).toBe(2.4);
    expect(notes).toHaveLength(5);
    expect(CameraRig.safeParse(rig).success).toBe(true);
  });

  it("Bildkreis kleiner als die Sensordiagonale wird gemeldet, mit Crop-Modus nicht mehr", () => {
    // Vollformat: Diagonale √(35,7² + 23,8²) = 42,9 mm; im Crop-Modus 1,5: 28,6 mm.
    const apsLens: LensProfile = { ...sel200600, id: crypto.randomUUID(), imageCircleMm: 30 };
    const full = composeRig(prev, { ...base, body: a7rv, lens: apsLens, tc: null, lensFocalMm: 300, crop: false });
    expect(full.notes).toHaveLength(1);
    expect(full.notes[0]).toContain("Bildkreis 30 mm kleiner als die Sensordiagonale 42.9 mm");
    const cropped = composeRig(prev, { ...base, body: a7rv, lens: apsLens, tc: null, lensFocalMm: 300, crop: true });
    expect(cropped.notes).toEqual([]);
    // Vollformatobjektiv und Objektiv ohne Angabe: keine Meldung.
    const ff: LensProfile = { ...apsLens, imageCircleMm: 43.3 };
    expect(composeRig(prev, { ...base, body: a7rv, lens: ff, tc: null, lensFocalMm: 300, crop: false }).notes).toEqual([]);
    expect(composeRig(prev, { ...base, body: a7rv, lens: sel200600, tc: null, lensFocalMm: 300, crop: false }).notes).toEqual([]);
  });

  it("Crop-Faktor ≠ 1,5 wird CUSTOM, Breathing wird mitkopiert", () => {
    const body: CameraBodyProfile = { ...apsc16, id: crypto.randomUUID(), cropModeFactor: 1.3 };
    const lens: LensProfile = { ...sel200600, focusBreathing: { kind: "THIN_LENS" } };
    const { rig } = composeRig(prev, { ...base, body, lens, tc: null, lensFocalMm: 400, crop: true, focusDistanceM: 50 });
    expect(rig.cropMode).toBe("CUSTOM");
    expect(rig.customCropFactor).toBe(1.3);
    expect(rig.focusBreathing).toEqual({ kind: "THIN_LENS" });
    const infinity = composeRig(prev, { ...base, lens, lensFocalMm: 400, focusDistanceM: null }).rig;
    expect(infinity.focusBreathing).toBeUndefined();
  });

  it("von Hand: Sensor und Brennweite frei, Crop aus dem bisherigen Rig", () => {
    const old: CameraRig = { ...prev, cropMode: "CUSTOM", customCropFactor: 2 };
    const { rig } = composeRig(old, { ...choiceFromRig(old, find), sensorWidthMm: 17.3, sensorHeightMm: 13, lensFocalMm: 300 });
    expect([rig.sensorWidthMm, rig.sensorHeightMm, rig.focalLengthMm]).toEqual([17.3, 13, 300]);
    expect([rig.cropMode, rig.customCropFactor]).toEqual(["CUSTOM", 2]);
    expect(rig.cameraBodyId).toBeUndefined();
  });
});

describe("Profilhilfen", () => {
  it("Duplikat ist ein eigenes Profil mit neuer ID", () => {
    const d = duplicateProfile(a7rv);
    expect(d.id).not.toBe(a7rv.id);
    expect(d.source.kind).toBe("USER");
    expect(d.label).toBe(`${a7rv.label} (Kopie)`);
  });

  it("Verzeichnung als Text", () => {
    expect(distortionFromText("100 0,01 -0.002 0\n\n400 0.004 0 0").value).toEqual([
      { focalLengthMm: 100, k1: 0.01, k2: -0.002, k3: 0 },
      { focalLengthMm: 400, k1: 0.004, k2: 0, k3: 0 },
    ]);
    expect(distortionFromText("100 0.01").error).toContain("Zeile 1");
    expect(distortionFromText("  ").value).toBeUndefined();
  });

  it("Lookup: frühere Liste gewinnt, IDs ohne Gross-/Kleinschreibung", () => {
    const mine: CameraBodyProfile = { ...a7rv, label: "Meine α7R V" };
    expect(lookupIn([mine], builtin)(a7rv.id.toUpperCase())?.label).toBe("Meine α7R V");
  });
});

describe("Verzeichnung im Objektivprofil (VIS-002)", () => {
  const wide: LensProfile = {
    schemaVersion: 1,
    kind: "LENS",
    id: "6b1f2c3d-0000-4000-8000-0000000000b2",
    label: "Weitwinkel 16–35 (Beispiel)",
    focalLengthMinMm: 16,
    focalLengthMaxMm: 35,
    distortion: [
      { focalLengthMm: 35, k1: 0.012, k2: 0, k3: 0 },
      { focalLengthMm: 16, k1: -0.05, k2: 0.01, k3: 0 },
      { focalLengthMm: 24, k1: -0.025, k2: 0, k3: 0 },
    ],
    teleconverterCompatible: false,
    source: { kind: "USER", note: "Beispiel", verified: false },
  };

  it("genau, linear interpoliert, ausserhalb keine Angabe", () => {
    expect(distortionAt(wide, 24)).toEqual({ k1: -0.025, k2: 0, k3: 0, lensFocalLengthMm: 24, interpolated: false });
    // 20 mm: halbwegs zwischen 16 und 24 mm
    expect(distortionAt(wide, 20)).toEqual({ k1: -0.0375, k2: 0.005, k3: 0, lensFocalLengthMm: 20, interpolated: true });
    // 30 mm: 6/11 zwischen 24 und 35 mm
    const d30 = distortionAt(wide, 30)!;
    expect(d30.k1).toBeCloseTo(-0.025 + (6 / 11) * 0.037, 9);
    expect(distortionAt(wide, 14)).toBeNull();
    expect(distortionAt(wide, 50)).toBeNull();
    expect(distortionAt({ ...wide, distortion: undefined }, 20)).toBeNull();
    expect(distortionAt(null, 20)).toBeNull();
    expect(cornerPercent(distortionAt(wide, 20)!)).toBeCloseTo(-3.25, 12);
  });

  it("composeRig kopiert die Werte; der Schalter bleibt beim Wechsel der Brennweite", () => {
    const prev = defaultRig();
    const lensFind = lookupIn([...builtin, wide]);
    const choice = { ...choiceFromRig(prev, lensFind), body: a7rv, lens: wide, lensFocalMm: 20 };
    const { rig } = composeRig(prev, choice);
    expect(rig.distortion).toEqual({ k1: -0.0375, k2: 0.005, k3: 0, lensFocalLengthMm: 20, interpolated: true, enabled: true });
    expect(CameraRig.safeParse(rig).success).toBe(true);
    expect(distortionSummary(rig)).toBe("Verzeichnung -3.25 % in der Sensorecke (Tonne) bei 20 mm, interpoliert");
    const off = { ...rig, distortion: { ...rig.distortion!, enabled: false } };
    expect(composeRig(off, { ...choice, lensFocalMm: 24 }).rig.distortion).toEqual({
      k1: -0.025,
      k2: 0,
      k3: 0,
      lensFocalLengthMm: 24,
      interpolated: false,
      enabled: false,
    });
    // ausserhalb der Einträge (Objektiv ohne Werte bei dieser Brennweite): keine Angabe
    expect(composeRig(rig, { ...choice, lens: sel200600, lensFocalMm: 400 }).rig.distortion).toBeUndefined();
    expect(distortionSummary(defaultRig())).toBe("Verzeichnung: keine Angabe (Lochkamera)");
  });

  it("Eingabe als k1–k3 oder % in der Sensorecke; nicht umkehrbare Werte abgewiesen", () => {
    expect(distortionFromText("16 -1,5 %\n24 −0.8%\n35 0,9 %").value).toEqual([
      { focalLengthMm: 16, k1: -0.015, k2: 0, k3: 0 },
      { focalLengthMm: 24, k1: -0.008, k2: 0, k3: 0 },
      { focalLengthMm: 35, k1: 0.009, k2: 0, k3: 0 },
    ]);
    expect(distortionFromText("20 -0.4 0 0").error).toMatch(/nicht umkehrbar/);
    expect(distortionFromText("20 -15 %").error).toMatch(/Zeile 1/);
    expect(distortionFromText("20 -14 %").value).toEqual([{ focalLengthMm: 20, k1: -0.14, k2: 0, k3: 0 }]);
  });
});
