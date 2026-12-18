/**
 * Umgebung im Sucher (G2, nach dem Handtest): Der Sucher kann mehr zeigen als das Bildfeld der gewählten Brennweite.
 * Gerechnet wird dann eine zweite Szene mit kürzerer «Umgebungsbrennweite» und derselben Ausrichtung; ein Rahmen in
 * der Mitte zeigt das Bildfeld der gewählten Brennweite. Nur Darstellung: Kamera-Kombination, Export, Tabellen und
 * alle anderen Werte bleiben bei der gewählten Brennweite.
 */
import type { CameraRig } from "@photoplanner/contracts";
import type { Crop } from "./crop.ts";

const RAD = Math.PI / 180;

/** Grösster horizontaler Bildwinkel der Umgebung (Lochkamera wird darüber stark verzerrt). */
export const WIDE_MAX_HFOV_DEG = 120;

/**
 * Kürzeste Umgebungsbrennweite: so, dass der horizontale Bildwinkel höchstens 120° beträgt. `focalMm` und
 * `hFovDeg` gehören zur gewählten Brennweite (Bildwinkel aus dem Kern).
 */
export function minWideFocal(focalMm: number, hFovDeg: number): number {
  return (focalMm * Math.tan((hFovDeg / 2) * RAD)) / Math.tan((WIDE_MAX_HFOV_DEG / 2) * RAD);
}

/**
 * Nächste Umgebungsbrennweite nach einem Zoomschritt (`factor` > 1 = vergrössern). `null` = keine Umgebung (die
 * gewählte Brennweite ist erreicht).
 */
export function stepWideFocal(current: number | null, factor: number, focalMm: number, minMm: number): number | null {
  const next = (current ?? focalMm) * factor;
  if (next >= focalMm * 0.999) return null;
  return Math.max(minMm, Math.min(focalMm, next));
}

/** Rahmen der gewählten Brennweite in der Umgebung: Anteil von Breite und Höhe der Zeichnung (mittig). */
export function frameFraction(
  real: { horizontalDeg: number; verticalDeg: number },
  wide: { horizontalDeg: number; verticalDeg: number },
): { w: number; h: number } {
  const t = (d: number) => Math.tan((d / 2) * RAD);
  return { w: Math.min(1, t(real.horizontalDeg) / t(wide.horizontalDeg)), h: Math.min(1, t(real.verticalDeg) / t(wide.verticalDeg)) };
}

/**
 * Kamera-Kombination für die Umgebung: gleiche Kamera, kürzere Brennweite, ohne Verzeichnung und Fokus-Breathing (die
 * gelten nur für die gewählte Brennweite).
 */
export function wideRig(rig: CameraRig, focalMm: number): CameraRig {
  const { distortion: _d, focusBreathing: _b, focusDistanceM: _f, ...rest } = rig;
  return { ...rest, focalLengthMm: focalMm };
}

/** Beschnitt (Anteile des Bildfelds) in Anteile der Umgebung umrechnen. */
export function cropInView(c: Crop, f: { w: number; h: number }): Crop {
  return { ...c, x: (1 - f.w) / 2 + c.x * f.w, y: (1 - f.h) / 2 + c.y * f.h, w: c.w * f.w, h: c.h * f.h };
}
