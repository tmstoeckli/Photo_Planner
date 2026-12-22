//! Suchaufträge im Hintergrund und Erinnerungen (SRCH-004, P4 Etappe 3, ADR-0031).
//!
//! Ein Arbeits-Thread arbeitet die Warteschlange ab: immer ein Auftrag, Monat für Monat. Nach jedem Monat
//! wird das zusammengeführte Zwischenergebnis gespeichert (eine Transaktion, `pp_storage::search_jobs`).
//! Anhalten und Abbrechen wirken beim nächsten Fortschrittsschritt der Suche; der angefangene Monat wird
//! verworfen, gespeicherte Monate bleiben. Projekte werden dabei nie geschrieben.

use crate::{dem_read, lock, stamp, AppState, CmdResult, CommandError};
use pp_astro::SofaEphemeris;
use pp_core::provenance::CalculationResult;
use pp_core::CoreError;
use pp_geo::ElevationModel;
use pp_search::jobs::{chunk_request, merge, plan_chunks};
use pp_search::{run_search_with_access, AccessField, SearchReport, SearchRequest};
use pp_storage::search_jobs::{JobState, NewSearchJob, Reminder, SearchJobSummary};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::Manager;

/// Zustand der Ablaufsteuerung.
#[derive(Default)]
pub(crate) struct JobControl {
    /// Arbeits-Thread läuft.
    worker: AtomicBool,
    /// Auftrag, der gerade rechnet.
    current: Mutex<Option<String>>,
    /// Anhalten bzw. Abbrechen des laufenden Auftrags angefordert.
    pause: AtomicBool,
    cancel: AtomicBool,
    /// Fortschritt: (Anteil am ganzen Auftrag, Abschnitt, Phase).
    progress: Mutex<(f64, usize, String)>,
}

pub(crate) fn now_utc() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as f64)
        .unwrap_or(0.0);
    pp_core::time::UtcInstant::from_unix_seconds(secs)
        .map(|t| t.to_iso8601())
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".into())
}

/// Beim Start: laufende Aufträge der letzten Sitzung gelten als unterbrochen.
pub(crate) fn interrupt_on_start(store: &mut pp_storage::ProjectStore) {
    let _ = store.interrupt_running_search_jobs(&now_utc());
}

fn set_state(app: &tauri::AppHandle, id: &str, to: JobState, error: Option<&str>) -> CmdResult<SearchJobSummary> {
    let state = app.state::<AppState>();
    let summary = lock(&state)?.set_search_job_state(id, to, error, &now_utc())?;
    Ok(summary)
}

/// Startet den Arbeits-Thread, falls er nicht schon läuft.
fn ensure_worker(app: &tauri::AppHandle) {
    let state = app.state::<AppState>();
    if state.jobs.worker.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || loop {
        let next = {
            let state = app.state::<AppState>();
            lock(&state)
                .ok()
                .and_then(|s| s.next_queued_search_job().ok().flatten())
        };
        match next {
            Some(job) => run_job(&app, &job.id),
            None => {
                let state = app.state::<AppState>();
                state.jobs.worker.store(false, Ordering::SeqCst);
                // Zwischen Abfrage und Ende eingereiht? Dann weiter, sofern kein anderer Thread übernommen hat.
                let again = lock(&state)
                    .ok()
                    .and_then(|s| s.next_queued_search_job().ok().flatten())
                    .is_some();
                if !again || state.jobs.worker.swap(true, Ordering::SeqCst) {
                    return;
                }
            }
        }
    });
}

fn run_job(app: &tauri::AppHandle, id: &str) {
    let state = app.state::<AppState>();
    let control = &state.jobs;
    control.pause.store(false, Ordering::SeqCst);
    control.cancel.store(false, Ordering::SeqCst);
    if set_state(app, id, JobState::Running, None).is_err() {
        return;
    }
    if let Ok(mut c) = control.current.lock() {
        *c = Some(id.to_string());
    }
    let outcome = work(app, id);
    if let Ok(mut c) = control.current.lock() {
        *c = None;
    }
    let end = match outcome {
        Ok(()) => None,
        Err(e) if e.code == "E_CANCELLED" => Some((
            if control.cancel.load(Ordering::SeqCst) {
                JobState::Cancelled
            } else {
                JobState::Paused
            },
            None,
        )),
        Err(e) => Some((JobState::Failed, Some(format!("{}: {}", e.code, e.message)))),
    };
    if let Some((to, error)) = end {
        let _ = set_state(app, id, to, error.as_deref());
    }
    if let Ok(mut p) = control.progress.lock() {
        *p = (0.0, 0, String::new());
    };
}

/// Gehzeit-Feld der Grundkarte als Zugang für die Suche.
struct Walking(pp_offline::walking::WalkingField);

impl AccessField for Walking {
    fn walking_minutes(&self, latitude_deg: f64, longitude_deg: f64) -> Option<f64> {
        self.0.minutes_at(latitude_deg, longitude_deg)
    }
}

fn work(app: &tauri::AppHandle, id: &str) -> CmdResult<()> {
    let state = app.state::<AppState>();
    let control = &state.jobs;
    let record = lock(&state)?
        .load_search_job(id)?
        .ok_or_else(|| CommandError::new("E_SEARCH_JOB", "Auftrag nicht gefunden"))?;
    let request: SearchRequest = serde_json::from_str(&record.request_json)
        .map_err(|e| CommandError::new("E_SEARCH_JOB", format!("Gespeicherte Anfrage unlesbar: {e}")))?;
    let mut acc: Option<CalculationResult<SearchReport>> = match &record.result_json {
        Some(j) => Some(
            serde_json::from_str(j)
                .map_err(|e| CommandError::new("E_SEARCH_JOB", format!("Zwischenergebnis unlesbar: {e}")))?,
        ),
        None => None,
    };
    let chunks = plan_chunks(&request)?;
    if chunks.len() != record.summary.chunks_total as usize {
        return Err(CommandError::new(
            "E_SEARCH_JOB",
            "Abschnitte passen nicht zum gespeicherten Auftrag",
        ));
    }
    let total = chunks.len() as f64;
    // Wegnetz einmal je Auftrag; Höhen aus dem Höhenmodell, ohne Modell gilt der Weg als eben.
    let walking = match &request.access {
        Some(a) => {
            let dem = dem_read(&state)?;
            let elevation = |lat: f64, lon: f64| dem.set().elevation_m(lat, lon).ok().flatten();
            let field = crate::offline::offline(&state)
                .walking_field([a.start_latitude_deg, a.start_longitude_deg], a.max_minutes, &elevation)
                .map_err(|m| CommandError::new("E_WALKING", m))?;
            Some(Walking(field))
        }
        None => None,
    };
    for chunk in chunks.iter().skip(record.summary.chunks_done as usize) {
        let i = chunk.index;
        let progress = |f: f64, phase: &str| {
            if let Ok(mut p) = control.progress.lock() {
                *p = ((i as f64 + f) / total, i, phase.to_string());
            }
            !(control.pause.load(Ordering::Relaxed) || control.cancel.load(Ordering::Relaxed))
        };
        if !progress(0.0, "Start") {
            return Err(CoreError::Cancelled.into());
        }
        let result = {
            let dem = dem_read(&state)?;
            let access = walking.as_ref().map(|w| w as &(dyn AccessField + Sync));
            run_search_with_access(
                &chunk_request(&request, chunk),
                dem.set(),
                &SofaEphemeris,
                access,
                &progress,
            )?
        };
        acc = Some(stamp(merge(acc, result, request.max_results)));
        let json = serde_json::to_string(&acc)
            .map_err(|e| CommandError::new("E_SEARCH_JOB", format!("Ergebnis nicht speicherbar: {e}")))?;
        lock(&state)?.record_search_chunk(id, i as u32, &json, &now_utc())?;
    }
    Ok(())
}

/// Legt einen Auftrag an und reiht ihn ein. Die Anfrage wird wie die Einzelsuche geprüft, Zeitraum bis 10 Jahre.
#[tauri::command]
pub(crate) fn search_job_create(
    app: tauri::AppHandle,
    id: String,
    label: String,
    project_id: Option<String>,
    request: SearchRequest,
) -> CmdResult<SearchJobSummary> {
    let chunks = plan_chunks(&request)?;
    let request_json = serde_json::to_string(&request)
        .map_err(|e| CommandError::new("E_SEARCH_JOB", format!("Anfrage nicht speicherbar: {e}")))?;
    let summary = {
        let state = app.state::<AppState>();
        let mut store = lock(&state)?;
        store.create_search_job(
            &NewSearchJob {
                id,
                project_id,
                label,
                request_json,
                chunks_total: chunks.len() as u32,
            },
            &now_utc(),
        )?
    };
    ensure_worker(&app);
    Ok(summary)
}

/// Alle Aufträge, neueste zuerst.
#[tauri::command]
pub(crate) fn search_jobs_list(state: tauri::State<'_, AppState>) -> CmdResult<Vec<SearchJobSummary>> {
    Ok(lock(&state)?.list_search_jobs()?)
}

/// Auftrag mit Anfrage und (Zwischen-)Ergebnis.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SearchJobView {
    #[serde(flatten)]
    summary: SearchJobSummary,
    request: SearchRequest,
    result: Option<CalculationResult<SearchReport>>,
}

#[tauri::command]
pub(crate) fn search_job_load(state: tauri::State<'_, AppState>, id: String) -> CmdResult<SearchJobView> {
    let r = lock(&state)?
        .load_search_job(&id)?
        .ok_or_else(|| CommandError::new("E_SEARCH_JOB", "Auftrag nicht gefunden"))?;
    let bad = |e: serde_json::Error| CommandError::new("E_SEARCH_JOB", format!("Gespeicherter Auftrag unlesbar: {e}"));
    Ok(SearchJobView {
        request: serde_json::from_str(&r.request_json).map_err(bad)?,
        result: r
            .result_json
            .as_deref()
            .map(serde_json::from_str)
            .transpose()
            .map_err(bad)?,
        summary: r.summary,
    })
}

/// Fortschritt des laufenden Auftrags.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct JobStatus {
    job_id: Option<String>,
    fraction: f64,
    chunk_index: usize,
    phase: String,
}

#[tauri::command]
pub(crate) fn search_job_status(state: tauri::State<'_, AppState>) -> JobStatus {
    let job_id = state.jobs.current.lock().ok().and_then(|c| c.clone());
    let (fraction, chunk_index, phase) =
        state
            .jobs
            .progress
            .lock()
            .map(|p| p.clone())
            .unwrap_or((0.0, 0, String::new()));
    JobStatus {
        job_id,
        fraction,
        chunk_index,
        phase,
    }
}

fn is_current(state: &AppState, id: &str) -> bool {
    state.jobs.current.lock().is_ok_and(|c| c.as_deref() == Some(id))
}

/// Hält einen Auftrag an: der laufende beim nächsten Schritt (angefangener Monat wird verworfen), ein wartender sofort.
#[tauri::command]
pub(crate) fn search_job_pause(app: tauri::AppHandle, id: String) -> CmdResult<()> {
    let state = app.state::<AppState>();
    if is_current(&state, &id) {
        state.jobs.pause.store(true, Ordering::SeqCst);
        return Ok(());
    }
    set_state(&app, &id, JobState::Paused, None).map(|_| ())
}

/// Bricht einen Auftrag endgültig ab; das gespeicherte Zwischenergebnis bleibt.
#[tauri::command]
pub(crate) fn search_job_cancel(app: tauri::AppHandle, id: String) -> CmdResult<()> {
    let state = app.state::<AppState>();
    if is_current(&state, &id) {
        state.jobs.cancel.store(true, Ordering::SeqCst);
        return Ok(());
    }
    set_state(&app, &id, JobState::Cancelled, None).map(|_| ())
}

/// Setzt einen angehaltenen, unterbrochenen oder fehlgeschlagenen Auftrag fort (hinten in der Warteschlange).
#[tauri::command]
pub(crate) fn search_job_resume(app: tauri::AppHandle, id: String) -> CmdResult<SearchJobSummary> {
    let s = set_state(&app, &id, JobState::Queued, None)?;
    ensure_worker(&app);
    Ok(s)
}

/// Löscht einen Auftrag (nicht während er rechnet).
#[tauri::command]
pub(crate) fn search_job_delete(state: tauri::State<'_, AppState>, id: String) -> CmdResult<bool> {
    if is_current(&state, &id) {
        return Err(CommandError::new(
            "E_SEARCH_JOB",
            "Auftrag rechnet; zuerst anhalten oder abbrechen",
        ));
    }
    Ok(lock(&state)?.delete_search_job(&id)?)
}

// ---------- Erinnerungen ----------

#[tauri::command]
pub(crate) fn reminder_save(state: tauri::State<'_, AppState>, reminder: Reminder) -> CmdResult<Reminder> {
    Ok(lock(&state)?.save_reminder(&reminder, &now_utc())?)
}

#[tauri::command]
pub(crate) fn reminders_list(state: tauri::State<'_, AppState>) -> CmdResult<Vec<Reminder>> {
    Ok(lock(&state)?.list_reminders()?)
}

/// Fällige, nicht erledigte Erinnerungen (Zeit dieses Rechners).
#[tauri::command]
pub(crate) fn reminders_due(state: tauri::State<'_, AppState>) -> CmdResult<Vec<Reminder>> {
    Ok(lock(&state)?.due_reminders(&now_utc())?)
}

#[tauri::command]
pub(crate) fn reminder_dismiss(state: tauri::State<'_, AppState>, id: String) -> CmdResult<bool> {
    Ok(lock(&state)?.dismiss_reminder(&id, &now_utc())?)
}

#[tauri::command]
pub(crate) fn reminder_delete(state: tauri::State<'_, AppState>, id: String) -> CmdResult<bool> {
    Ok(lock(&state)?.delete_reminder(&id)?)
}
