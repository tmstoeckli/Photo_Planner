/** Motiv-/Zielpunkt – Vertrag `Target` v1. In P0 nur Punktgeometrie (Flächen/Silhouetten ab P2). */
import { z } from "zod";
import { Height, Label, Uuid, WgsPoint } from "./common.ts";

export const TARGET_SCHEMA_VERSION = 1 as const;

export const Target = z.strictObject({
  schemaVersion: z.literal(TARGET_SCHEMA_VERSION),
  id: Uuid,
  label: Label,
  geometry: WgsPoint,
  /** Höhe des Zielpunkts; `null`, solange unbekannt (z. B. noch kein DEM geladen). */
  elevation: Height.nullable(),
  provenance: z.strictObject({
    /** Herkunft der Zielkoordinate, z. B. `manuell`, `swisstopo-names`. */
    source: z.string().min(1).max(200),
    note: z.string().max(2000).optional(),
  }),
});
export type Target = z.infer<typeof Target>;
