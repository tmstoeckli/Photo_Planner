/**
 * Suchaufträge im Hintergrund und Erinnerungen (SRCH-004, P4 Etappe 3, ADR-0031): Verwaltung der Warteschlange
 * (Anhalten, Fortsetzen, Abbrechen, Löschen, Anzeigen) und Liste der Erinnerungen.
 */
import { useState } from "react";
import {
  cancelSearchJob,
  deleteReminder,
  deleteSearchJob,
  describeError,
  dismissReminder,
  pauseSearchJob,
  resumeSearchJob,
  type JobState,
  type JobStatus,
  type Reminder,
  type SearchJobSummary,
} from "./api.ts";
import { ExportButtons } from "./ExchangePanel.tsx";
import { localText, remindersCalendar } from "./exchange.ts";

export const JOB_STATE_TEXT: Record<JobState, string> = {
  QUEUED: "wartet",
  RUNNING: "rechnet",
  PAUSED: "angehalten",
  INTERRUPTED: "unterbrochen",
  COMPLETED: "fertig",
  CANCELLED: "abgebrochen",
  FAILED: "Fehler",
};

const RESUMABLE: JobState[] = ["PAUSED", "INTERRUPTED", "FAILED"];
const ACTIVE: JobState[] = ["QUEUED", "RUNNING"];

/** Fortschritt eines Auftrags in Prozent (laufend: mit dem angefangenen Monat). */
export function jobPercent(j: SearchJobSummary, status: JobStatus | null): number {
  if (j.state === "RUNNING" && status?.jobId === j.id) return 100 * status.fraction;
  return (100 * j.chunksDone) / Math.max(1, j.chunksTotal);
}

/** Stand in Worten, z. B. «Zwischenstand nach 4 von 121 Monaten». */
export function jobStatusText(j: SearchJobSummary, status: JobStatus | null): string {
  const months = `${j.chunksDone} von ${j.chunksTotal} ${j.chunksTotal === 1 ? "Monat" : "Monaten"}`;
  switch (j.state) {
    case "COMPLETED":
      return `Fertig: ${j.chunksTotal} ${j.chunksTotal === 1 ? "Monat" : "Monate"} gerechnet.`;
    case "RUNNING":
      return `Rechnet Monat ${(status?.jobId === j.id ? status.chunkIndex : j.chunksDone) + 1} von ${j.chunksTotal}; Zwischenstand nach ${months}.`;
    case "QUEUED":
      return `Wartet in der Warteschlange; Zwischenstand nach ${months}.`;
    case "PAUSED":
      return `Angehalten; Zwischenstand nach ${months}. «Fortsetzen» rechnet ab dem nächsten Monat weiter.`;
    case "INTERRUPTED":
      return `Beim Beenden der App unterbrochen; Zwischenstand nach ${months}. «Fortsetzen» rechnet ab dem nächsten Monat weiter.`;
    case "CANCELLED":
      return `Abgebrochen; Zwischenstand nach ${months}.`;
    case "FAILED":
      return `Fehler nach ${months}: ${j.error ?? "unbekannt"}`;
  }
}

interface JobsProps {
  jobs: SearchJobSummary[];
  status: JobStatus | null;
  viewedId: string | null;
  onView: (id: string) => void;
  onChanged: () => void;
  confirmDelete: (label: string) => Promise<boolean>;
}

export function JobsPanel(p: JobsProps) {
  const [error, setError] = useState<string | null>(null);
  const act = async (f: () => Promise<unknown>) => {
    setError(null);
    try {
      await f();
    } catch (e) {
      setError(describeError(e));
    }
    p.onChanged();
  };
  const interrupted = p.jobs.filter((j) => j.state === "INTERRUPTED").length;
  if (p.jobs.length === 0) return <p className="muted">Noch keine Suchaufträge. «Suche starten» legt einen Auftrag an.</p>;
  return (
    <div className="jobs">
      {interrupted > 0 && (
        <p className="notice">
          {interrupted} {interrupted === 1 ? "Auftrag wurde" : "Aufträge wurden"} beim letzten Beenden unterbrochen. Gespeicherte Monate bleiben; «Fortsetzen» rechnet
          weiter.
        </p>
      )}
      {error && <p className="error">{error}</p>}
      <table className="bodies jobs-list">
        <thead>
          <tr>
            <th>Auftrag</th>
            <th>Zustand</th>
            <th>Fortschritt</th>
            <th>Angelegt</th>
            <th />
          </tr>
        </thead>
        <tbody>
          {p.jobs.map((j) => {
            const pct = jobPercent(j, p.status);
            return (
              <tr key={j.id} className={j.id === p.viewedId ? "current" : ""}>
                <td>{j.label}</td>
                <td className={j.state === "FAILED" ? "warn" : ""} title={j.error ?? undefined}>
                  {JOB_STATE_TEXT[j.state]}
                </td>
                <td>
                  <progress max={100} value={pct} /> {j.chunksDone}/{j.chunksTotal} Mt.
                </td>
                <td>{localText(j.createdAt).slice(0, 17)}</td>
                <td className="actions">
                  <button type="button" disabled={!j.hasResult && j.state !== "RUNNING"} onClick={() => p.onView(j.id)}>
                    Anzeigen
                  </button>
                  {ACTIVE.includes(j.state) && (
                    <button type="button" onClick={() => void act(() => pauseSearchJob(j.id))}>
                      Anhalten
                    </button>
                  )}
                  {RESUMABLE.includes(j.state) && (
                    <button type="button" onClick={() => void act(() => resumeSearchJob(j.id))}>
                      Fortsetzen
                    </button>
                  )}
                  {(ACTIVE.includes(j.state) || RESUMABLE.includes(j.state)) && (
                    <button type="button" className="danger" onClick={() => void act(() => cancelSearchJob(j.id))}>
                      Abbrechen
                    </button>
                  )}
                  {j.state !== "RUNNING" && (
                    <button
                      type="button"
                      onClick={() =>
                        void p.confirmDelete(j.label).then((ok) => {
                          if (ok) void act(() => deleteSearchJob(j.id));
                        })
                      }
                    >
                      Löschen
                    </button>
                  )}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      <p className="muted">
        Ein Auftrag rechnet, weitere warten. Gerechnet und gespeichert wird Monat für Monat; Anhalten oder Abbrechen verwirft nur den angefangenen Monat.
        Projekte werden dabei nicht verändert.
      </p>
    </div>
  );
}

interface RemindersProps {
  reminders: Reminder[];
  onChanged: () => void;
}

export function RemindersPanel(p: RemindersProps) {
  const [error, setError] = useState<string | null>(null);
  const open = p.reminders.filter((r) => r.dismissedAt === null);
  const done = p.reminders.filter((r) => r.dismissedAt !== null);
  const act = async (f: () => Promise<unknown>) => {
    setError(null);
    try {
      await f();
    } catch (e) {
      setError(describeError(e));
    }
    p.onChanged();
  };
  const row = (r: Reminder) => (
    <tr key={r.id} className={r.dismissedAt ? "muted" : ""}>
      <td>{r.title}</td>
      <td>{localText(r.eventUtc).slice(0, 17)}</td>
      <td>{localText(r.remindUtc).slice(0, 17)}</td>
      <td>{r.location ?? ""}</td>
      <td className="actions">
        {!r.dismissedAt && (
          <button type="button" onClick={() => void act(() => dismissReminder(r.id))}>
            Erledigt
          </button>
        )}
        <button type="button" onClick={() => void act(() => deleteReminder(r.id))}>
          Löschen
        </button>
      </td>
    </tr>
  );
  return (
    <div className="reminders">
      {error && <p className="error">{error}</p>}
      {p.reminders.length === 0 ? (
        <p className="muted">Keine Erinnerungen. In der Trefferliste «Erinnern» wählen.</p>
      ) : (
        <>
          <div className="row">
            <ExportButtons
              name="Erinnerungen"
              ics={() => remindersCalendar(open, new Date().toISOString().slice(0, 19) + "Z")}
              disabled={open.length === 0}
            />
            <span className="muted">Kalender mit Alarm zum Erinnerungszeitpunkt – erinnert auch, wenn die App nicht läuft.</span>
          </div>
          <table className="bodies reminder-list">
            <thead>
              <tr>
                <th>Erinnerung</th>
                <th>Termin</th>
                <th>Erinnern am</th>
                <th>Ort</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {open.map(row)}
              {done.map(row)}
            </tbody>
          </table>
        </>
      )}
    </div>
  );
}

/** Hinweis für fällige Erinnerungen (oben in der App). */
export function DueReminders({ due, onDismiss }: { due: Reminder[]; onDismiss: (id: string) => void }) {
  if (due.length === 0) return null;
  return (
    <div className="notice due-reminders" role="status">
      {due.map((r) => (
        <p key={r.id}>
          <strong>Erinnerung:</strong> {r.title} – Termin {localText(r.eventUtc).slice(0, 17)}
          {r.location ? ` · ${r.location}` : ""}{" "}
          <button type="button" onClick={() => onDismiss(r.id)}>
            Erledigt
          </button>
        </p>
      ))}
    </div>
  );
}
