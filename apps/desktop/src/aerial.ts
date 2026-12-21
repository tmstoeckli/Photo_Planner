/**
 * Luftbild Schweiz (SWISSIMAGE, P7 Etappe D2): Kacheln von swisstopo, nur online und erst nach Zustimmung.
 * Die Angaben stammen aus den WMTS-Capabilities (EPSG:3857).
 */
export const AERIAL_KEY = "photoplanner.aerial";
export const AERIAL_CONSENT_KEY = "photoplanner.aerialConsent";

export const AERIAL_SOURCE = {
  type: "raster" as const,
  tiles: ["https://wmts.geo.admin.ch/1.0.0/ch.swisstopo.swissimage/default/current/3857/{z}/{x}/{y}.jpeg"],
  tileSize: 256,
  maxzoom: 20,
  // Ausserhalb dieses Rechtecks wird nichts angefragt.
  bounds: [5.140242, 45.398181, 11.47757, 48.230651] as [number, number, number, number],
  attribution: "© swisstopo",
};

/**
 * Ebenen der Grundkarte, die über dem Luftbild lägen und es verdecken würden: alles oberhalb von `above`
 * ausser den Beschriftungen.
 */
export function coveringLayers(base: { id: string; type: string }[], above: string | undefined): string[] {
  const from = above === undefined ? base.length : base.findIndex((l) => l.id === above);
  return from < 0 ? [] : base.slice(from).filter((l) => l.type !== "symbol").map((l) => l.id);
}
