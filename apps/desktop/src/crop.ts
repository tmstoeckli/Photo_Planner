/**
 * Beschnittrahmen im Sucher (Gestaltungs-Etappe G2): ein späterer Beschnitt des Fotos, kleiner als das Bildfeld der
 * Brennweite. Lage und Grösse als Anteile des Bildfelds (0 … 1, links oben = 0). Nur Darstellung und Export; die
 * berechneten Lagen im Sucher ändern sich nicht.
 */

export type CropRatio = "free" | "1:1" | "4:5" | "5:4" | "3:2" | "2:3" | "16:9" | "9:16";
export const CROP_RATIOS: ReadonlyArray<readonly [CropRatio, string]> = [
  ["free", "frei"],
  ["1:1", "1:1"],
  ["4:5", "4:5 hoch"],
  ["5:4", "5:4 quer"],
  ["3:2", "3:2 quer"],
  ["2:3", "2:3 hoch"],
  ["16:9", "16:9 quer"],
  ["9:16", "9:16 hoch"],
];

export interface Crop {
  ratio: CropRatio;
  x: number;
  y: number;
  w: number;
  h: number;
}

export const MIN_CROP = 0.05;

/** Seitenverhältnis Breite/Höhe des Beschnitts in Bildpunkten (null = frei). */
export function ratioValue(r: CropRatio): number | null {
  if (r === "free") return null;
  const [a, b] = r.split(":").map(Number);
  return a! / b!;
}

/**
 * Rahmen in das Bildfeld einpassen; bei festem Seitenverhältnis bleibt die Breite (oder, wenn die Höhe nicht reicht,
 * die Höhe) massgebend. `frameAspect` = Breite/Höhe des Bildfelds.
 */
export function fitCrop(c: Crop, frameAspect: number): Crop {
  const r = ratioValue(c.ratio);
  let w = Math.min(1, Math.max(MIN_CROP, c.w));
  let h = Math.min(1, Math.max(MIN_CROP, c.h));
  if (r !== null) {
    // Anteile: (w · Bildbreite) / (h · Bildhöhe) = r  →  h = w · frameAspect / r.
    h = (w * frameAspect) / r;
    if (h > 1) {
      h = 1;
      w = r / frameAspect;
    }
    if (h < MIN_CROP) {
      h = MIN_CROP;
      w = (h * r) / frameAspect;
    }
  }
  const x = Math.min(1 - w, Math.max(0, c.x));
  const y = Math.min(1 - h, Math.max(0, c.y));
  return { ratio: c.ratio, x, y, w, h };
}

/** Grösster mittiger Rahmen mit dem Seitenverhältnis (Vorgabe beim Einschalten). */
export function centeredCrop(ratio: CropRatio, frameAspect: number, scale = 0.8): Crop {
  const c = fitCrop({ ratio, x: 0, y: 0, w: scale, h: scale }, frameAspect);
  return { ...c, x: (1 - c.w) / 2, y: (1 - c.h) / 2 };
}

export type Handle = "move" | "nw" | "ne" | "sw" | "se";

/** Rahmen verschieben oder an einer Ecke ziehen; d = Verschiebung in Anteilen des Bildfelds. */
export function dragCrop(c: Crop, handle: Handle, dx: number, dy: number, frameAspect: number): Crop {
  if (handle === "move") return fitCrop({ ...c, x: c.x + dx, y: c.y + dy }, frameAspect);
  const left = handle === "nw" || handle === "sw";
  const top = handle === "nw" || handle === "ne";
  const r = ratioValue(c.ratio);
  let w = c.w + (left ? -dx : dx);
  let h = c.h + (top ? -dy : dy);
  if (r !== null) h = (w * frameAspect) / r;
  w = Math.min(1, Math.max(MIN_CROP, w));
  const fixed = fitCrop({ ...c, w, h, x: 0, y: 0 }, frameAspect);
  // Die gegenüberliegende Ecke bleibt stehen.
  const right = c.x + c.w;
  const bottom = c.y + c.h;
  const x = left ? right - fixed.w : c.x;
  const y = top ? bottom - fixed.h : c.y;
  return fitCrop({ ...fixed, x, y }, frameAspect);
}

export interface CropInfo {
  /** Brennweite mit gleichem Bildwinkel über die Breite des Beschnitts (mittig) [mm]. */
  equivalentFocalMm: number;
  /** Bildwinkel des Beschnitts (mittig) [°]. */
  horizontalDeg: number;
  verticalDeg: number;
  /** Pixel des Beschnitts, wenn das Kameraprofil die Pixelzahl kennt. */
  pixels: { wide: number; high: number; megapixels: number } | null;
}

export function cropInfo(
  c: Crop,
  focalMm: number,
  fov: { horizontalDeg: number; verticalDeg: number },
  sensorPixels: { wide: number; high: number } | null,
): CropInfo {
  const deg = (frac: number, full: number) => (2 * Math.atan(frac * Math.tan(((full / 2) * Math.PI) / 180)) * 180) / Math.PI;
  const wide = sensorPixels ? Math.round(c.w * sensorPixels.wide) : 0;
  const high = sensorPixels ? Math.round(c.h * sensorPixels.high) : 0;
  return {
    equivalentFocalMm: focalMm / c.w,
    horizontalDeg: deg(c.w, fov.horizontalDeg),
    verticalDeg: deg(c.h, fov.verticalDeg),
    pixels: sensorPixels ? { wide, high, megapixels: (wide * high) / 1e6 } : null,
  };
}

export function parseCrop(raw: string | null): Crop | null {
  if (!raw) return null;
  try {
    const v = JSON.parse(raw) as Partial<Crop>;
    if (!CROP_RATIOS.some(([r]) => r === v.ratio)) return null;
    const n = (x: unknown) => (typeof x === "number" && Number.isFinite(x) ? x : null);
    const [x, y, w, h] = [n(v.x), n(v.y), n(v.w), n(v.h)];
    if (x === null || y === null || w === null || h === null) return null;
    return { ratio: v.ratio as CropRatio, x, y, w, h };
  } catch {
    return null;
  }
}
