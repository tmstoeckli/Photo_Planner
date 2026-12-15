/**
 * Suchauftrag – Vertrag `SearchJob` v1. Seit P2 Etappe 3 trägt `query` die vollständige, typisierte
 * Suchanfrage (`SearchQuery`); `searchArea`, `utcRange`, `constraints` und `weights` bleiben als
 * P0-Datenmodell erhalten (ältere Projekte) und werden beim Speichern aus `query` gespiegelt.
 */
import { z } from "zod";
import { Label, LatitudeDeg, LongitudeDeg, UtcRange, Uuid } from "./common.ts";
import { SearchQuery } from "./search-query.ts";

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
  /** Typisierte Suchanfrage (seit P2 Etappe 3, optional). */
  query: SearchQuery.optional(),
  checkpoint: z
    .strictObject({ completedFraction: z.number().min(0).max(1), opaqueState: z.string().max(1_000_000) })
    .nullable(),
});
export type SearchJob = z.infer<typeof SearchJob>;
