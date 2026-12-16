/** Kamera-Objektiv-Kombination – Vertrag `CameraRig` v1. */
import { z } from "zod";
import { Label, Uuid } from "./common.ts";
import { AspectRatio, FocusBreathing } from "./equipment.ts";

export const CAMERA_RIG_SCHEMA_VERSION = 1 as const;

export const CameraRig = z
  .strictObject({
    schemaVersion: z.literal(CAMERA_RIG_SCHEMA_VERSION),
    id: Uuid,
    label: Label,
    sensorWidthMm: z.number().gt(0).max(100),
    sensorHeightMm: z.number().gt(0).max(100),
    focalLengthMm: z.number().gt(0).max(5000),
    /** Aktives Aufnahmefenster relativ zum Sensor. */
    cropMode: z.enum(["FULL_SENSOR", "APS_C", "CUSTOM"]),
    /** Nur bei `CUSTOM`: Crop-Faktor ≥ 1. */
    customCropFactor: z.number().min(1).max(10).optional(),
    orientation: z.enum(["LANDSCAPE", "PORTRAIT"]),
    rollDeg: z.number().min(-180).max(180),
    distortionProfileId: Uuid.nullable(),
    /** Kameraprofil, aus dem Sensor und Crop stammen (CAM-001, seit P2 Etappe 2, optional). */
    cameraBodyId: Uuid.optional(),
    /** Objektivprofil (optional). */
    lensId: Uuid.optional(),
    /** Telekonverter (optional, nur mit `lensId`); `focalLengthMm` enthält den Faktor bereits. */
    teleconverterId: Uuid.optional(),
    /** Bildformat; fehlt = Sensorformat. */
    aspectRatio: AspectRatio.optional(),
    /** Fokusdistanz [m]; fehlt = Unendlich. */
    focusDistanceM: z.number().gt(0).max(1_000_000).optional(),
    /** Fokus-Breathing (Kopie aus dem Objektivprofil); fehlt = unbekannt. */
    focusBreathing: FocusBreathing.optional(),
    /**
     * Zubehör (CAM-002, seit P3 Etappe 1, optional): Filter, Filterhalter, Stativ/Kopf, Startracker, Adapter.
     * Ein Adapter-Faktor ist wie der Konverter bereits in `focalLengthMm` enthalten.
     */
    accessoryIds: z.array(Uuid).max(20).optional(),
    /** Gewähltes Aufnahmeprofil (CAM-002, optional). */
    shootingProfileId: Uuid.optional(),
  })
  .refine((r) => (r.cropMode === "CUSTOM") === (r.customCropFactor !== undefined), {
    message: "customCropFactor ist genau dann anzugeben, wenn cropMode = CUSTOM",
    path: ["customCropFactor"],
  })
  .refine((r) => r.focusDistanceM === undefined || r.focusDistanceM * 1000 > 1.05 * r.focalLengthMm, {
    message: "focusDistanceM muss grösser als die Brennweite sein",
    path: ["focusDistanceM"],
  })
  .refine((r) => r.teleconverterId === undefined || r.lensId !== undefined, {
    message: "teleconverterId nur zusammen mit lensId",
    path: ["teleconverterId"],
  })
  .refine((r) => r.accessoryIds === undefined || new Set(r.accessoryIds.map((id) => id.toLowerCase())).size === r.accessoryIds.length, {
    message: "accessoryIds ohne Wiederholungen",
    path: ["accessoryIds"],
  });
export type CameraRig = z.infer<typeof CameraRig>;
