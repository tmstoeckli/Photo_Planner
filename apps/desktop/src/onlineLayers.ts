/**
 * Zuschaltbare Online-Ebenen der Karte (P7 Etappen D2 und D3): Luftbild Schweiz von swisstopo und Nachtlichter der NASA.
 * Jede Ebene lädt erst nach eigener Zustimmung; die Angaben stammen aus den WMTS-Capabilities (EPSG:3857).
 */
export type OnlineLayerId = "aerial" | "nightlights";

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
  source: {
    type: "raster";
    tiles: string[];
    tileSize: number;
    maxzoom: number;
    bounds?: [number, number, number, number];
    attribution: string;
  };
}

/** Reihenfolge = Zeichenreihenfolge: die Nachtlichter liegen über dem Luftbild. */
export const ONLINE_LAYERS: Record<OnlineLayerId, OnlineLayer> = {
  aerial: {
    key: "photoplanner.aerial",
    label: "Luftbild Schweiz (swisstopo, online)",
    consent: { provider: "swisstopo", host: "wmts.geo.admin.ch" },
    activate: "Luftbild aktivieren",
    note: "Luftbild: SWISSIMAGE © swisstopo; bei Seen teils «Includes material © Planet». Es verdeckt Flächen und Wege der Grundkarte.",
    opacity: 1,
    source: {
      type: "raster",
      tiles: ["https://wmts.geo.admin.ch/1.0.0/ch.swisstopo.swissimage/default/current/3857/{z}/{x}/{y}.jpeg"],
      tileSize: 256,
      maxzoom: 20,
      // Ausserhalb dieses Rechtecks wird nichts angefragt.
      bounds: [5.140242, 45.398181, 11.47757, 48.230651],
      attribution: "© swisstopo",
    },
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
    source: {
      type: "raster",
      tiles: [
        "https://gibs.earthdata.nasa.gov/wmts/epsg3857/best/VIIRS_Black_Marble/default/2016-01-01/GoogleMapsCompatible_Level8/{z}/{y}/{x}.png",
      ],
      tileSize: 256,
      maxzoom: 8,
      attribution: "NASA GIBS / ESDIS",
    },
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
  return { aerial: state("aerial"), nightlights: state("nightlights") };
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
