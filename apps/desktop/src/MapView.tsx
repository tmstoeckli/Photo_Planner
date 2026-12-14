/**
 * Europakarte (GEO-001, ADR-0010): MapLibre GL mit OSM-Vektorkacheln von OpenFreeMap.
 *
 * Die Karte lädt Kacheln aus dem Netz. Sie wird erst nach ausdrücklicher Zustimmung aktiviert
 * (SEC-001): Der Kartenanbieter erfährt dabei, welcher Kartenausschnitt angezeigt wird.
 * Ohne Zustimmung bleibt die Anwendung offline nutzbar (Koordinaten von Hand eingeben).
 */
import { useEffect, useRef } from "react";
import { Map as MapLibreMap, NavigationControl, ScaleControl, setWorkerUrl, type GeoJSONSource, type MapMouseEvent } from "maplibre-gl";
import type { Feature as GeoFeature, FeatureCollection, Geometry } from "geojson";
import "maplibre-gl/dist/maplibre-gl.css";
// MapLibre 6 lädt seinen Web-Worker aus einer eigenen Datei. Vite muss sie als Asset mitliefern,
// sonst bleiben Vektorkacheln und eigene Ebenen leer (nur Rasterschummerung sichtbar).
import workerUrl from "maplibre-gl/dist/maplibre-gl-worker.mjs?url";
import type { BodyView, TileInfo } from "./api.ts";

setWorkerUrl(workerUrl);

export const MAP_STYLE_URL = "https://tiles.openfreemap.org/styles/liberty";
const EUROPE_CENTER: [number, number] = [8.2, 46.8];

export interface MapPoint {
  latitudeDeg: number;
  longitudeDeg: number;
}

interface Props {
  observer: MapPoint | null;
  target: MapPoint | null;
  bodies: BodyView[];
  tiles: TileInfo[];
  onPick: (p: MapPoint) => void;
}

type Feature = GeoFeature<Geometry, Record<string, unknown>>;

/** Punkt in `distanceM` Entfernung entlang `azimuthDeg` (Kugelnäherung, nur für die Kartendarstellung). */
function destination(p: MapPoint, azimuthDeg: number, distanceM: number): [number, number] {
  const r = 6_371_000;
  const d = distanceM / r;
  const az = (azimuthDeg * Math.PI) / 180;
  const lat1 = (p.latitudeDeg * Math.PI) / 180;
  const lon1 = (p.longitudeDeg * Math.PI) / 180;
  const lat2 = Math.asin(Math.sin(lat1) * Math.cos(d) + Math.cos(lat1) * Math.sin(d) * Math.cos(az));
  const lon2 = lon1 + Math.atan2(Math.sin(az) * Math.sin(d) * Math.cos(lat1), Math.cos(d) - Math.sin(lat1) * Math.sin(lat2));
  return [(lon2 * 180) / Math.PI, (lat2 * 180) / Math.PI];
}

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
  const { observer, target } = props;
  if (observer && target) {
    features.push({
      type: "Feature",
      properties: { kind: "sight" },
      geometry: {
        type: "LineString",
        coordinates: [
          [observer.longitudeDeg, observer.latitudeDeg],
          [target.longitudeDeg, target.latitudeDeg],
        ],
      },
    });
  }
  if (observer) {
    for (const b of props.bodies) {
      features.push({
        type: "Feature",
        properties: { kind: b.body },
        geometry: {
          type: "LineString",
          coordinates: [[observer.longitudeDeg, observer.latitudeDeg], destination(observer, b.azimuthDeg, 25_000)],
        },
      });
    }
    features.push({
      type: "Feature",
      properties: { kind: "observer" },
      geometry: { type: "Point", coordinates: [observer.longitudeDeg, observer.latitudeDeg] },
    });
  }
  if (target) {
    features.push({
      type: "Feature",
      properties: { kind: "target" },
      geometry: { type: "Point", coordinates: [target.longitudeDeg, target.latitudeDeg] },
    });
  }
  return { type: "FeatureCollection", features };
}

export function MapView(props: Props) {
  const container = useRef<HTMLDivElement>(null);
  const map = useRef<MapLibreMap | null>(null);
  const ready = useRef(false);
  const onPick = useRef(props.onPick);
  onPick.current = props.onPick;

  useEffect(() => {
    if (!container.current) return;
    const m = new MapLibreMap({
      container: container.current,
      style: MAP_STYLE_URL,
      center: props.observer ? [props.observer.longitudeDeg, props.observer.latitudeDeg] : EUROPE_CENTER,
      zoom: props.observer ? 11 : 5,
      attributionControl: { compact: false },
    });
    m.addControl(new NavigationControl({ visualizePitch: false }), "top-right");
    m.addControl(new ScaleControl({ unit: "metric" }), "bottom-left");
    m.on("click", (e: MapMouseEvent) => onPick.current({ latitudeDeg: e.lngLat.lat, longitudeDeg: e.lngLat.lng }));
    m.on("load", () => {
      m.addSource("plan", { type: "geojson", data: overlay(props) });
      m.addLayer({
        id: "tiles",
        type: "line",
        source: "plan",
        filter: ["==", ["get", "kind"], "tile"],
        paint: { "line-color": "#6b6b6b", "line-dasharray": [2, 2], "line-width": 1 },
      });
      m.addLayer({
        id: "sight",
        type: "line",
        source: "plan",
        filter: ["==", ["get", "kind"], "sight"],
        paint: { "line-color": "#1f2a44", "line-width": 2 },
      });
      m.addLayer({
        id: "bodies",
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
        id: "points",
        type: "circle",
        source: "plan",
        filter: ["in", ["get", "kind"], ["literal", ["observer", "target"]]],
        paint: {
          "circle-radius": 7,
          "circle-color": ["match", ["get", "kind"], "observer", "#1f6feb", "#c0392b"],
          "circle-stroke-color": "#ffffff",
          "circle-stroke-width": 2,
        },
      });
      ready.current = true;
    });
    map.current = m;
    return () => {
      ready.current = false;
      m.remove();
      map.current = null;
    };
    // Karte nur einmal anlegen; Daten werden im nächsten Effekt nachgeführt.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    const m = map.current;
    if (!m || !ready.current) return;
    (m.getSource("plan") as GeoJSONSource | undefined)?.setData(overlay(props));
  });

  return <div ref={container} className="map" />;
}
