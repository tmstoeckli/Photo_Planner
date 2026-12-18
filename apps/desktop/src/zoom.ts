/**
 * Vergrössern und Verschieben einer Zeichnung (Sucher, Sichtlinie) wie bei der Karte: nur Darstellung, die
 * berechneten Werte ändern sich nicht. Zustand: Massstab `s` (≥ 1) und linke obere Ecke `x`, `y` des sichtbaren
 * Ausschnitts in Zeichnungseinheiten. Abbildung: Bildschirm = (Zeichnung − Ecke) · s. Der Ausschnitt bleibt immer
 * innerhalb der Zeichnung (Breite `w`, Höhe `h`).
 */

export interface Zoom {
  s: number;
  x: number;
  y: number;
}

export const NO_ZOOM: Zoom = { s: 1, x: 0, y: 0 };
export const MAX_ZOOM = 40;

/** Ausschnitt in die Zeichnung zurückholen, Massstab auf 1 … MAX_ZOOM begrenzen. */
export function clampZoom(z: Zoom, w: number, h: number): Zoom {
  const s = Math.min(MAX_ZOOM, Math.max(1, Number.isFinite(z.s) ? z.s : 1));
  const maxX = w - w / s;
  const maxY = h - h / s;
  return { s, x: Math.min(maxX, Math.max(0, z.x)), y: Math.min(maxY, Math.max(0, z.y)) };
}

/** Um den Faktor `f` vergrössern, der Punkt (px, py) in Bildschirmeinheiten der Zeichnung bleibt stehen. */
export function zoomAt(z: Zoom, f: number, px: number, py: number, w: number, h: number): Zoom {
  const s = Math.min(MAX_ZOOM, Math.max(1, z.s * f));
  const cx = z.x + px / z.s;
  const cy = z.y + py / z.s;
  return clampZoom({ s, x: cx - px / s, y: cy - py / s }, w, h);
}

/** Um (dx, dy) Bildschirmeinheiten verschieben (Ziehen nach rechts zeigt mehr von links). */
export function panBy(z: Zoom, dx: number, dy: number, w: number, h: number): Zoom {
  return clampZoom({ s: z.s, x: z.x - dx / z.s, y: z.y - dy / z.s }, w, h);
}

/** Abbildung Zeichnung → Bildschirm. */
export const zx = (z: Zoom, x: number) => (x - z.x) * z.s;
export const zy = (z: Zoom, y: number) => (y - z.y) * z.s;
/** Abbildung Bildschirm → Zeichnung. */
export const unzx = (z: Zoom, x: number) => z.x + x / z.s;
export const unzy = (z: Zoom, y: number) => z.y + y / z.s;

/** Faktor je Mausrad-Ereignis (Zeilen oder Pixel); 100 px ≈ eine Stufe von 1,25. */
export function wheelFactor(deltaY: number, deltaMode: number): number {
  const px = deltaMode === 1 ? deltaY * 33 : deltaMode === 2 ? deltaY * 400 : deltaY;
  return Math.pow(1.25, -px / 100);
}

export const isZoomed = (z: Zoom) => z.s > 1.0001;
