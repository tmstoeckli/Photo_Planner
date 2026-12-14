/** Beobachter-/Kamerastandort – Vertrag `Observer` v1 (gespiegelt in `pp_core::contracts::ObserverV1`). */
import { z } from "zod";
import { Label, LatitudeDeg, LongitudeDeg, Uuid, VerticalReference } from "./common.ts";

export const OBSERVER_SCHEMA_VERSION = 1 as const;

export const Observer = z.strictObject({
  schemaVersion: z.literal(OBSERVER_SCHEMA_VERSION),
  id: Uuid,
  label: Label,
  latitudeDeg: LatitudeDeg,
  longitudeDeg: LongitudeDeg,
  groundHeightM: z.number().min(-500).max(9000),
  verticalReference: VerticalReference,
  cameraHeightAboveGroundM: z.number().min(0).max(500),
});
export type Observer = z.infer<typeof Observer>;
