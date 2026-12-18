/**
 * Tauri-Seite der freien Fensteranordnung (G3): Fenster öffnen, schliessen und nach vorne holen (Hauptfenster);
 * Lage merken und Ereignisse senden/empfangen (beide Seiten). Nur in der App; im Browser tun die Funktionen nichts.
 */
import { emitTo } from "@tauri-apps/api/event";
import { availableMonitors, getCurrentWindow } from "@tauri-apps/api/window";
import { WebviewWindow, getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import {
  DEFAULT_SIZE,
  PANE_TITLE,
  inTauri,
  paneLabel,
  placeWindow,
  readPanePrefs,
  withGeometry,
  writePanePrefs,
  type Geometry,
  type PaneKind,
  type Screen,
} from "./paneWindows.ts";

/** Bildschirme in logischen Pixeln. */
async function screens(): Promise<Screen[]> {
  const ms = await availableMonitors();
  return ms.map((m) => ({
    x: m.position.x / m.scaleFactor,
    y: m.position.y / m.scaleFactor,
    w: m.size.width / m.scaleFactor,
    h: m.size.height / m.scaleFactor,
  }));
}

/** Lage und Grösse des Hauptfensters (logisch). */
async function mainGeometry(): Promise<Geometry> {
  const w = getCurrentWindow();
  const [pos, size, f] = await Promise.all([w.outerPosition(), w.innerSize(), w.scaleFactor()]);
  return { x: pos.x / f, y: pos.y / f, w: size.width / f, h: size.height / f };
}

/**
 * Ansicht als eigenes Fenster öffnen (oder das offene nach vorne holen). `at` = gewünschte linke obere Ecke
 * (Kopfzeile über den Rand gezogen); sonst gespeicherte Lage bzw. neben dem Hauptfenster. `onClosed` meldet das
 * Schliessen (durch die Benutzerin oder den Benutzer bzw. `closePane`).
 */
export async function openPane(kind: PaneKind, onClosed: () => void, at?: { x: number; y: number }): Promise<void> {
  if (!inTauri()) return;
  const label = paneLabel(kind);
  const existing = await WebviewWindow.getByLabel(label);
  if (existing) {
    await existing.setFocus();
    return;
  }
  const saved = readPanePrefs().geo[kind];
  const size = saved ? { w: saved.w, h: saved.h } : DEFAULT_SIZE[kind];
  const geo = at ? { x: at.x, y: at.y, w: size.w, h: size.h } : placeWindow(saved, size, await screens(), await mainGeometry());
  const win = new WebviewWindow(label, {
    url: `index.html#pane=${kind}`,
    title: `${PANE_TITLE[kind]} – PhotoPlanner Pro`,
    x: Math.round(geo.x),
    y: Math.round(geo.y),
    width: Math.round(geo.w),
    height: Math.round(geo.h),
    minWidth: 360,
    minHeight: 240,
  });
  void win.once("tauri://destroyed", () => onClosed());
  void win.once("tauri://error", () => onClosed());
}

export async function closePane(kind: PaneKind): Promise<void> {
  if (!inTauri()) return;
  const w = await WebviewWindow.getByLabel(paneLabel(kind));
  if (w) await w.close();
}

/** Im gelösten Fenster: Lage und Grösse beim Verschieben und Ändern merken. */
export async function trackGeometry(kind: PaneKind): Promise<() => void> {
  if (!inTauri()) return () => {};
  const w = getCurrentWindow();
  let t: ReturnType<typeof setTimeout> | undefined;
  const save = () => {
    clearTimeout(t);
    t = setTimeout(() => {
      void Promise.all([w.outerPosition(), w.innerSize(), w.scaleFactor()]).then(([pos, size, f]) => {
        writePanePrefs(withGeometry(readPanePrefs(), kind, { x: pos.x / f, y: pos.y / f, w: size.width / f, h: size.height / f }));
      });
    }, 300);
  };
  const un = await Promise.all([w.onMoved(save), w.onResized(save)]);
  save();
  return () => un.forEach((u) => u());
}

/** Hauptfenster → Fenster: Daten der Ansicht. */
export function sendState(kind: PaneKind, state: unknown): void {
  if (inTauri()) void emitTo(paneLabel(kind), "pane-state", state);
}

/** Fenster → Hauptfenster: Bedienung. */
export function sendAction(kind: PaneKind, action: unknown): void {
  if (inTauri()) void emitTo("main", "pane-action", { kind, action });
}

/** Fenster → Hauptfenster: «bin bereit, bitte Daten schicken». */
export function sendReady(kind: PaneKind): void {
  if (inTauri()) void emitTo("main", "pane-ready", { kind });
}

/** Ereignis an dieses Fenster empfangen. */
export async function listenHere<T>(event: string, handler: (payload: T) => void): Promise<() => void> {
  if (!inTauri()) return () => {};
  return getCurrentWebviewWindow().listen<T>(event, (e) => handler(e.payload));
}
