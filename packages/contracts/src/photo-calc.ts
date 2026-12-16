/**
 * Einstellungen der Fotorechner (CAL-001…005, seit P3 Etappe 1) – Vertrag `PhotoCalcSettings` v1.
 *
 * Die Rechner lesen Kamera und Objektiv aus dem `CameraRig` (inkl. Zubehör und Aufnahmeprofil),
 * Standort und Ausrichtung aus der aktiven Variante und rechnen im Kern (`pp-calc`). Hier stehen nur
 * die Eingaben, die zu keinem Rig gehören. Formeln und Grenzfälle: ADR-0018.
 */
import { z } from "zod";
import { FileFormat } from "./equipment.ts";

export const PHOTO_CALC_SCHEMA_VERSION = 1 as const;

export const PhotoCalcSettings = z.strictObject({
  schemaVersion: z.literal(PHOTO_CALC_SCHEMA_VERSION),
  /** Grundbelichtung ohne Filter (aus dem Aufnahmeprofil übernommen, frei einstellbar). */
  shot: z.strictObject({
    iso: z.number().min(25).max(409_600),
    shutterS: z.number().min(1 / 64000).max(86_400),
    apertureF: z.number().min(0.5).max(64),
    /** Weissabgleich [K]; fehlt = automatisch (nur Information, keine Rechnung). */
    whiteBalanceK: z.int().min(2000).max(12_000).optional(),
    fileFormat: FileFormat,
  }),
  /** Schärfentiefe und Fokus (CAL-001). */
  dof: z
    .strictObject({
      /** Zerstreuungskreis = Diagonale des Aufnahmefensters ÷ `cocDivisor` (Vorgabe 1500). */
      cocDivisor: z.number().min(500).max(5000),
      /** Fester Zerstreuungskreis [mm]; ersetzt die Formel. */
      cocMm: z.number().min(0.001).max(0.2).optional(),
      /** `CAMERA` = Fokusdistanz des Rigs (leer = Unendlich), `HYPERFOCAL` = auf die Hyperfokaldistanz. */
      focus: z.enum(["CAMERA", "HYPERFOCAL"]),
      /** Fokus-Stacking: nächster Punkt [m]; fehlt = kein Stacking. */
      stackNearM: z.number().min(0.01).max(100_000).optional(),
      /** Fokus-Stacking: fernster Punkt [m]; fehlt = Unendlich. */
      stackFarM: z.number().min(0.01).max(1_000_000).optional(),
      /** Überlappung benachbarter Schärfebereiche (Anteil der Tiefe, 0–0,5). */
      stackOverlap: z.number().min(0).max(0.5),
    })
    .refine((d) => d.stackFarM === undefined || (d.stackNearM !== undefined && d.stackNearM < d.stackFarM), {
      message: "stackFarM nur mit stackNearM und grösser als dieser",
      path: ["stackFarM"],
    }),
  /** Belichtung, ND und HDR (CAL-002). */
  exposure: z.strictObject({
    /** Zusätzliche Filterstufen ohne Profil (Schnellrechnung), werden zu den Filtern im Rig addiert. */
    extraFilterStops: z.number().min(0).max(30),
    /** Gleichwertige Belichtung mit anderer ISO und/oder Blende (optional). */
    equivalentIso: z.number().min(25).max(409_600).optional(),
    equivalentApertureF: z.number().min(0.5).max(64).optional(),
    /** HDR-Reihe: Anzahl Aufnahmen und Abstand [EV]. */
    hdrFrames: z.int().min(1).max(15),
    hdrStepEv: z.number().min(0.3).max(4),
    /** Dynamikumfang der Szene [EV] (optional). */
    sceneDynamicRangeEv: z.number().min(1).max(30).optional(),
  }),
  /** Astrobelichtung (CAL-003). */
  astro: z.strictObject({
    /** NPF-Toleranzfaktor k: 1 = punktförmige Sterne; grösser lässt kurze Spuren zu. */
    npfTolerance: z.number().min(0.5).max(5),
    /** Deklination des Bildfelds: aus der Sucherausrichtung oder fest. */
    declination: z.discriminatedUnion("mode", [
      z.strictObject({ mode: z.literal("POINTING") }),
      z.strictObject({ mode: z.literal("MANUAL"), deg: z.number().min(-90).max(90) }),
    ]),
    /** Pixelabstand [µm], falls das Kameraprofil keine Pixelzahl hat. */
    pixelPitchUm: z.number().min(0.5).max(30).optional(),
    /** Sequenz (Stacking, Sternspuren): Anzahl Aufnahmen und Pause dazwischen [s]. */
    sequenceFrames: z.int().min(1).max(100_000),
    sequenceGapS: z.number().min(0).max(3600),
  }),
  /** Panorama (CAL-004): Gesamtbildwinkel und Überlappung. */
  panorama: z.strictObject({
    horizontalDeg: z.number().min(1).max(360),
    verticalDeg: z.number().min(1).max(180),
    overlap: z.number().min(0.05).max(0.8),
  }),
  /** Zeitraffer (CAL-004). */
  timelapse: z.strictObject({
    intervalS: z.number().min(0.1).max(86_400),
    /** Gewünschte Videodauer [s] und Bildrate [1/s]. */
    clipS: z.number().min(1).max(36_000),
    fps: z.number().min(1).max(120),
  }),
  /** Speicherkarte (CAL-004) [GB, 10⁹ Byte]. */
  storage: z.strictObject({ cardGb: z.number().min(0.1).max(100_000) }),
});
export type PhotoCalcSettings = z.infer<typeof PhotoCalcSettings>;
