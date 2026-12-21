/**
 * Luftbild auf dem Gelände der 3D-Szene (VIS-003, P8 Etappe V1, ADR-0049): welche SWISSIMAGE-Kacheln nötig sind und
 * wo jede Gitterecke in diesem Bild liegt. Die Lage der Ecken (Breite, Länge) kommt aus dem Kern.
 */
import { ONLINE_LAYERS } from "./onlineLayers.ts";

/** Fern- und Nahbild: höchstens so viele Kacheln je Seite (256 px, also höchstens 3072 px). */
export const MAX_TILES_PER_SIDE = 12;
/** Bis zu diesem Abstand gilt das schärfere Nahbild [m]. */
export const NEAR_RADIUS_M = 2500;
const MAX_ZOOM = 18;
const METERS_PER_DEGREE = 111_320;

export interface TilePlan {
  z: number;
  x0: number;
  y0: number;
  nx: number;
  ny: number;
}

export const tileX = (lonDeg: number, z: number) => ((lonDeg + 180) / 360) * 2 ** z;
export const tileY = (latDeg: number, z: number) => ((1 - Math.asinh(Math.tan((latDeg * Math.PI) / 180)) / Math.PI) / 2) * 2 ** z;

/** Feinster Zoom, bei dem das Quadrat um den Standort mit höchstens [`MAX_TILES_PER_SIDE`] Kacheln je Seite auskommt. */
export function tilePlan(latDeg: number, lonDeg: number, radiusM: number): TilePlan {
  const dLat = radiusM / METERS_PER_DEGREE;
  const dLon = radiusM / (METERS_PER_DEGREE * Math.cos((latDeg * Math.PI) / 180));
  for (let z = MAX_ZOOM; ; z--) {
    const x0 = Math.floor(tileX(lonDeg - dLon, z));
    const y0 = Math.floor(tileY(latDeg + dLat, z));
    const nx = Math.floor(tileX(lonDeg + dLon, z)) - x0 + 1;
    const ny = Math.floor(tileY(latDeg - dLat, z)) - y0 + 1;
    if (z === 0 || (nx <= MAX_TILES_PER_SIDE && ny <= MAX_TILES_PER_SIDE)) return { z, x0, y0, nx, ny };
  }
}

/** Kacheln des Plans, die im Gebiet von SWISSIMAGE liegen (ausserhalb wird nichts angefragt). */
export function tilesToLoad(plan: TilePlan): { x: number; y: number; url: string }[] {
  const source = ONLINE_LAYERS.aerial.sources[0];
  const template = source?.tiles[0];
  const bounds = source?.bounds;
  if (!template || !bounds) return [];
  const [west, south, east, north] = bounds;
  const out: { x: number; y: number; url: string }[] = [];
  for (let y = plan.y0; y < plan.y0 + plan.ny; y++) {
    for (let x = plan.x0; x < plan.x0 + plan.nx; x++) {
      const inside = x + 1 > tileX(west, plan.z) && x < tileX(east, plan.z) && y + 1 > tileY(north, plan.z) && y < tileY(south, plan.z);
      if (inside) out.push({ x, y, url: template.replace("{z}", String(plan.z)).replace("{x}", String(x)).replace("{y}", String(y)) });
    }
  }
  return out;
}

/**
 * Bildkoordinaten je Ecke (u nach Osten, v nach Norden, 0…1 über das Kachelrechteck); `geo` = (Breite, Länge) je Ecke,
 * `center` = Standort für die zusätzliche Ecke unter der Kamera (am Ende).
 */
export function textureUv(geo: Float32Array, center: { latitudeDeg: number; longitudeDeg: number }, plan: TilePlan): Float32Array {
  const n = geo.length / 2;
  const out = new Float32Array(2 * (n + 1));
  const put = (i: number, lat: number, lon: number) => {
    out[2 * i] = (tileX(lon, plan.z) - plan.x0) / plan.nx;
    out[2 * i + 1] = 1 - (tileY(lat, plan.z) - plan.y0) / plan.ny;
  };
  for (let i = 0; i < n; i++) put(i, geo[2 * i] ?? 0, geo[2 * i + 1] ?? 0);
  put(n, center.latitudeDeg, center.longitudeDeg);
  return out;
}

/** Teilt die Dreiecke in nah (alle Ecken bis `nearM`) und fern; die Mittelecke (Index = Ecken des Gitters) ist nah. */
export function splitIndices(
  indices: Uint32Array,
  azimuthSteps: number,
  ringDistanceM: Float32Array,
  nearM: number,
): { near: Uint32Array; far: Uint32Array } {
  const vertices = azimuthSteps * ringDistanceM.length;
  const distance = (v: number) => (v >= vertices ? 0 : (ringDistanceM[Math.floor(v / azimuthSteps)] ?? 0));
  const near = new Uint32Array(indices.length);
  const far = new Uint32Array(indices.length);
  let nearUsed = 0;
  let farUsed = 0;
  for (let i = 0; i + 2 < indices.length; i += 3) {
    const a = indices[i] ?? 0;
    const b = indices[i + 1] ?? 0;
    const c = indices[i + 2] ?? 0;
    if (Math.max(distance(a), distance(b), distance(c)) <= nearM) {
      near[nearUsed++] = a;
      near[nearUsed++] = b;
      near[nearUsed++] = c;
    } else {
      far[farUsed++] = a;
      far[farUsed++] = b;
      far[farUsed++] = c;
    }
  }
  return { near: near.slice(0, nearUsed), far: far.slice(0, farUsed) };
}

function loadTile(url: string): Promise<HTMLImageElement | null> {
  return new Promise((resolve) => {
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onload = () => resolve(img);
    img.onerror = () => resolve(null);
    img.src = url;
  });
}

/** Setzt die Kacheln zu einem Bild zusammen; `failed` zählt Kacheln, die nicht kamen. */
export async function composeTexture(plan: TilePlan, stale: () => boolean): Promise<{ canvas: HTMLCanvasElement; loaded: number; failed: number } | null> {
  const canvas = document.createElement("canvas");
  canvas.width = plan.nx * 256;
  canvas.height = plan.ny * 256;
  const ctx = canvas.getContext("2d");
  if (!ctx) return null;
  ctx.fillStyle = "#6f7a62";
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  const queue = tilesToLoad(plan);
  let loaded = 0;
  let failed = 0;
  const worker = async () => {
    for (let t = queue.shift(); t && !stale(); t = queue.shift()) {
      const img = await loadTile(t.url);
      if (img) {
        ctx.drawImage(img, (t.x - plan.x0) * 256, (t.y - plan.y0) * 256, 256, 256);
        loaded++;
      } else failed++;
    }
  };
  await Promise.all(Array.from({ length: 6 }, worker));
  return stale() ? null : { canvas, loaded, failed };
}
