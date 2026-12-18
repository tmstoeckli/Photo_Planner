//! Import und Export (PRJ-002, P4 Etappe 2, ADR-0030): Dateien lesen und schreiben; die Formate erzeugt und liest
//! `pp_exchange`. Geschrieben wird erst in eine Nebendatei, die danach umbenannt wird: Eine abgebrochene Ausgabe
//! hinterlässt keine halbe Zieldatei.

use crate::{CmdResult, CommandError};
use pp_exchange::csv::{CsvOptions, Table};
use pp_exchange::envelope::{self, ExportInfo};
use pp_exchange::geo::{GeoExport, ImportedPoints};
use pp_exchange::ics::Calendar;
use pp_exchange::pdf::Report;
use pp_exchange::ExchangeError;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Grösste lesbare Datei (Projekt, GPX, KML).
const MAX_READ_BYTES: u64 = 64 * 1024 * 1024;

impl From<ExchangeError> for CommandError {
    fn from(e: ExchangeError) -> Self {
        CommandError::new(e.code(), e.to_string())
    }
}

fn io_error(path: &Path, e: std::io::Error) -> CommandError {
    CommandError::new("E_EXCHANGE_IO", format!("{}: {e}", path.display()))
}

/// Schreibt über eine Nebendatei und benennt sie danach um.
fn write_atomic(path: &str, bytes: &[u8]) -> CmdResult<usize> {
    let target = PathBuf::from(path);
    let mut tmp = target.clone().into_os_string();
    tmp.push(".photoplanner-tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, bytes).map_err(|e| io_error(&tmp, e))?;
    if let Err(e) = std::fs::rename(&tmp, &target) {
        let _ = std::fs::remove_file(&tmp);
        return Err(io_error(&target, e));
    }
    Ok(bytes.len())
}

fn read_text(path: &str) -> CmdResult<String> {
    let p = Path::new(path);
    let meta = std::fs::metadata(p).map_err(|e| io_error(p, e))?;
    if meta.len() > MAX_READ_BYTES {
        return Err(CommandError::new(
            "E_EXCHANGE_FORMAT",
            format!("{}: Datei grösser als {} MB", p.display(), MAX_READ_BYTES / 1024 / 1024),
        ));
    }
    let bytes = std::fs::read(p).map_err(|e| io_error(p, e))?;
    String::from_utf8(bytes)
        .map_err(|_| CommandError::new("E_EXCHANGE_FORMAT", format!("{}: kein UTF-8-Text", p.display())))
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> CmdResult<T> + Send + 'static) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| CommandError::new("E_INTERNAL", e.to_string()))?
}

/// Ergebnis eines Exports.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    /// Dateigrösse [Byte].
    bytes: usize,
    /// Angaben der Hülle (nur Projektexport).
    #[serde(skip_serializing_if = "Option::is_none")]
    info: Option<ExportInfo>,
}

fn now_utc() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    chrono::DateTime::from_timestamp(secs, 0)
        .unwrap_or_default()
        .format("%Y-%m-%dT%H:%M:%SZ")
        .to_string()
}

/// Projekt als `*.ppproj.json` mit Hülle und Prüfsumme speichern.
#[tauri::command]
pub async fn export_project_file(path: String, project_json: String) -> CmdResult<ExportResult> {
    blocking(move || {
        let (text, info) = envelope::wrap(&project_json, env!("CARGO_PKG_VERSION"), &now_utc())?;
        let bytes = write_atomic(&path, text.as_bytes())?;
        Ok(ExportResult {
            bytes,
            info: Some(info),
        })
    })
    .await
}

/// Gelesene Projektdatei.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFile {
    #[serde(flatten)]
    project: envelope::UnwrappedProject,
    /// Fotodateien des Projekts, die auf diesem Rechner fehlen.
    missing_photos: Vec<String>,
}

/// Projektdatei lesen und prüfen (Format, Version, Prüfsumme). Die Vertragsprüfung macht danach die Oberfläche.
#[tauri::command]
pub async fn read_project_file(path: String) -> CmdResult<ProjectFile> {
    blocking(move || {
        let text = read_text(&path)?;
        let project = envelope::unwrap(&text)?;
        let missing_photos = envelope::photo_paths(&project.project_json)
            .into_iter()
            .filter(|p| !Path::new(p).exists())
            .collect();
        Ok(ProjectFile {
            project,
            missing_photos,
        })
    })
    .await
}

/// Format für Punkte und Linien.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GeoFormat {
    /// GPX 1.1.
    Gpx,
    /// KML 2.2.
    Kml,
}

/// Standorte, Ziele, Sichtlinien und Bildwinkel als GPX oder KML speichern.
#[tauri::command]
pub async fn export_geo_file(path: String, format: GeoFormat, data: GeoExport) -> CmdResult<ExportResult> {
    blocking(move || {
        let text = match format {
            GeoFormat::Gpx => pp_exchange::gpx::write(&data)?,
            GeoFormat::Kml => pp_exchange::kml::write(&data)?,
        };
        Ok(ExportResult {
            bytes: write_atomic(&path, text.as_bytes())?,
            info: None,
        })
    })
    .await
}

/// Punkte aus GPX oder KML lesen.
#[tauri::command]
pub async fn import_geo_file(path: String) -> CmdResult<ImportedPoints> {
    blocking(move || Ok(pp_exchange::geo::import_points(&read_text(&path)?)?)).await
}

/// Tabelle als CSV speichern.
#[tauri::command]
pub async fn export_csv_file(path: String, table: Table, options: CsvOptions) -> CmdResult<ExportResult> {
    blocking(move || {
        let text = pp_exchange::csv::write(&table, &options)?;
        Ok(ExportResult {
            bytes: write_atomic(&path, text.as_bytes())?,
            info: None,
        })
    })
    .await
}

/// Termine als ICS speichern.
#[tauri::command]
pub async fn export_ics_file(path: String, calendar: Calendar) -> CmdResult<ExportResult> {
    blocking(move || {
        let text = pp_exchange::ics::write(&calendar)?;
        Ok(ExportResult {
            bytes: write_atomic(&path, text.as_bytes())?,
            info: None,
        })
    })
    .await
}

/// Bericht als PDF speichern.
#[tauri::command]
pub async fn export_pdf_file(path: String, report: Report) -> CmdResult<ExportResult> {
    blocking(move || {
        let bytes = pp_exchange::pdf::render(&report)?;
        Ok(ExportResult {
            bytes: write_atomic(&path, &bytes)?,
            info: None,
        })
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_leaves_no_temporary_file() {
        let dir = std::env::temp_dir().join(format!("pp-exchange-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("Ordner");
        let target = dir.join("a.txt");
        let path = target.to_string_lossy().to_string();
        assert_eq!(write_atomic(&path, b"eins").expect("ok"), 4);
        assert_eq!(write_atomic(&path, b"zwei!").expect("ok"), 5);
        assert_eq!(std::fs::read(&target).expect("lesbar"), b"zwei!");
        let names: Vec<_> = std::fs::read_dir(&dir)
            .expect("Ordner")
            .map(|e| e.expect("e").file_name())
            .collect();
        assert_eq!(names.len(), 1, "{names:?}");
        let missing = dir.join("fehlt").join("b.txt");
        assert!(write_atomic(&missing.to_string_lossy(), b"x").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
