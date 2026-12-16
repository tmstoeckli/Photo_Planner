/**
 * Fotorechner in der Oberfläche (CAL-001…005, P3 Etappe 1): Vorgabe-Einstellungen, Übernahme eines
 * Aufnahmeprofils, Ergebnistypen und Anzeigeformate. Gerechnet wird ausschliesslich im Kern (`pp-calc`).
 */
import { PhotoCalcSettings, type ShootingProfile } from "@photoplanner/contracts";
import type { FieldOfView } from "./api.ts";

export type { PhotoCalcSettings };

/** Vorgabe (gleich `PhotoCalcSettings::default()` im Kern). */
export function defaultPhotoCalc(): PhotoCalcSettings {
  return {
    schemaVersion: 1,
    shot: { iso: 100, shutterS: 1 / 125, apertureF: 8, fileFormat: "RAW" },
    dof: { cocDivisor: 1500, focus: "CAMERA", stackOverlap: 0.1 },
    exposure: { extraFilterStops: 0, hdrFrames: 3, hdrStepEv: 2 },
    astro: { npfTolerance: 1, declination: { mode: "POINTING" }, sequenceFrames: 1, sequenceGapS: 1 },
    panorama: { horizontalDeg: 120, verticalDeg: 40, overlap: 0.3 },
    timelapse: { intervalS: 5, clipS: 10, fps: 25 },
    storage: { cardGb: 128 },
  };
}

/**
 * Übernimmt die Werte eines Aufnahmeprofils als Kopie (wie Profile → Rig, ADR-0014).
 * `focusDistanceM`: neue Fokusdistanz der Kamera (`null` = Unendlich, `undefined` = unverändert).
 */
export function applyShootingProfile(
  s: PhotoCalcSettings,
  p: ShootingProfile,
): { settings: PhotoCalcSettings; focusDistanceM: number | null | undefined } {
  const shot: PhotoCalcSettings["shot"] = {
    iso: p.iso,
    shutterS: p.shutterS,
    apertureF: p.apertureF,
    fileFormat: p.fileFormat,
    ...(p.whiteBalanceK !== undefined ? { whiteBalanceK: p.whiteBalanceK } : {}),
  };
  const timelapse =
    p.intervalS !== undefined || p.frames !== undefined
      ? {
          ...s.timelapse,
          ...(p.intervalS !== undefined ? { intervalS: p.intervalS } : {}),
          ...(p.frames !== undefined ? { clipS: Math.max(1, p.frames / s.timelapse.fps) } : {}),
        }
      : s.timelapse;
  const astro =
    p.genre === "STAR_TRAILS" && p.frames !== undefined
      ? { ...s.astro, sequenceFrames: p.frames, sequenceGapS: Math.max(0, (p.intervalS ?? p.shutterS) - p.shutterS) }
      : s.astro;
  const settings = PhotoCalcSettings.parse({
    ...s,
    shot,
    timelapse,
    astro,
    dof: { ...s.dof, focus: p.focus === "HYPERFOCAL" ? "HYPERFOCAL" : "CAMERA" },
  });
  const focusDistanceM = p.focus === "INFINITY" ? null : p.focus === "DISTANCE" ? (p.focusDistanceM ?? null) : undefined;
  return { settings, focusDistanceM };
}

// ---------- Ergebnis (Spiegel von pp_calc::PhotoCalcReport) ----------

export type Section<T> = { status: "OK"; value: T } | { status: "UNAVAILABLE"; reason: string };

export interface ShutterValue {
  seconds: number;
  standard: string | null;
  bulb: boolean;
  tooShort: boolean;
}

export interface Optics {
  fieldOfView: FieldOfView;
  focalMm: number;
  focalEqMm: number;
  formatFactor: number;
  diagonalMm: number;
  apertureF: number;
  pixelPitchUm: number | null;
  pixelPitchSource: "PROFILE" | "SETTINGS" | "ASSUMED" | null;
  activePixels: [number, number] | null;
  megapixels: number | null;
}

export interface DepthOfField {
  cocMm: number;
  hyperfocalM: number;
  focusM: number | null;
  nearM: number;
  farM: number | null;
  depthM: number | null;
  inFrontM: number | null;
  behindM: number | null;
  magnification: number;
  airyDiskUm: number;
  notes: string[];
}

export interface FocusStack {
  positions: { focusM: number; nearM: number; farM: number | null }[];
  nearM: number;
  farM: number | null;
  overlap: number;
}

export interface Exposure {
  ev100: number;
  base: ShutterValue;
  filters: { label: string; stops: number; counted: boolean }[];
  filterStops: number;
  filterFactor: number;
  shutter: ShutterValue;
  equivalent: { iso: number; apertureF: number; shutter: ShutterValue } | null;
  hdr: { stepEv: number; frames: ShutterValue[]; coveredDynamicRangeEv: number | null; recommendedFrames: number | null };
  shutterRangeS: [number, number];
  shutterRangeFromProfile: boolean;
  notes: string[];
}

export interface Astro {
  declinationDeg: number;
  declinationSource: "POINTING" | "MANUAL" | "ASSUMED";
  pixelPitchUm: number | null;
  npfS: number | null;
  npfSimpleS: number | null;
  rule500S: number;
  tolerance: number;
  trailPxAtShutter: number | null;
  shutterS: number;
  exceedsNpf: boolean | null;
  tracker: { label: string; maxS: number | null; driftArcsecS: number | null } | null;
  fieldRotation: { degPerMin: number; perExposureDeg: number; cornerPx: number | null; sequenceDeg: number } | null;
  sequence: {
    frames: number;
    exposureS: number;
    totalS: number;
    integrationS: number;
    rotationDeg: number;
    trailArcDeg: number;
    endUtc: string | null;
  };
  notes: string[];
}

export interface Panorama {
  frameDeg: [number, number];
  columns: number;
  rows: number;
  frames: number;
  framesWithHdr: number;
  stepDeg: [number, number];
  actualOverlap: [number, number];
  fullCircle: boolean;
  resultPx: [number, number] | null;
  notes: string[];
}

export interface Timelapse {
  intervalS: number;
  exposureS: number;
  minGapS: number | null;
  frames: number;
  clipS: number;
  fps: number;
  shootingS: number;
  speedup: number;
  endUtc: string | null;
  notes: string[];
}

export interface Storage {
  fileMb: number;
  estimated: boolean;
  framesOnCard: number;
  cardGb: number;
  needs: { label: string; frames: number; gb: number; fits: boolean }[];
  notes: string[];
}

export interface LoadCheck {
  label: string;
  payloadKg: number;
  maxLoadKg: number;
  ok: boolean;
  missingWeights: string[];
}

export interface ComboReport {
  rigId: string;
  label: string;
  optics: Optics;
  dof: Section<DepthOfField>;
  stack: Section<FocusStack> | null;
  exposure: Section<Exposure>;
  astro: Section<Astro>;
  panorama: Section<Panorama>;
  timelapse: Section<Timelapse>;
  storage: Section<Storage>;
  load: LoadCheck[];
  notes: string[];
}

export interface PhotoCalcReport {
  combos: ComboReport[];
}

// ---------- Anzeige ----------

const de = (v: number, digits: number) => v.toLocaleString("de-CH", { maximumFractionDigits: digits, useGrouping: false });

/** Belichtungszeit: «1/125 s», «8,19 s», «8 min 44 s», «2 h 05 min». */
export function fmtShutter(s: number): string {
  if (s < 0.3) return `1/${de(Math.round(1 / s), 0)} s`;
  if (s < 60) return `${de(s, s < 10 ? 3 : 1)} s`;
  if (s < 3600) return `${Math.floor(s / 60)} min ${String(Math.round(s % 60)).padStart(2, "0")} s`;
  const m = Math.round(s / 60);
  return `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, "0")} min`;
}

/** Distanz: «∞», «35 cm», «2,34 m», «1,2 km». */
export function fmtDistance(m: number | null): string {
  if (m === null) return "∞";
  if (m < 1) return `${de(m * 100, 1)} cm`;
  if (m < 1000) return `${de(m, m < 10 ? 2 : 1)} m`;
  return `${de(m / 1000, 2)} km`;
}

export const fmtNum = de;

export function sectionValue<T>(s: Section<T> | null | undefined): T | null {
  return s && s.status === "OK" ? s.value : null;
}

/** Text der Zeitangabe mit Kamerazeit/Bulb-Hinweis. */
export function shutterText(v: ShutterValue): string {
  const base = fmtShutter(v.seconds);
  if (v.bulb) return `${base} (Bulb)`;
  if (v.tooShort) return `${base} (zu kurz für die Kamera)`;
  return v.standard && v.standard !== base.replace(" s", "") ? `${base} (Kamera: ${v.standard} s)` : base;
}

/** Belichtungszeit aus Text: «1/125», «8», «2,5», «30s», «4 min». `null` = unlesbar. */
export function parseShutter(text: string): number | null {
  const t = text.trim().replace(",", ".").replace(/\s*s$/, "");
  const frac = /^1\s*\/\s*(\d+(?:\.\d+)?)$/.exec(t);
  if (frac) {
    const d = Number(frac[1]);
    return d > 0 ? 1 / d : null;
  }
  const min = /^(\d+(?:\.\d+)?)\s*min$/.exec(t);
  if (min) return Number(min[1]) * 60;
  const v = Number(t);
  return t !== "" && Number.isFinite(v) && v > 0 ? v : null;
}
