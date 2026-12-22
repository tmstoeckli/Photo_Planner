//! Abgleich im Hintergrund (PRJ-003, ADR-0057): Solange das Programm läuft und der Haken gesetzt ist, gleicht es einmal kurz nach dem
//! Start, 30 Sekunden nach dem Speichern eines Projekts und danach alle 15 Minuten mit dem Sync-Ordner ab. Der Abgleich ist derselbe wie
//! der Knopf «Jetzt abgleichen»: Konflikte entscheidet er nie, sie erscheinen in der Übersicht; vorher wird bei Bedarf gesichert.

use crate::backup::run_sync;
use crate::{lock, AppState};
use pp_storage::sync::SyncReport;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::Manager;

/// Pause zwischen zwei Prüfungen, ob ein Lauf fällig ist.
const TICK: Duration = Duration::from_secs(5);
/// Erster Lauf nach dem Start (die Oberfläche soll zuerst da sein).
const FIRST_RUN_AFTER: Duration = Duration::from_secs(15);
/// Ruhe nach dem Speichern eines Projekts, bevor abgeglichen wird.
const QUIET_AFTER_SAVE: Duration = Duration::from_secs(30);
/// Regelmässiger Lauf.
const PERIOD: Duration = Duration::from_secs(15 * 60);
/// So lange darf die Prüfung, ob der Ordner erreichbar ist (Netzlaufwerk), höchstens dauern.
const REACH_TIMEOUT: Duration = Duration::from_secs(5);

/// Ergebnis des letzten Laufs im Hintergrund.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    /// Zeitpunkt (UTC).
    at: String,
    /// Bericht, wenn der Lauf gelang.
    report: Option<SyncReport>,
    /// Fehlercode, wenn nicht (`E_SYNC_LOCKED`: Passphrase fehlt).
    error_code: Option<String>,
    /// Meldung zum Fehler.
    error: Option<String>,
    /// Der Lauf hat lokale Projekte oder Einträge verändert (Listen neu laden).
    local_changed: bool,
}

/// Stand für die Oberfläche.
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AutoStatus {
    /// Zählt die Läufe; die Oberfläche merkt sich den zuletzt gesehenen Wert.
    counter: u64,
    last: Option<Outcome>,
}

#[derive(Default)]
struct Inner {
    dirty_since: Option<Instant>,
    last_run: Option<Instant>,
    status: AutoStatus,
}

/// Zeitplan und Ergebnis des Abgleichs im Hintergrund.
#[derive(Default)]
pub struct SyncAuto {
    inner: Mutex<Inner>,
}

impl SyncAuto {
    fn with<R>(&self, f: impl FnOnce(&mut Inner) -> R) -> Option<R> {
        self.inner.lock().ok().map(|mut g| f(&mut g))
    }

    /// Ein Projekt wurde gespeichert.
    pub fn nudge(&self) {
        self.with(|i| {
            i.dirty_since.get_or_insert_with(Instant::now);
        });
    }

    /// Ein Abgleich lief (von Hand oder im Hintergrund): Zeitplan zurücksetzen.
    pub fn ran(&self) {
        self.with(|i| i.last_run = Some(Instant::now()));
    }

    /// Letzter Lauf im Hintergrund.
    pub fn status(&self) -> AutoStatus {
        self.with(|i| i.status.clone()).unwrap_or_default()
    }

    fn due(&self, started: Instant) -> bool {
        self.due_at(Instant::now(), started)
    }

    /// Ob zum Zeitpunkt `now` ein Lauf fällig ist; `started` ist der Start des Programms.
    fn due_at(&self, now: Instant, started: Instant) -> bool {
        self.with(|i| {
            let first = i.last_run.is_none() && now.duration_since(started) >= FIRST_RUN_AFTER;
            let saved = i.dirty_since.is_some_and(|d| now.duration_since(d) >= QUIET_AFTER_SAVE);
            let periodic = i.last_run.is_some_and(|l| now.duration_since(l) >= PERIOD);
            first || saved || periodic
        })
        .unwrap_or(false)
    }

    fn record(&self, at: String, result: Result<SyncReport, (String, String)>) {
        self.with(|i| {
            i.last_run = Some(Instant::now());
            i.status.counter += 1;
            i.status.last = Some(match result {
                Ok(report) => Outcome {
                    at,
                    local_changed: !(report.pulled.is_empty()
                        && report.trashed.is_empty()
                        && report.removed.is_empty()),
                    report: Some(report),
                    error_code: None,
                    error: None,
                },
                Err((code, message)) => Outcome {
                    at,
                    report: None,
                    error_code: Some(code),
                    error: Some(message),
                    local_changed: false,
                },
            });
        });
    }
}

/// Ob der Ordner innerhalb kurzer Zeit antwortet (ein getrenntes Netzlaufwerk darf das Programm nicht aufhalten).
fn reachable(dir: PathBuf) -> bool {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(dir.is_dir());
    });
    rx.recv_timeout(REACH_TIMEOUT).unwrap_or(false)
}

fn run_once(state: &AppState) {
    // Neue Speicherungen während des Laufs lösen den nächsten aus.
    state.sync_auto.with(|i| i.dirty_since = None);
    let at = pp_core::time::UtcInstant::from_unix_seconds(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0),
    )
    .map(|u| u.to_iso8601())
    .unwrap_or_default();
    let folder = lock(state).ok().and_then(|s| s.sync_folder().ok().flatten());
    let result = match folder {
        None => return,
        Some(f) if !reachable(PathBuf::from(&f)) => Err((
            "E_SAFETY".to_owned(),
            "Der Sync-Ordner ist nicht erreichbar; der nächste Versuch folgt später".to_owned(),
        )),
        Some(_) => run_sync(state).map_err(|e| (e.code.to_owned(), e.message)),
    };
    state.sync_auto.record(at, result);
}

/// Startet den Hintergrundfaden (läuft bis zum Ende des Programms).
pub fn spawn(app: tauri::AppHandle) {
    let started = Instant::now();
    std::thread::spawn(move || loop {
        std::thread::sleep(TICK);
        let state = app.state::<AppState>();
        let on = lock(&state).is_ok_and(|s| s.sync_auto().unwrap_or(false) && s.sync_folder().ok().flatten().is_some());
        if on && state.sync_auto.due(started) {
            run_once(&state);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn the_first_run_follows_the_start_then_saves_and_the_period() {
        let a = SyncAuto::default();
        let t0 = Instant::now();
        assert!(!a.due_at(t0 + secs(14), t0), "zu früh nach dem Start");
        assert!(a.due_at(t0 + secs(15), t0), "erster Lauf");
        a.ran();
        let t1 = Instant::now();
        assert!(!a.due_at(t1 + secs(60), t0), "gleich danach nichts");
        // Speichern löst nach 30 s Ruhe einen Lauf aus, mehrmaliges Speichern verschiebt nicht.
        a.nudge();
        a.nudge();
        let n = Instant::now();
        assert!(!a.due_at(n + secs(29), t0));
        assert!(a.due_at(n + secs(30), t0));
        a.with(|i| i.dirty_since = None);
        assert!(!a.due_at(n + secs(14 * 60), t0));
        assert!(a.due_at(t1 + secs(15 * 60), t0), "regelmässiger Lauf");
    }

    #[test]
    fn the_status_counts_runs_and_flags_local_changes() {
        let a = SyncAuto::default();
        assert_eq!(a.status().counter, 0);
        a.record("2026-12-22T12:00:00Z".into(), Ok(SyncReport::default()));
        let s = a.status();
        assert_eq!(s.counter, 1);
        assert!(!s.last.as_ref().unwrap().local_changed);
        a.record(
            "2026-12-22T12:15:00Z".into(),
            Err(("E_SYNC_LOCKED".into(), "gesperrt".into())),
        );
        let s = a.status();
        assert_eq!(
            (s.counter, s.last.unwrap().error_code.as_deref()),
            (2, Some("E_SYNC_LOCKED"))
        );
    }
}
