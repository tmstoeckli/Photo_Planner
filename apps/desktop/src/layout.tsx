/**
 * Oberfläche (P2 Etappe 5): Farbschema hell/dunkel/Rotlicht (UX-002), ein-/ausklappbare Seitenleiste
 * und Abschnitte (UX-001) und ein eigener Bestätigungsdialog statt der hellen Systemdialoge.
 * Einstellungen liegen lokal (localStorage) und werden nach einem Neustart wiederhergestellt.
 * Gestaltungs-Etappe G1: Arbeitsbereiche über die Navigationsleiste oben und zwei verschiebbare Trennlinien im
 * Bereich «Planen»: unter der Karte (Höhe der Karte) und unter Sucher/Sichtlinie (deren Höhe). Höhen in Prozent der
 * Fensterhöhe; zusammen dürfen sie mehr als ein Fenster ergeben (die Seite scrollt dann).
 */
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";

export type Theme = "system" | "light" | "dark" | "red";
export const THEMES: ReadonlyArray<readonly [Theme, string]> = [
  ["system", "System"],
  ["light", "Hell"],
  ["dark", "Dunkel"],
  ["red", "Rotlicht"],
];

export type Workspace = "plan" | "sky" | "search" | "calc" | "project" | "settings";
export const WORKSPACES: ReadonlyArray<readonly [Workspace, string, string]> = [
  ["plan", "Planen", "Karte, Sucher, Sichtlinie, Zeitleiste und Horizont 360°"],
  ["sky", "Himmel", "Sonne und Mond, Finsternisse, Himmelsqualität"],
  ["search", "Rückwärtssuche", "Termin- und Standortsuche"],
  ["calc", "Rechner", "Fotorechner: Schärfentiefe, Belichtung, Astro, Panorama, Zeitraffer"],
  ["project", "Projekt", "Varianten, Fotoeinsätze, Vergleich Standorte × Ziele"],
  ["settings", "Einstellungen", "Geräteprofile, Höhenmodell, Offline-Pakete, Refraktion, Farbschema"],
];

/** Höhe von Karte bzw. Sucher/Sichtlinie in Prozent der Fensterhöhe. */
export const PANE_MIN = 15;
export const PANE_MAX = 150;

export interface LayoutPrefs {
  theme: Theme;
  sidebarHidden: boolean;
  /** Eingeklappte Abschnitte (IDs). */
  folded: string[];
  workspace: Workspace;
  /** Höhe der Karte in Prozent der Fensterhöhe (Planen, Rückwärtssuche). */
  mapVh: number;
  /** Höhe von Sucher und Sichtlinie in Prozent der Fensterhöhe (Planen). */
  viewerVh: number;
  /** Breite der Seitenleiste in Pixeln (G2). */
  sidebarPx: number;
}

export const SIDEBAR_MIN = 220;
export const SIDEBAR_MAX = 640;
export const clampSidebar = (v: number) => Math.round(Math.min(SIDEBAR_MAX, Math.max(SIDEBAR_MIN, v)));

export const LAYOUT_KEY = "photoplanner.layout.v1";
export const DEFAULT_PREFS: LayoutPrefs = {
  theme: "system",
  sidebarHidden: false,
  folded: [],
  workspace: "plan",
  mapVh: 50,
  viewerVh: 45,
  sidebarPx: 320,
};

export const clampPane = (v: number) => Math.min(PANE_MAX, Math.max(PANE_MIN, v));
const paneValue = (v: unknown, fallback: number) => (typeof v === "number" && Number.isFinite(v) ? clampPane(v) : fallback);

/** Liest gespeicherte Einstellungen; Unbekanntes oder Defektes fällt auf die Vorgabe zurück. */
export function parsePrefs(raw: string | null): LayoutPrefs {
  if (!raw) return DEFAULT_PREFS;
  try {
    const v = JSON.parse(raw) as Partial<LayoutPrefs>;
    return {
      theme: THEMES.some(([t]) => t === v.theme) ? (v.theme as Theme) : DEFAULT_PREFS.theme,
      sidebarHidden: v.sidebarHidden === true,
      folded: Array.isArray(v.folded) ? v.folded.filter((x): x is string => typeof x === "string").slice(0, 100) : [],
      // «offline» war bis G1 ein eigener Bereich und liegt seit G2 in den Einstellungen.
      workspace:
        (v.workspace as string) === "offline"
          ? "settings"
          : WORKSPACES.some(([w]) => w === v.workspace)
            ? (v.workspace as Workspace)
            : DEFAULT_PREFS.workspace,
      mapVh: paneValue(v.mapVh, DEFAULT_PREFS.mapVh),
      viewerVh: paneValue(v.viewerVh, DEFAULT_PREFS.viewerVh),
      sidebarPx: typeof v.sidebarPx === "number" && Number.isFinite(v.sidebarPx) ? clampSidebar(v.sidebarPx) : DEFAULT_PREFS.sidebarPx,
    };
  } catch {
    return DEFAULT_PREFS;
  }
}

/** Tatsächlich angewandtes Schema («System» folgt der Einstellung des Betriebssystems). */
export function resolveTheme(theme: Theme, systemDark: boolean): "light" | "dark" | "red" {
  return theme === "system" ? (systemDark ? "dark" : "light") : theme;
}

function load(): LayoutPrefs {
  try {
    return parsePrefs(localStorage.getItem(LAYOUT_KEY));
  } catch {
    return DEFAULT_PREFS;
  }
}

interface LayoutApi {
  prefs: LayoutPrefs;
  setTheme: (t: Theme) => void;
  toggleSidebar: () => void;
  setWorkspace: (w: Workspace) => void;
  setPaneHeight: (pane: "map" | "viewer", vh: number) => void;
  setSidebarWidth: (px: number) => void;
  isFolded: (id: string) => boolean;
  toggleFold: (id: string) => void;
  /** Bestätigung im App-Stil (statt window.confirm). */
  confirm: (opts: ConfirmOptions) => Promise<boolean>;
}

export interface ConfirmOptions {
  title: string;
  body: ReactNode;
  ok: string;
  danger?: boolean;
}

const Ctx = createContext<LayoutApi | null>(null);

export function useLayout(): LayoutApi {
  const v = useContext(Ctx);
  if (!v) throw new Error("LayoutProvider fehlt");
  return v;
}

export function LayoutProvider({ children }: { children: ReactNode }) {
  const [prefs, setPrefs] = useState<LayoutPrefs>(load);
  const [systemDark, setSystemDark] = useState(() => window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? false);
  const [dialog, setDialog] = useState<(ConfirmOptions & { resolve: (v: boolean) => void }) | null>(null);

  useEffect(() => {
    const mq = window.matchMedia?.("(prefers-color-scheme: dark)");
    if (!mq) return;
    const on = (e: MediaQueryListEvent) => setSystemDark(e.matches);
    mq.addEventListener("change", on);
    return () => mq.removeEventListener("change", on);
  }, []);

  const applied = resolveTheme(prefs.theme, systemDark);
  useEffect(() => {
    document.documentElement.dataset.theme = applied;
  }, [applied]);

  useEffect(() => {
    try {
      localStorage.setItem(LAYOUT_KEY, JSON.stringify(prefs));
    } catch {
      // Speicher voll oder gesperrt: Einstellungen gelten nur bis zum Neustart.
    }
  }, [prefs]);

  const confirm = useCallback((opts: ConfirmOptions) => new Promise<boolean>((resolve) => setDialog({ ...opts, resolve })), []);
  const api = useMemo<LayoutApi>(
    () => ({
      prefs,
      setTheme: (theme) => setPrefs((p) => ({ ...p, theme })),
      toggleSidebar: () => setPrefs((p) => ({ ...p, sidebarHidden: !p.sidebarHidden })),
      setWorkspace: (workspace) => setPrefs((p) => ({ ...p, workspace })),
      setSidebarWidth: (px) => setPrefs((p) => ({ ...p, sidebarPx: clampSidebar(px) })),
      setPaneHeight: (pane, vh) => setPrefs((p) => (pane === "map" ? { ...p, mapVh: clampPane(vh) } : { ...p, viewerVh: clampPane(vh) })),
      isFolded: (id) => prefs.folded.includes(id),
      toggleFold: (id) =>
        setPrefs((p) => ({
          ...p,
          folded: p.folded.includes(id) ? p.folded.filter((x) => x !== id) : [...p.folded, id],
        })),
      confirm,
    }),
    [prefs, confirm],
  );

  const close = (v: boolean) => {
    dialog?.resolve(v);
    setDialog(null);
  };
  return (
    <Ctx.Provider value={api}>
      {children}
      {dialog && <ConfirmDialog {...dialog} onClose={close} />}
    </Ctx.Provider>
  );
}

function ConfirmDialog({ title, body, ok, danger, onClose }: ConfirmOptions & { onClose: (v: boolean) => void }) {
  const okRef = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    okRef.current?.focus();
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose(false);
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [onClose]);
  return (
    <div className="modal" role="presentation" onClick={(e) => e.target === e.currentTarget && onClose(false)}>
      <div className="modal-box confirm" role="alertdialog" aria-modal="true" aria-labelledby="confirm-title">
        <h2 id="confirm-title">{title}</h2>
        <div className="confirm-body">{body}</div>
        <div className="row confirm-actions">
          <button type="button" onClick={() => onClose(false)}>
            Abbrechen
          </button>
          <button type="button" ref={okRef} className={danger ? "primary danger-bg" : "primary"} onClick={() => onClose(true)}>
            {ok}
          </button>
        </div>
      </div>
    </div>
  );
}

/** Knopf zum Ein-/Ausklappen eines Abschnitts; gehört an den Anfang der Überschrift. */
export function FoldToggle({ id, label }: { id: string; label: string }) {
  const { isFolded, toggleFold } = useLayout();
  const folded = isFolded(id);
  return (
    <button
      type="button"
      className="fold"
      aria-expanded={!folded}
      aria-label={`${label} ${folded ? "aufklappen" : "einklappen"}`}
      title={folded ? "aufklappen" : "einklappen"}
      onClick={() => toggleFold(id)}
    >
      {folded ? "▸" : "▾"}
    </button>
  );
}

/** Attribute für einen einklappbaren Abschnitt. */
export function foldAttrs(folded: boolean, id: string): { "data-fold": string; "data-folded"?: "" } {
  return folded ? { "data-fold": id, "data-folded": "" } : { "data-fold": id };
}

/** Attribute für einen einklappbaren Abschnitt (`<section {...useFold("id")}>`). */
export function useFold(id: string): {
  "data-fold": string;
  "data-folded"?: "";
} {
  return foldAttrs(useLayout().isFolded(id), id);
}

/** Auswahl des Farbschemas. */
export function ThemeSelect() {
  const { prefs, setTheme } = useLayout();
  return (
    <label className="theme-select">
      Ansicht
      <select value={prefs.theme} onChange={(e) => setTheme(e.target.value as Theme)}>
        {THEMES.map(([t, text]) => (
          <option key={t} value={t}>
            {text}
          </option>
        ))}
      </select>
    </label>
  );
}
