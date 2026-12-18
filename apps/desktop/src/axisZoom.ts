/**
 * Zoom auf einer waagrechten Achse (Gestaltungs-Etappe G2): Horizont 360° (Azimut) und Zeitleiste (Uhrzeit). Der
 * sichtbare Bereich ist ein Fenster [from, from + span] in Anteilen der ganzen Achse (0 … 1); nur Darstellung.
 */

export interface AxisWindow {
  from: number;
  span: number;
}

export const FULL: AxisWindow = { from: 0, span: 1 };

export function clampWindow(w: AxisWindow, minSpan: number): AxisWindow {
  const span = Math.min(1, Math.max(minSpan, Number.isFinite(w.span) ? w.span : 1));
  return { from: Math.min(1 - span, Math.max(0, Number.isFinite(w.from) ? w.from : 0)), span };
}

/** Um den Faktor `f` vergrössern (> 1) oder verkleinern; die Stelle `at` (0 … 1 der Anzeige) bleibt stehen. */
export function zoomAxis(w: AxisWindow, f: number, at: number, minSpan: number): AxisWindow {
  const pos = w.from + at * w.span;
  const span = Math.min(1, Math.max(minSpan, w.span / f));
  return clampWindow({ from: pos - at * span, span }, minSpan);
}

/** Um `d` (Anteil der Anzeigebreite) verschieben; Ziehen nach rechts zeigt mehr von links. */
export function panAxis(w: AxisWindow, d: number, minSpan: number): AxisWindow {
  return clampWindow({ from: w.from - d * w.span, span: w.span }, minSpan);
}

/** Anteil der ganzen Achse → Anteil der Anzeige (ausserhalb < 0 oder > 1). */
export const toView = (w: AxisWindow, f: number) => (f - w.from) / w.span;
/** Anteil der Anzeige → Anteil der ganzen Achse. */
export const fromView = (w: AxisWindow, v: number) => w.from + v * w.span;

export const isZoomedAxis = (w: AxisWindow) => w.span < 0.9999;

/**
 * Teilstriche: grösster Schritt aus `steps` (absteigend, in Achseneinheiten), mit dem höchstens `max` Striche in
 * das Fenster fallen. `total` = Länge der ganzen Achse in denselben Einheiten.
 */
export function tickStep(w: AxisWindow, total: number, steps: number[], max = 12): number {
  const visible = w.span * total;
  let best = steps[0]!;
  for (const s of steps) if (visible / s <= max) best = s;
  return best;
}
