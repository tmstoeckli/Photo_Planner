/**
 * Suchanfrage der Rückwärtssuche (SRCH-001/002/003, seit P2 Etappe 3) – Vertrag `SearchQuery` v1.
 * Spiegelt `pp_search::SearchRequest` (Rust prüft dieselben Fixtures).
 *
 * Kompositionsziel in Scheibendurchmessern D des Körpers, relativ zum Ziel:
 * `horizontalDiameters` > 0 = rechts, `verticalDiameters` > 0 = oben; 0,5 oben = Scheibe sitzt auf dem Ziel.
 */
import { z } from "zod";
import { LatitudeDeg, LongitudeDeg, UtcTimestamp } from "./common.ts";
import { CameraRig } from "./camera-rig.ts";
import { RefractionModel } from "./scenario.ts";

const Vertex = z.strictObject({ latitudeDeg: LatitudeDeg, longitudeDeg: LongitudeDeg });
/** Polygon mit 3 bis 500 Ecken (Schluss implizit). */
const Polygon = z.array(Vertex).min(3).max(500);
const MinMax = (min: number, max: number) =>
  z
    .tuple([z.number().min(min).max(max), z.number().min(min).max(max)])
    .refine(([a, b]) => a <= b, { message: "Minimum grösser als Maximum" });

export const SearchConstraints = z.strictObject({
  /** Mindestbeleuchtung des Mondes 0…1 (nur Mond). */
  minIllumination: z.number().min(0).max(1).optional(),
  /** Bereich der Sonnenhöhe [°] (z. B. [−6, 0] bürgerliche Dämmerung). */
  sunElevationDeg: MinMax(-90, 90).optional(),
  /** Distanz Standort → Ziel [m]. */
  distanceM: MinMax(0, 200_000).optional(),
  /** Sichtlinie muss im ganzen Refraktionsband frei sein. */
  clearInBand: z.boolean().optional(),
  /** Scheibe und Ziel müssen ins Bildfeld von `cameraRig` passen. */
  fitInFrame: z.boolean().optional(),
});

/** Gewichte 0…1; Erreichbarkeit wirkt nur mit `access`, Wetter hat noch keine Daten und wirkt nicht. */
export const SearchWeights = z.strictObject({
  composition: z.number().min(0).max(1),
  sight: z.number().min(0).max(1),
  astronomy: z.number().min(0).max(1),
  accessibility: z.number().min(0).max(1),
  weather: z.number().min(0).max(1),
});

/** Erreichbarkeit zu Fuss: Gehzeit vom Ausgangspunkt über das Wegnetz der Grundkarte (SRCH-002). */
export const SearchAccess = z.strictObject({
  startLatitudeDeg: LatitudeDeg,
  startLongitudeDeg: LongitudeDeg,
  /** Längste zulässige Gehzeit [min]. */
  maxMinutes: z.number().min(5).max(600),
});

export const SearchQuery = z
  .strictObject({
    /** `DATES`: Termine an festem Standort; `LOCATIONS`: Standorte im Suchgebiet. */
    mode: z.enum(["DATES", "LOCATIONS"]),
    body: z.enum(["moon", "sun"]),
    target: z.strictObject({
      latitudeDeg: LatitudeDeg,
      longitudeDeg: LongitudeDeg,
      /** Zielhöhe [m]; fehlt = aus dem Höhenmodell. */
      heightM: z.number().min(-500).max(9000).optional(),
    }),
    observer: z
      .strictObject({
        latitudeDeg: LatitudeDeg,
        longitudeDeg: LongitudeDeg,
        heightAboveGroundM: z.number().min(0).max(500),
      })
      .optional(),
    searchArea: Polygon.optional(),
    exclusionAreas: z.array(Polygon).max(50).optional(),
    /** Kamerahöhe über Grund an gefundenen Standorten [m]. */
    cameraHeightM: z.number().min(0).max(500).optional(),
    startUtc: UtcTimestamp,
    endUtc: UtcTimestamp,
    composition: z.strictObject({
      horizontalDiameters: z.number().min(-5).max(5),
      verticalDiameters: z.number().min(-5).max(5),
      toleranceDiameters: z.number().min(0.05).max(10),
    }),
    constraints: SearchConstraints.optional(),
    weights: SearchWeights.optional(),
    access: SearchAccess.optional(),
    refraction: RefractionModel.optional(),
    cameraRig: CameraRig.optional(),
    maxResults: z.number().int().min(1).max(200).optional(),
  })
  .refine((q) => Date.parse(q.startUtc) < Date.parse(q.endUtc), {
    message: "startUtc muss vor endUtc liegen",
    path: ["endUtc"],
  })
  // Seit P4 Etappe 3 (SRCH-004): Suchaufträge im Hintergrund in Monatsabschnitten, bis 10 Jahre.
  .refine((q) => Date.parse(q.endUtc) - Date.parse(q.startUtc) <= 10 * 366 * 86_400_000, {
    message: "Zeitraum höchstens 10 Jahre",
    path: ["endUtc"],
  })
  .refine((q) => q.mode !== "DATES" || q.observer !== undefined, {
    message: "Terminsuche braucht observer",
    path: ["observer"],
  })
  .refine((q) => q.mode !== "LOCATIONS" || q.searchArea !== undefined, {
    message: "Standortsuche braucht searchArea",
    path: ["searchArea"],
  })
  .refine((q) => q.constraints?.minIllumination === undefined || q.body === "moon", {
    message: "minIllumination nur für den Mond",
    path: ["constraints", "minIllumination"],
  })
  .refine((q) => !q.constraints?.fitInFrame || q.cameraRig !== undefined, {
    message: "fitInFrame braucht cameraRig",
    path: ["constraints", "fitInFrame"],
  });
export type SearchQuery = z.infer<typeof SearchQuery>;
