/**
 * Import und Export (PRJ-002, P4 Etappe 2): Projekt als JSON mit Hülle, Orte als GPX/KML (Export und Import),
 * Fotoeinsätze als ICS, Vergleich als CSV; dazu die Knöpfe «CSV» und «ICS» für Ereignislisten.
 */
import { useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { migrateProject, type Project } from "@photoplanner/contracts";
import {
  describeError,
  exportCsvFile,
  exportGeoFile,
  exportIcsFile,
  exportMobileProject,
  exportProjectFile,
  importGeoFile,
  readProjectFile,
  type Calendar,
  type Comparison,
  type CsvSeparator,
  type CsvTable,
  type ImportedPoints,
  type ProjectFile,
  type ProjectSummary,
} from "./api.ts";
import {
  comparisonTable,
  CSV_SEPARATOR_KEY,
  defaultChoice,
  geoExportFromPlan,
  importedToPlan,
  localText,
  projectCopy,
  mobileCoverageText,
  safeFileName,
  sessionsCalendar,
  type FanInput,
  type PointChoice,
} from "./exchange.ts";
import { saveShape } from "./shapes.ts";
import { DISPLAY_TIME_ZONE, nowUtc, type ObserverState, type PlanState, type TargetState } from "./project.ts";

const kb = (bytes: number) => `${(bytes / 1024).toLocaleString("de-CH", { maximumFractionDigits: 1 })} KB`;

export function readCsvSeparator(): CsvSeparator {
  return localStorage.getItem(CSV_SEPARATOR_KEY) === "COMMA" ? "COMMA" : "SEMICOLON";
}

/** Knöpfe «CSV» und «ICS» für eine Liste; Inhalt wird erst beim Klick zusammengestellt. */
export function ExportButtons({
  name,
  csv,
  ics,
  disabled,
}: {
  name: string;
  csv?: () => CsvTable;
  ics?: () => Calendar;
  disabled?: boolean;
}) {
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const run = async (kind: "csv" | "ics") => {
    setMessage(null);
    setError(null);
    try {
      const path = await save({
        defaultPath: safeFileName(name, kind),
        filters: [kind === "csv" ? { name: "CSV", extensions: ["csv"] } : { name: "Kalender (ICS)", extensions: ["ics"] }],
      });
      if (!path) return;
      const r =
        kind === "csv" && csv
          ? await exportCsvFile(path, csv(), { separator: readCsvSeparator(), timeZone: DISPLAY_TIME_ZONE })
          : ics
            ? await exportIcsFile(path, ics())
            : null;
      if (r) setMessage(`Gespeichert: ${path} (${kb(r.bytes)})`);
    } catch (e) {
      setError(describeError(e));
    }
  };
  return (
    <span className="export-buttons">
      {csv && (
        <button type="button" disabled={disabled} title="Liste als CSV (UTC und Ortszeit, WGS84 und LV95)" onClick={() => void run("csv")}>
          CSV …
        </button>
      )}
      {ics && (
        <button type="button" disabled={disabled} title="Als Termine für den Kalender (ICS, Zeiten in UTC)" onClick={() => void run("ics")}>
          ICS …
        </button>
      )}
      {message && <span className="muted"> {message}</span>}
      {error && <span className="error"> {error}</span>}
    </span>
  );
}

interface Props {
  plan: PlanState;
  /** Projektdokument des Arbeitsstands; wirft bei Vertragsverletzung. */
  projectJson: () => string;
  projects: ProjectSummary[];
  comparison: Comparison | null;
  fan: FanInput | null;
  /** Geprüftes Projekt speichern und öffnen. */
  onImportProject: (p: Project) => Promise<void>;
  onAddPoints: (observers: ObserverState[], targets: TargetState[]) => void;
  /** Nach dem Speichern importierter Linien und Flächen (die Formenliste lädt neu). */
  onShapesSaved: () => void;
  confirmOverwrite: (title: string) => Promise<boolean>;
}

interface ProjectPreview {
  path: string;
  file: ProjectFile;
  project: Project | null;
  error: string | null;
}

export function ExchangePanel(p: Props) {
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [preview, setPreview] = useState<ProjectPreview | null>(null);
  const [points, setPoints] = useState<(ImportedPoints & { path: string; choices: PointChoice[]; shapeChoices: boolean[] }) | null>(null);
  const [separator, setSeparator] = useState<CsvSeparator>(readCsvSeparator);

  const wrap = async (f: () => Promise<void>) => {
    setMessage(null);
    setError(null);
    setBusy(true);
    try {
      await f();
    } catch (e) {
      setError(describeError(e));
    } finally {
      setBusy(false);
    }
  };

  const exportProject = () =>
    wrap(async () => {
      const json = p.projectJson();
      const path = await save({ defaultPath: safeFileName(p.plan.title, "ppproj.json"), filters: [{ name: "PhotoPlanner-Projekt", extensions: ["json"] }] });
      if (!path) return;
      const r = await exportProjectFile(path, json);
      setMessage(`Gespeichert: ${path} (${kb(r.bytes)}, SHA-256 ${r.info?.sha256.slice(0, 12)}…)`);
    });

  const readProject = () =>
    wrap(async () => {
      setPreview(null);
      const path = await open({ multiple: false, filters: [{ name: "PhotoPlanner-Projekt", extensions: ["json"] }] });
      if (typeof path !== "string") return;
      const file = await readProjectFile(path);
      try {
        setPreview({ path, file, project: migrateProject(JSON.parse(file.projectJson)), error: null });
      } catch (e) {
        setPreview({ path, file, project: null, error: describeError(e) });
      }
    });

  const exists = preview?.project ? p.projects.some((x) => x.id === preview.project?.id) : false;
  const importProject = (mode: "keep" | "copy" | "overwrite") =>
    wrap(async () => {
      const proj = preview?.project;
      if (!proj) return;
      if (mode === "overwrite" && !(await p.confirmOverwrite(proj.title))) return;
      const now = nowUtc();
      const doc = mode === "copy" ? projectCopy(proj, crypto.randomUUID(), now) : proj;
      await p.onImportProject(doc);
      setPreview(null);
      setMessage(`Importiert: ${doc.title}`);
    });

  const exportMobile = () =>
    wrap(async () => {
      const path = await save({ defaultPath: safeFileName(p.plan.title, "ppmobile.json"), filters: [{ name: "PhotoPlanner für das Telefon", extensions: ["json"] }] });
      if (!path) return;
      const r = await exportMobileProject({
        path,
        title: p.plan.title,
        observers: p.plan.observers.map((o) => ({ name: o.label, latitudeDeg: o.latitudeDeg, longitudeDeg: o.longitudeDeg, heightAboveGroundM: o.cameraHeightM })),
        targets: p.plan.targets.map((t) => ({ name: t.label, latitudeDeg: t.latitudeDeg, longitudeDeg: t.longitudeDeg, heightAboveGroundM: 0 })),
        refraction: p.plan.refraction,
      });
      setMessage(`Gespeichert: ${path} (${kb(r.bytes)}, ${r.targets} Ziel(e)). ${mobileCoverageText(r)}`);
    });

  const exportGeo = (format: "GPX" | "KML") =>
    wrap(async () => {
      const ext = format.toLowerCase();
      const path = await save({ defaultPath: safeFileName(p.plan.title, ext), filters: [{ name: format, extensions: [ext] }] });
      if (!path) return;
      const data = geoExportFromPlan(p.plan, p.comparison, p.fan, nowUtc());
      const r = await exportGeoFile(path, format, data);
      const extra = format === "KML" ? `, ${data.lines.length} Sichtlinien, ${data.fans.length} Bildwinkel` : "";
      setMessage(`Gespeichert: ${path} (${data.points.length} Punkte${extra}; ${kb(r.bytes)})`);
    });

  const readGeo = () =>
    wrap(async () => {
      setPoints(null);
      const path = await open({ multiple: false, filters: [{ name: "GPX oder KML", extensions: ["gpx", "kml"] }] });
      if (typeof path !== "string") return;
      const r = await importGeoFile(path);
      setPoints({ ...r, path, choices: r.points.map(defaultChoice), shapeChoices: r.shapes.map(() => true) });
    });

  const takePoints = () => {
    if (!points) return;
    const r = importedToPlan(points.points, points.choices, () => crypto.randomUUID());
    p.onAddPoints(r.observers, r.targets);
    setMessage(`Übernommen: ${r.observers.length} Standort(e), ${r.targets.length} Ziel(e). Die Geländehöhe wird aus dem Höhenmodell gerechnet.`);
    setPoints(null);
  };

  const takeShapes = () =>
    wrap(async () => {
      if (!points) return;
      const chosen = points.shapes.filter((_, i) => points.shapeChoices[i]);
      for (const s of chosen) {
        await saveShape({
          id: crypto.randomUUID(),
          name: s.label,
          kind: s.closed ? "area" : "line",
          points: s.points.map(([latitudeDeg, longitudeDeg]) => ({ latitudeDeg, longitudeDeg })),
          projectId: p.plan.projectId,
        });
      }
      p.onShapesSaved();
      setMessage(`Übernommen: ${chosen.length} Linie(n) und Fläche(n); sie gehören zu diesem Projekt und stehen unter «Linien und Flächen».`);
      setPoints({ ...points, shapes: points.shapes.filter((_, i) => !points.shapeChoices[i]), shapeChoices: points.shapes.filter((_, i) => !points.shapeChoices[i]).map(() => true) });
    });

  const exportSessions = () =>
    wrap(async () => {
      const { calendar, skipped } = sessionsCalendar(p.plan.sessions, p.plan, p.plan.base, nowUtc());
      if (calendar.events.length === 0) {
        setError("Kein Fotoeinsatz mit Beginn (abgesagte Einsätze werden nicht exportiert).");
        return;
      }
      const path = await save({ defaultPath: safeFileName(`${p.plan.title} Einsätze`, "ics"), filters: [{ name: "Kalender (ICS)", extensions: ["ics"] }] });
      if (!path) return;
      const r = await exportIcsFile(path, calendar);
      setMessage(`Gespeichert: ${path} (${calendar.events.length} Einsätze${skipped ? `, ${skipped} ohne Beginn oder abgesagt übersprungen` : ""}; ${kb(r.bytes)})`);
    });

  const exportComparison = () =>
    wrap(async () => {
      if (!p.comparison) return;
      const path = await save({ defaultPath: safeFileName(`${p.plan.title} Vergleich`, "csv"), filters: [{ name: "CSV", extensions: ["csv"] }] });
      if (!path) return;
      const r = await exportCsvFile(path, comparisonTable(p.plan, p.comparison), { separator, timeZone: DISPLAY_TIME_ZONE });
      setMessage(`Gespeichert: ${path} (${kb(r.bytes)})`);
    });

  const info = preview?.file.info;
  return (
    <div className="exchange">
      <h3>Projekt</h3>
      <div className="row">
        <button type="button" disabled={busy} onClick={() => void exportProject()} title="Ganzes Projekt mit Prüfsumme (*.ppproj.json)">
          Projekt exportieren …
        </button>
        <button type="button" disabled={busy} onClick={() => void readProject()}>
          Projekt importieren …
        </button>
      </div>
      {preview && (
        <div className="import-preview">
          <p>
            <strong>{preview.project?.title ?? info?.projectTitle ?? "Projektdatei"}</strong> <span className="muted">· {preview.path}</span>
          </p>
          <ul className="muted">
            {info ? (
              <li>
                Exportiert {localText(info.exportedAt)} mit {info.application} {info.applicationVersion}; Exportversion {info.exportVersion}, Schema v
                {info.projectSchemaVersion}; Prüfsumme stimmt (SHA-256 {info.sha256.slice(0, 12)}…).
              </li>
            ) : null}
            {preview.file.notes.map((n) => (
              <li key={n}>{n}</li>
            ))}
            {preview.project && (
              <li>
                {preview.project.observers.length} Standort(e), {preview.project.targets.length} Ziel(e), {preview.project.scenarios.length} Variante(n),{" "}
                {preview.project.sessions?.length ?? 0} Einsatz/Einsätze.
              </li>
            )}
            {preview.file.missingPhotos.length > 0 && (
              <li className="warn">
                {preview.file.missingPhotos.length} Fotodatei(en) fehlen auf diesem Rechner (Pfade bleiben gespeichert), z. B.{" "}
                {preview.file.missingPhotos[0]}.
              </li>
            )}
          </ul>
          {preview.error && <p className="error">Projekt verletzt den Vertrag und wird nicht importiert: {preview.error}</p>}
          <div className="row">
            {preview.project && !exists && (
              <button type="button" disabled={busy} onClick={() => void importProject("keep")}>
                Importieren
              </button>
            )}
            {preview.project && exists && (
              <>
                <button type="button" disabled={busy} onClick={() => void importProject("copy")} title="Neue Projekt-ID, Titel mit «(Kopie)»">
                  Als Kopie importieren
                </button>
                <button type="button" className="danger" disabled={busy} onClick={() => void importProject("overwrite")}>
                  Vorhandenes ersetzen …
                </button>
              </>
            )}
            <button type="button" onClick={() => setPreview(null)}>
              Verwerfen
            </button>
          </div>
          {exists && <p className="muted">Ein Projekt mit dieser ID ist schon in der Datenbank.</p>}
        </div>
      )}

      <h3>Telefon</h3>
      <div className="row">
        <button
          type="button"
          disabled={busy || p.plan.observers.length === 0}
          onClick={() => void exportMobile()}
          title="Standorte, Ziele und je Standort der Umriss von Gebäuden und Bäumen (*.ppmobile.json)"
        >
          Für das Telefon exportieren …
        </button>
      </div>
      <p className="muted">Datei aufs Telefon kopieren und in der App mit «Projekt laden …» öffnen. Gebäude und Bäume gelten dort nur nahe beim Standort.</p>

      <h3>Orte (GPX, KML)</h3>
      <div className="row">
        <button type="button" disabled={busy || p.plan.observers.length + p.plan.targets.length === 0} onClick={() => void exportGeo("GPX")} title="Standorte und Ziele als Wegpunkte">
          GPX exportieren …
        </button>
        <button
          type="button"
          disabled={busy || p.plan.observers.length + p.plan.targets.length === 0}
          onClick={() => void exportGeo("KML")}
          title="Standorte, Ziele, Sichtlinien und Bildwinkel (z. B. für Google Earth)"
        >
          KML exportieren …
        </button>
        <button type="button" disabled={busy} onClick={() => void readGeo()}>
          GPX/KML importieren …
        </button>
      </div>
      {points && (
        <div className="import-preview">
          <p>
            <strong>{points.format}</strong> <span className="muted">· {points.path}</span>
          </p>
          {points.notes.map((n) => (
            <p key={n} className="muted">
              {n}
            </p>
          ))}
          {points.points.length > 0 && (
            <table className="compact">
              <thead>
                <tr>
                  <th>Name</th>
                  <th>Breite</th>
                  <th>Länge</th>
                  <th>Höhe (Datei)</th>
                  <th>Übernehmen als</th>
                </tr>
              </thead>
              <tbody>
                {points.points.map((pt, i) => (
                  <tr key={i}>
                    <td>{pt.label}</td>
                    <td>{pt.latitudeDeg.toFixed(6)}°</td>
                    <td>{pt.longitudeDeg.toFixed(6)}°</td>
                    <td>{pt.elevationM === null ? "–" : `${pt.elevationM.toFixed(1)} m`}</td>
                    <td>
                      <select
                        value={points.choices[i] ?? ""}
                        onChange={(e) => {
                          const v = (e.target.value || null) as PointChoice;
                          setPoints({ ...points, choices: points.choices.map((c, j) => (j === i ? v : c)) });
                        }}
                      >
                        <option value="observer">Standort</option>
                        <option value="target">Ziel</option>
                        <option value="">nicht übernehmen</option>
                      </select>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
          {points.shapes.length > 0 && (
            <>
              <table className="compact">
                <thead>
                  <tr>
                    <th>Name</th>
                    <th>Art</th>
                    <th>Punkte</th>
                    <th>Übernehmen</th>
                  </tr>
                </thead>
                <tbody>
                  {points.shapes.map((s, i) => (
                    <tr key={i}>
                      <td>{s.label}</td>
                      <td>{s.closed ? "Fläche" : "Linie"}</td>
                      <td>{s.originalPoints > s.points.length ? `${s.points.length} (von ${s.originalPoints})` : s.points.length}</td>
                      <td>
                        <input
                          type="checkbox"
                          aria-label={`${s.label} übernehmen`}
                          checked={points.shapeChoices[i] ?? false}
                          onChange={(ev) => setPoints({ ...points, shapeChoices: points.shapeChoices.map((c, j) => (j === i ? ev.target.checked : c)) })}
                        />
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
              <div className="row">
                <button type="button" disabled={busy || !points.shapeChoices.some(Boolean)} onClick={() => void takeShapes()}>
                  Linien und Flächen übernehmen ({points.shapeChoices.filter(Boolean).length})
                </button>
              </div>
            </>
          )}
          <div className="row">
            <button type="button" disabled={!points.choices.some(Boolean)} onClick={takePoints}>
              Punkte übernehmen
            </button>
            <button type="button" onClick={() => setPoints(null)}>
              Verwerfen
            </button>
          </div>
        </div>
      )}

      <h3>Kalender und Tabellen</h3>
      <div className="row">
        <button type="button" disabled={busy || p.plan.sessions.length === 0} onClick={() => void exportSessions()} title="Fotoeinsätze mit Beginn als Termine (UTC)">
          Fotoeinsätze als ICS …
        </button>
        <button type="button" disabled={busy || !p.comparison} onClick={() => void exportComparison()} title="Vergleich Standorte × Ziele">
          Vergleich als CSV …
        </button>
        <label>
          CSV-Trennzeichen{" "}
          <select
            value={separator}
            onChange={(e) => {
              const v = e.target.value as CsvSeparator;
              setSeparator(v);
              localStorage.setItem(CSV_SEPARATOR_KEY, v);
            }}
          >
            <option value="SEMICOLON">Semikolon (Excel, Schweiz)</option>
            <option value="COMMA">Komma (RFC 4180)</option>
          </select>
        </label>
      </div>
      <p className="muted">
        Ereignislisten (Planeten, Finsternisse, Suchtreffer) haben eigene Knöpfe «CSV» und «ICS»; Bild (PNG/JPEG) und Bericht (PDF) gibt es beim
        Sucher im Bereich «Planen». Zeiten: ICS in UTC, CSV in UTC und Ortszeit ({DISPLAY_TIME_ZONE}); Koordinaten WGS84, in CSV zusätzlich LV95.
      </p>
      {message && <p className="ok">{message}</p>}
      {error && <p className="error">{error}</p>}
    </div>
  );
}
