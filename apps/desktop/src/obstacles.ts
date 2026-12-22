/**
 * Hindernis-Ebenen Gebäude und Bewuchs (TER-004, P3 Etappe 5): reine Hilfsfunktionen für Anzeige und Texte.
 * Gerechnet wird im Kern; hier wird nur gezeichnet und beschriftet.
 */
import type { Blocker, Coverage, ObstacleOptions, ObstaclePoint } from "./api.ts";
import { DEFAULT_OBSTACLE_OPTIONS } from "./api.ts";

export const COVERAGE_TEXT: Record<Coverage, string> = {
  NONE: "keine Daten",
  PARTIAL: "teilweise erfasst",
  COMPLETE: "erfasst",
};

export const BLOCKER_TEXT: Record<Blocker, string> = {
  TERRAIN: "Gelände",
  BUILDING: "Gebäude",
  VEGETATION: "Bewuchs",
  SURFACE: "Oberfläche (Gebäude oder Bäume)",
};

/** Optionen aus gespeichertem JSON; Unbekanntes fällt auf die Vorgabe (beide Ebenen ein) zurück. */
export function parseObstacleOptions(raw: string | null): ObstacleOptions {
  try {
    const o = JSON.parse(raw ?? "{}") as Partial<Record<keyof ObstacleOptions, unknown>>;
    return {
      buildings: typeof o.buildings === "boolean" ? o.buildings : DEFAULT_OBSTACLE_OPTIONS.buildings,
      vegetation: typeof o.vegetation === "boolean" ? o.vegetation : DEFAULT_OBSTACLE_OPTIONS.vegetation,
      surface: typeof o.surface === "boolean" ? o.surface : DEFAULT_OBSTACLE_OPTIONS.surface,
    };
  } catch {
    return { ...DEFAULT_OBSTACLE_OPTIONS };
  }
}

/**
 * Zerlegt eine Kante in zusammenhängende Linienzüge: Punkte ohne Hindernis (−90°) und Sprünge im Azimut
 * um mehr als 1,5 Schritte trennen.
 */
export function obstacleRuns<T extends { azimuthDeg: number; elevationDeg: number }>(points: T[], stepDeg: number): T[][] {
  const runs: T[][] = [];
  let cur: T[] = [];
  let prev: T | null = null;
  for (const p of points) {
    if (p.elevationDeg <= -89) {
      if (cur.length) runs.push(cur);
      cur = [];
      prev = null;
      continue;
    }
    const gap = prev !== null && Math.abs((((p.azimuthDeg - prev.azimuthDeg) % 360) + 540) % 360 - 180) > stepDeg * 1.5;
    if (gap && cur.length) {
      runs.push(cur);
      cur = [];
    }
    cur.push(p);
    prev = p;
  }
  if (cur.length) runs.push(cur);
  return runs;
}

/** Hinderniskante bei einem Azimut (nächster Punkt des Rasters) oder `null`. */
export function obstacleAt(points: ObstaclePoint[], stepDeg: number, azimuthDeg: number): ObstaclePoint | null {
  const n = points.length;
  if (n === 0) return null;
  const i = ((Math.round((((azimuthDeg % 360) + 360) % 360) / stepDeg) % n) + n) % n;
  const p = points[i]!;
  return p.elevationDeg > -89 ? p : null;
}

/**
 * Kurztext zu einer Kante, z. B. «Gebäude 12,4° (230 m, 25 m hoch, geschätzt)». `unsure` beschreibt einen
 * unsicheren Punkt: bei Gebäuden «geschätzt» (Höhe angenommen), bei Bewuchs «Lage unsicher» (näher als 50 m).
 */
export function edgeText(label: string, p: ObstaclePoint | null, unsure = "geschätzt"): string {
  if (!p) return `${label}: keine Kante`;
  const f = (v: number, d: number) => v.toLocaleString("de-CH", { minimumFractionDigits: d, maximumFractionDigits: d });
  return `${label} ${f(p.elevationDeg, 1)}° (${f(p.distanceM, 0)} m, ${f(p.heightM, 0)} m hoch${p.estimated ? `, ${unsure}` : ""})`;
}
