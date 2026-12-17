/**
 * Komposition und Export (VIS-007, P3 Etappe 8): Hilfslinien, Bildpunkte für das Ziel, Vorlagen, Grösse und
 * Angaben des exportierten Bildes. Alles in normierten Bildkoordinaten wie im Kern: u = −1 (links) … 1 (rechts),
 * v = −1 (unten) … 1 (oben).
 */

export interface GuideOptions {
  thirds: boolean;
  golden: boolean;
  diagonals: boolean;
  center: boolean;
  /** Waage: mathematischer Horizont. */
  level: boolean;
}

export const DEFAULT_GUIDES: GuideOptions = { thirds: true, golden: false, diagonals: false, center: false, level: false };

export type GuideKind = "thirds" | "golden" | "diagonals" | "center";
export interface GuideLine {
  kind: GuideKind;
  a: [number, number];
  b: [number, number];
}

/** Goldener Schnitt: 1/φ² = 0,381966 der Breite bzw. Höhe von links/unten. */
export const GOLDEN = (3 - Math.sqrt(5)) / 2;
/** Lage der Linie des Goldenen Schnitts in normierten Koordinaten (±0,236068). */
export const GOLDEN_UV = 1 - 2 * GOLDEN;

export function guideLines(o: GuideOptions): GuideLine[] {
  const out: GuideLine[] = [];
  const grid = (kind: GuideKind, k: number) => {
    for (const s of [-k, k]) {
      out.push({ kind, a: [s, -1], b: [s, 1] });
      out.push({ kind, a: [-1, s], b: [1, s] });
    }
  };
  if (o.thirds) grid("thirds", 1 / 3);
  if (o.golden) grid("golden", GOLDEN_UV);
  if (o.diagonals) {
    out.push({ kind: "diagonals", a: [-1, -1], b: [1, 1] });
    out.push({ kind: "diagonals", a: [-1, 1], b: [1, -1] });
  }
  if (o.center) {
    out.push({ kind: "center", a: [-0.06, 0], b: [0.06, 0] });
    out.push({ kind: "center", a: [0, -0.06], b: [0, 0.06] });
  }
  return out;
}

export interface PointPreset {
  id: string;
  label: string;
  u: number;
  v: number;
}

const t = 1 / 3;
const g = GOLDEN_UV;
export const POINT_PRESETS: PointPreset[] = [
  { id: "center", label: "Mitte", u: 0, v: 0 },
  { id: "thirds-tl", label: "Drittel oben links", u: -t, v: t },
  { id: "thirds-tr", label: "Drittel oben rechts", u: t, v: t },
  { id: "thirds-bl", label: "Drittel unten links", u: -t, v: -t },
  { id: "thirds-br", label: "Drittel unten rechts", u: t, v: -t },
  { id: "golden-tl", label: "Goldener Schnitt oben links", u: -g, v: g },
  { id: "golden-tr", label: "Goldener Schnitt oben rechts", u: g, v: g },
  { id: "golden-bl", label: "Goldener Schnitt unten links", u: -g, v: -g },
  { id: "golden-br", label: "Goldener Schnitt unten rechts", u: g, v: -g },
];

export const presetById = (id: string | null) => POINT_PRESETS.find((p) => p.id === id) ?? null;

export interface CompositionTemplate {
  id: string;
  name: string;
  guides: GuideOptions;
  /** Bildpunkt für das Ziel (Id aus POINT_PRESETS) oder null = Ausrichtung bleibt. */
  point: string | null;
  /** Format oder null = unverändert. */
  orientation: "LANDSCAPE" | "PORTRAIT" | null;
  builtin?: boolean;
}

export const BUILTIN_TEMPLATES: CompositionTemplate[] = [
  { id: "b-thirds", name: "Drittelregel", guides: { ...DEFAULT_GUIDES }, point: null, orientation: null, builtin: true },
  {
    id: "b-moon-tl",
    name: "Ziel im oberen Drittel links, Querformat",
    guides: { ...DEFAULT_GUIDES, level: true },
    point: "thirds-tl",
    orientation: "LANDSCAPE",
    builtin: true,
  },
  {
    id: "b-golden",
    name: "Goldener Schnitt",
    guides: { ...DEFAULT_GUIDES, thirds: false, golden: true },
    point: null,
    orientation: null,
    builtin: true,
  },
  {
    id: "b-portrait",
    name: "Hochformat, Ziel oben rechts, Diagonalen",
    guides: { thirds: true, golden: false, diagonals: true, center: false, level: true },
    point: "thirds-tr",
    orientation: "PORTRAIT",
    builtin: true,
  },
  {
    id: "b-center",
    name: "Ziel in der Mitte",
    guides: { ...DEFAULT_GUIDES, thirds: false, center: true, level: true },
    point: "center",
    orientation: null,
    builtin: true,
  },
];

/** Eigene Vorlagen aus dem Speicher lesen; Ungültiges fällt weg. */
export function parseTemplates(json: string | null): CompositionTemplate[] {
  let raw: unknown;
  try {
    raw = JSON.parse(json ?? "[]");
  } catch {
    return [];
  }
  if (!Array.isArray(raw)) return [];
  const out: CompositionTemplate[] = [];
  for (const r of raw as Record<string, unknown>[]) {
    if (typeof r !== "object" || r === null) continue;
    const gd = r.guides as Record<string, unknown> | undefined;
    const name = typeof r.name === "string" ? r.name.trim().slice(0, 80) : "";
    if (typeof r.id !== "string" || !name || typeof gd !== "object" || gd === null) continue;
    const point = typeof r.point === "string" && presetById(r.point) ? r.point : null;
    const orientation = r.orientation === "LANDSCAPE" || r.orientation === "PORTRAIT" ? r.orientation : null;
    out.push({
      id: r.id,
      name,
      guides: {
        thirds: gd.thirds === true,
        golden: gd.golden === true,
        diagonals: gd.diagonals === true,
        center: gd.center === true,
        level: gd.level === true,
      },
      point,
      orientation,
    });
  }
  return out;
}

// ---------- Export ----------

export const EXPORT_MIN_WIDTH = 320;
export const EXPORT_MAX_WIDTH = 10_000;

/** Grösse des exportierten Bildes: gewählte Breite, Höhe im Seitenverhältnis des Aufnahmefensters. */
export function exportSize(width: number, frame: { widthMm: number; heightMm: number }): { width: number; height: number } {
  const w = Number.isFinite(width) ? Math.round(Math.min(EXPORT_MAX_WIDTH, Math.max(EXPORT_MIN_WIDTH, width))) : 3000;
  return { width: w, height: Math.round((w * frame.heightMm) / frame.widthMm) };
}

/** Bildpunkt → Koordinate in einer Zeichenfläche der Breite `width` (Sucher wie Export). */
export const imageX = (u: number, width: number) => ((u + 1) / 2) * width;
/** Bildpunkt → Koordinate in einer Zeichenfläche der Höhe `height` (oben = 0). */
export const imageY = (v: number, height: number) => ((1 - v) / 2) * height;

/** Lage eines Bildpunkts im exportierten Bild [px] (Pixelmitte = ganze Zahl + 0,5). */
export function exportPixel(u: number, v: number, size: { width: number; height: number }): { x: number; y: number } {
  return { x: imageX(u, size.width), y: imageY(v, size.height) };
}

/** Höhe der Infozeile [px]: 2,2 % der Bildhöhe, mindestens 14 px. */
export const infoBarHeight = (height: number) => Math.max(14, Math.round(height * 0.022));

export interface PlanFacts {
  title: string;
  utc: string;
  timeZone: string;
  latitudeDeg: number | null;
  longitudeDeg: number | null;
  rigLabel: string;
  focalLengthMm: number;
  orientation: "LANDSCAPE" | "PORTRAIT";
  azimuthDeg: number;
  elevationDeg: number;
  rollDeg: number;
}

const f = (v: number, d: number) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });

export function latLonText(lat: number, lon: number): string {
  return `${f(Math.abs(lat), 5)}° ${lat >= 0 ? "N" : "S"} ${f(Math.abs(lon), 5)}° ${lon >= 0 ? "O" : "W"}`;
}

/** Infozeile im Bild und Beschreibung in den Metadaten. */
export function infoText(p: PlanFacts): string {
  const time = new Date(p.utc).toLocaleString("de-CH", {
    timeZone: p.timeZone,
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
    timeZoneName: "short",
  });
  return [
    p.title,
    time,
    p.latitudeDeg !== null && p.longitudeDeg !== null ? latLonText(p.latitudeDeg, p.longitudeDeg) : null,
    `${p.rigLabel} · ${f(p.focalLengthMm, 0)} mm${p.orientation === "PORTRAIT" ? " hoch" : ""}`,
    `Az ${f(p.azimuthDeg, 1)}° · Höhe ${f(p.elevationDeg, 1)}°${p.rollDeg !== 0 ? ` · Roll ${f(p.rollDeg, 1)}°` : ""}`,
  ]
    .filter((x): x is string => !!x)
    .join(" · ");
}

/** Einzelne Angaben in der Datei (XMP, Namensraum pp). */
export function metadataFields(p: PlanFacts): [string, string][] {
  const out: [string, string][] = [["utc", p.utc]];
  if (p.latitudeDeg !== null && p.longitudeDeg !== null) {
    out.push(["latitudeDeg", p.latitudeDeg.toFixed(6)], ["longitudeDeg", p.longitudeDeg.toFixed(6)]);
  }
  out.push(
    ["camera", p.rigLabel],
    ["focalLengthMm", String(p.focalLengthMm)],
    ["orientation", p.orientation],
    ["azimuthDeg", p.azimuthDeg.toFixed(3)],
    ["elevationDeg", p.elevationDeg.toFixed(3)],
    ["rollDeg", p.rollDeg.toFixed(1)],
  );
  return out;
}

/** Dateiname-Vorschlag: «photoplanner-2026-12-24-1710.png» (lokale Zeit). */
export function exportFileName(utc: string, timeZone: string, format: "PNG" | "JPEG"): string {
  const parts = new Intl.DateTimeFormat("en-CA", {
    timeZone,
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    hourCycle: "h23",
  }).formatToParts(new Date(utc));
  const get = (t: string) => parts.find((x) => x.type === t)?.value ?? "00";
  return `photoplanner-${get("year")}-${get("month")}-${get("day")}-${get("hour")}${get("minute")}.${format === "PNG" ? "png" : "jpg"}`;
}
