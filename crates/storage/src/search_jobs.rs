//! Suchaufträge im Hintergrund und Erinnerungen (SRCH-004, P4 Etappe 3, ADR-0031).
//!
//! Ein Auftrag liegt in einer eigenen Tabelle, getrennt von den Projektdokumenten: Eine abgebrochene oder
//! unterbrochene Suche berührt kein Projekt. Gerechnet wird in Zeitabschnitten; jeder fertige Abschnitt wird
//! zusammen mit dem zusammengeführten Zwischenergebnis in **einer** Transaktion gespeichert
//! ([`ProjectStore::record_search_chunk`]). Ein Abbruch mitten im Abschnitt verwirft nur diesen Abschnitt;
//! die Wiederaufnahme beginnt beim ersten nicht gespeicherten Abschnitt.
//!
//! Anfrage und Ergebnis werden als JSON-Text abgelegt; ihren Inhalt kennt die Speicherschicht nicht.

use crate::{normalize_id, ProjectStore, StorageError, StorageResult};
use pp_core::time::UtcInstant;
use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

/// Zustand eines Suchauftrags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum JobState {
    /// Wartet in der Warteschlange.
    Queued,
    /// Rechnet.
    Running,
    /// Vom Benutzer angehalten; Fortsetzen möglich.
    Paused,
    /// Beim Beenden der App unterbrochen; Fortsetzen möglich.
    Interrupted,
    /// Alle Abschnitte gerechnet.
    Completed,
    /// Vom Benutzer abgebrochen; Zwischenergebnis bleibt, kein Fortsetzen.
    Cancelled,
    /// Fehler in einem Abschnitt; Fortsetzen (erneuter Versuch) möglich.
    Failed,
}

impl JobState {
    fn as_str(self) -> &'static str {
        match self {
            JobState::Queued => "QUEUED",
            JobState::Running => "RUNNING",
            JobState::Paused => "PAUSED",
            JobState::Interrupted => "INTERRUPTED",
            JobState::Completed => "COMPLETED",
            JobState::Cancelled => "CANCELLED",
            JobState::Failed => "FAILED",
        }
    }

    fn parse(s: &str) -> StorageResult<Self> {
        Ok(match s {
            "QUEUED" => JobState::Queued,
            "RUNNING" => JobState::Running,
            "PAUSED" => JobState::Paused,
            "INTERRUPTED" => JobState::Interrupted,
            "COMPLETED" => JobState::Completed,
            "CANCELLED" => JobState::Cancelled,
            "FAILED" => JobState::Failed,
            other => return Err(StorageError::SearchJob(format!("Unbekannter Auftragszustand {other}"))),
        })
    }

    /// Kann fortgesetzt (wieder eingereiht) werden.
    pub fn resumable(self) -> bool {
        matches!(self, JobState::Paused | JobState::Interrupted | JobState::Failed)
    }

    /// Zulässiger Zustandswechsel durch den Benutzer oder die Ablaufsteuerung.
    fn allows(self, to: JobState) -> bool {
        use JobState::*;
        matches!(
            (self, to),
            (Queued, Running | Paused | Cancelled)
                | (Running, Paused | Cancelled | Failed | Interrupted)
                | (Paused | Interrupted | Failed, Queued | Cancelled)
        )
    }
}

/// Neuer Suchauftrag.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewSearchJob {
    /// Auftrags-ID (UUID).
    pub id: String,
    /// Projekt, aus dem der Auftrag stammt (nur Verweis).
    #[serde(default)]
    pub project_id: Option<String>,
    /// Bezeichnung.
    pub label: String,
    /// Suchanfrage (JSON).
    pub request_json: String,
    /// Anzahl Zeitabschnitte.
    pub chunks_total: u32,
}

/// Kurzinfo zu einem Suchauftrag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchJobSummary {
    /// Auftrags-ID.
    pub id: String,
    /// Projekt-ID (Verweis).
    pub project_id: Option<String>,
    /// Bezeichnung.
    pub label: String,
    /// Zustand.
    pub state: JobState,
    /// Anzahl Zeitabschnitte.
    pub chunks_total: u32,
    /// Fertige Zeitabschnitte.
    pub chunks_done: u32,
    /// Fehlermeldung (Zustand FAILED).
    pub error: Option<String>,
    /// Erstellt (UTC).
    pub created_at: String,
    /// Letzte Änderung (UTC).
    pub updated_at: String,
    /// Zwischenergebnis vorhanden.
    pub has_result: bool,
}

/// Vollständiger Suchauftrag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchJobRecord {
    /// Kurzinfo.
    #[serde(flatten)]
    pub summary: SearchJobSummary,
    /// Suchanfrage (JSON).
    pub request_json: String,
    /// Zusammengeführtes (Zwischen-)Ergebnis (JSON).
    pub result_json: Option<String>,
}

/// Erinnerung an einen Termin (z. B. einen Suchtreffer).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Reminder {
    /// ID (UUID).
    pub id: String,
    /// Auftrag, aus dem der Treffer stammt.
    #[serde(default)]
    pub job_id: Option<String>,
    /// Projekt (Verweis).
    #[serde(default)]
    pub project_id: Option<String>,
    /// Titel.
    pub title: String,
    /// Beschreibung.
    #[serde(default)]
    pub description: Option<String>,
    /// Ort als Text.
    #[serde(default)]
    pub location: Option<String>,
    /// Breite WGS84 [°].
    #[serde(default)]
    pub latitude_deg: Option<f64>,
    /// Länge WGS84 [°].
    #[serde(default)]
    pub longitude_deg: Option<f64>,
    /// Zeitpunkt des Termins (UTC).
    pub event_utc: String,
    /// Zeitpunkt der Erinnerung (UTC).
    pub remind_utc: String,
    /// Erledigt am (UTC).
    #[serde(default)]
    pub dismissed_at: Option<String>,
    /// Erstellt (UTC).
    #[serde(default)]
    pub created_at: String,
}

/// UTC-Zeit in einheitlicher Schreibweise (sortierbar als Text).
fn utc(s: &str) -> StorageResult<String> {
    Ok(UtcInstant::parse_iso8601(s)?.to_iso8601())
}

const SUMMARY_COLUMNS: &str =
    "id, project_id, label, state, chunks_total, chunks_done, error, created_at, updated_at, result IS NOT NULL";

fn summary(row: &Row<'_>) -> rusqlite::Result<(SearchJobSummary, String)> {
    let state: String = row.get(3)?;
    Ok((
        SearchJobSummary {
            id: row.get(0)?,
            project_id: row.get(1)?,
            label: row.get(2)?,
            state: JobState::Queued,
            chunks_total: row.get(4)?,
            chunks_done: row.get(5)?,
            error: row.get(6)?,
            created_at: row.get(7)?,
            updated_at: row.get(8)?,
            has_result: row.get(9)?,
        },
        state,
    ))
}

fn with_state((mut s, state): (SearchJobSummary, String)) -> StorageResult<SearchJobSummary> {
    s.state = JobState::parse(&state)?;
    Ok(s)
}

fn missing(id: &str) -> StorageError {
    StorageError::SearchJob(format!("Suchauftrag {id} nicht gefunden"))
}

impl ProjectStore {
    /// Legt einen Auftrag an (Zustand QUEUED, ans Ende der Warteschlange).
    pub fn create_search_job(&mut self, job: &NewSearchJob, now: &str) -> StorageResult<SearchJobSummary> {
        let id = normalize_id(&job.id)?;
        let project_id = job.project_id.as_deref().map(normalize_id).transpose()?;
        let label = job.label.trim();
        if label.is_empty() || label.chars().count() > 200 {
            return Err(StorageError::SearchJob("Bezeichnung mit 1 bis 200 Zeichen".into()));
        }
        if job.chunks_total == 0 || job.chunks_total > 10_000 {
            return Err(StorageError::SearchJob("1 bis 10 000 Zeitabschnitte".into()));
        }
        serde_json::from_str::<serde_json::Value>(&job.request_json)
            .map_err(|e| StorageError::SearchJob(format!("Suchanfrage ist kein JSON: {e}")))?;
        let now = utc(now)?;
        let tx = self.conn.transaction()?;
        let order: i64 = tx.query_row("SELECT COALESCE(MAX(queue_order), 0) + 1 FROM search_jobs", [], |r| {
            r.get(0)
        })?;
        tx.execute(
            "INSERT INTO search_jobs (id, project_id, label, state, request, chunks_total, chunks_done, result, error,
                 created_at, updated_at, queue_order)
             VALUES (?1, ?2, ?3, 'QUEUED', ?4, ?5, 0, NULL, NULL, ?6, ?6, ?7)",
            params![id, project_id, label, job.request_json, job.chunks_total, now, order],
        )?;
        tx.commit()?;
        self.search_job_summary(&id)?.ok_or_else(|| missing(&id))
    }

    fn search_job_summary(&self, id: &str) -> StorageResult<Option<SearchJobSummary>> {
        self.conn
            .query_row(
                &format!("SELECT {SUMMARY_COLUMNS} FROM search_jobs WHERE id = ?1"),
                [id],
                summary,
            )
            .optional()?
            .map(with_state)
            .transpose()
    }

    /// Alle Aufträge, neueste zuerst.
    pub fn list_search_jobs(&self) -> StorageResult<Vec<SearchJobSummary>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {SUMMARY_COLUMNS} FROM search_jobs ORDER BY queue_order DESC"
        ))?;
        let rows = stmt.query_map([], summary)?.collect::<Result<Vec<_>, _>>()?;
        rows.into_iter().map(with_state).collect()
    }

    /// Auftrag mit Anfrage und Zwischenergebnis.
    pub fn load_search_job(&self, id: &str) -> StorageResult<Option<SearchJobRecord>> {
        let id = normalize_id(id)?;
        let Some(s) = self.search_job_summary(&id)? else {
            return Ok(None);
        };
        let (request_json, result_json) =
            self.conn
                .query_row("SELECT request, result FROM search_jobs WHERE id = ?1", [&id], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
                })?;
        Ok(Some(SearchJobRecord {
            summary: s,
            request_json,
            result_json,
        }))
    }

    /// Nächster wartender Auftrag (ältester zuerst).
    pub fn next_queued_search_job(&self) -> StorageResult<Option<SearchJobSummary>> {
        self.conn
            .query_row(
                &format!(
                    "SELECT {SUMMARY_COLUMNS} FROM search_jobs WHERE state = 'QUEUED' ORDER BY queue_order ASC LIMIT 1"
                ),
                [],
                summary,
            )
            .optional()?
            .map(with_state)
            .transpose()
    }

    /// Zustandswechsel. Fortsetzen (→ QUEUED) reiht den Auftrag hinten ein; die Fehlermeldung wird nur bei
    /// FAILED gesetzt und sonst gelöscht.
    pub fn set_search_job_state(
        &mut self,
        id: &str,
        to: JobState,
        error: Option<&str>,
        now: &str,
    ) -> StorageResult<SearchJobSummary> {
        let id = normalize_id(id)?;
        let now = utc(now)?;
        let tx = self.conn.transaction()?;
        let state: Option<String> = tx
            .query_row("SELECT state FROM search_jobs WHERE id = ?1", [&id], |r| r.get(0))
            .optional()?;
        let from = JobState::parse(&state.ok_or_else(|| missing(&id))?)?;
        if !from.allows(to) {
            return Err(StorageError::SearchJob(format!(
                "Auftrag ist {} und kann nicht zu {} wechseln",
                from.as_str(),
                to.as_str()
            )));
        }
        let error = if to == JobState::Failed { error } else { None };
        if to == JobState::Queued {
            let order: i64 = tx.query_row("SELECT COALESCE(MAX(queue_order), 0) + 1 FROM search_jobs", [], |r| {
                r.get(0)
            })?;
            tx.execute(
                "UPDATE search_jobs SET state = ?2, error = NULL, updated_at = ?3, queue_order = ?4 WHERE id = ?1",
                params![id, to.as_str(), now, order],
            )?;
        } else {
            tx.execute(
                "UPDATE search_jobs SET state = ?2, error = ?3, updated_at = ?4 WHERE id = ?1",
                params![id, to.as_str(), error, now],
            )?;
        }
        tx.commit()?;
        self.search_job_summary(&id)?.ok_or_else(|| missing(&id))
    }

    /// Speichert einen fertigen Zeitabschnitt: Zähler und zusammengeführtes Ergebnis in einer Transaktion.
    /// `chunk_index` muss der nächste offene Abschnitt sein und der Auftrag muss laufen; sonst wird nichts
    /// geändert. Nach dem letzten Abschnitt ist der Auftrag COMPLETED.
    pub fn record_search_chunk(
        &mut self,
        id: &str,
        chunk_index: u32,
        result_json: &str,
        now: &str,
    ) -> StorageResult<SearchJobSummary> {
        let id = normalize_id(id)?;
        let now = utc(now)?;
        serde_json::from_str::<serde_json::Value>(result_json)
            .map_err(|e| StorageError::SearchJob(format!("Ergebnis ist kein JSON: {e}")))?;
        let tx = self.conn.transaction()?;
        let row: Option<(String, u32, u32)> = tx
            .query_row(
                "SELECT state, chunks_done, chunks_total FROM search_jobs WHERE id = ?1",
                [&id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let (state, done, total) = row.ok_or_else(|| missing(&id))?;
        if JobState::parse(&state)? != JobState::Running {
            return Err(StorageError::SearchJob(format!(
                "Abschnitt nicht gespeichert: Auftrag ist {state}"
            )));
        }
        if chunk_index != done || done >= total {
            return Err(StorageError::SearchJob(format!(
                "Abschnitt {} erwartet, {} erhalten",
                done + 1,
                chunk_index + 1
            )));
        }
        let next = if done + 1 == total { "COMPLETED" } else { "RUNNING" };
        tx.execute(
            "UPDATE search_jobs SET chunks_done = ?2, result = ?3, state = ?4, updated_at = ?5 WHERE id = ?1",
            params![id, done + 1, result_json, next, now],
        )?;
        tx.commit()?;
        self.search_job_summary(&id)?.ok_or_else(|| missing(&id))
    }

    /// Beim Start: Aufträge, die beim Beenden liefen, gelten als unterbrochen. Liefert die Anzahl.
    pub fn interrupt_running_search_jobs(&mut self, now: &str) -> StorageResult<usize> {
        let now = utc(now)?;
        Ok(self.conn.execute(
            "UPDATE search_jobs SET state = 'INTERRUPTED', updated_at = ?1 WHERE state = 'RUNNING'",
            [now],
        )?)
    }

    /// Löscht einen Auftrag (nicht während er rechnet). Erinnerungen bleiben.
    pub fn delete_search_job(&mut self, id: &str) -> StorageResult<bool> {
        let id = normalize_id(id)?;
        if let Some(s) = self.search_job_summary(&id)? {
            if s.state == JobState::Running {
                return Err(StorageError::SearchJob(
                    "Auftrag rechnet; zuerst anhalten oder abbrechen".into(),
                ));
            }
        }
        Ok(self.conn.execute("DELETE FROM search_jobs WHERE id = ?1", [id])? > 0)
    }

    // ---------- Erinnerungen ----------

    /// Legt eine Erinnerung an (oder ersetzt sie bei gleicher ID).
    pub fn save_reminder(&mut self, r: &Reminder, now: &str) -> StorageResult<Reminder> {
        let id = normalize_id(&r.id)?;
        let title = r.title.trim();
        if title.is_empty() || title.chars().count() > 300 {
            return Err(StorageError::SearchJob(
                "Titel der Erinnerung mit 1 bis 300 Zeichen".into(),
            ));
        }
        let event = utc(&r.event_utc)?;
        let remind = utc(&r.remind_utc)?;
        if remind > event {
            return Err(StorageError::SearchJob("Erinnerung liegt nach dem Termin".into()));
        }
        for (v, lim) in [(r.latitude_deg, 90.0), (r.longitude_deg, 180.0)] {
            if let Some(v) = v {
                if !v.is_finite() || v.abs() > lim {
                    return Err(StorageError::SearchJob(
                        "Koordinate ausserhalb des Wertebereichs".into(),
                    ));
                }
            }
        }
        let job = r.job_id.as_deref().map(normalize_id).transpose()?;
        let project = r.project_id.as_deref().map(normalize_id).transpose()?;
        let now = utc(now)?;
        self.conn.execute(
            "INSERT INTO reminders (id, job_id, project_id, title, description, location, latitude, longitude,
                 event_utc, remind_utc, dismissed_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, NULL, ?11)
             ON CONFLICT(id) DO UPDATE SET title = excluded.title, description = excluded.description,
                 location = excluded.location, latitude = excluded.latitude, longitude = excluded.longitude,
                 event_utc = excluded.event_utc, remind_utc = excluded.remind_utc, dismissed_at = NULL",
            params![
                id,
                job,
                project,
                title,
                r.description,
                r.location,
                r.latitude_deg,
                r.longitude_deg,
                event,
                remind,
                now
            ],
        )?;
        self.reminder(&id)?
            .ok_or_else(|| StorageError::SearchJob(format!("Erinnerung {id} nicht gefunden")))
    }

    fn reminders_where(&self, clause: &str, args: &[&dyn rusqlite::ToSql]) -> StorageResult<Vec<Reminder>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT id, job_id, project_id, title, description, location, latitude, longitude, event_utc,
                    remind_utc, dismissed_at, created_at
             FROM reminders {clause} ORDER BY remind_utc ASC, id ASC"
        ))?;
        let rows = stmt.query_map(args, |r| {
            Ok(Reminder {
                id: r.get(0)?,
                job_id: r.get(1)?,
                project_id: r.get(2)?,
                title: r.get(3)?,
                description: r.get(4)?,
                location: r.get(5)?,
                latitude_deg: r.get(6)?,
                longitude_deg: r.get(7)?,
                event_utc: r.get(8)?,
                remind_utc: r.get(9)?,
                dismissed_at: r.get(10)?,
                created_at: r.get(11)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    fn reminder(&self, id: &str) -> StorageResult<Option<Reminder>> {
        Ok(self.reminders_where("WHERE id = ?1", &[&id])?.into_iter().next())
    }

    /// Alle Erinnerungen, früheste zuerst.
    pub fn list_reminders(&self) -> StorageResult<Vec<Reminder>> {
        self.reminders_where("", &[])
    }

    /// Fällige, nicht erledigte Erinnerungen (Erinnerungszeit erreicht).
    pub fn due_reminders(&self, now: &str) -> StorageResult<Vec<Reminder>> {
        let now = utc(now)?;
        self.reminders_where("WHERE dismissed_at IS NULL AND remind_utc <= ?1", &[&now])
    }

    /// Markiert eine Erinnerung als erledigt.
    pub fn dismiss_reminder(&mut self, id: &str, now: &str) -> StorageResult<bool> {
        let id = normalize_id(id)?;
        let now = utc(now)?;
        Ok(self
            .conn
            .execute("UPDATE reminders SET dismissed_at = ?2 WHERE id = ?1", params![id, now])?
            > 0)
    }

    /// Löscht eine Erinnerung.
    pub fn delete_reminder(&mut self, id: &str) -> StorageResult<bool> {
        let id = normalize_id(id)?;
        Ok(self.conn.execute("DELETE FROM reminders WHERE id = ?1", [id])? > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "11111111-1111-4111-8111-111111111111";
    const B: &str = "22222222-2222-4222-8222-222222222222";
    const T0: &str = "2026-12-18T10:00:00Z";

    fn job(id: &str, chunks: u32) -> NewSearchJob {
        NewSearchJob {
            id: id.into(),
            project_id: None,
            label: "Mond über Eiger".into(),
            request_json: r#"{"mode":"DATES"}"#.into(),
            chunks_total: chunks,
        }
    }

    #[test]
    fn queue_order_and_chunk_progress() {
        let mut s = ProjectStore::open_in_memory().unwrap();
        s.create_search_job(&job(A, 2), T0).unwrap();
        s.create_search_job(&job(B, 1), T0).unwrap();
        assert_eq!(s.next_queued_search_job().unwrap().unwrap().id, A);
        s.set_search_job_state(A, JobState::Running, None, T0).unwrap();
        assert_eq!(s.next_queued_search_job().unwrap().unwrap().id, B);
        // Falscher Abschnitt: nichts geändert.
        assert!(s.record_search_chunk(A, 1, "{}", T0).is_err());
        let j = s.record_search_chunk(A, 0, r#"{"n":1}"#, T0).unwrap();
        assert_eq!((j.state, j.chunks_done), (JobState::Running, 1));
        let j = s.record_search_chunk(A, 1, r#"{"n":2}"#, T0).unwrap();
        assert_eq!((j.state, j.chunks_done), (JobState::Completed, 2));
        let r = s.load_search_job(A).unwrap().unwrap();
        assert_eq!(r.result_json.as_deref(), Some(r#"{"n":2}"#));
        assert!(
            s.set_search_job_state(A, JobState::Queued, None, T0).is_err(),
            "fertig bleibt fertig"
        );
    }

    #[test]
    fn pause_resume_and_interruption_keep_the_saved_chunks() {
        let mut s = ProjectStore::open_in_memory().unwrap();
        s.create_search_job(&job(A, 3), T0).unwrap();
        s.set_search_job_state(A, JobState::Running, None, T0).unwrap();
        s.record_search_chunk(A, 0, r#"{"n":1}"#, T0).unwrap();
        // Angehalten: weitere Abschnitte werden abgewiesen.
        s.set_search_job_state(A, JobState::Paused, None, T0).unwrap();
        assert!(s.record_search_chunk(A, 1, "{}", T0).is_err());
        let j = s.set_search_job_state(A, JobState::Queued, None, T0).unwrap();
        assert_eq!(j.chunks_done, 1);
        s.set_search_job_state(A, JobState::Running, None, T0).unwrap();
        // App beendet: beim nächsten Start unterbrochen, Stand bleibt.
        assert_eq!(s.interrupt_running_search_jobs(T0).unwrap(), 1);
        let j = s.load_search_job(A).unwrap().unwrap();
        assert_eq!((j.summary.state, j.summary.chunks_done), (JobState::Interrupted, 1));
        assert_eq!(j.result_json.as_deref(), Some(r#"{"n":1}"#));
        assert!(j.summary.state.resumable());
        // Abbrechen: endgültig, Zwischenergebnis bleibt.
        let j = s.set_search_job_state(A, JobState::Cancelled, None, T0).unwrap();
        assert!(j.has_result && !j.state.resumable());
        assert!(s.delete_search_job(A).unwrap());
    }

    #[test]
    fn running_job_cannot_be_deleted_and_failed_keeps_message() {
        let mut s = ProjectStore::open_in_memory().unwrap();
        s.create_search_job(&job(A, 1), T0).unwrap();
        s.set_search_job_state(A, JobState::Running, None, T0).unwrap();
        assert!(s.delete_search_job(A).is_err());
        let j = s
            .set_search_job_state(A, JobState::Failed, Some("E_DEM: keine Daten"), T0)
            .unwrap();
        assert_eq!(j.error.as_deref(), Some("E_DEM: keine Daten"));
        let j = s.set_search_job_state(A, JobState::Queued, None, T0).unwrap();
        assert_eq!(j.error, None);
    }

    #[test]
    fn reminders_become_due_and_can_be_dismissed() {
        let mut s = ProjectStore::open_in_memory().unwrap();
        let r = Reminder {
            id: A.into(),
            job_id: Some(B.into()),
            project_id: None,
            title: "Vollmond hinter Eiger".into(),
            description: None,
            location: Some("Gurten".into()),
            latitude_deg: Some(46.9188),
            longitude_deg: Some(7.4396),
            event_utc: "2027-02-20T16:52:10Z".into(),
            remind_utc: "2027-02-17T16:52:10Z".into(),
            dismissed_at: None,
            created_at: String::new(),
        };
        s.save_reminder(&r, T0).unwrap();
        assert!(s.due_reminders("2027-02-17T16:52:09Z").unwrap().is_empty());
        assert_eq!(s.due_reminders("2027-02-17T16:52:10Z").unwrap().len(), 1);
        assert!(s.dismiss_reminder(A, "2027-02-17T17:00:00Z").unwrap());
        assert!(s.due_reminders("2027-02-18T00:00:00Z").unwrap().is_empty());
        let bad = Reminder {
            remind_utc: "2027-02-21T00:00:00Z".into(),
            ..r
        };
        assert!(s.save_reminder(&bad, T0).is_err(), "Erinnerung nach dem Termin");
    }
}
