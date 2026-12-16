import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { EquipmentLibrary, PhotoCalcSettings, type ShootingProfile } from "@photoplanner/contracts";
import { applyShootingProfile, defaultPhotoCalc, fmtDistance, fmtShutter, parseShutter, shutterText } from "./photoCalc.ts";
import { choiceFromRig, composeRig, lookupIn, usedProfiles, type EquipmentProfile } from "./equipment.ts";
import { defaultRig } from "./project.ts";

const fixture = (name: string) =>
  JSON.parse(readFileSync(new URL(`../../../tests/contracts/valid/${name}`, import.meta.url), "utf8")) as unknown;
const builtin = EquipmentLibrary.parse(fixture("equipment-library.builtin.v1.json")).profiles;
const byLabel = <T extends EquipmentProfile>(start: string) => builtin.find((p) => p.label.startsWith(start)) as T;

describe("Fotorechner-Einstellungen (CAL-005)", () => {
  it("Vorgabe ist gültig und gleich der Vorgabe des Kerns (Fixture)", () => {
    expect(PhotoCalcSettings.parse(defaultPhotoCalc())).toEqual(fixture("photo-calc-settings.default.json"));
  });

  it("Aufnahmeprofil Sternspuren übernimmt Zeit, Sequenz und Fokus ∞", () => {
    const p = byLabel<ShootingProfile>("Sternspuren");
    const { settings, focusDistanceM } = applyShootingProfile(defaultPhotoCalc(), p);
    expect(settings.shot).toEqual({ iso: 800, shutterS: 30, apertureF: 4, fileFormat: "RAW", whiteBalanceK: 4000 });
    expect(settings.astro.sequenceFrames).toBe(240);
    expect(settings.astro.sequenceGapS).toBe(1);
    expect(focusDistanceM).toBeNull();
  });

  it("Landschaft: Fokus auf Hyperfokaldistanz, Kamera-Fokus unverändert", () => {
    const { settings, focusDistanceM } = applyShootingProfile(defaultPhotoCalc(), byLabel<ShootingProfile>("Landschaft"));
    expect(settings.dof.focus).toBe("HYPERFOCAL");
    expect(focusDistanceM).toBeUndefined();
  });

  it("Zeitraffer: Intervall und Videodauer aus der Bildzahl", () => {
    const { settings } = applyShootingProfile(defaultPhotoCalc(), byLabel<ShootingProfile>("Zeitraffer"));
    expect(settings.timelapse).toEqual({ intervalS: 5, clipS: 12, fps: 25 });
  });
});

describe("Anzeige", () => {
  it("Zeiten lesen und schreiben", () => {
    expect(parseShutter("1/125")).toBeCloseTo(0.008, 12);
    expect(parseShutter("8,192")).toBe(8.192);
    expect(parseShutter("30s")).toBe(30);
    expect(parseShutter("4 min")).toBe(240);
    expect(parseShutter("abc")).toBeNull();
    expect(parseShutter("0")).toBeNull();
    expect(fmtShutter(1 / 125)).toBe("1/125 s");
    expect(fmtShutter(524.288)).toBe("8 min 44 s");
    expect(shutterText({ seconds: 8.192, standard: "8", bulb: false, tooShort: false })).toBe("8.192 s (Kamera: 8 s)");
    expect(shutterText({ seconds: 524.288, standard: null, bulb: true, tooShort: false })).toBe("8 min 44 s (Bulb)");
    expect(fmtDistance(null)).toBe("∞");
    expect(fmtDistance(0.35)).toBe("35 cm");
  });
});

describe("Zubehör im Rig (CAM-002)", () => {
  const find = lookupIn(builtin);
  const prev = defaultRig();
  const base = choiceFromRig(prev, find);
  const booster = byLabel("Speedbooster");
  const nd = byLabel("ND 10");
  const shooting = byLabel<ShootingProfile>("Milchstrasse");

  it("Speedbooster verkürzt die Brennweite; Zubehör und Aufnahmeprofil stehen im Rig", () => {
    const { rig } = composeRig(prev, { ...base, lens: null, lensFocalMm: 50, accessories: [booster, nd], shooting });
    expect(rig.focalLengthMm).toBe(35.5);
    expect(rig.accessoryIds).toEqual([booster.id, nd.id]);
    expect(rig.shootingProfileId).toBe(shooting.id);
    const back = choiceFromRig(rig, find);
    expect(back.lensFocalMm).toBeCloseTo(50, 9);
    expect(back.accessories.map((p) => p.id)).toEqual([booster.id, nd.id]);
    expect(usedProfiles(rig, find).map((p) => p.id)).toEqual([booster.id, nd.id, shooting.id]);
  });

  it("unbekanntes Zubehör bleibt erhalten", () => {
    const id = "11111111-2222-4333-8444-555555555555";
    const c = choiceFromRig({ ...prev, accessoryIds: [id, nd.id] }, find);
    expect(c.missingAccessoryIds).toEqual([id]);
    expect(composeRig(prev, c).rig.accessoryIds).toEqual([nd.id, id]);
  });
});
