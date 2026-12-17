/**
 * Fotoeinsatz (PRJ-001, seit P3 Etappe 6): Einsatz mit zugeordneten Varianten, Checkliste, Zeitablauf, Notizen
 * und eingelesenen Fotos (nur EXIF und Dateipfad, kein Bild). Dazu die Checklisten-Vorlage `ChecklistTemplate`.
 */
import { z } from "zod";
import { Label, LatitudeDeg, LongitudeDeg, TimeZoneId, UtcTimestamp, Uuid } from "./common.ts";

export const CHECKLIST_TEMPLATE_SCHEMA_VERSION = 1 as const;
export const CORRECTION_PROFILE_SCHEMA_VERSION = 1 as const;

/** Lokale Zeit ohne Zone, wie EXIF sie speichert: `YYYY-MM-DDTHH:MM:SS`. */
export const LocalDateTime = z.string().regex(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}$/, "YYYY-MM-DDTHH:MM:SS");
/** Zeitversatz wie EXIF `OffsetTimeOriginal`: `+01:00`, `-05:30`. */
export const UtcOffset = z.string().regex(/^[+-]\d{2}:\d{2}$/, "±HH:MM");

const Text200 = z.string().trim().min(1).max(200);

/** Punkt einer Checkliste. */
export const ChecklistItem = z.strictObject({
  id: Uuid,
  text: z.string().trim().min(1).max(500),
  done: z.boolean(),
  /** Gruppe, z. B. «Kamera», «Kleidung». */
  group: Text200.optional(),
});
export type ChecklistItem = z.infer<typeof ChecklistItem>;

/** Schritt im Zeitablauf eines Einsatzes. */
export const TimelineEntry = z.strictObject({
  id: Uuid,
  utc: UtcTimestamp,
  label: Label,
  note: z.string().max(2000).optional(),
  done: z.boolean().optional(),
});
export type TimelineEntry = z.infer<typeof TimelineEntry>;

/** GPS-Angaben aus EXIF (WGS84). */
export const PhotoGps = z.strictObject({
  latitudeDeg: LatitudeDeg,
  longitudeDeg: LongitudeDeg,
  /** Höhe aus `GPSAltitude` [m]; Bezug laut Gerät (meist Meeresspiegel). */
  altitudeM: z.number().min(-1000).max(10000).nullable(),
  /** Aufnahmerichtung `GPSImgDirection` [°]. */
  imgDirectionDeg: z.number().min(0).max(360).nullable(),
  /** Bezug der Richtung: geografisch (T) oder magnetisch (M). */
  directionRef: z.enum(["TRUE", "MAGNETIC"]).nullable(),
  /** GPS-Zeitstempel (UTC). */
  gpsUtc: UtcTimestamp.nullable(),
});
export type PhotoGps = z.infer<typeof PhotoGps>;

/** EXIF-Werte eines Fotos, so wie gelesen (unverändert; Korrekturen stehen am Foto). */
export const PhotoExif = z.strictObject({
  make: Text200.nullable(),
  model: Text200.nullable(),
  lensModel: Text200.nullable(),
  focalLengthMm: z.number().positive().max(10000).nullable(),
  focalLength35mmMm: z.number().positive().max(10000).nullable(),
  fNumber: z.number().positive().max(1000).nullable(),
  exposureTimeS: z.number().positive().max(100000).nullable(),
  iso: z.number().int().positive().max(10_000_000).nullable(),
  /** `DateTimeOriginal`, lokale Kamerazeit. */
  dateTimeOriginal: LocalDateTime.nullable(),
  /** `OffsetTimeOriginal`, falls die Kamera ihn schreibt. */
  offsetTimeOriginal: UtcOffset.nullable(),
  widthPx: z.number().int().positive().nullable(),
  heightPx: z.number().int().positive().nullable(),
  orientation: z.number().int().min(1).max(8).nullable(),
  gps: PhotoGps.nullable(),
});
export type PhotoExif = z.infer<typeof PhotoExif>;

/** Woher die UTC-Aufnahmezeit stammt. */
export const CaptureTimeSource = z.enum(["EXIF_OFFSET", "GPS", "TIME_ZONE", "MANUAL", "NONE"]);
export type CaptureTimeSource = z.infer<typeof CaptureTimeSource>;

/** Foto eines Einsatzes: Datei (nur Verweis), EXIF und Zuordnung. */
export const SessionPhoto = z
  .strictObject({
    id: Uuid,
    fileName: z.string().min(1).max(260),
    path: z.string().min(1).max(4096),
    sizeBytes: z.number().int().min(0),
    exif: PhotoExif,
    /** Aufnahmezeit in UTC; `null`, wenn sie sich nicht bestimmen lässt. */
    captureUtc: UtcTimestamp.nullable(),
    captureTimeSource: CaptureTimeSource,
    /** Variante, zu der das Foto gehört; muss dem Einsatz zugeordnet sein. */
    scenarioId: Uuid.nullable(),
    /** Von Hand gesetzter Aufnahmeort, wenn EXIF keinen hat oder er falsch ist. */
    manualPosition: z.strictObject({ latitudeDeg: LatitudeDeg, longitudeDeg: LongitudeDeg }).optional(),
    note: z.string().max(5000).optional(),
  })
  .refine((p) => (p.captureTimeSource === "NONE") === (p.captureUtc === null), {
    message: "captureUtc fehlt genau dann, wenn captureTimeSource NONE ist",
    path: ["captureTimeSource"],
  });
export type SessionPhoto = z.infer<typeof SessionPhoto>;

/**
 * Korrekturwerte für Fotos (CAM-003, seit P3 Etappe 9). Die EXIF-Rohwerte bleiben unverändert; korrigierte Zeit und
 * Richtung stehen daneben und gelten für Abweichungen und «Variante aus Foto».
 */
const CorrectionFields = {
  label: Label,
  /** Nur für Fotos dieses Kameramodells (EXIF `Model`, ohne Gross-/Kleinschreibung); fehlt = alle Fotos. */
  cameraModel: Text200.optional(),
  /**
   * Gang der Kamerauhr [s]: Kamerazeit minus wahre Zeit (positiv = Kamera geht vor). Korrigiert = Kamerazeit −
   * Wert. Gilt für Zeiten aus der Kamerauhr (EXIF mit Versatz, Zeitzone), nicht für GPS- und Handzeiten.
   */
  clockOffsetS: z.number().min(-31_622_400).max(31_622_400),
  /** Richtungskorrektur [°]: korrigiert = EXIF-Richtung + Wert (z. B. Kompassfehler, Missweisung). */
  compassOffsetDeg: z.number().min(-180).max(180),
  /** Der Wert enthält die Missweisung: eine magnetische Richtung gilt nach der Korrektur als geografisch. */
  magneticToTrue: z.boolean(),
};

/** Eigenes Korrekturprofil (Bibliothek der App). */
export const CorrectionProfile = z.strictObject({
  schemaVersion: z.literal(CORRECTION_PROFILE_SCHEMA_VERSION),
  id: Uuid,
  ...CorrectionFields,
  note: z.string().max(2000).optional(),
});
export type CorrectionProfile = z.infer<typeof CorrectionProfile>;

/** Kopie der Korrekturwerte im Einsatz (Änderungen am Profil ändern den Einsatz nicht). */
export const SessionCorrection = z.strictObject({
  /** Profil, aus dem die Werte stammen (optional). */
  profileId: Uuid.optional(),
  ...CorrectionFields,
});
export type SessionCorrection = z.infer<typeof SessionCorrection>;

export const SessionStatus = z.enum(["PLANNED", "DONE", "CANCELLED"]);
export type SessionStatus = z.infer<typeof SessionStatus>;

/** Fotoeinsatz. */
export const Session = z
  .strictObject({
    id: Uuid,
    label: Label,
    status: SessionStatus,
    startUtc: UtcTimestamp.optional(),
    endUtc: UtcTimestamp.optional(),
    /** Zeitzone für die Anzeige und für EXIF-Zeiten ohne Zeitversatz. */
    displayTimeZone: TimeZoneId,
    /** Zugeordnete Varianten des Projekts. */
    scenarioIds: z.array(Uuid).max(50),
    checklist: z.array(ChecklistItem).max(500),
    timeline: z.array(TimelineEntry).max(500),
    notes: z.string().max(20_000).optional(),
    photos: z.array(SessionPhoto).max(2000),
    /** Korrekturwerte für die Fotos (CAM-003, seit P3 Etappe 9, optional). */
    correction: SessionCorrection.optional(),
  })
  .refine((s) => s.startUtc === undefined || s.endUtc === undefined || Date.parse(s.startUtc) <= Date.parse(s.endUtc), {
    message: "startUtc darf nicht nach endUtc liegen",
    path: ["endUtc"],
  });
export type Session = z.infer<typeof Session>;

/** Checklisten-Vorlage (eigene Bibliothek der App). */
export const ChecklistTemplate = z.strictObject({
  schemaVersion: z.literal(CHECKLIST_TEMPLATE_SCHEMA_VERSION),
  id: Uuid,
  label: Label,
  items: z
    .array(z.strictObject({ text: z.string().trim().min(1).max(500), group: Text200.optional() }))
    .min(1)
    .max(500),
});
export type ChecklistTemplate = z.infer<typeof ChecklistTemplate>;

/**
 * Ordnerpfad eines Projekts, z. B. `Landschaft/Berner Oberland`: 1–10 Stufen, je 1–64 Zeichen, getrennt durch `/`,
 * ohne Leerstufen und ohne Leerzeichen am Rand einer Stufe.
 */
export const FolderPath = z
  .string()
  .max(700)
  .refine((f) => {
    const parts = f.split("/");
    return parts.length >= 1 && parts.length <= 10 && parts.every((p) => p.length >= 1 && p.length <= 64 && p.trim() === p);
  }, "Ordnerpfad: 1–10 Stufen zu 1–64 Zeichen, getrennt durch /");
