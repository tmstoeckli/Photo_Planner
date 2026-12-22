/**
 * Zuschaltbare Online-Ebenen der Karte (P7 Etappen D2 bis D4, P9): Landeskarte und Luftbild Schweiz (swisstopo), Nachtlichter
 * (NASA) und Schutzgebiete (BAFU über swisstopo).
 * Jede Ebene lädt erst nach eigener Zustimmung; die Angaben stammen aus den WMTS-Capabilities (EPSG:3857).
 */
export type OnlineLayerId = "landmap" | "aerial" | "nightlights" | "protected";

export interface RasterSource {
  type: "raster";
  tiles: string[];
  tileSize: number;
  maxzoom: number;
  bounds?: [number, number, number, number];
  attribution: string;
}

export interface OnlineLayer {
  /** Schlüssel für Wahl und Zustimmung (`<key>` und `<key>Consent`), lokal auf dem Gerät. */
  key: string;
  label: string;
  /** Hinweis vor der Zustimmung: Anbieter und Adresse. */
  consent: { provider: string; host: string };
  /** Knopf, mit dem zugestimmt wird. */
  activate: string;
  /** Hinweis in der Legende, solange die Ebene sichtbar ist. */
  note: string;
  opacity: number;
  /** Flächendeckendes Bild: Flächen und Wege der Grundkarte darüber werden ausgeblendet. */
  covers: boolean;
  /** Farben der Ebene, falls sie eine eigene Legende braucht. */
  legend?: { color: string; text: string }[];
  /** Eine oder mehrere Kachelquellen, in Zeichenreihenfolge. */
  sources: RasterSource[];
}

// Ausserhalb dieses Rechtecks wird bei swisstopo nichts angefragt.
const SWISS_BOUNDS: [number, number, number, number] = [5.140242, 45.398181, 11.47757, 48.230651];

const bafu = (layer: string): RasterSource => ({
  type: "raster",
  tiles: [`https://wmts.geo.admin.ch/1.0.0/${layer}/default/current/3857/{z}/{x}/{y}.png`],
  tileSize: 256,
  maxzoom: 18,
  bounds: SWISS_BOUNDS,
  attribution: "© BAFU, Kantone",
});

/** Reihenfolge = Zeichenreihenfolge: Landeskarte zuunterst, Nachtlichter über dem Luftbild, Schutzgebiete zuoberst. */
export const ONLINE_LAYERS: Record<OnlineLayerId, OnlineLayer> = {
  landmap: {
    key: "photoplanner.landmap",
    label: "Landeskarte Schweiz (swisstopo, online)",
    consent: { provider: "swisstopo", host: "wmts.geo.admin.ch" },
    activate: "Landeskarte aktivieren",
    note: "Landeskarte: Pixelkarte farbig © swisstopo. Sie verdeckt Flächen und Wege der Grundkarte.",
    opacity: 1,
    covers: true,
    sources: [
      {
        type: "raster",
        tiles: ["https://wmts.geo.admin.ch/1.0.0/ch.swisstopo.pixelkarte-farbe/default/current/3857/{z}/{x}/{y}.jpeg"],
        tileSize: 256,
        maxzoom: 18,
        bounds: SWISS_BOUNDS,
        attribution: "© swisstopo",
      },
    ],
  },
  aerial: {
    key: "photoplanner.aerial",
    label: "Luftbild Schweiz (swisstopo, online)",
    consent: { provider: "swisstopo", host: "wmts.geo.admin.ch" },
    activate: "Luftbild aktivieren",
    note: "Luftbild: SWISSIMAGE © swisstopo; bei Seen teils «Includes material © Planet». Es verdeckt Flächen und Wege der Grundkarte.",
    opacity: 1,
    covers: true,
    sources: [
      {
        type: "raster",
        tiles: ["https://wmts.geo.admin.ch/1.0.0/ch.swisstopo.swissimage/default/current/3857/{z}/{x}/{y}.jpeg"],
        tileSize: 256,
        maxzoom: 20,
        bounds: SWISS_BOUNDS,
        attribution: "© swisstopo",
      },
    ],
  },
  nightlights: {
    key: "photoplanner.nightlights",
    label: "Nachtlichter 2016 (NASA, online)",
    consent: { provider: "NASA GIBS", host: "gibs.earthdata.nasa.gov" },
    activate: "Nachtlichter aktivieren",
    note:
      "Nachtlichter: «Black Marble» 2016, rund 500 m je Bildpunkt. Zeigt Lichtquellen am Boden, nicht die Himmelshelligkeit. " +
      "We acknowledge the use of imagery provided by services from NASA's Global Imagery Browse Services (GIBS), part of NASA's " +
      "Earth Science Data and Information System (ESDIS).",
    opacity: 0.85,
    covers: true,
    sources: [
      {
        type: "raster",
        tiles: [
          "https://gibs.earthdata.nasa.gov/wmts/epsg3857/best/VIIRS_Black_Marble/default/2016-01-01/GoogleMapsCompatible_Level8/{z}/{y}/{x}.png",
        ],
        tileSize: 256,
        maxzoom: 8,
        attribution: "NASA GIBS / ESDIS",
      },
    ],
  },
  protected: {
    key: "photoplanner.protected",
    label: "Schutzgebiete Schweiz (BAFU, online)",
    consent: { provider: "swisstopo (Daten des BAFU)", host: "wmts.geo.admin.ch" },
    activate: "Schutzgebiete aktivieren",
    note:
      "Wildschutz und Landschaft, nicht vollständig. Die Ebene zeigt, wo Regeln gelten können, nicht welche: vor Ort und beim " +
      "Kanton prüfen (Wegegebot, Zeiten, Drohnenverbot).",
    opacity: 0.8,
    covers: false,
    legend: [
      { color: "#fb3317", text: "Wildruhezonen (rot und gelb)" },
      { color: "#ffaa00", text: "Jagdbanngebiete" },
      { color: "#c500ff", text: "Wasser- und Zugvogelreservate" },
      { color: "#70a864", text: "Nationalpark" },
      { color: "#ffa77f", text: "Moorlandschaften" },
    ],
    sources: [
      bafu("ch.bafu.bundesinventare-moorlandschaften"),
      bafu("ch.bafu.schutzgebiete-schweizerischer_nationalpark"),
      bafu("ch.bafu.bundesinventare-jagdbanngebiete"),
      bafu("ch.bafu.bundesinventare-vogelreservate"),
      bafu("ch.bafu.wrz-wildruhezonen_portal"),
    ],
  },
};

export const ONLINE_LAYER_IDS = Object.keys(ONLINE_LAYERS) as OnlineLayerId[];

export interface OnlineLayerState {
  on: boolean;
  consent: boolean;
}

export type OnlineLayerStates = Record<OnlineLayerId, OnlineLayerState>;

/** Gespeicherte Wahl und Zustimmung. */
export function loadOnlineLayers(storage: Pick<Storage, "getItem">): OnlineLayerStates {
  const state = (id: OnlineLayerId) => ({
    on: storage.getItem(ONLINE_LAYERS[id].key) === "yes",
    consent: storage.getItem(`${ONLINE_LAYERS[id].key}Consent`) === "yes",
  });
  return { landmap: state("landmap"), aerial: state("aerial"), nightlights: state("nightlights"), protected: state("protected") };
}

/** Ein- oder Ausschalten; Einschalten gilt zugleich als Zustimmung. */
export function setOnlineLayer(
  storage: Pick<Storage, "setItem">,
  states: OnlineLayerStates,
  id: OnlineLayerId,
  on: boolean,
): OnlineLayerStates {
  storage.setItem(ONLINE_LAYERS[id].key, on ? "yes" : "no");
  if (on) storage.setItem(`${ONLINE_LAYERS[id].key}Consent`, "yes");
  return { ...states, [id]: { on, consent: on || states[id].consent } };
}

/** Zustimmung zum Anbieter, ohne die Ebene der Karte einzuschalten (3D-Szene). */
export function grantConsent(storage: Pick<Storage, "setItem">, states: OnlineLayerStates, id: OnlineLayerId): OnlineLayerStates {
  storage.setItem(`${ONLINE_LAYERS[id].key}Consent`, "yes");
  return { ...states, [id]: { ...states[id], consent: true } };
}

/** Ob die Ebene angezeigt (und damit geladen) werden darf. */
export const isShown = (s: OnlineLayerState) => s.on && s.consent;

/**
 * Ebenen der Grundkarte, die über einer Bildebene lägen und sie verdecken würden: alles oberhalb von `above`
 * ausser den Beschriftungen.
 */
export function coveringLayers(base: { id: string; type: string }[], above: string | undefined): string[] {
  const from = above === undefined ? base.length : base.findIndex((l) => l.id === above);
  return from < 0 ? [] : base.slice(from).filter((l) => l.type !== "symbol").map((l) => l.id);
}
