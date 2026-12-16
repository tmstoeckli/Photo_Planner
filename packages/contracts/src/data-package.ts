/** Offline-Datenpaket – Vertrag `DataPackage` v1 (Manifest, OFF-002). */
import { z } from "zod";
import { Label, LatitudeDeg, LongitudeDeg, UtcTimestamp, VerticalReference } from "./common.ts";

export const DATA_PACKAGE_SCHEMA_VERSION = 1 as const;

export const DataPackage = z
  .strictObject({
    schemaVersion: z.literal(DATA_PACKAGE_SCHEMA_VERSION),
    /** Stabile Paket-ID, z. B. `ch.swisstopo.dem.bern-oberland.v2026-1`. */
    id: z.string().regex(/^[a-z0-9][a-z0-9.-]{2,127}$/),
    label: Label,
    region: z.strictObject({
      name: z.string().min(1),
      bbox: z.strictObject({
        minLatitudeDeg: LatitudeDeg,
        minLongitudeDeg: LongitudeDeg,
        maxLatitudeDeg: LatitudeDeg,
        maxLongitudeDeg: LongitudeDeg,
      }),
    }),
    /** Koordinatenreferenzsystem, z. B. `EPSG:2056` (LV95) oder `EPSG:4326`; `ICRS` für Himmelsdaten (seit P3 Etappe 2). */
    crs: z.string().regex(/^(EPSG:\d{4,6}|ICRS)$/),
    verticalReference: VerticalReference,
    resolutionM: z.number().gt(0).nullable(),
    layers: z.array(z.string().min(1)).min(1),
    /** ID im Daten- und Lizenzregister (`docs/register/data-sources.json`). */
    licenceRegisterId: z.string().min(1),
    checksum: z.strictObject({ algorithm: z.literal("SHA-256"), value: z.string().regex(/^[0-9a-f]{64}$/) }),
    sizeBytes: z.number().int().nonnegative(),
    dataDate: UtcTimestamp,
    expiresAt: UtcTimestamp.nullable(),
    /** Dateien des Pakets (seit P2 Etappe 4); `checksum` ist dann SHA-256 über `"<sha256>  <pfad>\n"`, nach Pfad sortiert. */
    files: z
      .array(
        z.strictObject({
          path: z
            .string()
            .min(1)
            .regex(/^(?!\/)(?!.*\.\.)[^\\:]+$/, "relativer Pfad mit /, ohne .."),
          sizeBytes: z.number().int().nonnegative(),
          sha256: z.string().regex(/^[0-9a-f]{64}$/),
        }),
      )
      .optional(),
    /** Herkunft (Download-URL), seit P2 Etappe 4. */
    sourceUrl: z.string().url().startsWith("https://").optional(),
    /** Höchste Zoomstufe (Kartenpakete), seit P2 Etappe 4. */
    maxZoom: z.number().int().min(0).max(18).optional(),
  })
  .refine((p) => !p.files || p.files.reduce((s, f) => s + f.sizeBytes, 0) === p.sizeBytes, {
    message: "sizeBytes muss der Summe der Dateigrössen entsprechen",
    path: ["sizeBytes"],
  })
  .refine((p) => !p.files || new Set(p.files.map((f) => f.path)).size === p.files.length, {
    message: "Dateipfade müssen eindeutig sein",
    path: ["files"],
  })
  .refine((p) => p.region.bbox.minLatitudeDeg < p.region.bbox.maxLatitudeDeg, {
    message: "minLatitudeDeg muss kleiner als maxLatitudeDeg sein",
    path: ["region", "bbox"],
  });
export type DataPackage = z.infer<typeof DataPackage>;
