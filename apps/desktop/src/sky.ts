/** Darstellung des Sternhimmels im Sucher (AST-005): Punktgrösse nach Helligkeit, Farbe nach B−V. */

/** Radius in px: hell = gross; −1,5 mag → 4,5 px, 6 mag → 0,7 px. */
export function starRadius(mag: number): number {
  return Math.min(4.5, Math.max(0.6, 3.6 - 0.48 * mag));
}

/** Farbe aus dem Farbindex B−V (blau-weiss bis orange); ohne Wert weiss. */
export function starColor(bv: number | null): string {
  if (bv === null || !Number.isFinite(bv)) return "#ffffff";
  const stops: [number, [number, number, number]][] = [
    [-0.3, [155, 176, 255]],
    [0.0, [202, 215, 255]],
    [0.3, [248, 247, 255]],
    [0.6, [255, 244, 234]],
    [1.0, [255, 221, 180]],
    [1.5, [255, 189, 111]],
    [2.0, [255, 160, 90]],
  ];
  const x = Math.min(2.0, Math.max(-0.3, bv));
  for (let i = 1; i < stops.length; i++) {
    const [b, c] = stops[i]!;
    const [a, d] = stops[i - 1]!;
    if (x <= b) {
      const t = (x - a) / (b - a);
      const mix = d.map((v, k) => Math.round(v + (c[k]! - v) * t));
      return `rgb(${mix.join(",")})`;
    }
  }
  return "rgb(255,160,90)";
}

/** Grenzhelligkeit prüfen und auf eine Stelle runden (−2 … 12 mag). */
export function clampLimitingMagnitude(v: number): number {
  if (!Number.isFinite(v)) return 6;
  return Math.round(Math.min(12, Math.max(-2, v)) * 10) / 10;
}

/** Schwenk-Versatz, der den Sucher auf Azimut/Höhe ausrichtet (relativ zur Grundausrichtung auf Ziel bzw. Mond). */
export function offsetFor(
  current: { azimuthDeg: number; elevationDeg: number },
  offset: { az: number; el: number },
  aim: { azimuthDeg: number; elevationDeg: number },
): { az: number; el: number } {
  const baseAz = current.azimuthDeg - offset.az;
  const baseEl = current.elevationDeg - offset.el;
  const az = ((((aim.azimuthDeg - baseAz) % 360) + 540) % 360) - 180;
  const el = Math.min(89, Math.max(-89, aim.elevationDeg)) - baseEl;
  return { az: Math.round(az * 1000) / 1000, el: Math.round(el * 1000) / 1000 };
}
