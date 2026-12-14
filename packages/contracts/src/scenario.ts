/** Planungsvariante – Vertrag `Scenario` v1. */
import { z } from "zod";
import { Label, TimeZoneId, UtcTimestamp, Uuid } from "./common.ts";

export const SCENARIO_SCHEMA_VERSION = 1 as const;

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
  /** Datenquelle → Version, mit der die Variante berechnet wurde (Reproduzierbarkeit, NFR-02). */
  sourceVersions: z.record(z.string().min(1), z.string().min(1)),
});
export type Scenario = z.infer<typeof Scenario>;
