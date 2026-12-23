/**
 * Kartenfläche (Online-Zustimmung, Online- oder Offline-Grundkarte, Ebenen und Punkte). Wird im Hauptfenster und im
 * gelösten Kartenfenster (P5, Mehrmonitor) gleich verwendet: alles, was die Karte zeigt, steht in `MapAreaState`
 * (als Ereignis übertragbar), Bedienungen laufen über die Rückrufe.
 */
import type { BodyView, TileInfo } from "./api.ts";
import { MapView, MAP_STYLE_URL, type MapCone, type MapMarker, type MapPoint, type MapShape, type PluginMapOverlay, type SearchOverlay, type SightLine } from "./MapView.tsx";
import { offlineStyle, tileBase, type BasemapMode, type BBox, type CoverageArea, type OfflineStatus } from "./offline.ts";
import type { OnlineLayerId, OnlineLayerStates } from "./onlineLayers.ts";
import type { LayerId, MapViewState } from "./project.ts";

/** Was die Karte zeigt (Hauptfenster → Kartenfenster). */
export interface MapAreaState {
  basemapMode: BasemapMode;
  /** Zustimmung zur Online-Karte. */
  consent: boolean;
  /** Online-Ebenen: Wahl und Zustimmung je Anbieter. */
  onlineLayers: OnlineLayerStates;
  basemap: Pick<OfflineStatus, "basemapBounds" | "basemapMaxZoom" | "glyphs"> | null;
  /** Gebiete der installierten Pakete (Ebene «Geladene Gebiete»). */
  coverage: CoverageArea[];
  search: SearchOverlay;
  observers: MapMarker[];
  targets: MapMarker[];
  activeObserverId: string | null;
  viewTargetId: string | null;
  sightLines: SightLine[];
  /** Sichtkegel der Kamera (GEO-004). */
  cone: MapCone | null;
  bodies: BodyView[];
  tiles: TileInfo[];
  shapes: MapShape[];
  layers: Record<LayerId, boolean>;
  restore: { key: number; view: MapViewState | null };
  /** Objekte aus Karten-Plugins (auf Knopfdruck geholt). */
  pluginFeatures: PluginMapOverlay[];
}

/** Bedienungen der Karte. */
export interface MapAreaActions {
  onConsent: () => void;
  /** Einschalten gilt zugleich als Zustimmung. */
  onOnlineLayer: (id: OnlineLayerId, on: boolean) => void;
  onBounds: (b: BBox) => void;
  onLayersChange: (layers: Record<LayerId, boolean>) => void;
  onViewChange: (view: MapViewState) => void;
  onPick: (p: MapPoint) => void;
  /** `aim`: Griff des Sichtkegels gezogen; `p` liegt in der gewünschten Blickrichtung. */
  onMove: (kind: "observer" | "target" | "shape" | "aim", id: string, p: MapPoint) => void;
}

export function MapArea({ state: st, actions }: { state: MapAreaState; actions: MapAreaActions }) {
  const basemap = st.basemap ?? { basemapBounds: [], basemapMaxZoom: null, glyphs: false };
  const online = st.basemapMode === "online";
  return (
    <div className="map-wrap">
      {st.consent || st.basemapMode === "offline" ? (
        <MapView
          key={online ? "online" : `offline-${JSON.stringify([basemap.basemapBounds, basemap.basemapMaxZoom, basemap.glyphs])}`}
          mapStyle={online ? MAP_STYLE_URL : offlineStyle(basemap)}
          basemapNote={
            online
              ? "Grundkarte: OpenStreetMap über OpenFreeMap, online (Quellenangabe unten rechts)."
              : "Grundkarte: Offline-Paket (OpenStreetMap über Protomaps), ohne Netz. Ausserhalb der Pakete bleibt sie leer."
          }
          onlineLayers={online ? st.onlineLayers : null}
          onOnlineLayer={actions.onOnlineLayer}
          localTiles={tileBase()}
          onBounds={actions.onBounds}
          search={st.search}
          observers={st.observers}
          targets={st.targets}
          activeObserverId={st.activeObserverId}
          viewTargetId={st.viewTargetId}
          sightLines={st.sightLines}
          cone={st.cone}
          bodies={st.bodies}
          tiles={st.tiles}
          shapes={st.shapes}
          coverage={st.coverage}
          layers={st.layers}
          onLayersChange={actions.onLayersChange}
          restore={st.restore}
          pluginFeatures={st.pluginFeatures}
          onViewChange={actions.onViewChange}
          onPick={actions.onPick}
          onMove={actions.onMove}
        />
      ) : (
        <div className="map consent">
          <p>
            Die Karte lädt Kartenkacheln von <strong>OpenFreeMap</strong> ({new URL(MAP_STYLE_URL).host}). Der Anbieter sieht dabei, welchen
            Kartenausschnitt du anschaust. Ohne Karte kannst du Koordinaten links von Hand eingeben oder unter «Offline-Pakete» die Grundkarte
            «Offline aus Paketen» wählen (kein Netz).
          </p>
          <button type="button" onClick={actions.onConsent}>
            Online-Karte aktivieren
          </button>
        </div>
      )}
    </div>
  );
}
