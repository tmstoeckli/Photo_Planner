/**
 * Kamera- und Objektivprofile (CAM-001, seit P2 Etappe 2) – Verträge `EquipmentProfile` v1
 * und `EquipmentLibrary` v1 (Import/Export).
 *
 * Ein Profil beschreibt Ausrüstung, kein Aufnahmesetup: Die gewählte Kombination steht als Kopie
 * der Zahlen im `CameraRig` (Sensor, Brennweite inkl. Konverter, Crop, Format, Fokus). Ein Projekt
 * speichert zusätzlich Kopien der verwendeten Profile (`Project.equipment`).
 */
import { z } from "zod";
import { Label, UtcTimestamp, Uuid } from "./common.ts";

export const EQUIPMENT_SCHEMA_VERSION = 1 as const;

/** Bildformate (Seitenverhältnis lange : kurze Seite). `NATIVE` = Sensorformat. */
export const AspectRatio = z.enum(["NATIVE", "3:2", "4:3", "16:9", "1:1"]);
export type AspectRatio = z.infer<typeof AspectRatio>;

/** Herkunft eines Profils. Mitgelieferte Profile sind schreibgeschützt. */
export const ProfileSource = z.strictObject({
  kind: z.enum(["BUILTIN", "USER", "IMPORTED"]),
  /** Quelle der Werte, z. B. «Herstellerdatenblatt, ungeprüft». */
  note: z.string().max(2000),
  /** `true`, wenn die Werte gemessen oder gegen eine Quelle geprüft wurden. */
  verified: z.boolean(),
});
export type ProfileSource = z.infer<typeof ProfileSource>;

/**
 * Fokus-Breathing: Änderung des Abbildungsmassstabs beim Fokussieren.
 * * `THIN_LENS`: Einstellfokus mit Auszug, wirksame Brennweite f·u/(u − f).
 * * `MEASURED`: Massstab bei Naheinstellgrenze relativ zu Unendlich (> 1 = engerer Bildwinkel),
 *   dazwischen linear in 1/Distanz.
 */
export const FocusBreathing = z.discriminatedUnion("kind", [
  z.strictObject({ kind: z.literal("THIN_LENS") }),
  z.strictObject({
    kind: z.literal("MEASURED"),
    scaleAtMinFocus: z.number().min(0.5).max(2),
    minFocusDistanceM: z.number().min(0.01).max(100),
  }),
]);
export type FocusBreathing = z.infer<typeof FocusBreathing>;

/**
 * Radiale Verzeichnung (Brown-Conrady, nur k1–k3) bei einer Brennweite. Wird gespeichert,
 * aber noch nicht gerechnet (Foto-Overlay P3).
 */
export const RadialDistortion = z.strictObject({
  focalLengthMm: z.number().gt(0).max(5000),
  k1: z.number().min(-1).max(1),
  k2: z.number().min(-1).max(1),
  k3: z.number().min(-1).max(1),
});
export type RadialDistortion = z.infer<typeof RadialDistortion>;

const Manufacturer = z.string().trim().min(1).max(100);

export const CameraBodyProfile = z
  .strictObject({
    schemaVersion: z.literal(EQUIPMENT_SCHEMA_VERSION),
    kind: z.literal("CAMERA_BODY"),
    id: Uuid,
    label: Label,
    manufacturer: Manufacturer.optional(),
    sensorWidthMm: z.number().gt(0).max(100),
    sensorHeightMm: z.number().gt(0).max(100),
    pixelsWide: z.int().min(1).max(1_000_000).optional(),
    pixelsHigh: z.int().min(1).max(1_000_000).optional(),
    /** Crop-Faktor des APS-C-/Crop-Modus der Kamera; fehlt = kein Crop-Modus. */
    cropModeFactor: z.number().min(1).max(10).optional(),
    /** Wählbare Bildformate (mindestens `NATIVE`). */
    aspectRatios: z.array(AspectRatio).min(1).max(5),
    source: ProfileSource,
  })
  .refine((c) => c.aspectRatios.includes("NATIVE"), {
    message: "aspectRatios muss NATIVE enthalten",
    path: ["aspectRatios"],
  })
  .refine((c) => new Set(c.aspectRatios).size === c.aspectRatios.length, {
    message: "aspectRatios ohne Wiederholungen",
    path: ["aspectRatios"],
  })
  .refine((c) => (c.pixelsWide === undefined) === (c.pixelsHigh === undefined), {
    message: "pixelsWide und pixelsHigh nur zusammen",
    path: ["pixelsHigh"],
  });
export type CameraBodyProfile = z.infer<typeof CameraBodyProfile>;

export const LensProfile = z
  .strictObject({
    schemaVersion: z.literal(EQUIPMENT_SCHEMA_VERSION),
    kind: z.literal("LENS"),
    id: Uuid,
    label: Label,
    manufacturer: Manufacturer.optional(),
    /** Kürzeste Brennweite [mm]; bei Festbrennweiten gleich `focalLengthMaxMm`. */
    focalLengthMinMm: z.number().gt(0).max(5000),
    focalLengthMaxMm: z.number().gt(0).max(5000),
    /** Grösste Öffnung (kleinste Blendenzahl) am kurzen Ende. */
    maxApertureF: z.number().min(0.5).max(64).optional(),
    /** Naheinstellgrenze [m]. */
    minFocusDistanceM: z.number().min(0.01).max(100).optional(),
    /** Fokus-Breathing; fehlt = unbekannt (Bildwinkel für Fokus auf Unendlich). */
    focusBreathing: FocusBreathing.optional(),
    /** Verzeichnung je Brennweite (gespeichert, noch nicht gerechnet). */
    distortion: z.array(RadialDistortion).max(50).optional(),
    /** Telekonverter verwendbar. */
    teleconverterCompatible: z.boolean(),
    source: ProfileSource,
  })
  .refine((l) => l.focalLengthMinMm <= l.focalLengthMaxMm, {
    message: "focalLengthMinMm ≤ focalLengthMaxMm",
    path: ["focalLengthMaxMm"],
  });
export type LensProfile = z.infer<typeof LensProfile>;

export const TeleconverterProfile = z.strictObject({
  schemaVersion: z.literal(EQUIPMENT_SCHEMA_VERSION),
  kind: z.literal("TELECONVERTER"),
  id: Uuid,
  label: Label,
  manufacturer: Manufacturer.optional(),
  /** Verlängerungsfaktor, z. B. 1,4 oder 2. */
  factor: z.number().min(1).max(4),
  source: ProfileSource,
});
export type TeleconverterProfile = z.infer<typeof TeleconverterProfile>;

export const EquipmentProfile = z.discriminatedUnion("kind", [CameraBodyProfile, LensProfile, TeleconverterProfile]);
export type EquipmentProfile = z.infer<typeof EquipmentProfile>;

/** Austauschdatei für Profile (Import/Export, CAM-001). */
export const EquipmentLibrary = z
  .strictObject({
    schemaVersion: z.literal(EQUIPMENT_SCHEMA_VERSION),
    format: z.literal("PHOTOPLANNER_EQUIPMENT"),
    exportedAt: UtcTimestamp,
    profiles: z.array(EquipmentProfile).max(1000),
  })
  .refine((l) => new Set(l.profiles.map((p) => p.id)).size === l.profiles.length, {
    message: "Doppelte Profil-ID",
    path: ["profiles"],
  });
export type EquipmentLibrary = z.infer<typeof EquipmentLibrary>;
