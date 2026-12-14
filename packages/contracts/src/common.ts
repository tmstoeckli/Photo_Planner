/**
 * Gemeinsame Bausteine der Datenverträge.
 *
 * Konventionen (ADR-0005):
 * - Winkel an Schnittstellen in Grad (Suffix `Deg`), Längen in Meter (Suffix `M`)
 *   bzw. Millimeter (Suffix `Mm`); der Rechenkern arbeitet intern in Radiant.
 * - Zeitpunkte als ISO-8601-UTC mit `Z`; lokale Darstellung nur über IANA-Zeitzonen-ID.
 * - IDs sind UUIDs. Alle Objekte sind strikt (unbekannte Felder werden abgewiesen).
 */
import { z } from "zod";

export const Uuid = z.uuid();

/** UTC-Zeitpunkt, z. B. `2026-10-25T01:30:00Z`. Offsets ausser `Z` sind unzulässig. */
export const UtcTimestamp = z.iso.datetime({ offset: false, local: false });

/** IANA-Zeitzonen-ID; die Gültigkeit prüft `Intl` der Laufzeitumgebung. */
export const TimeZoneId = z.string().refine(
  (tz) => {
    try {
      new Intl.DateTimeFormat("de-CH", { timeZone: tz });
      return true;
    } catch {
      return false;
    }
  },
  { message: "Unbekannte IANA-Zeitzone" },
);

export const LatitudeDeg = z.number().min(-90).max(90);
export const LongitudeDeg = z.number().min(-180).max(180);
export const Label = z.string().trim().min(1).max(200);

/** Höhenbezug – identisch zu `pp_core::coords::VerticalReference`. */
export const VerticalReference = z.enum([
  "ELLIPSOID_WGS84",
  "ELLIPSOID_BESSEL_1841",
  "LHN95",
  "LN02",
  "EGM2008",
  "UNKNOWN",
]);

/** Höhe mit Bezug; zulässig −500 m … 9000 m (wie im Rust-Kern). */
export const Height = z.strictObject({
  meters: z.number().min(-500).max(9000),
  reference: VerticalReference,
});

export const WgsPoint = z.strictObject({
  type: z.literal("Point"),
  latitudeDeg: LatitudeDeg,
  longitudeDeg: LongitudeDeg,
});

/** Zeitfenster mit Startzeit vor Endzeit. */
export const UtcRange = z
  .strictObject({ startUtc: UtcTimestamp, endUtc: UtcTimestamp })
  .refine((r) => Date.parse(r.startUtc) < Date.parse(r.endUtc), {
    message: "startUtc muss vor endUtc liegen",
    path: ["endUtc"],
  });
