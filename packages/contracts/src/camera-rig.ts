/** Kamera-Objektiv-Kombination – Vertrag `CameraRig` v1. */
import { z } from "zod";
import { Label, Uuid } from "./common.ts";
import { AspectRatio, distortionInvertible, FocusBreathing } from "./equipment.ts";

export const CAMERA_RIG_SCHEMA_VERSION = 1 as const;

/**
 * Verzeichnung der Kombination (VIS-002, seit P3 Etappe 9): Kopie der Werte aus dem Objektivprofil für die
 * eingestellte Brennweite (Brown-Conrady radial, r = 1 in der Ecke des Sensors dieses Rigs).
 */
export const RigDistortion = z
  .strictObject({
    k1: z.number().min(-1).max(1),
    k2: z.number().min(-1).max(1),
    k3: z.number().min(-1).max(1),
    /** Brennweite des Objektivs [mm], für die die Werte gelten (ohne Konverter). */
    lensFocalLengthMm: z.number().gt(0).max(5000),
    /** Zwischen zwei Einträgen des Profils linear interpoliert. */
    interpolated: z.boolean(),
    /** Im Sucher und in allen Rechnungen angewendet («Profil ein/aus»). */
    enabled: z.boolean(),
  })
  .refine((d) => distortionInvertible(d.k1, d.k2, d.k3), { message: "Verzeichnung nicht umkehrbar" });
export type RigDistortion = z.infer<typeof RigDistortion>;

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
    /** Altfeld, nicht ausgewertet; die Werte stehen seit P3 Etappe 9 in `distortion`. */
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
    /** Verzeichnung (VIS-002, seit P3 Etappe 9, optional); fehlt = keine Angabe. */
    distortion: RigDistortion.optional(),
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
