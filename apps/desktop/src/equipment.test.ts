import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { CameraRig, EquipmentLibrary } from "@photoplanner/contracts";
import { defaultRig } from "./project.ts";
import {
  choiceFromRig,
  composeRig,
  distortionFromText,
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
