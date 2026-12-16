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
/** Gewicht [kg] (CAM-002, für die Traglastprüfung). */
const WeightKg = z.number().gt(0).max(100);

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
    /** Gewicht [kg] (seit P3 Etappe 1, optional; ebenso die folgenden Felder). */
    weightKg: WeightKg.optional(),
    /** Längste Belichtungszeit ohne Bulb [s]; fehlt = 30 s angenommen. */
    shutterMaxS: z.number().min(1).max(3600).optional(),
    /** Kürzeste Belichtungszeit [s]; fehlt = 1/8000 s angenommen. */
    shutterMinS: z.number().min(1 / 64000).max(1).optional(),
    /** Dynamikumfang bei Basis-ISO [EV]. */
    dynamicRangeEv: z.number().min(1).max(25).optional(),
    /** Dateigrösse je Aufnahme [MB]; fehlt = Schätzung aus der Pixelzahl. */
    rawFileMb: z.number().gt(0).max(2000).optional(),
    jpegFileMb: z.number().gt(0).max(500).optional(),
    /** Kürzeste Pause zwischen zwei Aufnahmen (Speichern, Verarbeiten) [s]. */
    minFrameGapS: z.number().min(0).max(60).optional(),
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
  })
  .refine((c) => c.shutterMinS === undefined || c.shutterMaxS === undefined || c.shutterMinS < c.shutterMaxS, {
    message: "shutterMinS < shutterMaxS",
    path: ["shutterMaxS"],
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
    weightKg: WeightKg.optional(),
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
  weightKg: WeightKg.optional(),
  source: ProfileSource,
});
export type TeleconverterProfile = z.infer<typeof TeleconverterProfile>;

// ---------- Zubehör (CAM-002, seit P3 Etappe 1) ----------

/**
 * Filter. `stops` = Lichtverlust in Blendenstufen (ND 0,9 = ND8 = 3; ND 3,0 = ND1000 ≈ 10).
 * Grauverlauf (`GRADUATED_ND`): Stärke im dunklen Teil; geht nicht in die Belichtungszeit ein.
 */
export const FilterProfile = z.strictObject({
  schemaVersion: z.literal(EQUIPMENT_SCHEMA_VERSION),
  kind: z.literal("FILTER"),
  id: Uuid,
  label: Label,
  manufacturer: Manufacturer.optional(),
  filterType: z.enum(["ND", "POLARIZER", "GRADUATED_ND", "OTHER"]),
  stops: z.number().min(0).max(30),
  /** Schraubfilter oder Steckfilter (für den Filterhalter). */
  form: z.enum(["SCREW", "SQUARE"]).optional(),
  /** Durchmesser bzw. Breite [mm]. */
  sizeMm: z.number().gt(0).max(300).optional(),
  source: ProfileSource,
});
export type FilterProfile = z.infer<typeof FilterProfile>;

export const FilterHolderProfile = z.strictObject({
  schemaVersion: z.literal(EQUIPMENT_SCHEMA_VERSION),
  kind: z.literal("FILTER_HOLDER"),
  id: Uuid,
  label: Label,
  manufacturer: Manufacturer.optional(),
  /** Breite der Steckfilter [mm]. */
  sizeMm: z.number().gt(0).max(300),
  /** Steckplätze. */
  slots: z.int().min(1).max(6),
  weightKg: WeightKg.optional(),
  source: ProfileSource,
});
export type FilterHolderProfile = z.infer<typeof FilterHolderProfile>;

/** Stativ, Kopf oder beides. */
export const SupportProfile = z.strictObject({
  schemaVersion: z.literal(EQUIPMENT_SCHEMA_VERSION),
  kind: z.literal("SUPPORT"),
  id: Uuid,
  label: Label,
  manufacturer: Manufacturer.optional(),
  supportType: z.enum(["TRIPOD", "HEAD", "TRIPOD_WITH_HEAD", "PANORAMA_HEAD"]),
  /** Traglast [kg]. */
  maxLoadKg: z.number().gt(0).max(500).optional(),
  weightKg: WeightKg.optional(),
  source: ProfileSource,
});
export type SupportProfile = z.infer<typeof SupportProfile>;

/** Startracker (parallaktische Nachführung). Periodischer Fehler: Spitze–Spitze über eine Schneckenperiode. */
export const StarTrackerProfile = z
  .strictObject({
    schemaVersion: z.literal(EQUIPMENT_SCHEMA_VERSION),
    kind: z.literal("STAR_TRACKER"),
    id: Uuid,
    label: Label,
    manufacturer: Manufacturer.optional(),
    maxLoadKg: z.number().gt(0).max(500),
    weightKg: WeightKg.optional(),
    periodicErrorArcsec: z.number().gt(0).max(600).optional(),
    wormPeriodS: z.number().min(10).max(10_000).optional(),
    source: ProfileSource,
  })
  .refine((t) => (t.periodicErrorArcsec === undefined) === (t.wormPeriodS === undefined), {
    message: "periodicErrorArcsec und wormPeriodS nur zusammen",
    path: ["wormPeriodS"],
  });
export type StarTrackerProfile = z.infer<typeof StarTrackerProfile>;

/** Bajonettadapter; `factor` < 1 = Speedbooster (verkürzt die Brennweite), 1 = ohne Optik. */
export const AdapterProfile = z.strictObject({
  schemaVersion: z.literal(EQUIPMENT_SCHEMA_VERSION),
  kind: z.literal("ADAPTER"),
  id: Uuid,
  label: Label,
  manufacturer: Manufacturer.optional(),
  mountFrom: z.string().trim().min(1).max(50).optional(),
  mountTo: z.string().trim().min(1).max(50).optional(),
  factor: z.number().min(0.3).max(2),
  weightKg: WeightKg.optional(),
  source: ProfileSource,
});
export type AdapterProfile = z.infer<typeof AdapterProfile>;

export const FileFormat = z.enum(["RAW", "JPEG", "RAW_JPEG"]);
export type FileFormat = z.infer<typeof FileFormat>;

/**
 * Aufnahmeprofil je Fotoart (CAM-002): Ausgangswerte für ISO, Zeit, Blende, Fokus, Weissabgleich und
 * Dateiformat. Wird es gewählt, übernimmt der Rechner die Werte als Kopie; alles bleibt einstellbar.
 */
export const ShootingProfile = z
  .strictObject({
    schemaVersion: z.literal(EQUIPMENT_SCHEMA_VERSION),
    kind: z.literal("SHOOTING_PROFILE"),
    id: Uuid,
    label: Label,
    manufacturer: Manufacturer.optional(),
    genre: z.enum(["LANDSCAPE", "MOON", "MILKY_WAY", "STAR_TRAILS", "TIMELAPSE", "OTHER"]),
    iso: z.number().min(25).max(409_600),
    shutterS: z.number().min(1 / 64000).max(86_400),
    apertureF: z.number().min(0.5).max(64),
    /** Fokus: Unendlich, Hyperfokaldistanz, feste Distanz oder Autofokus. */
    focus: z.enum(["INFINITY", "HYPERFOCAL", "DISTANCE", "AUTO"]),
    /** Nur bei `DISTANCE` [m]. */
    focusDistanceM: z.number().min(0.01).max(1_000_000).optional(),
    /** Weissabgleich [K]; fehlt = automatisch. */
    whiteBalanceK: z.int().min(2000).max(12_000).optional(),
    fileFormat: FileFormat,
    /** Intervall [s] (Zeitraffer, Sternspuren). */
    intervalS: z.number().min(0.1).max(86_400).optional(),
    /** Anzahl Aufnahmen (Zeitraffer, Sternspuren). */
    frames: z.int().min(1).max(100_000).optional(),
    notes: z.string().max(2000).optional(),
    source: ProfileSource,
  })
  .refine((s) => (s.focus === "DISTANCE") === (s.focusDistanceM !== undefined), {
    message: "focusDistanceM genau dann, wenn focus = DISTANCE",
    path: ["focusDistanceM"],
  });
export type ShootingProfile = z.infer<typeof ShootingProfile>;

/** Zubehörarten, die ein CameraRig über `accessoryIds` verwenden darf. */
export const ACCESSORY_KINDS = ["FILTER", "FILTER_HOLDER", "SUPPORT", "STAR_TRACKER", "ADAPTER"] as const;

export const EquipmentProfile = z.discriminatedUnion("kind", [
  CameraBodyProfile,
  LensProfile,
  TeleconverterProfile,
  FilterProfile,
  FilterHolderProfile,
  SupportProfile,
  StarTrackerProfile,
  AdapterProfile,
  ShootingProfile,
]);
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
