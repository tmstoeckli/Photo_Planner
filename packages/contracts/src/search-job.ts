/**
 * Suchauftrag – Vertrag `SearchJob` v1. In P0 nur das Datenmodell; der Solver folgt in P2.
 * Nebenbedingungen sind bewusst generisch (`kind` + Parameter), bis SRCH-002 sie festlegt.
 */
import { z } from "zod";
import { Label, LatitudeDeg, LongitudeDeg, UtcRange, Uuid } from "./common.ts";

export const SEARCH_JOB_SCHEMA_VERSION = 1 as const;

const Vertex = z.strictObject({ latitudeDeg: LatitudeDeg, longitudeDeg: LongitudeDeg });

export const SearchJob = z.strictObject({
  schemaVersion: z.literal(SEARCH_JOB_SCHEMA_VERSION),
  id: Uuid,
  label: Label,
  state: z.enum(["DRAFT", "QUEUED", "RUNNING", "PAUSED", "COMPLETED", "CANCELLED", "FAILED"]),
  /** Suchgebiet als geschlossenes Polygon (erster ≠ letzter Punkt; Schluss implizit), mind. 3 Ecken. */
  searchArea: z.array(Vertex).min(3).nullable(),
  utcRange: UtcRange,
  constraints: z.array(
    z.strictObject({
      kind: z.string().regex(/^[a-z][a-zA-Z0-9.]*$/),
      parameters: z.record(z.string(), z.union([z.number(), z.string(), z.boolean()])),
    }),
  ),
  /** Gewichtungen 0…1 je Kriterium (SRCH-003). */
  weights: z.record(z.string(), z.number().min(0).max(1)),
  checkpoint: z
    .strictObject({ completedFraction: z.number().min(0).max(1), opaqueState: z.string().max(1_000_000) })
    .nullable(),
});
export type SearchJob = z.infer<typeof SearchJob>;
