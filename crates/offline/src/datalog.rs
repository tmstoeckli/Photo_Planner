//! Aktualisierungsprotokoll der Daten (OFF-003, P4 Etappe 4): eine Zeile JSON je Ereignis in `log.jsonl` im
//! Paketordner. Geschrieben wird beim Übernehmen, Ersetzen und Löschen von Paketen, beim Import von Höhenkacheln,
//! bei Sperren durch Dienst-Einstellungen und Kontingente sowie bei Aktualisierungsprüfungen. Schreibfehler werden
//! übergangen: Das Protokoll darf keinen Download oder Import scheitern lassen.

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::Path;

/// Art des Ereignisses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Action {
    /// Paket neu übernommen.
    Install,
    /// Paket durch einen neueren Stand ersetzt.
    Replace,
    /// Paket gelöscht.
    Delete,
    /// Datei importiert (z. B. Höhenkachel).
    Import,
    /// Abruf durch Dienst-Einstellung oder Kontingent gesperrt.
    Blocked,
    /// Aktualisierung geprüft, kein neuerer Stand.
    Checked,
}

/// Ein Eintrag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// Zeitpunkt (UTC, ISO 8601).
    pub utc: String,
    /// Ereignis.
    pub action: Action,
    /// Paket- oder Dienst-ID.
    pub id: String,
    /// Anzeigename.
    pub label: String,
    /// Einzelheiten (z. B. «Datenstand 2026-12-15 → 2026-12-18»).
    pub detail: String,
}

/// Jetzt (UTC, ISO 8601, ganze Sekunden).
pub fn now_utc() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    pp_core::time::UtcInstant::from_unix_seconds(secs as f64)
        .map(|t| t.to_iso8601())
        .unwrap_or_default()
}

const FILE: &str = "log.jsonl";

/// Hängt einen Eintrag an (Fehler werden übergangen).
pub fn append(root: &Path, action: Action, id: &str, label: &str, detail: &str) {
    let e = Entry {
        utc: now_utc(),
        action,
        id: id.into(),
        label: label.into(),
        detail: detail.into(),
    };
    if let Ok(line) = serde_json::to_string(&e) {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(root.join(FILE))
        {
            let _ = writeln!(f, "{line}");
        }
    }
}

/// Die letzten `limit` Einträge, neueste zuerst (unlesbare Zeilen werden übergangen).
pub fn read(root: &Path, limit: usize) -> Vec<Entry> {
    let text = std::fs::read_to_string(root.join(FILE)).unwrap_or_default();
    let mut out: Vec<Entry> = text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    out.reverse();
    out.truncate(limit);
    out
}
