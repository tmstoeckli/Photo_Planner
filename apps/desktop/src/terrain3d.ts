/**
 * Reine Hilfen der 3D-Szene (VIS-003, ADR-0038): Binärformat des Geländegitters, Dreiecksliste, Richtungen und Licht.
 * Keine Rechnung des Kerns wird hier ersetzt: Lagen der Gitterecken, Sonne und Mond kommen fertig aus dem Kern.
 * Rahmen: x = Ost, y = oben, z = Süd (= −Nord), damit die Kamera ohne Drehung nach Norden schaut (Three.js blickt nach −z).
 */

export interface TerrainMesh {
  rings: number;
  azimuthSteps: number;
  /** Anzahl Ecken ohne Höhendaten. */
  missing: number;
  cameraHeightM: number;
  ringDistanceM: Float32Array;
  /** (Ost, oben, Nord) je Ecke, relativ zur Kamera; NaN = keine Daten. */
  positions: Float32Array;
  /** (Breite, Länge) [°] je Ecke. */
  geo: Float32Array;
}

const HEADER_BYTES = 16;

/** Liest die Binärantwort von `terrain_mesh_3d`. */
export function parseTerrainMesh(buffer: ArrayBuffer): TerrainMesh {
  if (buffer.byteLength < HEADER_BYTES) throw new Error("Geländegitter: Antwort zu kurz");
  const head = new DataView(buffer);
  const rings = head.getUint32(0, true);
  const azimuthSteps = head.getUint32(4, true);
  const missing = head.getUint32(8, true);
  const cameraHeightM = head.getFloat32(12, true);
  const vertices = rings * azimuthSteps;
  const geoStart = HEADER_BYTES + 4 * rings + 12 * vertices;
  const expected = geoStart + 8 * vertices;
  if (rings < 2 || azimuthSteps < 3 || buffer.byteLength !== expected) {
    throw new Error("Geländegitter: Aufbau der Antwort stimmt nicht");
  }
  return {
    rings,
    azimuthSteps,
    missing,
    cameraHeightM,
    ringDistanceM: new Float32Array(buffer.slice(HEADER_BYTES, HEADER_BYTES + 4 * rings)),
    positions: new Float32Array(buffer.slice(HEADER_BYTES + 4 * rings, geoStart)),
    geo: new Float32Array(buffer.slice(geoStart)),
  };
}

/** Ecken im Three-Rahmen (Süd statt Nord); NaN-Ecken bleiben NaN. */
export function threePositions(mesh: TerrainMesh): Float32Array {
  const out = new Float32Array(mesh.positions);
  for (let i = 2; i < out.length; i += 3) out[i] = -(out[i] ?? 0);
  return out;
}

const finiteVertex = (p: Float32Array, v: number) =>
  Number.isFinite(p[3 * v]) && Number.isFinite(p[3 * v + 1]) && Number.isFinite(p[3 * v + 2]);

/** Dreiecke (gegen den Uhrzeigersinn von oben gesehen = Normale nach oben); Vierecke mit fehlenden Ecken entfallen. */
export function meshIndices(mesh: TerrainMesh): Uint32Array {
  const { rings, azimuthSteps: n, positions } = mesh;
  // Vorab in voller Grösse: beim feinen Gitter sind es fast eine Million Dreiecke.
  const out = new Uint32Array(6 * n * Math.max(0, rings - 1));
  let used = 0;
  for (let i = 0; i + 1 < rings; i++) {
    for (let j = 0; j < n; j++) {
      const a = i * n + j;
      const b = i * n + ((j + 1) % n);
      const c = (i + 1) * n + j;
      const d = (i + 1) * n + ((j + 1) % n);
      if (![a, b, c, d].every((v) => finiteVertex(positions, v))) continue;
      out[used++] = a;
      out[used++] = b;
      out[used++] = c;
      out[used++] = b;
      out[used++] = d;
      out[used++] = c;
    }
  }
  return out.slice(0, used);
}

/**
 * Dreiecksfächer vom Mittelpunkt (Index `center`, ausserhalb der Gitterecken) zum innersten Ring; füllt das Loch unter
 * der Kamera. Normale nach oben; Dreiecke mit fehlenden Ecken entfallen.
 */
export function fanIndices(mesh: TerrainMesh, center: number): Uint32Array {
  const n = mesh.azimuthSteps;
  const out: number[] = [];
  for (let j = 0; j < n; j++) {
    const a = j;
    const b = (j + 1) % n;
    if (finiteVertex(mesh.positions, a) && finiteVertex(mesh.positions, b)) out.push(center, b, a);
  }
  return Uint32Array.from(out);
}

/** Einheitsvektor (Ost, oben, Nord) für Azimut und Höhe in Grad. */
export function direction(azimuthDeg: number, elevationDeg: number): [number, number, number] {
  const az = (azimuthDeg * Math.PI) / 180;
  const el = (elevationDeg * Math.PI) / 180;
  return [Math.cos(el) * Math.sin(az), Math.sin(el), Math.cos(el) * Math.cos(az)];
}

export type TwilightPhase = "Tag" | "bürgerliche Dämmerung" | "nautische Dämmerung" | "astronomische Dämmerung" | "Nacht";

/** Dämmerungsstufe nach der Sonnenhöhe (Mitte der Scheibe, ohne Refraktion der Grenzen). */
export function twilightPhase(sunElevationDeg: number): TwilightPhase {
  if (sunElevationDeg > -0.833) return "Tag";
  if (sunElevationDeg > -6) return "bürgerliche Dämmerung";
  if (sunElevationDeg > -12) return "nautische Dämmerung";
  if (sunElevationDeg > -18) return "astronomische Dämmerung";
  return "Nacht";
}

export interface Lighting {
  phase: TwilightPhase;
  /** Himmel am Zenit / am Horizont (Hex). */
  skyTop: string;
  skyHorizon: string;
  /** Sonnenlicht (0 bis 1) und seine Farbe. */
  sunIntensity: number;
  sunColor: string;
  /** Mondlicht (0 bis 0.15). */
  moonIntensity: number;
  /** Umgebungslicht (0 bis 1). */
  ambient: number;
}

const clamp01 = (v: number) => Math.min(1, Math.max(0, v));
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
const hex = (rgb: [number, number, number]) =>
  `#${rgb.map((v) => Math.round(clamp01(v / 255) * 255).toString(16).padStart(2, "0")).join("")}`;
const mix = (a: [number, number, number], b: [number, number, number], t: number): [number, number, number] => [
  lerp(a[0], b[0], t),
  lerp(a[1], b[1], t),
  lerp(a[2], b[2], t),
];

/**
 * Licht und Himmelsfarbe aus den Höhen von Sonne und Mond (scheinbare Höhe aus dem Kern). Eine Näherung für die
 * Anschauung (Fotorealismus ist laut Pflichtenheft eine Näherung): Die Lage von Sonne und Mond ist exakt, die Farben nicht.
 * Der Mond liefert ein festes, schwaches Licht; die Phase fliesst nicht ein.
 */
export function lighting(sunElevationDeg: number, moonElevationDeg: number | null): Lighting {
  const e = sunElevationDeg;
  const day = clamp01((e + 4) / 14); // 0 bei −4°, 1 ab +10°
  const dusk = clamp01((e + 18) / 14); // 0 bei −18°, 1 bei −4°
  type Rgb = [number, number, number];
  // Zenit- und Horizontfarbe je Zustand.
  const night = { top: [6, 9, 24] as Rgb, hor: [16, 22, 44] as Rgb };
  const twi = { top: [40, 60, 110] as Rgb, hor: [230, 140, 90] as Rgb };
  const noon = { top: [70, 130, 210] as Rgb, hor: [170, 205, 235] as Rgb };
  const base = e < -4 ? mix(night.top, twi.top, dusk) : mix(twi.top, noon.top, day);
  const horizon = e < -4 ? mix(night.hor, twi.hor, dusk) : mix(twi.hor, noon.hor, day);
  const low = clamp01(1 - e / 12); // Sonne tief → warmes Licht
  const moonUp = moonElevationDeg !== null && moonElevationDeg > 0 && e < -4;
  return {
    phase: twilightPhase(e),
    skyTop: hex(base),
    skyHorizon: hex(horizon),
    sunIntensity: e > -0.833 ? clamp01(0.25 + e / 25) * 1.1 : 0,
    sunColor: hex(mix([255, 255, 245], [255, 170, 110], e > 0 ? low : 1)),
    moonIntensity: moonUp ? 0.15 * clamp01(moonElevationDeg / 10) : 0,
    ambient: 0.12 + 0.5 * day + 0.12 * dusk,
  };
}

/** Sichtweiten zur Wahl [km] (meteorologische Sichtweite nach Koschmieder). */
export const VISIBILITY_KM = [150, 60, 20, 5] as const;

/** Schwächung je Meter zur Sichtweite: bei der Sichtweite bleiben 2 % Kontrast (β = 3,912 / V). */
export const extinctionPerM = (visibilityKm: number) => 3.912 / (visibilityKm * 1000);

type Rgb = [number, number, number];
const rgb = (color: string): Rgb => [1, 3, 5].map((i) => parseInt(color.slice(i, i + 2), 16)) as Rgb;

export interface Sky {
  /** Farbe am Horizont, zugleich Dunstfarbe (Hex). */
  haze: string;
  /** Himmelsfarbe (Hex) in Richtung `dir` = (Ost, oben, Nord). */
  color: (dir: Rgb) => string;
}

/**
 * Himmel mit Hof um die Sonne, Abendrot auf der Sonnenseite und Dunst je nach Sichtweite. Eine Näherung für die
 * Anschauung, kein Strahlungstransport; die Richtung der Sonne ist die berechnete.
 */
export function sky(light: Lighting, sunAzimuthDeg: number, sunElevationDeg: number, visibilityKm: number): Sky {
  const thick = clamp01((60 - visibilityKm) / 55); // 0 ab 60 km, 1 bei 5 km
  const grey = (c: Rgb, t: number): Rgb => {
    const l = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
    return mix(c, [l, l, l], t);
  };
  const horizon = grey(rgb(light.skyHorizon), 0.6 * thick);
  const top = mix(rgb(light.skyTop), horizon, 0.75 * thick);
  const sun = direction(sunAzimuthDeg, sunElevationDeg);
  const sunColor = rgb(light.sunColor);
  const e = sunElevationDeg;
  const halo = clamp01((e + 6) / 8) * (1 - 0.7 * thick);
  const glow = clamp01(1 - Math.abs(e + 1) / 11) * (1 - 0.7 * thick); // Dämmerungsfarben um Sonnenauf- und -untergang
  return {
    haze: hex(horizon),
    color: (dir) => {
      const up = clamp01(dir[1]);
      let c = mix(horizon, top, Math.sqrt(up));
      const flat = Math.hypot(dir[0], dir[2]) * Math.hypot(sun[0], sun[2]);
      const side = flat > 1e-9 ? (dir[0] * sun[0] + dir[2] * sun[2]) / flat : 0;
      const low = (1 - up) ** 4;
      c = mix(c, [255, 125, 55], 0.8 * glow * low * Math.max(0, side) ** 2);
      c = mix(c, [105, 110, 150], 0.7 * glow * low * Math.max(0, -side));
      const toSun = Math.max(0, dir[0] * sun[0] + dir[1] * sun[1] + dir[2] * sun[2]);
      c = mix(c, sunColor, halo * (0.6 * toSun ** 200 + 0.25 * toSun ** 12));
      return hex(c);
    },
  };
}

/** Eine Zeile mit den Kamera-Angaben der Ansicht «Sucher» (für die Prüfung gegen den 2D-Sucher). */
export function viewText(azimuthDeg: number, elevationDeg: number, verticalFovDeg: number, rollDeg: number): string {
  const f = (v: number, d = 1) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });
  return `Azimut ${f(azimuthDeg)}°, Höhe ${f(elevationDeg)}°, Roll ${f(rollDeg)}°, Bildwinkel vertikal ${f(verticalFovDeg)}°`;
}
