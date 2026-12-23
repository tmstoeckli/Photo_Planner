//! Sicherung und Sync (PRJ-003, P4 Etappe 8, ADR-0036): tägliche Sicherung der Datenbank, Versionen, Papierkorb und
//! Ordner-Sync mit Konflikterkennung. Gerechnet wird in `pp_storage` (`safety`, `sync`); hier liegen Uhr, Ordner und Befehle.

use crate::{lock, AppState, CmdResult, CommandError};
use pp_core::time::UtcInstant;
use pp_storage::safety::{RestoreReport, SafetySettings, TrashItem, VersionInfo};
use pp_storage::sync::{Choice, ConflictInfo, FolderEncryption, ResolveReport, SyncReport};
use pp_storage::{LibraryTrashItem, LibraryVersion, ProjectStore, ProjectSummary};
use serde::Serialize;
use std::path::{Path, PathBuf};

fn now_s() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn iso(t: f64) -> String {
    UtcInstant::from_unix_seconds(t)
        .map(|u| u.to_iso8601())
        .unwrap_or_default()
}

/// Ordner der Sicherungen neben der Datenbank.
pub fn backup_dir(database_path: &Path) -> PathBuf {
    database_path.parent().unwrap_or_else(|| Path::new(".")).join("backups")
}

/// Dateiname einer Sicherung: `projekte-JJJJ-MM-TT.sqlite` oder `projekte-JJJJ-MM-TT-HHMMSS.sqlite`.
fn backup_date(name: &str) -> Option<&str> {
    let stem = name.strip_prefix("projekte-")?.strip_suffix(".sqlite")?;
    let b = stem.as_bytes();
    let digits = |r: std::ops::Range<usize>| b.get(r).is_some_and(|s| s.iter().all(u8::is_ascii_digit));
    let date_ok = b.len() >= 10 && digits(0..4) && b[4] == b'-' && digits(5..7) && b[7] == b'-' && digits(8..10);
    let rest_ok = b.len() == 10 || (b.len() == 17 && b[10] == b'-' && digits(11..17));
    (date_ok && rest_ok).then(|| &stem[..10])
}

/// Eine Sicherungsdatei.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupFile {
    name: String,
    /// Datum der Sicherung (UTC).
    date: String,
    size_bytes: u64,
}

fn list_backups(dir: &Path) -> Vec<BackupFile> {
    let mut out: Vec<BackupFile> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let date = backup_date(&name)?.to_owned();
            Some(BackupFile {
                size_bytes: e.metadata().map(|m| m.len()).unwrap_or(0),
                name,
                date,
            })
        })
        .collect();
    out.sort_by(|a, b| b.name.cmp(&a.name));
    out
}

/// Schreibt eine Sicherung; `stamped` hängt die Uhrzeit an (mehrere Sicherungen am selben Tag).
fn write_backup(store: &ProjectStore, dir: &Path, stamped: bool) -> CmdResult<String> {
    std::fs::create_dir_all(dir)
        .map_err(|e| CommandError::new("E_IO", format!("Sicherungsordner nicht anlegbar: {e}")))?;
    let now = iso(now_s());
    let name = if stamped {
        format!("projekte-{}-{}.sqlite", &now[..10], now[11..19].replace(':', ""))
    } else {
        format!("projekte-{}.sqlite", &now[..10])
    };
    let target = dir.join(&name);
    let part = dir.join(format!("{name}.part"));
    let _ = std::fs::remove_file(&part);
    store.backup_to(&part)?;
    std::fs::rename(&part, &target)
        .map_err(|e| CommandError::new("E_IO", format!("Sicherung nicht abschliessbar: {e}")))?;
    Ok(name)
}

/// Entfernt Sicherungen, die älter als `days` Tage sind.
fn prune_backups(dir: &Path, days: u32) -> usize {
    let cutoff = iso(now_s() - f64::from(days) * 86_400.0);
    let cutoff = &cutoff[..10];
    list_backups(dir)
        .iter()
        .filter(|b| b.date.as_str() < cutoff)
        .filter(|b| std::fs::remove_file(dir.join(&b.name)).is_ok())
        .count()
}

/// Beim Start: tägliche Sicherung (einmal je Tag), alte Sicherungen und alte Papierkorbeinträge aufräumen.
pub fn startup(store: &mut ProjectStore, database_path: &Path) {
    let dir = backup_dir(database_path);
    let Ok(settings) = store.settings() else { return };
    let today = iso(now_s());
    let name = format!("projekte-{}.sqlite", &today[..10]);
    if !dir.join(&name).exists() {
        if let Err(e) = write_backup(store, &dir, false) {
            eprintln!("Sicherung: {}", e.message);
        }
    }
    prune_backups(&dir, settings.backup_days);
    let cutoff = iso(now_s() - f64::from(settings.trash_days) * 86_400.0);
    if let Err(e) = store.purge_trash(&cutoff) {
        eprintln!("Papierkorb: {e}");
    }
    if let Err(e) = store.purge_library_trash(&cutoff) {
        eprintln!("Papierkorb der Sammlung: {e}");
    }
}

/// Stand von Sicherung, Papierkorb und Sync.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SafetyStatus {
    settings: SafetySettings,
    backup_dir: String,
    backups: Vec<BackupFile>,
    trash: Vec<TrashItem>,
    sync_folder: Option<String>,
    /// Verschlüsselung des Sync-Ordners (`None` ohne Ordner oder wenn er nicht erreichbar ist).
    sync_encryption: Option<FolderEncryption>,
    /// Ob die Passphrase im Anmeldeinformationstresor liegt.
    sync_passphrase_stored: bool,
    /// Abgleich im Hintergrund eingeschaltet.
    sync_auto: bool,
    /// Letzter Lauf im Hintergrund.
    auto: crate::sync_auto::AutoStatus,
    conflicts: Vec<ConflictInfo>,
}

#[tauri::command]
pub fn safety_status(state: tauri::State<'_, AppState>) -> CmdResult<SafetyStatus> {
    let dir = backup_dir(&state.database_path);
    let store = lock(&state)?;
    let sync_folder = store.sync_folder()?;
    Ok(SafetyStatus {
        settings: store.settings()?,
        backup_dir: dir.display().to_string(),
        backups: list_backups(&dir),
        trash: store.list_trash()?,
        sync_encryption: sync_folder
            .as_deref()
            .and_then(|f| store.sync_encryption(Path::new(f)).ok()),
        sync_passphrase_stored: pp_keystore::has_secret(SYNC_SECRET).unwrap_or(false),
        sync_auto: store.sync_auto()?,
        auto: state.sync_auto.status(),
        sync_folder,
        conflicts: store.sync_conflicts()?,
    })
}

#[tauri::command]
pub fn safety_set_settings(state: tauri::State<'_, AppState>, settings: SafetySettings) -> CmdResult<SafetySettings> {
    Ok(lock(&state)?.set_settings(settings)?)
}

/// Sicherung jetzt anlegen. Liefert den Dateinamen.
#[tauri::command]
pub fn backup_now(state: tauri::State<'_, AppState>) -> CmdResult<String> {
    let dir = backup_dir(&state.database_path);
    let store = lock(&state)?;
    write_backup(&store, &dir, true)
}

/// Aus einer Sicherung wiederherstellen. Vorher wird der aktuelle Stand gesichert.
#[tauri::command]
pub fn backup_restore(state: tauri::State<'_, AppState>, name: String) -> CmdResult<RestoreReport> {
    if backup_date(&name).is_none() {
        return Err(CommandError::new("E_SAFETY", "Ungültiger Name der Sicherung"));
    }
    let dir = backup_dir(&state.database_path);
    let mut store = lock(&state)?;
    write_backup(&store, &dir, true)?;
    Ok(store.restore_backup(&dir.join(&name))?)
}

#[tauri::command]
pub fn project_versions(state: tauri::State<'_, AppState>, id: String) -> CmdResult<Vec<VersionInfo>> {
    Ok(lock(&state)?.list_versions(&id)?)
}

#[tauri::command]
pub fn project_restore_version(
    state: tauri::State<'_, AppState>,
    id: String,
    version_no: u32,
) -> CmdResult<ProjectSummary> {
    Ok(lock(&state)?.restore_version(&id, version_no)?)
}

#[tauri::command]
pub fn trash_restore(state: tauri::State<'_, AppState>, id: String) -> CmdResult<ProjectSummary> {
    Ok(lock(&state)?.restore_from_trash(&id)?)
}

#[tauri::command]
pub fn trash_delete(state: tauri::State<'_, AppState>, id: String) -> CmdResult<bool> {
    Ok(lock(&state)?.delete_from_trash(&id)?)
}

/// Sync-Ordner wählen (`None`: ausschalten).
#[tauri::command]
pub fn sync_set_folder(state: tauri::State<'_, AppState>, path: Option<String>) -> CmdResult<Option<String>> {
    let mut store = lock(&state)?;
    store.set_sync_folder(path.as_deref().map(Path::new))?;
    Ok(store.sync_folder()?)
}

fn folder(store: &ProjectStore) -> CmdResult<PathBuf> {
    store
        .sync_folder()?
        .map(PathBuf::from)
        .ok_or_else(|| CommandError::new("E_SAFETY", "Kein Sync-Ordner gewählt"))
}

/// Name des Eintrags im Anmeldeinformationstresor für die Passphrase des Sync-Ordners.
const SYNC_SECRET: &str = "sync-folder";

/// Lädt bei einem verschlüsselten Ordner den Schlüssel aus dem Tresor, wenn er noch fehlt. Fehlt die Passphrase oder passt sie nicht,
/// bleibt der Ordner gesperrt (`E_SYNC_LOCKED`).
fn ensure_unlocked(store: &mut ProjectStore, dir: &Path) -> CmdResult<()> {
    let state = store.sync_encryption(dir)?;
    if !state.encrypted || state.unlocked {
        return Ok(());
    }
    match pp_keystore::get_secret(SYNC_SECRET) {
        Ok(Some(p)) if store.unlock_sync_folder(dir, &p).is_ok() => Ok(()),
        _ => Err(pp_storage::StorageError::SyncLocked.into()),
    }
}

/// Gleicht ab: Vorher wird der aktuelle Stand gesichert, wenn heute noch keine Sicherung besteht. Gemeinsam für den Knopf und den
/// Abgleich im Hintergrund.
pub(crate) fn run_sync(state: &AppState) -> CmdResult<SyncReport> {
    let dir = backup_dir(&state.database_path);
    let mut store = lock(state)?;
    let target = folder(&store)?;
    ensure_unlocked(&mut store, &target)?;
    // Einträge der Sammlung haben keinen Papierkorb: würde der Abgleich welche löschen, wird vorher neu gesichert.
    if store.sync_would_delete_entries(&target)? {
        write_backup(&store, &dir, true)?;
    } else if list_backups(&dir).is_empty() {
        write_backup(&store, &dir, false)?;
    }
    let report = store.sync_with(&target)?;
    state.sync_auto.ran();
    Ok(report)
}

/// Mit dem Sync-Ordner abgleichen.
#[tauri::command]
pub fn sync_run(state: tauri::State<'_, AppState>) -> CmdResult<SyncReport> {
    run_sync(&state)
}

/// Verschlüsselt den Sync-Ordner mit der Passphrase und merkt sie im Anmeldeinformationstresor. Liefert die Zahl der umgestellten Dateien.
#[tauri::command]
pub fn sync_encryption_enable(state: tauri::State<'_, AppState>, passphrase: String) -> CmdResult<u32> {
    let mut store = lock(&state)?;
    let target = folder(&store)?;
    let n = store.enable_sync_encryption(&target, &passphrase)?;
    pp_keystore::set_secret(SYNC_SECRET, &passphrase)?;
    Ok(n)
}

/// Wechselt die Passphrase des verschlüsselten Sync-Ordners und merkt die neue im Anmeldeinformationstresor. Nach einem Abbruch
/// wiederholt man den Aufruf mit denselben Angaben. Liefert die Zahl der umgestellten Dateien.
#[tauri::command]
pub fn sync_encryption_change(state: tauri::State<'_, AppState>, old: String, new: String) -> CmdResult<u32> {
    let mut store = lock(&state)?;
    let target = folder(&store)?;
    let n = store.change_sync_passphrase(&target, &old, &new)?;
    pp_keystore::set_secret(SYNC_SECRET, &new)?;
    Ok(n)
}

/// Frühere Fassungen der Einträge der Sammlung (Ausrüstung, Vorlagen, Korrekturprofile, Orte, Linien und Flächen), neueste zuerst.
#[tauri::command]
pub fn library_versions(state: tauri::State<'_, AppState>) -> CmdResult<Vec<LibraryVersion>> {
    Ok(lock(&state)?.list_library_versions(300)?)
}

/// Stellt eine frühere Fassung eines Eintrags der Sammlung her; die bisherige bleibt als Version erhalten.
#[tauri::command]
pub fn library_version_restore(
    state: tauri::State<'_, AppState>,
    kind: String,
    id: String,
    version_no: u32,
) -> CmdResult<()> {
    Ok(lock(&state)?.restore_library_version(&kind, &id, version_no)?)
}

/// Gelöschte Einträge der Sammlung.
#[tauri::command]
pub fn library_trash(state: tauri::State<'_, AppState>) -> CmdResult<Vec<LibraryTrashItem>> {
    Ok(lock(&state)?.list_library_trash()?)
}

/// Holt einen gelöschten Eintrag der Sammlung zurück.
#[tauri::command]
pub fn library_trash_restore(state: tauri::State<'_, AppState>, kind: String, id: String) -> CmdResult<()> {
    Ok(lock(&state)?.restore_library_trash(&kind, &id)?)
}

/// Gibt auf diesem Gerät die Passphrase eines schon verschlüsselten Ordners ein und merkt sie im Tresor.
#[tauri::command]
pub fn sync_encryption_unlock(state: tauri::State<'_, AppState>, passphrase: String) -> CmdResult<()> {
    let mut store = lock(&state)?;
    let target = folder(&store)?;
    store.unlock_sync_folder(&target, &passphrase)?;
    pp_keystore::set_secret(SYNC_SECRET, &passphrase)?;
    Ok(())
}

/// Stellt den Sync-Ordner wieder auf Klartext um und löscht die gemerkte Passphrase. Liefert die Zahl der umgestellten Dateien.
#[tauri::command]
pub fn sync_encryption_disable(state: tauri::State<'_, AppState>) -> CmdResult<u32> {
    let mut store = lock(&state)?;
    let target = folder(&store)?;
    ensure_unlocked(&mut store, &target)?;
    let n = store.disable_sync_encryption(&target)?;
    let _ = pp_keystore::delete_secret(SYNC_SECRET);
    Ok(n)
}

/// Vergisst die gemerkte Passphrase auf diesem Gerät (der Ordner bleibt verschlüsselt).
#[tauri::command]
pub fn sync_passphrase_forget(state: tauri::State<'_, AppState>) -> CmdResult<()> {
    let mut store = lock(&state)?;
    store.lock_sync_folder();
    pp_keystore::delete_secret(SYNC_SECRET)?;
    Ok(())
}

/// Abgleich im Hintergrund ein- oder ausschalten.
#[tauri::command]
pub fn sync_set_auto(state: tauri::State<'_, AppState>, on: bool) -> CmdResult<bool> {
    let mut store = lock(&state)?;
    store.set_sync_auto(on)?;
    Ok(store.sync_auto()?)
}

/// Meldet, dass ein Projekt gespeichert wurde: Der Abgleich im Hintergrund folgt nach kurzer Ruhe.
#[tauri::command]
pub fn sync_nudge(state: tauri::State<'_, AppState>) {
    state.sync_auto.nudge();
}

#[tauri::command]
pub fn sync_resolve(state: tauri::State<'_, AppState>, id: String, choice: Choice) -> CmdResult<ResolveReport> {
    let mut store = lock(&state)?;
    let target = folder(&store)?;
    ensure_unlocked(&mut store, &target)?;
    Ok(store.resolve_conflict(&target, &id, choice)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_names_are_recognised_strictly() {
        assert_eq!(backup_date("projekte-2026-12-18.sqlite"), Some("2026-12-18"));
        assert_eq!(backup_date("projekte-2026-12-18-203045.sqlite"), Some("2026-12-18"));
        for bad in [
            "projekte-2026-12-18.sqlite.part",
            "../projekte-2026-12-18.sqlite",
            "projekte-2026-12-18-2030.sqlite",
            "projekte-20261218.sqlite",
            "x.sqlite",
            "projekte-2026-12-1x.sqlite",
        ] {
            assert_eq!(backup_date(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_daily_backup_is_written_once_and_old_ones_are_pruned() {
        let dir = tempfile::tempdir().expect("Ordner");
        let db = dir.path().join("projekte.sqlite");
        let mut store = ProjectStore::open(&db).expect("öffnen");
        let old = backup_dir(&db).join("projekte-2020-01-01.sqlite");
        std::fs::create_dir_all(old.parent().expect("Ordner")).expect("anlegen");
        std::fs::write(&old, b"alt").expect("schreiben");
        startup(&mut store, &db);
        startup(&mut store, &db);
        let files = list_backups(&backup_dir(&db));
        assert_eq!(files.len(), 1, "eine Sicherung von heute, die von 2020 ist aufgeräumt");
        assert!(files[0].name.starts_with(&format!("projekte-{}", &iso(now_s())[..10])));
        assert!(files[0].size_bytes > 0);
        // Die Sicherung lässt sich wiederherstellen
        assert!(store.restore_backup(&backup_dir(&db).join(&files[0].name)).is_ok());
    }
}
