/**
 * Europakarte (GEO-001, ADR-0010): MapLibre GL mit OSM-Vektorkacheln von OpenFreeMap.
 *
 * Die Karte lädt Kacheln aus dem Netz. Sie wird erst nach ausdrücklicher Zustimmung aktiviert
 * (SEC-001): Der Kartenanbieter erfährt dabei, welcher Kartenausschnitt angezeigt wird.
 * Ohne Zustimmung bleibt die Anwendung offline nutzbar (Koordinaten von Hand eingeben).
 *
 * Ebenen (GEO-001) sind einzeln schaltbar; die Legende erklärt die eigenen Ebenen, die
 * Quellenangabe (© OpenStreetMap, OpenFreeMap, OpenMapTiles) liefert der Kartenstil.
 *
 * Offline (P2 Etappe 4): Grundkarte aus lokalen Protomaps-Paketen; Schummerung und Höhenlinien
 * rechnet die App aus dem lokalen Höhenmodell (Protokoll `pptiles`, kein Netz).
 *
 * Gestaltungs-Etappe G1: Gesetzte Standorte und Ziele lassen sich mit der Maus ziehen; während des Ziehens folgen
 * Punkt, Sichtlinien und Richtungen von Sonne/Mond, beim Loslassen meldet `onMove` die neue Lage.
 */
import { Fragment, useEffect, useRef, useState } from "react";
import {
  coveringLayers,
  isShown,
  ONLINE_LAYER_IDS,
  ONLINE_LAYERS,
  type OnlineLayerId,
  type OnlineLayerStates,
} from "./onlineLayers.ts";
import { same, withDrag, type DragState } from "./mapDrag.ts";
import {
  Map as MapLibreMap,
  NavigationControl,
  ScaleControl,
  setWorkerUrl,
  type GeoJSONSource,
  type MapMouseEvent,
  type StyleSpecification,
} from "maplibre-gl";
import type { Feature as GeoFeature, FeatureCollection, Geometry } from "geojson";
import "maplibre-gl/dist/maplibre-gl.css";
// MapLibre 6 lädt seinen Web-Worker aus einer eigenen Datei. Vite muss sie als Asset mitliefern,
// sonst bleiben Vektorkacheln und eigene Ebenen leer (nur Rasterschummerung sichtbar).
import workerUrl from "maplibre-gl/dist/maplibre-gl-worker.mjs?url";
import type { BodyView, PluginMapFeature, TileInfo } from "./api.ts";
import { aimedAzimuthDeg, coneRing, destination, type MapCone } from "./mapGeometry.ts";
import type { BBox, CoverageArea, CoverageKind } from "./offline.ts";
import { LAYERS, type LayerId, type MapViewState } from "./project.ts";

setWorkerUrl(workerUrl);

export const MAP_STYLE_URL = "https://tiles.openfreemap.org/styles/liberty";
export type { MapCone };
const EUROPE_CENTER: [number, number] = [8.2, 46.8];

export interface MapPoint {
  latitudeDeg: number;
  longitudeDeg: number;
}

export interface MapMarker extends MapPoint {
  id: string;
  label: string;
}

export interface SightLine {
  from: MapPoint;
  to: MapPoint;
  /** `null` = nicht berechnet (z. B. ausserhalb der Höhendaten). */
  visible: boolean | null;
}

/** Ergebnis eines Karten-Plugins für die Karte. */
export interface PluginMapOverlay {
  pluginId: string;
  pluginName: string;
  features: PluginMapFeature[];
}

/** Gezeichnete Linie oder Fläche. */
export interface MapShape {
  name: string;
  kind: "line" | "area";
  points: MapPoint[];
  /** Wird gerade gezeichnet: Stützpunkte sichtbar. */
  draft: boolean;
}

/** Rückwärtssuche: Suchgebiet, Ausschlusszonen und Treffer (SRCH-001). */
export interface SearchOverlay {
  area: MapPoint[];
  exclusions: MapPoint[][];
  candidates: (MapPoint & { rank: number })[];
  selectedRank: number | null;
}

export interface Props {
  /** Kartenstil: URL (online) oder Stilobjekt (offline). */
  mapStyle: string | StyleSpecification;
  /** Online-Ebenen über der Grundkarte; `null` = nicht angeboten (Offline-Grundkarte). */
  onlineLayers: OnlineLayerStates | null;
  onOnlineLayer: (id: OnlineLayerId, on: boolean) => void;
  /** Hinweis zur Grundkarte in der Legende. */
  basemapNote: string;
  /** Basis-URL des lokalen Kachelprotokolls (Schummerung, Höhenlinien). */
  localTiles: string;
  search: SearchOverlay;
  observers: MapMarker[];
  targets: MapMarker[];
  activeObserverId: string | null;
  viewTargetId: string | null;
  sightLines: SightLine[];
  /** Sichtkegel der Kamera; `null` = keiner (kein Standort oder kein Sucher). Gehört zur Ebene «Sichtlinien». */
  cone?: MapCone | null;
  bodies: BodyView[];
  tiles: TileInfo[];
  /** Eigene Linien und Flächen samt der gerade gezeichneten (GEO-002). */
  shapes: MapShape[];
  /** Gebiete der installierten Pakete (Ebene «Geladene Gebiete»). */
  coverage: CoverageArea[];
  layers: Record<LayerId, boolean>;
  onLayersChange: (layers: Record<LayerId, boolean>) => void;
  /** Ansicht, auf die gesprungen wird, wenn sich `restore.key` ändert (Projekt geöffnet). */
  restore: { key: number; view: MapViewState | null };
  onViewChange: (view: MapViewState) => void;
  /** Sichtbarer Ausschnitt (für Offline-Pakete). */
  onBounds?: (b: BBox) => void;
  /** Orte, Linien und Flächen aus Karten-Plugins (nur auf Knopfdruck geholt). */
  pluginFeatures?: PluginMapOverlay[];
  onPick: (p: MapPoint) => void;
  /** Gesetzten Punkt gezogen und losgelassen (bei `shape`: `id` = Nummer des Punkts im Entwurf). */
  onMove?: (kind: DragState["kind"], id: string, p: MapPoint) => void;
}



type Feature = GeoFeature<Geometry, Record<string, unknown>>;


const pt = (p: MapPoint): [number, number] => [p.longitudeDeg, p.latitudeDeg];

function overlay(props: Props): FeatureCollection {
  const features: Feature[] = [];
  for (const t of props.tiles) {
    features.push({
      type: "Feature",
      properties: { kind: "tile" },
      geometry: {
        type: "Polygon",
        coordinates: [
          [
            [t.westDeg, t.southDeg],
            [t.eastDeg, t.southDeg],
            [t.eastDeg, t.northDeg],
            [t.westDeg, t.northDeg],
            [t.westDeg, t.southDeg],
          ],
        ],
      },
    });
  }
  for (const l of props.sightLines) {
    features.push({
      type: "Feature",
      properties: { kind: "sight", state: l.visible === null ? "unknown" : l.visible ? "visible" : "hidden" },
      geometry: { type: "LineString", coordinates: [pt(l.from), pt(l.to)] },
    });
  }
  if (props.cone && props.cone.radiusM > 0) {
    features.push({ type: "Feature", properties: { kind: "cone" }, geometry: { type: "Polygon", coordinates: [coneRing(props.cone)] } });
    features.push({
      type: "Feature",
      properties: { kind: "cone-handle" },
      geometry: { type: "Point", coordinates: destination(props.cone.origin, props.cone.azimuthDeg, props.cone.radiusM) },
    });
    features.push({
      type: "Feature",
      properties: { kind: "cone-axis" },
      geometry: { type: "LineString", coordinates: [pt(props.cone.origin), destination(props.cone.origin, props.cone.azimuthDeg, props.cone.radiusM)] },
    });
  }
  const ring = (pts: MapPoint[]) => [...pts.map(pt), pt(pts[0] as MapPoint)];
  const zones: [string, MapPoint[]][] = [["area", props.search.area], ...props.search.exclusions.map((z): [string, MapPoint[]] => ["exclusion", z])];
  for (const [zone, pts] of zones) {
    if (pts.length >= 3)
      features.push({ type: "Feature", properties: { kind: "zone", zone }, geometry: { type: "Polygon", coordinates: [ring(pts)] } });
    else if (pts.length > 0)
      features.push({ type: "Feature", properties: { kind: "zone-draft", zone }, geometry: { type: "LineString", coordinates: pts.length === 1 ? [pt(pts[0] as MapPoint), pt(pts[0] as MapPoint)] : pts.map(pt) } });
  }
  for (const c of props.search.candidates) {
    features.push({
      type: "Feature",
      properties: { kind: "candidate", label: String(c.rank), active: c.rank === props.search.selectedRank },
      geometry: { type: "Point", coordinates: pt(c) },
    });
  }
  const observer = props.observers.find((o) => o.id === props.activeObserverId) ?? props.observers[0];
  if (observer) {
    for (const b of props.bodies) {
      features.push({
        type: "Feature",
        properties: { kind: b.body },
        geometry: { type: "LineString", coordinates: [pt(observer), destination(observer, b.azimuthDeg, 25_000)] },
      });
    }
  }
  for (const o of props.observers) {
    features.push({
      type: "Feature",
      properties: { kind: "observer", id: o.id, label: o.label, active: o.id === observer?.id },
      geometry: { type: "Point", coordinates: pt(o) },
    });
  }
  for (const t of props.targets) {
    features.push({
      type: "Feature",
      properties: { kind: "target", id: t.id, label: t.label, active: t.id === props.viewTargetId },
      geometry: { type: "Point", coordinates: pt(t) },
    });
  }
  for (const s of props.shapes) {
    const properties = { kind: "shape", label: s.name, draft: s.draft };
    const points = s.points.map(pt);
    if (s.kind === "area" && points.length >= 3)
      features.push({ type: "Feature", properties, geometry: { type: "Polygon", coordinates: [ring(s.points)] } });
    else if (points.length >= 2) features.push({ type: "Feature", properties, geometry: { type: "LineString", coordinates: points } });
    if (s.draft)
      points.forEach((p, index) => features.push({ type: "Feature", properties: { kind: "shape-point", index }, geometry: { type: "Point", coordinates: p } }));
  }
  for (const o of props.pluginFeatures ?? []) {
    for (const f of o.features) {
      const properties = { label: f.name, plugin: o.pluginName };
      const g = f.geometry;
      if (g.type === "point")
        features.push({ type: "Feature", properties: { kind: "plug-point", ...properties }, geometry: { type: "Point", coordinates: [g.longitudeDeg, g.latitudeDeg] } });
      else if (g.type === "line")
        features.push({
          type: "Feature",
          properties: { kind: "plug-line", ...properties },
          geometry: { type: "LineString", coordinates: g.points.map(([lat, lon]) => [lon, lat]) },
        });
      else {
        const ring = g.points.map(([lat, lon]) => [lon, lat]);
        if (ring.length > 0) ring.push(ring[0] as number[]);
        features.push({ type: "Feature", properties: { kind: "plug-area", ...properties }, geometry: { type: "Polygon", coordinates: [ring] } });
      }
    }
  }
  return { type: "FeatureCollection", features };
}

/** Eigene Ebenen je Schalter. */
const OWN_LAYERS: Partial<Record<LayerId, string[]>> = {
  demTiles: ["tiles"],
  sightLines: ["sight", "cone-fill", "cone-line", "cone-axis", "cone-handle"],
  bodies: ["bodies"],
  search: ["zone-fill", "zone-line", "zone-excl", "candidates", "candidate-labels"],
  shapes: ["shape-fill", "shape-line", "shape-point", "shape-label"],
  relief: ["relief"],
  contours: ["contours"],
  coverage: ["coverage-fill", "coverage-line"],
};

const COVERAGE_COLOR: Record<CoverageKind, string> = {
  swissDem: "#2e8b57",
  swissSurface: "#e67e22",
  basemap: "#1f6feb",
  canopy: "#a67c00",
};

function coverageCollection(areas: CoverageArea[]): FeatureCollection {
  return {
    type: "FeatureCollection",
    features: areas.map((a) => {
      const b = a.bbox;
      return {
        type: "Feature",
        properties: { cov: a.kind },
        geometry: {
          type: "Polygon",
          coordinates: [
            [
              [b.minLongitudeDeg, b.minLatitudeDeg],
              [b.maxLongitudeDeg, b.minLatitudeDeg],
              [b.maxLongitudeDeg, b.maxLatitudeDeg],
              [b.minLongitudeDeg, b.maxLatitudeDeg],
              [b.minLongitudeDeg, b.minLatitudeDeg],
            ],
          ],
        },
      } satisfies Feature;
    }),
  };
}

/** Ordnet die Ebenen des Grundkartenstils einem Schalter zu (über `source-layer` und Typ). */
function baseGroup(layer: { type: string; "source-layer"?: string }): LayerId | null {
  const src = layer["source-layer"] ?? "";
  if (layer.type === "symbol" && src !== "transportation") return "labels";
  if (src === "transportation" || src === "transportation_name" || src === "roads") return "roads";
  if (src === "water" || src === "waterway") return "water";
  return null;
}

function applyLayers(m: MapLibreMap, layers: Record<LayerId, boolean>) {
  for (const l of m.getStyle().layers) {
    if (l.id.startsWith("pp-")) continue;
    const g = baseGroup(l as { type: string; "source-layer"?: string });
    if (g) m.setLayoutProperty(l.id, "visibility", layers[g] ? "visible" : "none");
  }
  for (const [id, own] of Object.entries(OWN_LAYERS) as [LayerId, string[]][])
    for (const l of own) if (m.getLayer(`pp-${l}`)) m.setLayoutProperty(`pp-${l}`, "visibility", layers[id] ? "visible" : "none");
}

/** Legende der eigenen Ebenen (Farben wie in den Ebenen unten). */
const LEGEND: { swatch: string; dashed?: boolean; dot?: boolean; text: string }[] = [
  { swatch: "#1f6feb", dot: true, text: "Standort (gross = aktiv)" },
  { swatch: "#c0392b", dot: true, text: "Ziel (gross = im Sucher)" },
  { swatch: "#2e7d32", text: "Sichtlinie frei" },
  { swatch: "#c0392b", text: "Sichtlinie verdeckt" },
  { swatch: "#8a8a8a", text: "Sichtlinie ohne Höhendaten" },
  { swatch: "#1f6feb", dashed: true, text: "Sichtkegel der Kamera (Blickrichtung gestrichelt)" },
  { swatch: "#d98e04", dashed: true, text: "Richtung Sonne" },
  { swatch: "#7a7fb8", dashed: true, text: "Richtung Mond" },
  { swatch: "#6b6b6b", dashed: true, text: "Höhenmodell-Kachel" },
  { swatch: "#8e44ad", text: "Suchgebiet" },
  { swatch: "#555555", dashed: true, text: "Ausschlusszone" },
  { swatch: "#8e44ad", dot: true, text: "Treffer der Suche (Rang)" },
  { swatch: "#b5179e", text: "Eigene Linien und Flächen" },
  { swatch: "#0f9d8a", dot: true, text: "Objekte aus Plugins" },
];

/** Legende der Ebene «Geladene Gebiete» (nur sichtbar, solange die Ebene eingeschaltet ist). */
const COVERAGE_LEGEND: { kind: CoverageKind; text: string }[] = [
  { kind: "swissDem", text: "Gelände swissALTI3D (je 1-km-Kachel)" },
  { kind: "swissSurface", text: "Oberfläche swissSURFACE3D (je 1-km-Kachel)" },
  { kind: "basemap", text: "Offline-Grundkarte" },
  { kind: "canopy", text: "Vegetation (ETH)" },
];

export function MapView(props: Props) {
  const container = useRef<HTMLDivElement>(null);
  const map = useRef<MapLibreMap | null>(null);
  const [ready, setReady] = useState(false);
  const [asking, setAsking] = useState<OnlineLayerId | null>(null);
  // Ebenen der Grundkarte, die eine Bildebene verdecken würden.
  const covering = useRef<string[]>([]);
  const latest = useRef(props);
  latest.current = props;
  const drag = useRef<DragState | null>(null);
  const lastDragEnd = useRef(0);
  /** Ziehen aus der Fläche des Kegels: Startpunkt in Pixeln und ob schon bewegt wurde (sonst gilt es als Klick). */
  const softAim = useRef<{ x: number; y: number; moved: boolean } | null>(null);

  useEffect(() => {
    if (!container.current) return;
    const v = props.restore.view;
    const first = props.observers[0];
    const m = new MapLibreMap({
      container: container.current,
      style: props.mapStyle,
      center: v ? [v.centerLongitudeDeg, v.centerLatitudeDeg] : first ? pt(first) : EUROPE_CENTER,
      zoom: v ? v.zoom : first ? 11 : 5,
      bearing: v?.bearingDeg ?? 0,
      attributionControl: { compact: false },
    });
    m.addControl(new NavigationControl({ visualizePitch: false }), "top-right");
    m.addControl(new ScaleControl({ unit: "metric" }), "bottom-left");
    m.on("click", (e: MapMouseEvent) => {
      // Ein Klick direkt nach dem Ziehen eines Punkts setzt keinen neuen Punkt.
      if (Date.now() - lastDragEnd.current < 400) return;
      latest.current.onPick({ latitudeDeg: e.lngLat.lat, longitudeDeg: e.lngLat.lng });
    });
    const reportBounds = () => {
      const b = m.getBounds();
      const r = (v: number) => Math.round(v * 1e4) / 1e4;
      latest.current.onBounds?.({
        minLatitudeDeg: r(b.getSouth()),
        minLongitudeDeg: r(Math.max(-180, b.getWest())),
        maxLatitudeDeg: r(b.getNorth()),
        maxLongitudeDeg: r(Math.min(180, b.getEast())),
      });
    };
    m.on("moveend", () => {
      reportBounds();
      const c = m.getCenter();
      latest.current.onViewChange({
        centerLatitudeDeg: Math.round(c.lat * 1e6) / 1e6,
        centerLongitudeDeg: Math.round(c.wrap().lng * 1e6) / 1e6,
        zoom: Math.round(m.getZoom() * 100) / 100,
        bearingDeg: Math.round(m.getBearing() * 10) / 10,
      });
    });
    m.on("load", () => {
      // Schummerung und Höhenlinien aus dem lokalen Höhenmodell, unter den Beschriftungen der Grundkarte.
      const firstSymbol = m.getStyle().layers.find((l) => l.type === "symbol")?.id;
      const base = latest.current.localTiles;
      // Nur was der Stil selbst zeigt, darf später wieder eingeblendet werden.
      covering.current = coveringLayers(m.getStyle().layers, firstSymbol).filter((id) => m.getLayoutProperty(id, "visibility") !== "none");
      m.addSource("pp-relief", { type: "raster", tiles: [`${base}/relief/{z}/{x}/{y}.png`], tileSize: 256, minzoom: 8, maxzoom: 14 });
      m.addSource("pp-contours", { type: "raster", tiles: [`${base}/contours/{z}/{x}/{y}.png`], tileSize: 256, minzoom: 11, maxzoom: 15 });
      m.addLayer({ id: "pp-relief", type: "raster", source: "pp-relief", minzoom: 8, paint: { "raster-opacity": 0.9 } }, firstSymbol);
      m.addLayer({ id: "pp-contours", type: "raster", source: "pp-contours", minzoom: 11, paint: { "raster-opacity": 0.7 } }, firstSymbol);
      // Geladene Gebiete: eigene Quelle, nur bei Änderung der Pakete neu gesetzt; unter allen Plan-Ebenen.
      m.addSource("pp-coverage", { type: "geojson", data: coverageCollection(latest.current.coverage) });
      m.addLayer({
        id: "pp-coverage-fill",
        type: "fill",
        source: "pp-coverage",
        paint: {
          "fill-color": ["match", ["get", "cov"], "swissDem", COVERAGE_COLOR.swissDem, "swissSurface", COVERAGE_COLOR.swissSurface, "basemap", COVERAGE_COLOR.basemap, COVERAGE_COLOR.canopy],
          "fill-opacity": 0.2,
        },
      });
      m.addLayer({
        id: "pp-coverage-line",
        type: "line",
        source: "pp-coverage",
        filter: ["in", ["get", "cov"], ["literal", ["basemap", "canopy"]]],
        paint: {
          "line-color": ["match", ["get", "cov"], "basemap", COVERAGE_COLOR.basemap, COVERAGE_COLOR.canopy],
          "line-width": 1.5,
          "line-dasharray": [3, 2],
        },
      });
      m.addSource("plan", { type: "geojson", data: overlay(latest.current) });
      m.addLayer({
        id: "pp-tiles",
        type: "line",
        source: "plan",
        filter: ["==", ["get", "kind"], "tile"],
        paint: { "line-color": "#6b6b6b", "line-dasharray": [2, 2], "line-width": 1 },
      });
      m.addLayer({
        id: "pp-zone-fill",
        type: "fill",
        source: "plan",
        filter: ["==", ["get", "kind"], "zone"],
        paint: { "fill-color": ["match", ["get", "zone"], "area", "#8e44ad", "#555555"], "fill-opacity": ["match", ["get", "zone"], "area", 0.08, 0.25] },
      });
      m.addLayer({
        id: "pp-zone-line",
        type: "line",
        source: "plan",
        filter: ["all", ["in", ["get", "kind"], ["literal", ["zone", "zone-draft"]]], ["==", ["get", "zone"], "area"]],
        paint: { "line-color": "#8e44ad", "line-width": 2 },
      });
      m.addLayer({
        id: "pp-zone-excl",
        type: "line",
        source: "plan",
        filter: ["all", ["in", ["get", "kind"], ["literal", ["zone", "zone-draft"]]], ["==", ["get", "zone"], "exclusion"]],
        paint: { "line-color": "#555555", "line-width": 2, "line-dasharray": [2, 2] },
      });
      m.addLayer({
        id: "pp-shape-fill",
        type: "fill",
        source: "plan",
        filter: ["all", ["==", ["get", "kind"], "shape"], ["==", ["geometry-type"], "Polygon"]],
        paint: { "fill-color": "#b5179e", "fill-opacity": 0.12 },
      });
      m.addLayer({
        id: "pp-shape-line",
        type: "line",
        source: "plan",
        filter: ["==", ["get", "kind"], "shape"],
        paint: { "line-color": "#b5179e", "line-width": ["case", ["get", "draft"], 3, 2] },
      });
      m.addLayer({
        id: "pp-shape-point",
        type: "circle",
        source: "plan",
        filter: ["==", ["get", "kind"], "shape-point"],
        paint: { "circle-radius": 4, "circle-color": "#ffffff", "circle-stroke-color": "#b5179e", "circle-stroke-width": 2 },
      });
      m.addLayer({
        id: "pp-shape-label",
        type: "symbol",
        source: "plan",
        filter: ["==", ["get", "kind"], "shape"],
        layout: { "text-field": ["get", "label"], "text-font": ["Noto Sans Regular"], "text-size": 11 },
        paint: { "text-color": "#7a0f6b", "text-halo-color": "#ffffff", "text-halo-width": 1.5 },
      });
      m.addLayer({
        id: "pp-cone-fill",
        type: "fill",
        source: "plan",
        filter: ["==", ["get", "kind"], "cone"],
        paint: { "fill-color": "#1f6feb", "fill-opacity": 0.14 },
      });
      m.addLayer({
        id: "pp-cone-line",
        type: "line",
        source: "plan",
        filter: ["==", ["get", "kind"], "cone"],
        paint: { "line-color": "#1f6feb", "line-width": 1.5 },
      });
      m.addLayer({
        id: "pp-cone-axis",
        type: "line",
        source: "plan",
        filter: ["==", ["get", "kind"], "cone-axis"],
        paint: { "line-color": "#1f6feb", "line-width": 1, "line-dasharray": [2, 2] },
      });
      m.addLayer({
        id: "pp-sight",
        type: "line",
        source: "plan",
        filter: ["==", ["get", "kind"], "sight"],
        paint: {
          "line-color": ["match", ["get", "state"], "visible", "#2e7d32", "hidden", "#c0392b", "#8a8a8a"],
          "line-width": 2,
        },
      });
      m.addLayer({
        id: "pp-bodies",
        type: "line",
        source: "plan",
        filter: ["in", ["get", "kind"], ["literal", ["sun", "moon"]]],
        paint: {
          "line-color": ["match", ["get", "kind"], "sun", "#d98e04", "#7a7fb8"],
          "line-width": 2,
          "line-dasharray": [3, 2],
        },
      });
      m.addLayer({
        id: "pp-points",
        type: "circle",
        source: "plan",
        filter: ["in", ["get", "kind"], ["literal", ["observer", "target"]]],
        paint: {
          "circle-radius": ["case", ["get", "active"], 8, 5],
          "circle-color": ["match", ["get", "kind"], "observer", "#1f6feb", "#c0392b"],
          "circle-stroke-color": "#ffffff",
          "circle-stroke-width": 2,
        },
      });
      m.addLayer({
        id: "pp-point-labels",
        type: "symbol",
        source: "plan",
        filter: ["in", ["get", "kind"], ["literal", ["observer", "target"]]],
        layout: {
          "text-field": ["get", "label"],
          "text-font": ["Noto Sans Regular"],
          "text-size": 12,
          "text-offset": [0, 1.1],
          "text-anchor": "top",
        },
        paint: { "text-color": "#1f2a44", "text-halo-color": "#ffffff", "text-halo-width": 1.5 },
      });
      m.addLayer({
        id: "pp-candidates",
        type: "circle",
        source: "plan",
        filter: ["==", ["get", "kind"], "candidate"],
        paint: {
          "circle-radius": ["case", ["get", "active"], 9, 6],
          "circle-color": "#8e44ad",
          "circle-stroke-color": "#ffffff",
          "circle-stroke-width": 1.5,
        },
      });
      m.addLayer({
        id: "pp-candidate-labels",
        type: "symbol",
        source: "plan",
        filter: ["==", ["get", "kind"], "candidate"],
        layout: { "text-field": ["get", "label"], "text-font": ["Noto Sans Regular"], "text-size": 10, "text-allow-overlap": true },
        paint: { "text-color": "#ffffff" },
      });
      m.addLayer({
        id: "pp-plug-area",
        type: "fill",
        source: "plan",
        filter: ["==", ["get", "kind"], "plug-area"],
        paint: { "fill-color": "#0f9d8a", "fill-opacity": 0.18, "fill-outline-color": "#0f9d8a" },
      });
      m.addLayer({
        id: "pp-plug-line",
        type: "line",
        source: "plan",
        filter: ["in", ["get", "kind"], ["literal", ["plug-line", "plug-area"]]],
        paint: { "line-color": "#0f9d8a", "line-width": 2.5 },
      });
      m.addLayer({
        id: "pp-plug-point",
        type: "circle",
        source: "plan",
        filter: ["==", ["get", "kind"], "plug-point"],
        paint: { "circle-radius": 6, "circle-color": "#0f9d8a", "circle-stroke-color": "#ffffff", "circle-stroke-width": 2 },
      });
      m.addLayer({
        id: "pp-plug-label",
        type: "symbol",
        source: "plan",
        filter: ["in", ["get", "kind"], ["literal", ["plug-point", "plug-line", "plug-area"]]],
        layout: {
          "text-field": ["get", "label"],
          "text-font": ["Noto Sans Regular"],
          "text-size": 11,
          "text-offset": [0, 1],
          "text-anchor": "top",
        },
        paint: { "text-color": "#0b5d52", "text-halo-color": "#ffffff", "text-halo-width": 1.5 },
      });
      // Griff am Ende der Blickachse: ziehen richtet den Sucher aus.
      m.addLayer({
        id: "pp-cone-handle",
        type: "circle",
        source: "plan",
        filter: ["==", ["get", "kind"], "cone-handle"],
        paint: { "circle-radius": 7, "circle-color": "#ffffff", "circle-stroke-color": "#1f6feb", "circle-stroke-width": 3 },
      });
      applyLayers(m, latest.current.layers);
      reportBounds();
      // Standorte und Ziele ziehen (G1): Maustaste auf dem Punkt drücken, ziehen, loslassen.
      const canvas = m.getCanvas();
      const redraw = () => (m.getSource("plan") as GeoJSONSource | undefined)?.setData(overlay(withDrag(latest.current, drag.current)));
      const onDragMove = (e: MapMouseEvent) => {
        if (!drag.current) return;
        // Fassen in der Fläche des Kegels: erst ab einigen Pixeln Bewegung gilt es als Ziehen (ein Klick setzt weiter einen Punkt).
        const s = softAim.current;
        if (s && !s.moved) {
          if (Math.hypot(e.point.x - s.x, e.point.y - s.y) < 5) return;
          s.moved = true;
        }
        drag.current = { ...drag.current, to: { latitudeDeg: e.lngLat.lat, longitudeDeg: e.lngLat.wrap().lng } };
        redraw();
      };
      const onDragEnd = () => {
        m.off("mousemove", onDragMove);
        const d = drag.current;
        const soft = softAim.current;
        drag.current = null;
        softAim.current = null;
        canvas.style.cursor = "";
        // Ein blosser Klick auf den Griff setzt keinen neuen Punkt; ein Klick in der Fläche des Kegels schon.
        if (d?.kind === "aim" && (!soft || soft.moved)) lastDragEnd.current = Date.now();
        if (d && !same(d.from, d.to)) {
          lastDragEnd.current = Date.now();
          const cone = latest.current.cone;
          // Der Kegel meldet die neue Blickrichtung als Punkt auf der Achse (die App rechnet daraus die Richtung).
          const at = d.kind === "aim" && cone ? destination(cone.origin, aimedAzimuthDeg(cone, d.from, d.to), cone.radiusM) : null;
          latest.current.onMove?.(d.kind, d.id, at ? { latitudeDeg: at[1], longitudeDeg: at[0] } : d.to);
        }
        redraw();
      };
      m.on("mouseenter", "pp-points", () => {
        if (latest.current.onMove && !drag.current) canvas.style.cursor = "move";
      });
      m.on("mouseleave", "pp-points", () => {
        if (!drag.current) canvas.style.cursor = "";
      });
      const startDrag = (kind: DragState["kind"], id: string, from: MapPoint) => {
        drag.current = { kind, id, from, to: from };
        canvas.style.cursor = "grabbing";
        m.on("mousemove", onDragMove);
        m.once("mouseup", onDragEnd);
      };
      // Punkte der gerade bearbeiteten Linie oder Fläche.
      m.on("mouseenter", "pp-shape-point", () => {
        if (latest.current.onMove && !drag.current) canvas.style.cursor = "move";
      });
      m.on("mouseleave", "pp-shape-point", () => {
        if (!drag.current) canvas.style.cursor = "";
      });
      m.on("mousedown", "pp-shape-point", (e) => {
        const index: unknown = e.features?.[0]?.properties?.index;
        if (!latest.current.onMove || drag.current || e.originalEvent.button !== 0 || typeof index !== "number") return;
        const point = latest.current.shapes.find((s) => s.draft)?.points[index];
        if (!point) return;
        e.preventDefault(); // keine Kartenverschiebung
        startDrag("shape", String(index), { latitudeDeg: point.latitudeDeg, longitudeDeg: point.longitudeDeg });
      });
      m.on("mouseenter", "pp-cone-handle", () => {
        if (latest.current.onMove && !drag.current) canvas.style.cursor = "grab";
      });
      m.on("mouseleave", "pp-cone-handle", () => {
        if (!drag.current) canvas.style.cursor = "";
      });
      m.on("mousedown", "pp-cone-handle", (e) => {
        const cone = latest.current.cone;
        if (!latest.current.onMove || drag.current || e.originalEvent.button !== 0 || !cone) return;
        e.preventDefault(); // keine Kartenverschiebung
        const tip = destination(cone.origin, cone.azimuthDeg, cone.radiusM);
        startDrag("aim", "cone", { latitudeDeg: tip[1], longitudeDeg: tip[0] });
      });
      // Fläche des Kegels: überall darin lässt sich die Blickrichtung ziehen, nicht nur am Griff. Punkte, Formpunkte und Griff haben Vorrang.
      m.on("mouseenter", "pp-cone-fill", () => {
        if (latest.current.onMove && !drag.current) canvas.style.cursor = "grab";
      });
      m.on("mouseleave", "pp-cone-fill", () => {
        if (!drag.current) canvas.style.cursor = "";
      });
      m.on("mousedown", "pp-cone-fill", (e) => {
        const cone = latest.current.cone;
        if (!latest.current.onMove || drag.current || e.originalEvent.button !== 0 || !cone) return;
        if (m.queryRenderedFeatures(e.point, { layers: ["pp-points", "pp-shape-point", "pp-cone-handle"] }).length > 0) return;
        e.preventDefault(); // keine Kartenverschiebung
        softAim.current = { x: e.point.x, y: e.point.y, moved: false };
        startDrag("aim", "cone", { latitudeDeg: e.lngLat.lat, longitudeDeg: e.lngLat.wrap().lng });
      });
      m.on("mousedown", "pp-points", (e) => {
        const f = e.features?.[0];
        const kind = f?.properties?.kind;
        const id = f?.properties?.id;
        if (!latest.current.onMove || e.originalEvent.button !== 0 || (kind !== "observer" && kind !== "target") || typeof id !== "string") return;
        if (drag.current) return; // ein Formpunkt liegt auf dem Standort
        const list: MapMarker[] = kind === "observer" ? latest.current.observers : latest.current.targets;
        const point = list.find((x) => x.id === id);
        if (!point) return;
        e.preventDefault(); // keine Kartenverschiebung
        startDrag(kind, id, { latitudeDeg: point.latitudeDeg, longitudeDeg: point.longitudeDeg });
      });
      setReady(true);
    });
    map.current = m;
    // Die Karte passt sich der Grösse ihres Rahmens an (Trennlinie, Wechsel des Arbeitsbereichs, Fenster).
    const ro = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(() => m.resize());
    ro?.observe(container.current);
    return () => {
      ro?.disconnect();
      setReady(false);
      m.remove();
      map.current = null;
    };
    // Karte nur einmal anlegen; Daten werden in den nächsten Effekten nachgeführt.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    const m = map.current;
    if (!m || !ready) return;
    (m.getSource("plan") as GeoJSONSource | undefined)?.setData(overlay(withDrag(props, drag.current)));
  });

  // Geladene Gebiete: nur bei geänderten Paketen neu setzen (nicht bei jeder Bewegung).
  useEffect(() => {
    const m = map.current;
    if (!m || !ready) return;
    (m.getSource("pp-coverage") as GeoJSONSource | undefined)?.setData(coverageCollection(props.coverage));
  }, [props.coverage, ready]);

  const shown = ONLINE_LAYER_IDS.filter((id) => props.onlineLayers !== null && isShown(props.onlineLayers[id]));
  const shownKey = shown.join(",");
  useEffect(() => {
    const m = map.current;
    if (!m || !ready) return;
    // Quellen entstehen erst beim Einschalten (ohne Zustimmung keine Anfrage). Neu aufgebaut wird in fester
    // Reihenfolge unter den eigenen Ebenen.
    for (const id of ONLINE_LAYER_IDS) {
      ONLINE_LAYERS[id].sources.forEach((_, i) => {
        const name = `pp-${id}-${i}`;
        if (m.getLayer(name)) m.removeLayer(name);
        if (m.getSource(name) && !shown.includes(id)) m.removeSource(name);
      });
    }
    for (const id of shown) {
      const layer = ONLINE_LAYERS[id];
      layer.sources.forEach((source, i) => {
        const name = `pp-${id}-${i}`;
        if (!m.getSource(name)) m.addSource(name, source);
        m.addLayer({ id: name, type: "raster", source: name, paint: { "raster-opacity": layer.opacity } }, "pp-relief");
      });
    }
    // Erst alles herstellen, dann die Ebenenwahl anwenden, zuletzt unter den Bildebenen Verdecktes ausblenden.
    for (const id of covering.current) m.setLayoutProperty(id, "visibility", "visible");
    applyLayers(m, props.layers);
    if (shown.some((id) => ONLINE_LAYERS[id].covers)) for (const id of covering.current) m.setLayoutProperty(id, "visibility", "none");
    // `shownKey` steht für `shown`.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [shownKey, props.layers, ready]);

  useEffect(() => {
    const v = props.restore.view;
    if (map.current && v) map.current.jumpTo({ center: [v.centerLongitudeDeg, v.centerLatitudeDeg], zoom: v.zoom, bearing: v.bearingDeg });
    // Nur beim Öffnen eines Projekts springen, nicht bei jeder eigenen Bewegung.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [props.restore.key]);

  return (
    <div className="map-box">
      <div ref={container} className="map" />
      <div className="map-rotate" role="group" aria-label="Kartendrehung">
        <button type="button" onClick={() => map.current?.rotateTo(0, { duration: 300 })} title="Karte mit Norden nach oben">
          Norden oben
        </button>
        <button
          type="button"
          disabled={!props.cone}
          onClick={() => props.cone && map.current?.rotateTo(props.cone.azimuthDeg, { duration: 300 })}
          title="Karte so drehen, dass die Blickrichtung der Kamera nach oben zeigt"
        >
          Blickrichtung oben
        </button>
      </div>
      <details className="legend">
        <summary>Ebenen und Legende</summary>
        {(Object.keys(LAYERS) as LayerId[]).map((id) => (
          <label key={id} className="check">
            <input
              type="checkbox"
              checked={props.layers[id]}
              onChange={(e) => props.onLayersChange({ ...props.layers, [id]: e.target.checked })}
            />
            {LAYERS[id].label}
          </label>
        ))}
        {props.onlineLayers &&
          ONLINE_LAYER_IDS.map((id) => {
            const layer = ONLINE_LAYERS[id];
            const state = props.onlineLayers![id];
            return (
              <Fragment key={id}>
                <label className="check">
                  <input
                    type="checkbox"
                    checked={isShown(state)}
                    onChange={(e) => {
                      if (e.target.checked && !state.consent) setAsking(id);
                      else {
                        setAsking(null);
                        props.onOnlineLayer(id, e.target.checked);
                      }
                    }}
                  />
                  {layer.label}
                </label>
                {asking === id && !state.consent && (
                  <p className="muted">
                    Diese Ebene lädt Kacheln von <strong>{layer.consent.provider}</strong> ({layer.consent.host}). Der Anbieter sieht dabei,
                    welchen Ausschnitt du anschaust.{" "}
                    <button type="button" onClick={() => props.onOnlineLayer(id, true)}>
                      {layer.activate}
                    </button>
                  </p>
                )}
                {isShown(state) && layer.legend && (
                  <ul>
                    {layer.legend.map((l) => (
                      <li key={l.text}>
                        <span className="swatch" style={{ borderTop: `3px solid ${l.color}` }} />
                        {l.text}
                      </li>
                    ))}
                  </ul>
                )}
                {isShown(state) && <p className="muted">{layer.note}</p>}
              </Fragment>
            );
          })}
        <ul>
          {LEGEND.filter((l) => l.text !== "Objekte aus Plugins" || (props.pluginFeatures ?? []).some((o) => o.features.length > 0)).map((l) => (
            <li key={l.text}>
              <span
                className={l.dot ? "swatch dot" : "swatch"}
                style={l.dot ? { background: l.swatch } : { borderTop: `3px ${l.dashed ? "dashed" : "solid"} ${l.swatch}` }}
              />
              {l.text}
            </li>
          ))}
        </ul>
        {props.layers.coverage && (
          <>
            <ul>
              {COVERAGE_LEGEND.map((l) => (
                <li key={l.kind}>
                  <span className="swatch" style={{ borderTop: `3px solid ${COVERAGE_COLOR[l.kind]}` }} />
                  {l.text}
                </li>
              ))}
            </ul>
            <p className="muted">
              {props.coverage.length === 0
                ? "Noch keine Gebiete geladen. Das Gelände von Copernicus erscheint als gestrichelte Kachel unter «Höhenmodell-Kacheln»."
                : `${props.coverage.length} geladene Gebiete. Das Gelände von Copernicus erscheint als gestrichelte Kachel unter «Höhenmodell-Kacheln».`}
            </p>
          </>
        )}
        <p className="muted">{props.basemapNote}</p>
        <p className="muted">Schummerung und Höhenlinien: lokal aus dem Höhenmodell (Copernicus GLO-30) gerechnet, nur wo Kacheln geladen sind.</p>
      </details>
    </div>
  );
}
