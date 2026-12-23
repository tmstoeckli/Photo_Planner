//! Versionen und Papierkorb für Einträge der Sammlung (PRJ-003, ADR-0058): Ausrüstung, Checklistenvorlagen, Korrekturprofile,
//! gemerkte Orte sowie Linien und Flächen.
//!
//! Vor jedem Überschreiben oder Löschen bleibt die bisherige Fassung erhalten, je Eintrag die letzten [`VERSIONS_KEEP`]; gelöschte
//! Einträge liegen im Papierkorb der Sammlung und werden nach den Tagen des Projekt-Papierkorbs aufgeräumt. Der Text einer
//! Fassung ist derselbe wie in der Sync-Datei (`<art>.<id>.json`), damit ein Wiederherstellen und der Abgleich dieselben Regeln haben.

use crate::sync::library::{title, Kind, KINDS};
use crate::{normalize_id, ProjectStore, StorageError, StorageResult};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Anzahl der Fassungen, die je Eintrag erhalten bleiben.
pub const VERSIONS_KEEP: u32 = 10;
/// Felder, die sich bei jeder Änderung ändern und deshalb nicht als «geändert» gemeldet werden.
const QUIET_FIELDS: [&str; 3] = ["updatedAt", "updated_at", "source"];

/// Eine frühere Fassung eines Eintrags der Sammlung.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryVersion {
    /// Art des Eintrags (`equipment`, `checklist`, `correction`, `place`, `shape`).
    pub kind: String,
    /// Bezeichnung der Art für die Anzeige.
    pub kind_label: String,
    /// ID des Eintrags.
    pub entry_id: String,
    /// Laufende Nummer (höher = neuer).
    pub version_no: u32,
    /// Zeitpunkt, zu dem die Fassung abgelegt wurde (UTC).
    pub saved_at: String,
    /// Name des Eintrags in dieser Fassung.
    pub title: String,
    /// Anlass («Geändert», «Beim Abgleich ersetzt» …).
    pub reason: String,
    /// Felder, die sich gegenüber dem aktuellen Eintrag unterscheiden; leer, wenn er gelöscht ist oder nichts abweicht.
    pub changed: Vec<String>,
    /// Der Eintrag existiert noch (sonst liegt er im Papierkorb der Sammlung).
    pub exists: bool,
}

/// Ein gelöschter Eintrag der Sammlung.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryTrashItem {
    /// Art des Eintrags.
    pub kind: String,
    /// Bezeichnung der Art für die Anzeige.
    pub kind_label: String,
    /// ID des Eintrags.
    pub entry_id: String,
    /// Name des Eintrags.
    pub title: String,
    /// Zeitpunkt des Löschens (UTC).
    pub deleted_at: String,
    /// Anlass («Gelöscht», «Im Sync-Ordner gelöscht»).
    pub reason: String,
}

fn safety_error(msg: impl Into<String>) -> StorageError {
    StorageError::Safety(msg.into())
}

fn kind_of(prefix: &str) -> StorageResult<Kind> {
    Kind::from_prefix(prefix).ok_or_else(|| safety_error(format!("Unbekannte Art eines Eintrags: {prefix}")))
}

/// Namen der Felder, in denen sich zwei Fassungen unterscheiden (oberste Ebene, ohne die ruhigen Felder).
fn changed_fields(old: &str, new: &str) -> Vec<String> {
    let (Ok(Value::Object(a)), Ok(Value::Object(b))) = (serde_json::from_str(old), serde_json::from_str(new)) else {
        return Vec::new();
    };
    let keys: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    keys.into_iter()
        .filter(|k| !QUIET_FIELDS.contains(&k.as_str()) && a.get(*k) != b.get(*k))
        .cloned()
        .collect()
}

impl ProjectStore {
    /// Hält die Fassung fest, die vor einer Änderung galt: Weicht der Eintrag jetzt von `before` ab, wird `before` zur neuen
    /// Version (die ältesten über [`VERSIONS_KEEP`] hinaus entfallen). Ein Eintrag, der jetzt existiert, ist nicht mehr im Papierkorb.
    pub(crate) fn keep_library_version(&mut self, kind: Kind, id: &str, before: Option<String>) -> StorageResult<()> {
        let after = self.library_doc(kind, id)?;
        self.conn.execute(
            "DELETE FROM library_trash WHERE kind = ?1 AND entry_id = ?2",
            params![kind.prefix(), id],
        )?;
        let Some(before) = before.filter(|b| after.as_ref() != Some(b)) else {
            return Ok(());
        };
        let reason = self.history_reason.unwrap_or("Geändert");
        let tx = self.conn.transaction()?;
        tx.execute(
            &format!(
                "INSERT INTO library_versions (kind, entry_id, version_no, saved_at, title, reason, document)
                 VALUES (?1, ?2, COALESCE((SELECT MAX(version_no) FROM library_versions WHERE kind = ?1 AND entry_id = ?2), 0) + 1,
                         {now}, ?3, ?4, ?5)",
                now = crate::safety::NOW_SQL
            ),
            params![kind.prefix(), id, title(kind, &before), reason, before],
        )?;
        tx.execute(
            "DELETE FROM library_versions WHERE kind = ?1 AND entry_id = ?2
             AND version_no <= (SELECT MAX(version_no) FROM library_versions WHERE kind = ?1 AND entry_id = ?2) - ?3",
            params![kind.prefix(), id, i64::from(VERSIONS_KEEP)],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Legt einen gerade gelöschten Eintrag in den Papierkorb der Sammlung (`doc` ist sein letzter Text).
    pub(crate) fn trash_library_entry(&mut self, kind: Kind, id: &str, doc: &str) -> StorageResult<()> {
        let reason = self.history_reason.unwrap_or("Gelöscht");
        self.conn.execute(
            &format!(
                "INSERT OR REPLACE INTO library_trash (kind, entry_id, title, deleted_at, reason, document)
                 VALUES (?1, ?2, ?3, {now}, ?4, ?5)",
                now = crate::safety::NOW_SQL
            ),
            params![kind.prefix(), id, title(kind, doc), reason, doc],
        )?;
        Ok(())
    }

    /// Frühere Fassungen aller Einträge, neueste zuerst (höchstens `limit`).
    pub fn list_library_versions(&self, limit: u32) -> StorageResult<Vec<LibraryVersion>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT kind, entry_id, version_no, saved_at, title, reason, document FROM library_versions
             ORDER BY saved_at DESC, version_no DESC LIMIT {}",
            limit.clamp(1, 1000)
        ))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut current: BTreeMap<Kind, BTreeMap<String, String>> = BTreeMap::new();
        let mut out = Vec::with_capacity(rows.len());
        for (kind, entry_id, no, saved_at, title, reason, doc) in rows {
            let Some(k) = Kind::from_prefix(&kind) else {
                continue;
            };
            let now = match current.entry(k) {
                std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::btree_map::Entry::Vacant(e) => e.insert(self.library_docs(k)?),
            };
            let live = now.get(&entry_id);
            out.push(LibraryVersion {
                kind,
                kind_label: k.label().to_owned(),
                entry_id,
                version_no: no as u32,
                saved_at,
                title: title.split_once(": ").map_or(title.clone(), |(_, n)| n.to_owned()),
                reason,
                changed: live.map(|l| changed_fields(&doc, l)).unwrap_or_default(),
                exists: live.is_some(),
            });
        }
        Ok(out)
    }

    /// Text einer früheren Fassung.
    pub fn load_library_version(&self, kind: &str, id: &str, version_no: u32) -> StorageResult<Option<String>> {
        let kind = kind_of(kind)?;
        let id = normalize_id(id)?;
        Ok(self
            .conn
            .query_row(
                "SELECT document FROM library_versions WHERE kind = ?1 AND entry_id = ?2 AND version_no = ?3",
                params![kind.prefix(), id, i64::from(version_no)],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Stellt eine frühere Fassung als aktuelle her; die bisherige bleibt als Version erhalten.
    pub fn restore_library_version(&mut self, kind: &str, id: &str, version_no: u32) -> StorageResult<()> {
        let k = kind_of(kind)?;
        let id = normalize_id(id)?;
        let doc = self
            .load_library_version(kind, &id, version_no)?
            .ok_or_else(|| safety_error(format!("Version {version_no} dieses Eintrags nicht gefunden")))?;
        self.history_reason = Some("Vor Wiederherstellung einer Version");
        let result = self.apply_library(k, &doc);
        self.history_reason = None;
        result
    }

    /// Gelöschte Einträge der Sammlung, zuletzt gelöschte zuerst.
    pub fn list_library_trash(&self) -> StorageResult<Vec<LibraryTrashItem>> {
        let mut stmt = self.conn.prepare(
            "SELECT kind, entry_id, title, deleted_at, reason FROM library_trash ORDER BY deleted_at DESC, kind, entry_id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (kind, entry_id, title, deleted_at, reason) = row?;
            let Some(k) = Kind::from_prefix(&kind) else {
                continue;
            };
            out.push(LibraryTrashItem {
                kind,
                kind_label: k.label().to_owned(),
                entry_id,
                title: title.split_once(": ").map_or(title.clone(), |(_, n)| n.to_owned()),
                deleted_at,
                reason,
            });
        }
        Ok(out)
    }

    /// Holt einen gelöschten Eintrag aus dem Papierkorb zurück.
    pub fn restore_library_trash(&mut self, kind: &str, id: &str) -> StorageResult<()> {
        let k = kind_of(kind)?;
        let id = normalize_id(id)?;
        let doc: String = self
            .conn
            .query_row(
                "SELECT document FROM library_trash WHERE kind = ?1 AND entry_id = ?2",
                params![k.prefix(), id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| safety_error("Der Eintrag liegt nicht im Papierkorb"))?;
        self.history_reason = Some("Aus dem Papierkorb zurückgeholt");
        let result = self.apply_library(k, &doc);
        self.history_reason = None;
        result
    }

    /// Räumt den Papierkorb der Sammlung auf (Einträge, die vor `older_than` gelöscht wurden) und mit ihm die Versionen von
    /// Einträgen, die weder existieren noch im Papierkorb liegen. Gibt die Zahl der entfernten Einträge zurück.
    pub fn purge_library_trash(&mut self, older_than: &str) -> StorageResult<usize> {
        let n = self
            .conn
            .execute("DELETE FROM library_trash WHERE deleted_at < ?1", [older_than])?;
        for kind in KINDS {
            let live = self.library_docs(kind)?;
            let mut stmt = self
                .conn
                .prepare("SELECT DISTINCT entry_id FROM library_versions WHERE kind = ?1")?;
            let ids = stmt
                .query_map([kind.prefix()], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            drop(stmt);
            for id in ids {
                let trashed: bool = self.conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM library_trash WHERE kind = ?1 AND entry_id = ?2)",
                    params![kind.prefix(), id],
                    |r| r.get(0),
                )?;
                if !live.contains_key(&id) && !trashed {
                    self.conn.execute(
                        "DELETE FROM library_versions WHERE kind = ?1 AND entry_id = ?2",
                        params![kind.prefix(), id],
                    )?;
                }
            }
        }
        Ok(n)
    }
}
