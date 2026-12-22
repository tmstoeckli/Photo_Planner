/**
 * Eigene Linien und Flächen (GEO-002): auf der Karte zeichnen, messen, speichern. Der Entwurf liegt in der App, weil
 * die Kartenklicks dort ankommen (auch aus dem gelösten Kartenfenster).
 */
import { useCallback, useEffect, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { exportGeoFile, friendlyError } from "./api.ts";
import { safeFileName } from "./exchange.ts";
import { FoldToggle, useFold, useLayout } from "./layout.tsx";
import type { MapPoint } from "./MapView.tsx";
import {
  deleteShape,
  listShapes,
  measureShape,
  measureText,
  minimumPoints,
  saveShape,
  shapeOwner,
  shapesExport,
  shapesOfProject,
  type Shape,
  type ShapeKind,
  type ShapeMeasure,
} from "./shapes.ts";

interface Props {
  draft: Shape | null;
  /** Entwurf setzen oder mit `null` beenden. */
  onDraft: (draft: Shape | null) => void;
  saved: Shape[];
  onSaved: (saved: Shape[]) => void;
  onShow: (p: MapPoint) => void;
  /** Neu laden, wenn sich die Zahl ändert (Sync). */
  version: number;
  /** Geöffnetes Projekt; neue Formen gehören ihm. */
  projectId: string;
  /** Alle Projekte, für die Namen in der Liste. */
  projects: { id: string; title: string }[];
}

export function ShapesPanel({ draft, onDraft, saved, onSaved, onShow, version, projectId, projects }: Props) {
  const fold = useFold("shapes");
  const { confirm } = useLayout();
  const [measures, setMeasures] = useState<Record<string, ShapeMeasure>>({});
  const [current, setCurrent] = useState<ShapeMeasure | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);

  const reload = useCallback(async () => {
    try {
      const all = await listShapes();
      onSaved(all);
      const measured = await Promise.all(all.map(async (s) => [s.id, await measureShape(s.points, s.kind === "area")] as const));
      setMeasures(Object.fromEntries(measured));
    } catch (e) {
      setError(friendlyError(e));
    }
  }, [onSaved]);
  useEffect(() => void reload(), [reload, version]);

  useEffect(() => {
    if (!draft) return setCurrent(null);
    let stale = false;
    measureShape(draft.points, draft.kind === "area")
      .then((m) => !stale && setCurrent(m))
      .catch((e: unknown) => !stale && setError(friendlyError(e)));
    return () => {
      stale = true;
    };
  }, [draft]);

  const change = async (action: () => Promise<unknown>) => {
    try {
      await action();
      setError(null);
      await reload();
      return true;
    } catch (e) {
      setError(friendlyError(e));
      return false;
    }
  };

  const start = (kind: ShapeKind) => {
    const n = saved.filter((s) => s.kind === kind).length + 1;
    onDraft({ id: crypto.randomUUID(), name: `${kind === "line" ? "Linie" : "Fläche"} ${n}`, kind, points: [], projectId });
  };

  const remove = async (s: Shape) => {
    const ok = await confirm({ title: `${s.kind === "line" ? "Linie" : "Fläche"} löschen?`, ok: "Löschen", danger: true, body: <p>«{s.name}» wird gelöscht.</p> });
    if (ok) await change(() => deleteShape(s.id));
  };

  const exportShapes = async (shapes: Shape[], format: "GPX" | "KML") => {
    setMessage(null);
    try {
      const ext = format.toLowerCase();
      const name = shapes.length === 1 ? shapes[0]!.name : "Linien und Flächen";
      const path = await save({ defaultPath: safeFileName(name, ext), filters: [{ name: format, extensions: [ext] }] });
      if (!path) return;
      await exportGeoFile(path, format, shapesExport(shapes, measures, new Date().toISOString()));
      setError(null);
      setMessage(`Gespeichert: ${path}`);
    } catch (e) {
      setError(friendlyError(e));
    }
  };

  // Abschnitt, der zum zuletzt gesetzten Punkt führt (bei Flächen folgt danach noch die Schlussseite).
  const last = draft && draft.points.length >= 2 ? current?.segments[draft.points.length - 2] : undefined;

  return (
    <section {...fold}>
      <h2>
        <FoldToggle id="shapes" label="Linien und Flächen" />
        Linien und Flächen
      </h2>
      {!draft && (
        <p className="row">
          <button type="button" onClick={() => start("line")}>
            Linie zeichnen
          </button>
          <button type="button" onClick={() => start("area")}>
            Fläche zeichnen
          </button>
        </p>
      )}
      {draft && (
        <div className="shape-draft">
          <p className="muted">In die Karte klicken, um Punkte zu setzen. Gesetzte Punkte lassen sich ziehen.</p>
          <label>
            Name
            <input type="text" maxLength={120} value={draft.name} onChange={(e) => onDraft({ ...draft, name: e.target.value })} />
          </label>
          <label>
            Gilt für
            <select
              value={!draft.projectId ? "all" : draft.projectId === projectId ? "project" : "other"}
              onChange={(e) => {
                if (e.target.value !== "other") onDraft({ ...draft, projectId: e.target.value === "all" ? null : projectId });
              }}
            >
              <option value="project">Dieses Projekt</option>
              <option value="all">Alle Projekte</option>
              {draft.projectId && draft.projectId !== projectId && <option value="other">{shapeOwner(draft, projectId, projects)}</option>}
            </select>
          </label>
          <p aria-live="polite">
            {draft.points.length} {draft.points.length === 1 ? "Punkt" : "Punkte"}{current && draft.points.length >= 2 ? ` · ${measureText(draft.kind, current)}` : ""}
            {last && (
              <span className="muted">
                {" "}
                · letzter Abschnitt {Math.round(last.distanceM)} m, Richtung {Math.round(last.azimuthDeg) % 360}°
              </span>
            )}
          </p>
          <p className="row">
            <button
              type="button"
              disabled={draft.points.length < minimumPoints(draft.kind) || !draft.name.trim()}
              onClick={() => void change(() => saveShape(draft)).then((ok) => ok && onDraft(null))}
            >
              Speichern
            </button>
            <button type="button" disabled={draft.points.length === 0} onClick={() => onDraft({ ...draft, points: draft.points.slice(0, -1) })}>
              Punkt zurück
            </button>
            <button type="button" onClick={() => onDraft(null)}>
              Abbrechen
            </button>
          </p>
        </div>
      )}
      <ul className="points">
        {saved.map((s) => {
          const m = measures[s.id];
          const first = s.points[0];
          return (
            <li key={s.id}>
              <strong>{s.name}</strong>
              <div className="muted">
                {shapeOwner(s, projectId, projects)}
                {m ? ` · ${measureText(s.kind, m)}` : ""}
                {s.projectId && s.projectId !== projectId ? " · auf der Karte nur im eigenen Projekt" : ""}
              </div>
              <span className="row">
                {first && (
                  <button type="button" className="link" onClick={() => onShow(first)}>
                    Zeigen
                  </button>
                )}
                <button type="button" className="link" disabled={draft !== null} onClick={() => onDraft(s)}>
                  Bearbeiten
                </button>
                <button
                  type="button"
                  className="link"
                  disabled={draft !== null}
                  onClick={() => void change(() => saveShape({ ...s, projectId: s.projectId === projectId ? null : projectId }))}
                >
                  {s.projectId === projectId ? "Für alle Projekte" : "Diesem Projekt zuordnen"}
                </button>
                <button type="button" className="link" onClick={() => void exportShapes([s], "KML")}>
                  KML …
                </button>
                <button type="button" className="link" onClick={() => void exportShapes([s], "GPX")}>
                  GPX …
                </button>
                <button type="button" className="link danger" disabled={draft !== null} onClick={() => void remove(s)}>
                  Löschen
                </button>
              </span>
            </li>
          );
        })}
      </ul>
      {shapesOfProject(saved, projectId).length > 1 && (
        <p className="row">
          <button type="button" onClick={() => void exportShapes(shapesOfProject(saved, projectId), "KML")}>
            Alle dieses Projekts als KML …
          </button>
          <button type="button" onClick={() => void exportShapes(shapesOfProject(saved, projectId), "GPX")}>
            Alle dieses Projekts als GPX …
          </button>
        </p>
      )}
      {message && <p className="muted">{message}</p>}
      {error && <p className="warn">{error}</p>}
    </section>
  );
}
