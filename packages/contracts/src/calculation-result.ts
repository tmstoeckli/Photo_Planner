/** Ergebnis-Hülle mit Provenienz – Vertrag `CalculationResult` v1 (gespiegelt in `pp_core::provenance`). */
import { z } from "zod";
import { UtcTimestamp } from "./common.ts";

export const CALCULATION_RESULT_SCHEMA_VERSION = 1 as const;

export const WarningCode = z.enum([
  "HEIGHT_NOT_TRANSFORMED",
  "UNKNOWN_HEIGHT_REFERENCE",
  "LEAP_SECOND_TABLE_EXPIRED",
  "APPROXIMATE_MODEL",
  "OUTSIDE_PRIMARY_DOMAIN",
  "UT1_ASSUMED",
  "POLAR_MOTION_IGNORED",
  "NO_REFRACTION",
  "INCOMPLETE_DATA",
]);

export const Uncertainty = z
  .strictObject({
    status: z.enum(["bounded", "estimated", "unknown"]),
    magnitude: z.number().min(0).optional(),
    unit: z.string().min(1).optional(),
    note: z.string().min(1),
  })
  .refine(
    (u) =>
      u.status === "unknown"
        ? u.magnitude === undefined && u.unit === undefined
        : u.magnitude !== undefined && u.unit !== undefined,
    { message: "bounded/estimated verlangen magnitude und unit; unknown erlaubt keine" },
  );

/** Erzeugt das Schema für ein Ergebnis mit konkretem Werttyp. */
export function calculationResult<T extends z.ZodType>(value: T) {
  return z.strictObject({
    schemaVersion: z.literal(CALCULATION_RESULT_SCHEMA_VERSION),
    value,
    units: z.record(z.string().min(1), z.string().min(1)),
    method: z.strictObject({
      id: z.string().min(1),
      description: z.string().min(1),
      implementationVersion: z.string().min(1),
    }),
    sources: z.array(z.strictObject({ id: z.string().min(1), version: z.string().min(1) })),
    uncertainty: Uncertainty,
    warnings: z.array(z.strictObject({ code: WarningCode, message: z.string().min(1) })),
    calculatedAt: UtcTimestamp.optional(),
  });
}

/** Ergebnis mit beliebigem (aber vorhandenem) JSON-Wert. */
export const CalculationResult = calculationResult(
  z.union([z.number(), z.string(), z.boolean(), z.array(z.unknown()), z.record(z.string(), z.unknown())]),
);
export type CalculationResult = z.infer<typeof CalculationResult>;
