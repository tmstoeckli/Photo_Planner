//! Versionen, Papierkorb, Sicherungen und Einstellungen (PRJ-003, P4 Etappe 8, ADR-0036).
//!
//! * **Versionen:** Wird ein Projekt gespeichert und unterscheidet sich der Text von der bisherigen Fassung, bleibt die
//!   bisherige Fassung als Version erhalten (je Projekt die letzten `versions_keep`, voreingestellt 20).
//! * **Papierkorb:** Löschen verschiebt das Projekt in den Papierkorb (`trash`); nach `trash_days` (voreingestellt 30) räumt
//!   die Anwendung auf ([`ProjectStore::purge_trash`]).
//! * **Sicherung:** [`ProjectStore::backup_to`] schreibt eine vollständige, konsistente Kopie der Datenbank;
//!   [`ProjectStore::restore_backup`] stellt die Projekte daraus wieder her, **ohne etwas still zu überschreiben**: jede
//!   ersetzte Fassung wird Version, jedes Projekt, das es in der Sicherung nicht gab, kommt in den Papierkorb.
//!
//! Zeitstempel setzt SQLite (`strftime(… 'now')`); der Kern rechnet damit nicht.

use crate::{
    inspect_project, normalize_id, ProjectStore, ProjectSummary, StorageError, StorageResult, DATABASE_VERSION,
};
use rusqlite::{params, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Voreinstellung: so viele Versionen je Projekt.
pub const DEFAULT_VERSIONS_KEEP: u32 = 20;
/// Voreinstellung: so viele Tage bleiben tägliche Sicherungen erhalten.
pub const DEFAULT_BACKUP_DAYS: u32 = 7;
/// Voreinstellung: so viele Tage bleibt ein gelöschtes Projekt im Papierkorb.
pub const DEFAULT_TRASH_DAYS: u32 = 30;

pub(crate) const NOW_SQL: &str = "strftime('%Y-%m-%dT%H:%M:%SZ','now')";

fn safety(msg: impl Into<String>) -> StorageError {
    StorageError::Safety(msg.into())
}

/// Einstellungen der Sicherung.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SafetySettings {
    /// Versionen je Projekt (1 bis 200).
    pub versions_keep: u32,
    /// Aufbewahrung der täglichen Sicherungen in Tagen (1 bis 90).
    pub backup_days: u32,
    /// Aufbewahrung im Papierkorb in Tagen (1 bis 365).
    pub trash_days: u32,
}

impl Default for SafetySettings {
    fn default() -> Self {
        SafetySettings {
            versions_keep: DEFAULT_VERSIONS_KEEP,
            backup_days: DEFAULT_BACKUP_DAYS,
            trash_days: DEFAULT_TRASH_DAYS,
        }
    }
}

/// Eine gespeicherte frühere Fassung eines Projekts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionInfo {
    /// Projekt-ID.
    pub project_id: String,
    /// Laufende Nummer (höher = neuer).
    pub version_no: u32,
    /// Zeitpunkt, zu dem die Fassung als Version abgelegt wurde (UTC).
    pub saved_at: String,
    /// Titel der Fassung.
    pub title: String,
    /// `updatedAt` der Fassung.
    pub updated_at: String,
    /// Anlass («Speichern», «Vor Wiederherstellung» …).
    pub reason: String,
}

/// Ein Projekt im Papierkorb.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashItem {
    /// Projekt-ID.
    pub id: String,
    /// Titel.
    pub title: String,
    /// `updatedAt` des Projekts.
    pub updated_at: String,
    /// Zeitpunkt des Löschens (UTC).
    pub deleted_at: String,
    /// Anlass («Gelöscht», «Auf anderem Gerät gelöscht» …).
    pub reason: String,
}

/// Ergebnis einer Wiederherstellung aus einer Sicherung.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RestoreReport {
    /// Aus der Sicherung übernommene Projekte (neu oder ersetzt).
    pub projects: u32,
    /// Davon unterschieden sich vom aktuellen Stand; die aktuelle Fassung ist als Version erhalten.
    pub replaced: u32,
    /// Projekte, die es in der Sicherung nicht gab; sie liegen jetzt im Papierkorb.
    pub moved_to_trash: u32,
    /// Fehlende Profile und Vorlagen, die ergänzt wurden (vorhandene bleiben unverändert).
    pub library_added: u32,
}

pub(crate) fn add_version(
    tx: &Transaction<'_>,
    project_id: &str,
    title: &str,
    updated_at: &str,
    document: &str,
    reason: &str,
    keep: u32,
) -> StorageResult<()> {
    let next: i64 = tx.query_row(
        "SELECT COALESCE(MAX(version_no), 0) + 1 FROM project_versions WHERE project_id = ?1",
        [project_id],
        |r| r.get(0),
    )?;
    tx.execute(
        &format!(
            "INSERT INTO project_versions (project_id, version_no, saved_at, title, updated_at, reason, document)
             VALUES (?1, ?2, {NOW_SQL}, ?3, ?4, ?5, ?6)"
        ),
        params![project_id, next, title, updated_at, reason, document],
    )?;
    tx.execute(
        "DELETE FROM project_versions WHERE project_id = ?1 AND version_no <= ?2",
        params![project_id, next - i64::from(keep)],
    )?;
    Ok(())
}

/// Legt die aktuelle Fassung als Version ab, wenn sie sich von `new_doc` unterscheidet (`None`: immer).
pub(crate) fn snapshot(
    tx: &Transaction<'_>,
    id: &str,
    new_doc: Option<&str>,
    reason: &str,
    keep: u32,
) -> StorageResult<()> {
    let current: Option<(String, String, String)> = tx
        .query_row(
            "SELECT title, updated_at, document FROM projects WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    if let Some((title, updated_at, doc)) = current {
        if new_doc != Some(doc.as_str()) {
            add_version(tx, id, &title, &updated_at, &doc, reason, keep)?;
        }
    }
    Ok(())
}

/// Verschiebt ein Projekt in den Papierkorb. `false`, wenn es nicht existierte.
pub(crate) fn move_to_trash(tx: &Transaction<'_>, id: &str, reason: &str) -> StorageResult<bool> {
    let row: Option<(String, String, String)> = tx
        .query_row(
            "SELECT title, updated_at, document FROM projects WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let Some((title, updated_at, doc)) = row else {
        return Ok(false);
    };
    tx.execute(
        &format!(
            "INSERT OR REPLACE INTO trash (id, title, updated_at, deleted_at, reason, document)
             VALUES (?1, ?2, ?3, {NOW_SQL}, ?4, ?5)"
        ),
        params![id, title, updated_at, reason, doc],
    )?;
    tx.execute("DELETE FROM projects WHERE id = ?1", [id])?;
    Ok(true)
}

/// Schreibt ein Projekt (neu oder ersetzend) und nimmt es aus dem Papierkorb.
pub(crate) fn put_project(tx: &Transaction<'_>, summary: &ProjectSummary, json: &str) -> StorageResult<()> {
    tx.execute(
        "INSERT INTO projects (id, schema_version, title, updated_at, document)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(id) DO UPDATE SET schema_version = excluded.schema_version,
             title = excluded.title, updated_at = excluded.updated_at, document = excluded.document",
        params![
            summary.id,
            summary.schema_version as i64,
            summary.title,
            summary.updated_at,
            json
        ],
    )?;
    tx.execute("DELETE FROM trash WHERE id = ?1", [&summary.id])?;
    Ok(())
}

impl ProjectStore {
    /// Einstellungen der Sicherung (Voreinstellung, wenn nichts gespeichert ist).
    pub fn settings(&self) -> StorageResult<SafetySettings> {
        let get = |key: &str, default: u32| -> StorageResult<u32> {
            let v: Option<String> = self
                .conn
                .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0))
                .optional()?;
            Ok(v.and_then(|v| v.parse().ok()).unwrap_or(default))
        };
        Ok(SafetySettings {
            versions_keep: get("versions_keep", DEFAULT_VERSIONS_KEEP)?.clamp(1, 200),
            backup_days: get("backup_days", DEFAULT_BACKUP_DAYS)?.clamp(1, 90),
            trash_days: get("trash_days", DEFAULT_TRASH_DAYS)?.clamp(1, 365),
        })
    }

    /// Speichert die Einstellungen; Werte ausserhalb des Bereichs werden abgewiesen.
    pub fn set_settings(&mut self, s: SafetySettings) -> StorageResult<SafetySettings> {
        if !(1..=200).contains(&s.versions_keep) {
            return Err(safety("Versionen je Projekt: 1 bis 200"));
        }
        if !(1..=90).contains(&s.backup_days) {
            return Err(safety("Aufbewahrung der Sicherungen: 1 bis 90 Tage"));
        }
        if !(1..=365).contains(&s.trash_days) {
            return Err(safety("Aufbewahrung im Papierkorb: 1 bis 365 Tage"));
        }
        let tx = self.conn.transaction()?;
        for (k, v) in [
            ("versions_keep", s.versions_keep),
            ("backup_days", s.backup_days),
            ("trash_days", s.trash_days),
        ] {
            tx.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![k, v.to_string()],
            )?;
        }
        tx.commit()?;
        Ok(s)
    }

    /// Wert einer Einstellung (Text).
    pub(crate) fn setting_text(&self, key: &str) -> StorageResult<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0))
            .optional()?)
    }

    /// Setzt oder löscht eine Einstellung (Text).
    pub(crate) fn set_setting_text(&mut self, key: &str, value: Option<&str>) -> StorageResult<()> {
        match value {
            Some(v) => self.conn.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, v],
            )?,
            None => self.conn.execute("DELETE FROM settings WHERE key = ?1", [key])?,
        };
        Ok(())
    }

    /// Frühere Fassungen eines Projekts, neueste zuerst.
    pub fn list_versions(&self, project_id: &str) -> StorageResult<Vec<VersionInfo>> {
        let id = normalize_id(project_id)?;
        let mut stmt = self.conn.prepare(
            "SELECT project_id, version_no, saved_at, title, updated_at, reason
             FROM project_versions WHERE project_id = ?1 ORDER BY version_no DESC",
        )?;
        let rows = stmt.query_map([id], |r| {
            Ok(VersionInfo {
                project_id: r.get(0)?,
                version_no: r.get::<_, i64>(1)? as u32,
                saved_at: r.get(2)?,
                title: r.get(3)?,
                updated_at: r.get(4)?,
                reason: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Text einer früheren Fassung.
    pub fn load_version(&self, project_id: &str, version_no: u32) -> StorageResult<Option<String>> {
        let id = normalize_id(project_id)?;
        Ok(self
            .conn
            .query_row(
                "SELECT document FROM project_versions WHERE project_id = ?1 AND version_no = ?2",
                params![id, i64::from(version_no)],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Stellt eine frühere Fassung als aktuelle her. Die bisherige Fassung bleibt als neue Version erhalten.
    pub fn restore_version(&mut self, project_id: &str, version_no: u32) -> StorageResult<ProjectSummary> {
        let id = normalize_id(project_id)?;
        let doc = self
            .load_version(&id, version_no)?
            .ok_or_else(|| safety(format!("Version {version_no} dieses Projekts nicht gefunden")))?;
        let summary = inspect_project(&doc)?;
        if summary.id != id {
            return Err(safety("Die Version gehört zu einem anderen Projekt"));
        }
        let keep = self.settings()?.versions_keep;
        let tx = self.conn.transaction()?;
        snapshot(&tx, &id, Some(&doc), "Vor Wiederherstellung einer Version", keep)?;
        put_project(&tx, &summary, &doc)?;
        tx.commit()?;
        Ok(summary)
    }

    /// Projekte im Papierkorb, zuletzt gelöschte zuerst.
    pub fn list_trash(&self) -> StorageResult<Vec<TrashItem>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, title, updated_at, deleted_at, reason FROM trash ORDER BY deleted_at DESC, id")?;
        let rows = stmt.query_map([], |r| {
            Ok(TrashItem {
                id: r.get(0)?,
                title: r.get(1)?,
                updated_at: r.get(2)?,
                deleted_at: r.get(3)?,
                reason: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Holt ein Projekt aus dem Papierkorb zurück. Existiert die ID schon wieder, wird nichts überschrieben.
    pub fn restore_from_trash(&mut self, id: &str) -> StorageResult<ProjectSummary> {
        let id = normalize_id(id)?;
        let doc: Option<String> = self
            .conn
            .query_row("SELECT document FROM trash WHERE id = ?1", [&id], |r| r.get(0))
            .optional()?;
        let doc = doc.ok_or_else(|| safety("Das Projekt ist nicht im Papierkorb"))?;
        let exists: bool = self
            .conn
            .query_row("SELECT 1 FROM projects WHERE id = ?1", [&id], |_| Ok(()))
            .optional()?
            .is_some();
        if exists {
            return Err(safety(
                "Ein Projekt mit dieser ID existiert bereits; es wird nicht überschrieben",
            ));
        }
        let summary = inspect_project(&doc)?;
        let tx = self.conn.transaction()?;
        put_project(&tx, &summary, &doc)?;
        tx.commit()?;
        Ok(summary)
    }

    /// Löscht ein Projekt endgültig aus dem Papierkorb (die Versionen bleiben bis zu ihrer Grenze erhalten).
    pub fn delete_from_trash(&mut self, id: &str) -> StorageResult<bool> {
        let id = normalize_id(id)?;
        Ok(self.conn.execute("DELETE FROM trash WHERE id = ?1", [id])? > 0)
    }

    /// Räumt Papierkorbeinträge auf, die vor `older_than` (UTC, ISO 8601) gelöscht wurden. Liefert die Anzahl.
    pub fn purge_trash(&mut self, older_than: &str) -> StorageResult<usize> {
        let tx = self.conn.transaction()?;
        let ids: Vec<String> = {
            let mut stmt = tx.prepare("SELECT id FROM trash WHERE deleted_at < ?1")?;
            let rows = stmt.query_map([older_than], |r| r.get(0))?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        for id in &ids {
            tx.execute("DELETE FROM trash WHERE id = ?1", [id])?;
            // Ohne Projekt und Papierkorbeintrag sind auch Versionen und Sync-Stand nicht mehr nötig.
            tx.execute("DELETE FROM project_versions WHERE project_id = ?1", [id])?;
        }
        tx.commit()?;
        Ok(ids.len())
    }

    /// Schreibt eine vollständige, konsistente Kopie der Datenbank nach `path` (die Datei darf noch nicht existieren).
    pub fn backup_to(&self, path: &Path) -> StorageResult<()> {
        if path.exists() {
            return Err(safety("Die Sicherungsdatei existiert bereits"));
        }
        let p = path
            .to_str()
            .ok_or_else(|| safety("Pfad der Sicherung ist nicht lesbar"))?;
        self.conn.execute("VACUUM INTO ?1", [p])?;
        Ok(())
    }

    /// Stellt die Projekte einer Sicherung wieder her (siehe Modulbeschreibung). Profile, Vorlagen und gemerkte Orte
    /// werden nur ergänzt, nie überschrieben.
    pub fn restore_backup(&mut self, path: &Path) -> StorageResult<RestoreReport> {
        if !path.is_file() {
            return Err(safety("Sicherungsdatei nicht gefunden"));
        }
        let p = path
            .to_str()
            .ok_or_else(|| safety("Pfad der Sicherung ist nicht lesbar"))?;
        let keep = self.settings()?.versions_keep;
        self.conn.execute("ATTACH DATABASE ?1 AS bk", [p])?;
        let result = (|| -> StorageResult<RestoreReport> {
            let version: u32 = self.conn.query_row("PRAGMA bk.user_version", [], |r| r.get(0))?;
            if version > DATABASE_VERSION {
                return Err(StorageError::NewerDatabase {
                    found: version,
                    supported: DATABASE_VERSION,
                });
            }
            let has = |t: &str| -> StorageResult<bool> {
                Ok(self
                    .conn
                    .query_row(
                        "SELECT 1 FROM bk.sqlite_master WHERE type = 'table' AND name = ?1",
                        [t],
                        |_| Ok(()),
                    )
                    .optional()?
                    .is_some())
            };
            if !has("projects")? {
                return Err(safety(
                    "Die Datei ist keine Sicherung von PhotoPlanner (Tabelle der Projekte fehlt)",
                ));
            }
            let mut report = RestoreReport::default();
            let tx = self.conn.unchecked_transaction()?;
            let backup: Vec<(String, String)> = {
                let mut stmt = tx.prepare("SELECT id, document FROM bk.projects")?;
                let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
                rows.collect::<Result<Vec<_>, _>>()?
            };
            let ids: std::collections::BTreeSet<&str> = backup.iter().map(|(i, _)| i.as_str()).collect();
            let current: Vec<String> = {
                let mut stmt = tx.prepare("SELECT id FROM projects")?;
                let rows = stmt.query_map([], |r| r.get(0))?;
                rows.collect::<Result<Vec<_>, _>>()?
            };
            for id in current.iter().filter(|i| !ids.contains(i.as_str())) {
                if move_to_trash(&tx, id, "Nach der Sicherung angelegt (Wiederherstellung)")? {
                    report.moved_to_trash += 1;
                }
            }
            for (id, doc) in &backup {
                let summary = inspect_project(doc)?;
                let before: Option<String> = tx
                    .query_row("SELECT document FROM projects WHERE id = ?1", [id], |r| r.get(0))
                    .optional()?;
                if before.as_deref().is_some_and(|b| b != doc) {
                    snapshot(&tx, id, Some(doc), "Vor Wiederherstellung der Sicherung", keep)?;
                    report.replaced += 1;
                }
                put_project(&tx, &summary, doc)?;
                report.projects += 1;
            }
            for (table, label_col) in [
                ("equipment", "label"),
                ("checklist_templates", "label"),
                ("correction_profiles", "label"),
            ] {
                if !has(table)? {
                    continue;
                }
                let sql = if table == "equipment" {
                    format!("INSERT OR IGNORE INTO main.{table} (id, kind, {label_col}, document) SELECT id, kind, {label_col}, document FROM bk.{table}")
                } else {
                    format!("INSERT OR IGNORE INTO main.{table} (id, {label_col}, document) SELECT id, {label_col}, document FROM bk.{table}")
                };
                report.library_added += tx.execute(&sql, [])? as u32;
            }
            // Gemerkte Orte, Linien und Flächen ebenso nur ergänzen (GEO-002); der Verlauf wird nicht zurückgeholt.
            if has("places")? {
                report.library_added +=
                    tx.execute("INSERT OR IGNORE INTO main.places SELECT * FROM bk.places", [])? as u32;
            }
            if has("shapes")? {
                // Sicherungen vor Version 9 kennen die Zuordnung zu einem Projekt noch nicht.
                let assigned: bool = tx
                    .query_row(
                        "SELECT 1 FROM pragma_table_info('shapes', 'bk') WHERE name = 'project_id'",
                        [],
                        |_| Ok(()),
                    )
                    .optional()?
                    .is_some();
                let project = if assigned { "project_id" } else { "NULL" };
                let sql = format!(
                    "INSERT OR IGNORE INTO main.shapes (id, name, kind, points, updated_at, project_id)
                     SELECT id, name, kind, points, updated_at, {project} FROM bk.shapes"
                );
                report.library_added += tx.execute(&sql, [])? as u32;
            }
            tx.commit()?;
            Ok(report)
        })();
        let _ = self.conn.execute("DETACH DATABASE bk", []);
        result
    }
}
