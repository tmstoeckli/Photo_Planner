/** Kamera-Objektiv-Kombination – Vertrag `CameraRig` v1. */
import { z } from "zod";
import { Label, Uuid } from "./common.ts";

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
  })
  .refine((r) => (r.cropMode === "CUSTOM") === (r.customCropFactor !== undefined), {
    message: "customCropFactor ist genau dann anzugeben, wenn cropMode = CUSTOM",
    path: ["customCropFactor"],
  });
export type CameraRig = z.infer<typeof CameraRig>;
