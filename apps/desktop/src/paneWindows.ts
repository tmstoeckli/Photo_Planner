/**
 * Freie Fensteranordnung (Gestaltungs-Etappe G3): Sucher, Sichtlinie, Horizont und Zeitleiste lassen sich als eigenes
 * Fenster lösen. Gerechnet wird nur im Hauptfenster; es schickt den Fenstern ihre Daten als Ereignis
 * («pane-state») und bekommt Bedienungen zurück («pane-action»). Lage und Grösse der Fenster und welche gelöst sind,
 * stehen im lokalen Speicher (gemeinsam für alle Fenster der App) und werden beim Start wiederhergestellt.
 *
 * Der reine Teil (Speichern, Lage auf einem Bildschirm) ist ohne Tauri getestet; die Fensterfunktionen gibt es nur in
 * der App (im Browser bleibt alles im Hauptfenster).
 */

export type PaneKind = "viewfinder" | "los" | "horizon" | "timeline" | "scene" | "photo" | "weather" | "map";

export const PANE_KINDS: PaneKind[] = ["viewfinder", "los", "horizon", "timeline", "scene", "photo", "weather", "map"];

export const PANE_TITLE: Record<PaneKind, string> = {
  viewfinder: "Sucher",
  los: "Sichtlinie",
  horizon: "Horizont 360°",
  timeline: "Zeitleiste",
  scene: "3D-Szene",
  photo: "Foto-Overlay",
  weather: "Wetter",
  map: "Karte",
};

/** Lage und Grösse in logischen Pixeln (wie `screenX` im Browser). */
export interface Geometry {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface PanePrefs {
  open: PaneKind[];
  geo: Partial<Record<PaneKind, Geometry>>;
}

export const PANES_KEY = "photoplanner.panes.v1";

export const DEFAULT_SIZE: Record<PaneKind, { w: number; h: number }> = {
  viewfinder: { w: 900, h: 680 },
  los: { w: 760, h: 420 },
  horizon: { w: 1100, h: 520 },
  timeline: { w: 1100, h: 360 },
  scene: { w: 1000, h: 700 },
  photo: { w: 1100, h: 760 },
  weather: { w: 900, h: 760 },
  map: { w: 1200, h: 800 },
};

const isKind = (v: unknown): v is PaneKind => typeof v === "string" && (PANE_KINDS as string[]).includes(v);
const isNum = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v);

export function parsePanePrefs(raw: string | null): PanePrefs {
  const out: PanePrefs = { open: [], geo: {} };
  if (!raw) return out;
  let v: unknown;
  try {
    v = JSON.parse(raw);
  } catch {
    return out;
  }
  if (!v || typeof v !== "object") return out;
  const o = v as { open?: unknown; geo?: unknown };
  if (Array.isArray(o.open)) out.open = [...new Set(o.open.filter(isKind))];
  if (o.geo && typeof o.geo === "object") {
    for (const [k, g] of Object.entries(o.geo as Record<string, unknown>)) {
      if (!isKind(k) || !g || typeof g !== "object") continue;
      const { x, y, w, h } = g as Record<string, unknown>;
      if (isNum(x) && isNum(y) && isNum(w) && isNum(h) && w >= 200 && h >= 150) out.geo[k] = { x, y, w, h };
    }
  }
  return out;
}

export function readPanePrefs(): PanePrefs {
  return parsePanePrefs(localStorage.getItem(PANES_KEY));
}

export function writePanePrefs(p: PanePrefs): void {
  localStorage.setItem(PANES_KEY, JSON.stringify(p));
}

export function withOpen(p: PanePrefs, kind: PaneKind, open: boolean): PanePrefs {
  const set = p.open.filter((k) => k !== kind);
  return { ...p, open: open ? [...set, kind] : set };
}

export function withGeometry(p: PanePrefs, kind: PaneKind, g: Geometry): PanePrefs {
  return { ...p, geo: { ...p.geo, [kind]: g } };
}

/** Bildschirm in logischen Pixeln. */
export interface Screen {
  x: number;
  y: number;
  w: number;
  h: number;
}

/**
 * Lage für ein Fenster: die gespeicherte, wenn ihre Titelleiste (obere 40 px, mindestens 100 px breit) auf einem der
 * Bildschirme liegt; sonst rechts neben dem Hauptfenster bzw. auf dessen Bildschirm eingepasst.
 */
export function placeWindow(saved: Geometry | undefined, size: { w: number; h: number }, screens: Screen[], main: Geometry): Geometry {
  if (saved) {
    const visible = screens.some((s) => {
      const left = Math.max(saved.x, s.x);
      const right = Math.min(saved.x + saved.w, s.x + s.w);
      return right - left >= 100 && saved.y >= s.y && saved.y + 40 <= s.y + s.h;
    });
    if (visible) return saved;
  }
  const w = saved?.w ?? size.w;
  const h = saved?.h ?? size.h;
  const home = screens.find((s) => main.x + main.w / 2 >= s.x && main.x + main.w / 2 < s.x + s.w) ?? screens[0] ?? { x: 0, y: 0, w: 1920, h: 1080 };
  // Rechts neben dem Hauptfenster, wenn dort Platz ist; sonst rechts im Hauptfenster.
  let x = main.x + main.w + 8;
  if (!screens.some((s) => x >= s.x && x + w <= s.x + s.w)) x = main.x + main.w - w - 24;
  const y = Math.max(home.y, Math.min(main.y + 40, home.y + home.h - Math.min(h, home.h)));
  return { x: Math.round(Math.max(home.x, x)), y: Math.round(y), w, h };
}

/** Fenster-Label in Tauri. */
export const paneLabel = (kind: PaneKind) => `pane-${kind}`;

/** Ansicht dieses Fensters aus der Adresse (`#pane=sucher`), sonst `null` (Hauptfenster). */
export function paneFromHash(hash: string): PaneKind | null {
  const m = /^#pane=([a-z]+)$/.exec(hash);
  return m && isKind(m[1]) ? m[1] : null;
}

export const inTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** Ist der Punkt (Bildschirm, logisch) ausserhalb des Fensterinhalts? (Kopfzeile über den Rand gezogen.) */
export function outsideWindow(clientX: number, clientY: number, width: number, height: number, margin = 0): boolean {
  return clientX < -margin || clientY < -margin || clientX > width + margin || clientY > height + margin;
}
