/**
 * Formular der Rückwärtssuche (UC-01) ↔ Vertrag `SearchQuery`. Nur Umformung, keine Fachrechnung.
 */
import type { CameraRig, RefractionModel, SearchJob, SearchQuery } from "@photoplanner/contracts";
import type { MapPoint } from "./MapView.tsx";

/** Kompositionsziele: Versatz der Scheibenmitte in Durchmessern (rechts, oben). */
export const COMPOSITIONS = {
  ON_TOP: { label: "Scheibe sitzt auf dem Ziel", horizontal: 0, vertical: 0.5 },
  CENTER: { label: "Scheibenmitte auf dem Ziel", horizontal: 0, vertical: 0 },
  ABOVE: { label: "eine Scheibe über dem Ziel", horizontal: 0, vertical: 1.5 },
  CUSTOM: { label: "eigene Lage", horizontal: 0, vertical: 0.5 },
} as const;
export type CompositionId = keyof typeof COMPOSITIONS;

/** Bereiche der Sonnenhöhe [°] (Mittelpunkt, ohne Refraktion). */
export const SUN_RANGES = {
  ANY: { label: "beliebig", range: null },
  NIGHT: { label: "Nacht (< −18°)", range: [-90, -18] },
  ASTRONOMICAL: { label: "astronomische Dämmerung (−18° … −12°)", range: [-18, -12] },
  NAUTICAL: { label: "nautische Dämmerung (−12° … −6°)", range: [-12, -6] },
  BLUE: { label: "blaue Stunde (−6° … −4°)", range: [-6, -4] },
  CIVIL: { label: "bürgerliche Dämmerung (−6° … 0°)", range: [-6, 0] },
  GOLDEN: { label: "goldene Stunde (−4° … 6°)", range: [-4, 6] },
  DAY: { label: "Tag (> 6°)", range: [6, 90] },
  CUSTOM: { label: "eigener Bereich", range: null },
} as const satisfies Record<string, { label: string; range: readonly [number, number] | null }>;
export type SunRangeId = keyof typeof SUN_RANGES;

export interface SearchWeightsForm {
  composition: number;
  sight: number;
  astronomy: number;
  accessibility: number;
  weather: number;
}

export interface SearchForm {
  mode: "DATES" | "LOCATIONS";
  body: "moon" | "sun";
  targetId: string | null;
  /** Lokale Kalendertage `YYYY-MM-DD` (Anzeigezone); Ende einschliesslich. */
  startDate: string;
  endDate: string;
  composition: CompositionId;
  horizontal: number;
  vertical: number;
  tolerance: number;
  /** Mindestbeleuchtung [%] oder `null`. */
  minIlluminationPct: number | null;
  sunRange: SunRangeId;
  sunMin: number;
  sunMax: number;
  distanceMinKm: number | null;
  distanceMaxKm: number | null;
  clearInBand: boolean;
  fitInFrame: boolean;
  weights: SearchWeightsForm;
  /** Erreichbarkeit zu Fuss als Bedingung (Ausgangspunkt und längste Gehzeit). */
  accessOn: boolean;
  /** Ausgangspunkt: Standort-Kennung; `null` = aktiver Standort. */
  accessStartId: string | null;
  accessMaxMinutes: number;
  maxResults: number;
  cameraHeightM: number;
  area: MapPoint[];
  exclusions: MapPoint[][];
}

export const DEFAULT_WEIGHTS: SearchWeightsForm = { composition: 0.5, sight: 0.3, astronomy: 0.2, accessibility: 0, weather: 0 };

export function defaultForm(startDate: string): SearchForm {
  const [y, m, d] = startDate.split("-");
  return {
    mode: "DATES",
    body: "moon",
    targetId: null,
    startDate,
    endDate: `${Number(y) + 1}-${m}-${d}`,
    composition: "ON_TOP",
    horizontal: 0,
    vertical: 0.5,
    tolerance: 0.5,
    minIlluminationPct: null,
    sunRange: "ANY",
    sunMin: -6,
    sunMax: 0,
    distanceMinKm: null,
    distanceMaxKm: null,
    clearInBand: false,
    fitInFrame: false,
    weights: { ...DEFAULT_WEIGHTS },
    accessOn: false,
    accessStartId: null,
    accessMaxMinutes: 60,
    maxResults: 50,
    cameraHeightM: 1.6,
    area: [],
    exclusions: [],
  };
}

export interface QueryContext {
  target: MapPoint & { groundM: number | null };
  observer: (MapPoint & { cameraHeightM: number }) | null;
  /** Standorte des Projekts als mögliche Ausgangspunkte der Erreichbarkeit. */
  observers?: (MapPoint & { id: string })[];
  startUtc: string;
  endUtc: string;
  refraction: RefractionModel;
  rig: CameraRig;
}

const vertex = (p: MapPoint) => ({ latitudeDeg: p.latitudeDeg, longitudeDeg: p.longitudeDeg });

/** Baut die Suchanfrage; Fehler als verständlicher Text (vor dem Vertrag geprüft). */
export function buildQuery(f: SearchForm, c: QueryContext): SearchQuery | string {
  if (f.mode === "DATES" && !c.observer) return "Terminsuche braucht einen aktiven Standort.";
  if (f.mode === "LOCATIONS" && f.area.length < 3) return "Suchgebiet mit mindestens 3 Ecken auf der Karte zeichnen.";
  const sun = f.sunRange === "CUSTOM" ? ([f.sunMin, f.sunMax] as [number, number]) : SUN_RANGES[f.sunRange].range;
  const distance =
    f.distanceMinKm !== null || f.distanceMaxKm !== null
      ? ([(f.distanceMinKm ?? 0) * 1000, (f.distanceMaxKm ?? 200) * 1000] as [number, number])
      : null;
  const comp = f.composition === "CUSTOM" ? { horizontal: f.horizontal, vertical: f.vertical } : COMPOSITIONS[f.composition];
  const exclusions = f.exclusions.filter((z) => z.length >= 3);
  const start = f.accessOn ? ((f.accessStartId !== null ? c.observers?.find((o) => o.id === f.accessStartId) : undefined) ?? c.observer) : null;
  if (f.accessOn && !start) return "Erreichbarkeit braucht einen Ausgangspunkt: links einen Standort anlegen.";
  return {
    mode: f.mode,
    body: f.body,
    target: { latitudeDeg: c.target.latitudeDeg, longitudeDeg: c.target.longitudeDeg },
    ...(f.mode === "DATES" && c.observer
      ? { observer: { ...vertex(c.observer), heightAboveGroundM: c.observer.cameraHeightM } }
      : {}),
    ...(f.mode === "LOCATIONS"
      ? { searchArea: f.area.map(vertex), ...(exclusions.length ? { exclusionAreas: exclusions.map((z) => z.map(vertex)) } : {}), cameraHeightM: f.cameraHeightM }
      : {}),
    startUtc: c.startUtc,
    endUtc: c.endUtc,
    composition: { horizontalDiameters: comp.horizontal, verticalDiameters: comp.vertical, toleranceDiameters: f.tolerance },
    constraints: {
      ...(f.body === "moon" && f.minIlluminationPct !== null ? { minIllumination: f.minIlluminationPct / 100 } : {}),
      ...(sun ? { sunElevationDeg: [sun[0], sun[1]] as [number, number] } : {}),
      ...(distance ? { distanceM: distance } : {}),
      clearInBand: f.clearInBand,
      fitInFrame: f.fitInFrame,
    },
    weights: { ...f.weights },
    ...(start ? { access: { startLatitudeDeg: start.latitudeDeg, startLongitudeDeg: start.longitudeDeg, maxMinutes: f.accessMaxMinutes } } : {}),
    refraction: c.refraction,
    ...(f.fitInFrame ? { cameraRig: c.rig } : {}),
    maxResults: f.maxResults,
  };
}

/** Stellt das Formular aus einer gespeicherten Anfrage wieder her (Ziel über Koordinaten). */
export function formFromQuery(q: SearchQuery, targets: (MapPoint & { id: string })[], dates: { startDate: string; endDate: string }): SearchForm {
  const base = defaultForm(dates.startDate);
  const target = targets.find(
    (t) => Math.abs(t.latitudeDeg - q.target.latitudeDeg) < 1e-7 && Math.abs(t.longitudeDeg - q.target.longitudeDeg) < 1e-7,
  );
  const comp = (Object.keys(COMPOSITIONS) as CompositionId[]).find(
    (k) =>
      k !== "CUSTOM" &&
      COMPOSITIONS[k].horizontal === q.composition.horizontalDiameters &&
      COMPOSITIONS[k].vertical === q.composition.verticalDiameters,
  );
  const sun = q.constraints?.sunElevationDeg;
  const sunId = sun
    ? ((Object.keys(SUN_RANGES) as SunRangeId[]).find((k) => {
        const r = SUN_RANGES[k].range;
        return r !== null && r[0] === sun[0] && r[1] === sun[1];
      }) ?? "CUSTOM")
    : "ANY";
  const dist = q.constraints?.distanceM;
  return {
    ...base,
    ...dates,
    mode: q.mode,
    body: q.body,
    targetId: target?.id ?? null,
    composition: comp ?? "CUSTOM",
    horizontal: q.composition.horizontalDiameters,
    vertical: q.composition.verticalDiameters,
    tolerance: q.composition.toleranceDiameters,
    minIlluminationPct: q.constraints?.minIllumination !== undefined ? Math.round(q.constraints.minIllumination * 1000) / 10 : null,
    sunRange: sunId,
    sunMin: sun?.[0] ?? base.sunMin,
    sunMax: sun?.[1] ?? base.sunMax,
    distanceMinKm: dist ? dist[0] / 1000 : null,
    distanceMaxKm: dist ? dist[1] / 1000 : null,
    clearInBand: q.constraints?.clearInBand ?? false,
    fitInFrame: q.constraints?.fitInFrame ?? false,
    weights: { ...DEFAULT_WEIGHTS, ...q.weights },
    accessOn: q.access !== undefined,
    accessStartId: null,
    accessMaxMinutes: q.access?.maxMinutes ?? base.accessMaxMinutes,
    maxResults: q.maxResults ?? 50,
    cameraHeightM: q.cameraHeightM ?? 1.6,
    area: q.searchArea ?? [],
    exclusions: q.exclusionAreas ?? [],
  };
}

/** Suchauftrag für das Projekt; Felder des P0-Datenmodells werden aus der Anfrage gespiegelt. */
export function toSearchJob(q: SearchQuery, id: string, label: string, state: SearchJob["state"]): SearchJob {
  const constraints: SearchJob["constraints"] = [];
  if (q.constraints?.minIllumination !== undefined) constraints.push({ kind: "moon.illumination", parameters: { min: q.constraints.minIllumination } });
  if (q.constraints?.sunElevationDeg)
    constraints.push({ kind: "sun.elevation", parameters: { minDeg: q.constraints.sunElevationDeg[0], maxDeg: q.constraints.sunElevationDeg[1] } });
  if (q.constraints?.distanceM) constraints.push({ kind: "distance", parameters: { minM: q.constraints.distanceM[0], maxM: q.constraints.distanceM[1] } });
  return {
    schemaVersion: 1,
    id,
    label,
    state,
    searchArea: q.searchArea ?? null,
    utcRange: { startUtc: q.startUtc, endUtc: q.endUtc },
    constraints,
    weights: { ...(q.weights ?? DEFAULT_WEIGHTS) },
    query: q,
    checkpoint: null,
  };
}

/** Absicht der KI (SRCH-005), schon vom Kern geprüft; hier nur die Zuordnung ins Formular. */
export interface IntentLike {
  mode: SearchForm["mode"] | null;
  body: SearchForm["body"] | null;
  target: string | null;
  startDate: string | null;
  endDate: string | null;
  composition: Exclude<CompositionId, "CUSTOM"> | null;
  minIlluminationPct: number | null;
  sunRange: Exclude<SunRangeId, "CUSTOM"> | null;
  distanceMinKm: number | null;
  distanceMaxKm: number | null;
  clearInBand: boolean | null;
  fitInFrame: boolean | null;
  maxResults: number | null;
}

const MODE_TEXT = { DATES: "Termine am Standort", LOCATIONS: "Standorte im Gebiet" } as const;
const BODY_TEXT = { moon: "Mond", sun: "Sonne" } as const;
const ymd = (s: string) => s.split("-").reverse().join(".");

/**
 * Überträgt die Absicht in das Formular und nennt jede Änderung als Satz, damit die Interpretation zur Korrektur sichtbar ist.
 * Was die KI nicht gesagt hat, bleibt unverändert; ein Ziel ausserhalb der Liste wird nicht gesetzt.
 */
export function applyIntent(
  form: SearchForm,
  intent: IntentLike,
  targets: { id: string; label: string }[],
): { form: SearchForm; applied: string[]; notes: string[] } {
  const next: SearchForm = { ...form };
  const applied: string[] = [];
  const notes: string[] = [];
  if (intent.mode) {
    next.mode = intent.mode;
    applied.push(`Suche: ${MODE_TEXT[intent.mode]}`);
  }
  if (intent.body) {
    next.body = intent.body;
    if (intent.body === "sun") next.minIlluminationPct = null;
    applied.push(`Körper: ${BODY_TEXT[intent.body]}`);
  }
  if (intent.target) {
    const wanted = intent.target.toLowerCase();
    const hit = targets.find((t) => t.label.toLowerCase() === wanted) ?? targets.find((t) => t.label.toLowerCase().includes(wanted));
    if (hit) {
      next.targetId = hit.id;
      applied.push(`Ziel: ${hit.label}`);
    } else notes.push(`Ziel «${intent.target}» gibt es im Projekt nicht; bitte selbst wählen.`);
  }
  let start = intent.startDate ?? form.startDate;
  let end = intent.endDate ?? form.endDate;
  if (end < start) {
    notes.push(`Zeitraum ${ymd(start)} bis ${ymd(end)} ergibt keinen Sinn; die Daten wurden nicht übernommen.`);
    start = form.startDate;
    end = form.endDate;
  } else if (intent.startDate || intent.endDate) {
    next.startDate = start;
    next.endDate = end;
    applied.push(`Zeitraum: ${ymd(start)} bis ${ymd(end)}`);
  }
  if (intent.composition) {
    next.composition = intent.composition;
    next.horizontal = COMPOSITIONS[intent.composition].horizontal;
    next.vertical = COMPOSITIONS[intent.composition].vertical;
    applied.push(`Komposition: ${COMPOSITIONS[intent.composition].label}`);
  }
  if (intent.minIlluminationPct !== null) {
    if (next.body === "moon") {
      next.minIlluminationPct = intent.minIlluminationPct;
      applied.push(`Mondbeleuchtung mindestens ${intent.minIlluminationPct} %`);
    } else notes.push("Mindestbeleuchtung gilt nur für den Mond und wurde nicht übernommen.");
  }
  if (intent.sunRange) {
    next.sunRange = intent.sunRange;
    applied.push(`Sonnenstand: ${SUN_RANGES[intent.sunRange].label}`);
  }
  if (intent.distanceMinKm !== null || intent.distanceMaxKm !== null) {
    if (intent.distanceMinKm !== null) next.distanceMinKm = intent.distanceMinKm;
    if (intent.distanceMaxKm !== null) next.distanceMaxKm = intent.distanceMaxKm;
    if (next.distanceMinKm !== null && next.distanceMaxKm !== null && next.distanceMinKm > next.distanceMaxKm) {
      next.distanceMinKm = form.distanceMinKm;
      next.distanceMaxKm = form.distanceMaxKm;
      notes.push("Entfernung widerspricht der bisherigen Eingabe und wurde nicht übernommen.");
    } else applied.push(`Entfernung: ${next.distanceMinKm ?? 0} bis ${next.distanceMaxKm ?? "…"} km`);
  }
  if (intent.clearInBand !== null) {
    next.clearInBand = intent.clearInBand;
    applied.push(`Freie Sicht im Band: ${intent.clearInBand ? "ja" : "nein"}`);
  }
  if (intent.fitInFrame !== null) {
    next.fitInFrame = intent.fitInFrame;
    applied.push(`Scheibe muss ins Bild passen: ${intent.fitInFrame ? "ja" : "nein"}`);
  }
  if (intent.maxResults !== null) {
    next.maxResults = intent.maxResults;
    applied.push(`Höchstens ${intent.maxResults} Ergebnisse`);
  }
  return { form: next, applied, notes };
}
