/**
 * Kamera mit der Maus ausrichten (Gestaltungs-Etappe G2): Ziehen im Sucher ändert Schwenk und Neigung so, dass das
 * Bild der Maus folgt; mit Shift dreht Ziehen um die Bildmitte (Roll). Zusätzlich die Vorschau, solange der Kern
 * die neue Szene noch rechnet (nur Darstellung). Koordinaten in Zeichnungseinheiten des Suchers (ohne Zoom),
 * Bildmitte (w/2, h/2), Bildwinkel horizontal `hFovDeg` (Lochkamera).
 */

const RAD = Math.PI / 180;

export interface DragView {
  w: number;
  h: number;
  hFovDeg: number;
  /** Drehung der Kamera um die optische Achse; positiv = im Uhrzeigersinn (Horizont rechts höher). */
  rollDeg: number;
  /** Höhe der Blickrichtung (für die Umrechnung Bildwinkel → Azimut). */
  elevationDeg: number;
}

/** Brennweite in Zeichnungseinheiten. */
const focalUnits = (v: DragView) => v.w / 2 / Math.tan((v.hFovDeg / 2) * RAD);

/** Lage relativ zur Bildmitte, zerlegt in «waagrecht» und «nach oben» bezüglich des Horizonts (Roll berücksichtigt). */
function worldAxes(v: DragView, p: [number, number]): [number, number] {
  const dx = p[0] - v.w / 2;
  const dy = p[1] - v.h / 2;
  const r = v.rollDeg * RAD;
  // Waagrechte im Bild: (cos r, −sin r); «oben»: (−sin r, −cos r) (Bildschirm-y nach unten).
  return [dx * Math.cos(r) - dy * Math.sin(r), -dx * Math.sin(r) - dy * Math.cos(r)];
}

/** Änderung von Schwenk (Azimut) und Neigung, damit der Bildinhalt von `a` nach `b` mitwandert. */
export function panTilt(v: DragView, a: [number, number], b: [number, number]): { dAzDeg: number; dElDeg: number } {
  const f = focalUnits(v);
  const [ha, ua] = worldAxes(v, a);
  const [hb, ub] = worldAxes(v, b);
  const horiz = (Math.atan(hb / f) - Math.atan(ha / f)) / RAD;
  const up = (Math.atan(ub / f) - Math.atan(ua / f)) / RAD;
  const cosEl = Math.max(0.2, Math.cos(v.elevationDeg * RAD));
  // Inhalt nach rechts → Kamera nach links; Inhalt nach oben → Kamera nach unten.
  return { dAzDeg: -horiz / cosEl, dElDeg: -up };
}

/** Änderung des Rolls beim Drehen um die Bildmitte von `a` nach `b` (Inhalt dreht mit der Maus). */
export function rollDelta(v: DragView, a: [number, number], b: [number, number]): number {
  const c = [v.w / 2, v.h / 2];
  const ta = Math.atan2(a[1] - c[1]!, a[0] - c[0]!);
  const tb = Math.atan2(b[1] - c[1]!, b[0] - c[0]!);
  // Bildschirmwinkel wächst im Uhrzeigersinn; Inhalt im Uhrzeigersinn = Kamera gegen den Uhrzeigersinn.
  return -wrap180((tb - ta) / RAD);
}

export const wrap180 = (d: number) => ((((d + 180) % 360) + 360) % 360) - 180;

/**
 * Vorschau, solange die Szene noch die alte Ausrichtung zeigt: Verschiebung (Zeichnungseinheiten) und Drehung [°]
 * des Bildinhalts um die Bildmitte. `d…` = gewünschte minus gezeichnete Ausrichtung.
 */
export function previewShift(v: DragView, dAzDeg: number, dElDeg: number, dRollDeg: number): { dx: number; dy: number; rotateDeg: number } {
  const f = focalUnits(v);
  const cosEl = Math.max(0.2, Math.cos(v.elevationDeg * RAD));
  const h = -f * Math.tan(wrap180(dAzDeg) * cosEl * RAD);
  const u = -f * Math.tan(dElDeg * RAD);
  const r = v.rollDeg * RAD;
  return {
    dx: h * Math.cos(r) - u * Math.sin(r),
    dy: -h * Math.sin(r) - u * Math.cos(r),
    rotateDeg: -dRollDeg,
  };
}
