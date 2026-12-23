/**
 * Offline-Pakete (OFF-001/002, P2 Etappe 4): Typen, Aufrufe und der Kartenstil für die lokale
 * Grundkarte (Protomaps-Schema, Daten © OpenStreetMap). Kacheln, Schriften, Schummerung und
 * Höhenlinien kommen über das lokale Protokoll `pptiles` aus dem Paketspeicher – ohne Netz.
 */
import { invoke } from "@tauri-apps/api/core";
import type { StyleSpecification, ExpressionSpecification } from "maplibre-gl";

export interface BBox {
  minLatitudeDeg: number;
  minLongitudeDeg: number;
  maxLatitudeDeg: number;
  maxLongitudeDeg: number;
}

export interface PackageManifest {
  id: string;
  label: string;
  region: { name: string; bbox: BBox };
  crs: string;
  verticalReference: string;
  resolutionM: number | null;
  layers: string[];
  licenceRegisterId: string;
  checksum: { algorithm: "SHA-256"; value: string };
  sizeBytes: number;
  dataDate: string;
  expiresAt: string | null;
  files?: { path: string; sizeBytes: number; sha256: string }[];
  sourceUrl?: string;
  maxZoom?: number;
}

/** Art eines geladenen Gebiets, wie die Karte es zeigt. */
export type CoverageKind = "swissDem" | "swissSurface" | "basemap" | "canopy";

export interface CoverageArea {
  kind: CoverageKind;
  label: string;
  bbox: BBox;
}

/**
 * Gebiete der installierten Pakete für die Kartenebene «Geladene Gebiete»: Gelände und Oberfläche der swisstopo
 * (je Kachel), Offline-Grundkarte und Vegetation. Pakete ohne Fläche (ein Punkt) und weltweite Pakete fehlen.
 */
export function coverageAreas(packages: PackageManifest[]): CoverageArea[] {
  const out: CoverageArea[] = [];
  for (const p of packages) {
    const b = p.region.bbox;
    if (!(b.maxLatitudeDeg > b.minLatitudeDeg && b.maxLongitudeDeg > b.minLongitudeDeg)) continue;
    if (b.maxLatitudeDeg - b.minLatitudeDeg >= 90) continue;
    const kind: CoverageKind | null = p.id.startsWith("swissalti3d.")
      ? "swissDem"
      : p.id.startsWith("swisssurface.")
        ? "swissSurface"
        : p.layers.includes("basemap")
          ? "basemap"
          : p.layers.includes("canopy")
            ? "canopy"
            : null;
    if (kind) out.push({ kind, label: p.label, bbox: b });
  }
  return out;
}

export interface Usage {
  packagesBytes: number;
  workBytes: number;
  quotaBytes: number;
}

export interface RunReport {
  installed: string[];
  /** [Code, Meldung] */
  error: [string, string] | null;
}

export interface OfflineStatus {
  packages: PackageManifest[];
  broken: string[];
  usage: Usage;
  running: boolean;
  lastReport: RunReport | null;
  basemapBounds: BBox[];
  basemapMaxZoom: number | null;
  glyphs: boolean;
}

export interface DownloadRequest {
  bbox: BBox;
  regionName: string;
  dem: boolean;
  basemap: boolean;
  maxZoom: number;
  /** Sternkatalog Hipparcos (AST-005), unabhängig vom Gebiet. */
  stars: boolean;
  /** Vegetationshöhe (ETH, TER-004) für das Gebiet; höchstens 0,5° × 0,5°. */
  canopy: boolean;
  /** swissALTI3D (swisstopo, 2 m) für das Gebiet, nur Schweiz (ADR-0056). */
  swissDem: boolean;
  /** swissSURFACE3D (swisstopo) als Höhe über Grund; verlangt `swissDem` im selben Auftrag. */
  swissSurface?: boolean;
}

export type ItemKind = "DEM" | "BASEMAP" | "GLYPHS" | "STARS" | "CANOPY" | "SWISS_DEM" | "SWISS_SURFACE";
export type ItemAction = "NEW" | "REPLACE" | "INSTALLED" | "MISSING";

export interface PlanItem {
  id: string;
  label: string;
  kind: ItemKind;
  action: ItemAction;
  downloadBytes: number;
  diskBytes: number;
  url: string;
}

export interface DownloadPlan {
  request: DownloadRequest;
  items: PlanItem[];
  downloadBytes: number;
  additionalDiskBytes: number;
  hosts: string[];
  build: string | null;
  fitsQuota: boolean;
  usedBytes: number;
  quotaBytes: number;
}

export interface DownloadProgress {
  running: boolean;
  doneBytes: number;
  totalBytes: number;
  phase: string;
}

export interface VerifyReport {
  id: string;
  ok: boolean;
  problems: string[];
}

export const offlineStatus = () => invoke<OfflineStatus>("offline_status");
export const offlinePlan = (request: DownloadRequest) => invoke<DownloadPlan>("offline_plan", { request });
export const offlineDownload = () => invoke<RunReport>("offline_download");
export const offlineProgress = () => invoke<DownloadProgress>("offline_progress");
export const offlineCancel = () => invoke<void>("offline_cancel");
export const offlineVerify = (id: string) => invoke<VerifyReport>("offline_verify", { id });
export const offlineDelete = (id: string) => invoke<OfflineStatus>("offline_delete", { id });
/** Entfernt alle swissALTI3D-Kacheln auf einmal (ein Index-Neuaufbau statt je Kachel). */
/** Löscht alle swissALTI3D-Pakete, mit `surface` alle der Oberfläche (swissSURFACE3D). */
export const swissDeleteAll = (surface = false) => invoke<OfflineStatus>("swiss_delete_all", { surface });
export const offlineCleanup = () => invoke<number>("offline_cleanup");
export const offlineSetQuota = (bytes: number) => invoke<Usage>("offline_set_quota", { bytes });

/** Grundkarte: online (OpenFreeMap) oder offline (lokale Pakete). */
export type BasemapMode = "online" | "offline";
export const BASEMAP_MODE_KEY = "photoplanner.basemapMode";

export function loadBasemapMode(): BasemapMode {
  return localStorage.getItem(BASEMAP_MODE_KEY) === "offline" ? "offline" : "online";
}

/** Basis-URL des lokalen Protokolls (Windows/Android: http://pptiles.localhost, sonst pptiles://localhost). */
export function tileBase(userAgent: string = navigator.userAgent): string {
  return /Windows|Android/i.test(userAgent) ? "http://pptiles.localhost" : "pptiles://localhost";
}

export const MB = 1_000_000;

/** 1234567 → «1.2 MB» (de-CH wie in der übrigen Oberfläche). */
export function formatBytes(b: number): string {
  const [v, unit] = b >= 1e9 ? [b / 1e9, "GB"] : b >= 1e6 ? [b / 1e6, "MB"] : b >= 1e3 ? [b / 1e3, "kB"] : [b, "B"];
  return `${v.toLocaleString("de-CH", { maximumFractionDigits: v >= 100 || unit === "B" ? 0 : 1 })} ${unit}`;
}

/** Gebiet um einen Punkt (± halbe Kante in km, auf 0,01° gerundet). */
export function bboxAround(latitudeDeg: number, longitudeDeg: number, halfKm = 15): BBox {
  const dLat = halfKm / 111.2;
  const dLon = halfKm / (111.2 * Math.max(0.2, Math.cos((latitudeDeg * Math.PI) / 180)));
  const r = (v: number) => Math.round(v * 100) / 100;
  return {
    minLatitudeDeg: r(latitudeDeg - dLat),
    minLongitudeDeg: r(longitudeDeg - dLon),
    maxLatitudeDeg: r(latitudeDeg + dLat),
    maxLongitudeDeg: r(longitudeDeg + dLon),
  };
}

/** Gebiet als Eingabetext (je Feld frei editierbar). */
export type BBoxText = Record<keyof BBox, string>;

/** Dezimalzahl aus einem Feld; Komma oder Punkt; leer/ungültig → NaN. */
export function parseDecimal(v: string): number {
  const t = v.trim().replace(",", ".");
  return /^[-−]?\d+(\.\d*)?$|^[-−]?\.\d+$/.test(t) ? Number(t.replace("−", "-")) : NaN;
}

export function bboxFromText(t: BBoxText): BBox {
  return {
    minLatitudeDeg: parseDecimal(t.minLatitudeDeg),
    minLongitudeDeg: parseDecimal(t.minLongitudeDeg),
    maxLatitudeDeg: parseDecimal(t.maxLatitudeDeg),
    maxLongitudeDeg: parseDecimal(t.maxLongitudeDeg),
  };
}

export function bboxToText(b: BBox): BBoxText {
  return {
    minLatitudeDeg: String(b.minLatitudeDeg),
    minLongitudeDeg: String(b.minLongitudeDeg),
    maxLatitudeDeg: String(b.maxLatitudeDeg),
    maxLongitudeDeg: String(b.maxLongitudeDeg),
  };
}

/** Prüft ein Gebiet wie der Kern (Kante höchstens 3°). Liefert eine Meldung oder `null`. */
export function bboxProblem(b: BBox): string | null {
  const vals = [b.minLatitudeDeg, b.minLongitudeDeg, b.maxLatitudeDeg, b.maxLongitudeDeg];
  if (vals.some((v) => !Number.isFinite(v))) return "Gebiet unvollständig";
  if (b.minLatitudeDeg < -85 || b.maxLatitudeDeg > 85) return "Breite zwischen −85° und 85°";
  if (b.minLongitudeDeg < -180 || b.maxLongitudeDeg > 180) return "Länge zwischen −180° und 180°";
  if (b.minLatitudeDeg >= b.maxLatitudeDeg || b.minLongitudeDeg >= b.maxLongitudeDeg) return "Süd/West muss kleiner als Nord/Ost sein";
  if (b.maxLatitudeDeg - b.minLatitudeDeg > 3 || b.maxLongitudeDeg - b.minLongitudeDeg > 3) return "Gebiet höchstens 3° × 3°";
  return null;
}

const ACTION_TEXT: Record<ItemAction, string> = {
  NEW: "neu",
  REPLACE: "ersetzt",
  INSTALLED: "schon vorhanden",
  MISSING: "keine Daten (z. B. Meer)",
};
export const actionText = (a: ItemAction) => ACTION_TEXT[a];

// ---------- Kartenstil ----------

const NAME: ExpressionSpecification = ["coalesce", ["get", "name"], ""];
const FONT_REGULAR = ["Noto Sans Regular"];
const FONT_MEDIUM = ["Noto Sans Medium"];
const FONT_ITALIC = ["Noto Sans Italic"];

/** Hintergrund, wenn keine Grundkarte geladen ist oder ausserhalb der Pakete. */
export const OFFLINE_BACKGROUND = "#f2efe9";

/**
 * Stil der Offline-Grundkarte. Ohne Grundkarten-Paket bleibt nur der Hintergrund; Schummerung,
 * Höhenlinien und eigene Ebenen legt die Karte darüber.
 */
export function offlineStyle(status: Pick<OfflineStatus, "basemapBounds" | "basemapMaxZoom" | "glyphs">, base = tileBase()): StyleSpecification {
  const style: StyleSpecification = {
    version: 8,
    glyphs: `${base}/glyphs/{fontstack}/{range}.pbf`,
    sources: {},
    layers: [{ id: "background", type: "background", paint: { "background-color": OFFLINE_BACKGROUND } }],
  };
  if (status.basemapBounds.length === 0 || status.basemapMaxZoom === null) return style;
  const b = status.basemapBounds;
  style.sources.protomaps = {
    type: "vector",
    tiles: [`${base}/basemap/{z}/{x}/{y}.mvt`],
    minzoom: 0,
    maxzoom: status.basemapMaxZoom,
    bounds: [
      Math.min(...b.map((x) => x.minLongitudeDeg)),
      Math.min(...b.map((x) => x.minLatitudeDeg)),
      Math.max(...b.map((x) => x.maxLongitudeDeg)),
      Math.max(...b.map((x) => x.maxLatitudeDeg)),
    ],
    attribution:
      '<a href="https://www.openstreetmap.org/copyright">© OpenStreetMap</a> · <a href="https://protomaps.com">Protomaps</a> (Offline-Paket)',
  };
  const src = { source: "protomaps" } as const;
  style.layers.push(
    { id: "earth", type: "fill", ...src, "source-layer": "earth", filter: ["==", ["get", "kind"], "earth"], paint: { "fill-color": OFFLINE_BACKGROUND } },
    {
      id: "landcover",
      type: "fill",
      ...src,
      "source-layer": "landcover",
      paint: {
        "fill-color": [
          "match",
          ["get", "kind"],
          "forest",
          "#cfe3c1",
          "glacier",
          "#fbfdff",
          "barren",
          "#e8e2d6",
          "grassland",
          "#e3edcf",
          "farmland",
          "#eef0d5",
          "scrub",
          "#dde8c8",
          "urban_area",
          "#e5e0da",
          OFFLINE_BACKGROUND,
        ],
        "fill-opacity": ["interpolate", ["linear"], ["zoom"], 8, 1, 11, 0.3],
      },
    },
    {
      id: "landuse",
      type: "fill",
      ...src,
      "source-layer": "landuse",
      paint: {
        "fill-color": [
          "match",
          ["get", "kind"],
          ["forest", "wood"],
          "#c3dcb0",
          ["meadow", "grassland", "grass"],
          "#dfeccb",
          "bare_rock",
          "#e0dbd2",
          "scrub",
          "#d3e2bf",
          "glacier",
          "#f8fbff",
          ["residential", "commercial", "industrial", "railway"],
          "#e6e1db",
          "farmland",
          "#eef0d5",
          "wetland",
          "#d7e6df",
          ["park", "nature_reserve", "golf_course", "pitch", "playground", "cemetery", "allotments"],
          "#d4ebc4",
          "rgba(0,0,0,0)",
        ],
      },
    },
    { id: "water-area", type: "fill", ...src, "source-layer": "water", filter: ["==", ["geometry-type"], "Polygon"], paint: { "fill-color": "#a8cdea" } },
    {
      id: "water-line",
      type: "line",
      ...src,
      "source-layer": "water",
      filter: ["==", ["geometry-type"], "LineString"],
      paint: { "line-color": "#a8cdea", "line-width": ["match", ["get", "kind"], ["river", "canal"], 2, 1] },
    },
    { id: "cliffs", type: "line", ...src, "source-layer": "earth", filter: ["==", ["get", "kind"], "cliff"], minzoom: 13, paint: { "line-color": "#9a8f80", "line-width": 0.8 } },
    { id: "buildings", type: "fill", ...src, "source-layer": "buildings", minzoom: 14, paint: { "fill-color": "#d9d0c9" } },
    {
      id: "boundaries",
      type: "line",
      ...src,
      "source-layer": "boundaries",
      filter: ["in", ["get", "kind"], ["literal", ["country", "region"]]],
      paint: { "line-color": "#8a6f9a", "line-width": ["match", ["get", "kind"], "country", 1.5, 0.8], "line-dasharray": [3, 2] },
    },
    {
      id: "roads-casing",
      type: "line",
      ...src,
      "source-layer": "roads",
      filter: ["in", ["get", "kind"], ["literal", ["highway", "major_road", "minor_road"]]],
      minzoom: 11,
      layout: { "line-cap": "round", "line-join": "round" },
      paint: {
        "line-color": "#b9b2a6",
        "line-width": ["interpolate", ["linear"], ["zoom"], 11, ["match", ["get", "kind"], "highway", 3, "major_road", 2.4, 1.2], 15, ["match", ["get", "kind"], "highway", 9, "major_road", 7, 5]],
      },
    },
    {
      id: "roads",
      type: "line",
      ...src,
      "source-layer": "roads",
      layout: { "line-cap": "round", "line-join": "round" },
      paint: {
        "line-color": [
          "match",
          ["get", "kind"],
          "highway",
          "#e8a25e",
          "major_road",
          "#f5d27a",
          "minor_road",
          "#ffffff",
          "path",
          "#a0745a",
          "rail",
          "#8a8a8a",
          "aerialway",
          "#555555",
          "ferry",
          "#6a9fd4",
          "#cccccc",
        ],
        "line-width": ["interpolate", ["linear"], ["zoom"], 8, ["match", ["get", "kind"], "highway", 1.5, "major_road", 1, 0.4], 15, ["match", ["get", "kind"], "highway", 7, "major_road", 5, "minor_road", 3.5, 1.2]],
        "line-dasharray": ["match", ["get", "kind"], ["path", "ferry", "aerialway"], ["literal", [2, 1.5]], ["literal", [1, 0]]],
      },
    },
  );
  if (status.glyphs) {
    style.layers.push(
      {
        id: "water-labels",
        type: "symbol",
        ...src,
        "source-layer": "water",
        filter: ["all", ["==", ["geometry-type"], "Point"], ["has", "name"]],
        layout: { "text-field": NAME, "text-font": FONT_ITALIC, "text-size": 12 },
        paint: { "text-color": "#3f6f9a", "text-halo-color": "#ffffff", "text-halo-width": 1 },
      },
      {
        id: "road-labels",
        type: "symbol",
        ...src,
        "source-layer": "roads",
        minzoom: 13,
        filter: ["has", "name"],
        layout: { "symbol-placement": "line", "text-field": NAME, "text-font": FONT_REGULAR, "text-size": 11 },
        paint: { "text-color": "#5a5a5a", "text-halo-color": "#ffffff", "text-halo-width": 1.2 },
      },
      {
        id: "peaks",
        type: "symbol",
        ...src,
        "source-layer": "pois",
        minzoom: 10,
        filter: ["all", ["==", ["get", "kind"], "peak"], ["has", "name"]],
        layout: {
          "text-field": ["case", ["has", "elevation"], ["concat", NAME, "\n", ["to-string", ["round", ["get", "elevation"]]], " m"], NAME],
          "text-font": FONT_REGULAR,
          "text-size": 11,
          "text-anchor": "top",
          "text-offset": [0, 0.4],
          "symbol-sort-key": ["-", 0, ["coalesce", ["get", "elevation"], 0]],
        },
        paint: { "text-color": "#6b4a2b", "text-halo-color": "#ffffff", "text-halo-width": 1.2 },
      },
      {
        id: "places",
        type: "symbol",
        ...src,
        "source-layer": "places",
        filter: ["in", ["get", "kind"], ["literal", ["locality", "neighbourhood", "country"]]],
        layout: {
          "text-field": NAME,
          "text-font": FONT_MEDIUM,
          "text-size": ["match", ["get", "kind"], "country", 14, "neighbourhood", 10, ["interpolate", ["linear"], ["coalesce", ["get", "population_rank"], 0], 0, 11, 12, 16]],
          "symbol-sort-key": ["-", 0, ["coalesce", ["get", "population_rank"], 0]],
        },
        paint: { "text-color": "#222222", "text-halo-color": "#ffffff", "text-halo-width": 1.5 },
      },
    );
  }
  return style;
}
