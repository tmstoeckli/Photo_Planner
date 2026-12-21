/** Planungsvariante – Vertrag `Scenario` v1. */
import { z } from "zod";
import { Label, TimeZoneId, UtcTimestamp, Uuid } from "./common.ts";

export const SCENARIO_SCHEMA_VERSION = 1 as const;

/**
 * Refraktionsmodell (TER-005, seit P2 Etappe 1). Spiegelt `pp_core::atmosphere::RefractionModel`:
 * geometrisch (ohne Refraktion), Standardatmosphäre (k = 0,13; 1010 hPa; 10 °C) oder eigene Werte.
 */
export const RefractionModel = z.discriminatedUnion("kind", [
  z.strictObject({ kind: z.literal("GEOMETRIC") }),
  z.strictObject({ kind: z.literal("STANDARD") }),
  z.strictObject({
    kind: z.literal("MANUAL"),
    /** Luftdruck am Standort [hPa]. */
    pressureHpa: z.number().min(500).max(1100),
    /** Lufttemperatur am Standort [°C]. */
    temperatureC: z.number().min(-50).max(50),
    /** Terrestrischer Refraktionskoeffizient k. */
    terrainK: z.number().min(-0.5).max(1),
  }),
]);
export type RefractionModel = z.infer<typeof RefractionModel>;

export const Scenario = z.strictObject({
  schemaVersion: z.literal(SCENARIO_SCHEMA_VERSION),
  id: Uuid,
  label: Label,
  observerId: Uuid,
  targetIds: z.array(Uuid),
  cameraRigId: Uuid.nullable(),
  timeWindow: z
    .strictObject({
      startUtc: UtcTimestamp,
      endUtc: UtcTimestamp,
      /** Zeitzone für die lokale Anzeige; Berechnungen erfolgen in UTC. */
      displayTimeZone: TimeZoneId,
    })
    .refine((w) => Date.parse(w.startUtc) <= Date.parse(w.endUtc), {
      message: "startUtc darf nicht nach endUtc liegen",
      path: ["endUtc"],
    }),
  composition: z
    .strictObject({
      /** Gewünschte Lage des Hauptmotivs im Bild, normiert 0…1 (0,0 = oben links). */
      targetImagePosition: z.strictObject({ x: z.number().min(0).max(1), y: z.number().min(0).max(1) }).optional(),
      notes: z.string().max(5000).optional(),
    })
    .optional(),
  /**
   * Zustand des Suchers (FR-001, seit P1 Etappe 3, optional): worauf die Kamera ausgerichtet ist und
   * um wie viel der Benutzer davon weggeschwenkt hat. `targetId: null` = Ausrichtung auf den Mond.
   */
  viewfinder: z
    .strictObject({
      targetId: Uuid.nullable(),
      azimuthOffsetDeg: z.number().min(-180).max(180),
      elevationOffsetDeg: z.number().min(-90).max(90),
    })
    .optional(),
  /**
   * Gewähltes Himmelsobjekt (AST-006, optional): Stern, Sternbild oder Deep-Sky-Objekt. `id` ist die Kennung des
   * Rechenkerns (`HIP …`, `IAU …`, `CON …`, `DSO …`, `PLG …`); der Name dient der Anzeige.
   */
  skyObject: z
    .strictObject({
      kind: z.enum(["STAR", "CONSTELLATION", "DEEP_SKY"]),
      id: z.string().min(1).max(500),
      label: z.string().min(1).max(300),
    })
    .optional(),
  /** Refraktionsmodell (TER-005, seit P2 Etappe 1, optional; fehlt es, gilt die Standardatmosphäre). */
  refraction: RefractionModel.optional(),
  /**
   * Eigene Sonnenhöhen [°] (AST-002, seit P2 Etappe 1, optional): Mittelpunkt der Sonne, geometrisch
   * (ohne Refraktion), aufsteigend, ohne Doppelte, höchstens 16.
   */
  sunElevationsDeg: z
    .array(z.number().min(-90).max(90))
    .max(16)
    .refine((v) => v.every((x, i) => i === 0 || (v[i - 1] as number) < x), { message: "aufsteigend und ohne Doppelte" })
    .optional(),
  /** Datenquelle → Version, mit der die Variante berechnet wurde (Reproduzierbarkeit, NFR-02). */
  sourceVersions: z.record(z.string().min(1), z.string().min(1)),
});
export type Scenario = z.infer<typeof Scenario>;
