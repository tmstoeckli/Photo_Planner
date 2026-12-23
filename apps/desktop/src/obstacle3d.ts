/**
 * Gebäude, Bewuchs und Oberfläche der 3D-Szene (VIS-003, ADR-0051): Binärformat aus dem Kern und daraus Dreiecke im Three-Rahmen
 * (x = Ost, y = oben, z = Süd). Die Lage aller Ecken kommt fertig aus dem Kern; hier wird nur verbunden.
 */
import { ShapeUtils, Vector2 } from "three";

export interface ObstacleSolids {
  /** Wände und Dächer als Dreiecke (je 9 Zahlen). */
  buildings: Float32Array;
  vegetation: Float32Array;
  /** Oberfläche (swisstopo) als Dreiecke, je 9 Zahlen. */
  surface: Float32Array;
  buildingCount: number;
  /** Gebäude mit angenommener Höhe. */
  estimatedCount: number;
}

/** Liest die Binärantwort von `obstacle_mesh_3d`. */
export function parseObstacleMesh(buffer: ArrayBuffer): ObstacleSolids {
  const view = new DataView(buffer);
  let offset = 0;
  const u32 = () => {
    const v = view.getUint32(offset, true);
    offset += 4;
    return v;
  };
  const floats = (count: number) => {
    const out = new Float32Array(buffer.slice(offset, offset + 4 * count));
    if (out.length !== count) throw new Error("Hindernisse: Antwort zu kurz");
    offset += 4 * count;
    return out;
  };
  const buildingCount = u32();
  const vegetationVertices = u32();
  const surfaceVertices = u32();
  const triangles: number[] = [];
  let estimatedCount = 0;
  for (let b = 0; b < buildingCount; b++) {
    const n = u32();
    if (u32() !== 0) estimatedCount++;
    const base = floats(3 * n);
    const top = floats(3 * n);
    const push = (from: Float32Array, i: number) => triangles.push(from[3 * i] ?? 0, from[3 * i + 1] ?? 0, -(from[3 * i + 2] ?? 0));
    for (let i = 0; i < n; i++) {
      const j = (i + 1) % n;
      push(base, i);
      push(base, j);
      push(top, j);
      push(base, i);
      push(top, j);
      push(top, i);
    }
    const outline = Array.from({ length: n }, (_, i) => new Vector2(top[3 * i] ?? 0, top[3 * i + 2] ?? 0));
    for (const face of ShapeUtils.triangulateShape(outline, [])) for (const i of face) push(top, i);
  }
  const vegetation = floats(3 * vegetationVertices);
  for (let i = 2; i < vegetation.length; i += 3) vegetation[i] = -(vegetation[i] ?? 0);
  const surface = floats(3 * surfaceVertices);
  for (let i = 2; i < surface.length; i += 3) surface[i] = -(surface[i] ?? 0);
  if (offset !== buffer.byteLength) throw new Error("Hindernisse: Aufbau der Antwort stimmt nicht");
  return { buildings: Float32Array.from(triangles), vegetation, surface, buildingCount, estimatedCount };
}
