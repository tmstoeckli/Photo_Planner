//! Abgleich der eigenen Sammlung (PRJ-003, P7 Etappe C4): Ausrüstung, Checklistenvorlagen, Korrekturprofile, gemerkte
//! Orte sowie Linien und Flächen. Der Verlauf der Ortssuche bleibt auf dem Gerät.
//!
//! Im Unterordner [`LIBRARY_DIR`] liegt je Eintrag `<art>.<id>.json`, nach dem Löschen `<art>.<id>.deleted.json`.
//! Es gilt derselbe Dreiwegevergleich wie bei den Projekten; `sync_base` und `sync_conflicts` führen Einträge unter dem
//! Schlüssel `<art>:<id>`. Alles aus dem Ordner wird vor dem Speichern wie eine Eingabe geprüft. Einträge haben weder
//! Versionen noch Papierkorb: die Anwendung sichert deshalb vor einem Abgleich, der hier etwas löschen würde.

use super::{
    doc_hash, read_text, safety, write_atomic, Choice, ConflictInfo, ConflictKind, ResolveReport, SyncCipher, SyncItem,
    SyncReport,
};
use crate::places::SavedPlace;
use crate::shapes::Shape;
use crate::{normalize_id, ProjectStore, StorageResult};
use pp_photo::equipment::EquipmentProfile;
use rusqlite::OptionalExtension;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Unterordner im Sync-Ordner.
pub const LIBRARY_DIR: &str = "bibliothek";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    Equipment,
    Checklist,
    Correction,
    Place,
    Shape,
}

pub(crate) const KINDS: [Kind; 5] = [
    Kind::Equipment,
    Kind::Checklist,
    Kind::Correction,
    Kind::Place,
    Kind::Shape,
];

impl Kind {
    /// Die Art zu einem Teil des Dateinamens.
    pub(crate) fn from_prefix(prefix: &str) -> Option<Kind> {
        KINDS.into_iter().find(|k| k.prefix() == prefix)
    }

    /// Teil des Dateinamens und des Schlüssels.
    pub(crate) fn prefix(self) -> &'static str {
        match self {
            Kind::Equipment => "equipment",
            Kind::Checklist => "checklist",
            Kind::Correction => "correction",
            Kind::Place => "place",
            Kind::Shape => "shape",
        }
    }

    /// Bezeichnung in Meldungen.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Kind::Equipment => "Ausrüstung",
            Kind::Checklist => "Checklistenvorlage",
            Kind::Correction => "Korrekturprofil",
            Kind::Place => "Ort",
            Kind::Shape => "Linie/Fläche",
        }
    }

    fn table(self) -> &'static str {
        match self {
            Kind::Equipment => "equipment",
            Kind::Checklist => "checklist_templates",
            Kind::Correction => "correction_profiles",
            Kind::Place => "places",
            Kind::Shape => "shapes",
        }
    }

    /// Feld mit dem Namen im Dokument.
    fn name_field(self) -> &'static str {
        match self {
            Kind::Place | Kind::Shape => "name",
            _ => "label",
        }
    }

    fn file(self, root: &Path, id: &str) -> PathBuf {
        root.join(format!("{}.{id}.json", self.prefix()))
    }

    fn tombstone(self, root: &Path, id: &str) -> PathBuf {
        root.join(format!("{}.{id}.deleted.json", self.prefix()))
    }
}

/// Ob der Schlüssel aus `sync_base`/`sync_conflicts` zur Sammlung gehört (Projekt-IDs enthalten keinen Doppelpunkt).
pub(super) fn is_library_key(key: &str) -> bool {
    key.contains(':')
}

fn parse_key(key: &str) -> Option<(Kind, String)> {
    let (prefix, id) = key.split_once(':')?;
    let kind = KINDS.into_iter().find(|k| k.prefix() == prefix)?;
    Some((kind, normalize_id(id).ok()?))
}

/// Kurzer Titel eines Eintrags: «Ort: Niederhorn».
pub(crate) fn title(kind: Kind, doc: &str) -> String {
    let name = serde_json::from_str::<Value>(doc)
        .ok()
        .and_then(|v| v.get(kind.name_field()).and_then(Value::as_str).map(str::to_owned));
    format!("{}: {}", kind.label(), name.as_deref().unwrap_or("?"))
}

enum Remote {
    None,
    File(String),
    Tombstone,
    /// Vorhanden, aber nicht lesbar: nichts tun, nie überschreiben.
    Unreadable,
}

fn read_remote(kind: Kind, root: &Path, id: &str, cipher: Option<&SyncCipher>, problems: &mut Vec<String>) -> Remote {
    let file = kind.file(root, id);
    if file.is_file() {
        let doc = read_text(&file, cipher).ok().filter(|d| {
            serde_json::from_str::<Value>(d).is_ok_and(|v| v.get("id").and_then(Value::as_str) == Some(id))
        });
        return match doc {
            Some(d) => Remote::File(d),
            None => {
                problems.push(format!(
                    "{}.{id}.json: nicht lesbar oder ID passt nicht; übersprungen",
                    kind.prefix()
                ));
                Remote::Unreadable
            }
        };
    }
    if kind.tombstone(root, id).is_file() {
        return Remote::Tombstone;
    }
    Remote::None
}

fn write_tombstone(kind: Kind, root: &Path, id: &str, cipher: Option<&SyncCipher>) -> StorageResult<()> {
    let stone = serde_json::json!({ "id": id });
    write_atomic(&kind.tombstone(root, id), &stone.to_string(), cipher)
}

fn remove_file(path: &Path) -> StorageResult<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(safety(format!("Entfernen im Sync-Ordner fehlgeschlagen: {e}")))
        }
        _ => Ok(()),
    }
}

impl ProjectStore {
    /// Eigene Einträge einer Art als Text, so wie er in den Ordner geschrieben wird.
    pub(crate) fn library_docs(&self, kind: Kind) -> StorageResult<BTreeMap<String, String>> {
        let json = |v: serde_json::Result<String>| v.map_err(|e| safety(e.to_string()));
        match kind {
            Kind::Place => self
                .saved_places()?
                .into_iter()
                .map(|p| Ok((p.id.clone(), json(serde_json::to_string(&p))?)))
                .collect(),
            Kind::Shape => self
                .shapes()?
                .into_iter()
                .map(|s| Ok((s.id.clone(), json(serde_json::to_string(&s))?)))
                .collect(),
            _ => {
                let mut stmt = self
                    .conn
                    .prepare(&format!("SELECT id, document FROM {}", kind.table()))?;
                let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
                Ok(rows.collect::<Result<_, _>>()?)
            }
        }
    }

    pub(crate) fn library_doc(&self, kind: Kind, id: &str) -> StorageResult<Option<String>> {
        match kind {
            Kind::Equipment | Kind::Checklist | Kind::Correction => Ok(self
                .conn
                .query_row(
                    &format!("SELECT document FROM {} WHERE id = ?1", kind.table()),
                    [id],
                    |r| r.get(0),
                )
                .optional()?),
            _ => Ok(self.library_docs(kind)?.remove(id)),
        }
    }

    /// Prüft ein Dokument und speichert es (neu oder ersetzt).
    pub(crate) fn apply_library(&mut self, kind: Kind, doc: &str) -> StorageResult<()> {
        let bad = |e: serde_json::Error| safety(format!("Eintrag nicht lesbar: {e}"));
        match kind {
            Kind::Equipment => {
                self.save_equipment(EquipmentProfile::from_json(doc)?)?;
            }
            Kind::Checklist => {
                self.save_checklist_template(doc)?;
            }
            Kind::Correction => {
                self.save_correction_profile(doc)?;
            }
            Kind::Place => {
                let now = self.sqlite_now()?;
                self.save_place(&serde_json::from_str::<SavedPlace>(doc).map_err(bad)?, &now)?;
            }
            Kind::Shape => {
                let now = self.sqlite_now()?;
                self.save_shape(&serde_json::from_str::<Shape>(doc).map_err(bad)?, &now)?;
            }
        }
        Ok(())
    }

    fn sqlite_now(&self) -> StorageResult<String> {
        let sql = format!("SELECT {}", crate::safety::NOW_SQL);
        Ok(self.conn.query_row(&sql, [], |r| r.get(0))?)
    }

    fn remove_library(&mut self, kind: Kind, id: &str) -> StorageResult<()> {
        let before = self.library_doc(kind, id)?;
        let sql = format!("DELETE FROM {} WHERE id = ?1", kind.table());
        self.conn.execute(&sql, [id])?;
        if let Some(doc) = before {
            self.history_reason = Some("Im Sync-Ordner gelöscht");
            let result = self.trash_library_entry(kind, id, &doc);
            self.history_reason = None;
            result?;
        }
        Ok(())
    }

    /// Übernimmt die Fassung aus dem Ordner. Weicht der gespeicherte Text davon ab (z. B. Leerzeichen im Namen),
    /// wird er zurückgeschrieben, damit beide Seiten gleich sind.
    fn pull_library(
        &mut self,
        kind: Kind,
        root: &Path,
        id: &str,
        doc: &str,
        cipher: Option<&SyncCipher>,
    ) -> StorageResult<()> {
        self.history_reason = Some("Beim Abgleich ersetzt");
        let applied = self.apply_library(kind, doc);
        self.history_reason = None;
        applied?;
        let stored = self
            .library_doc(kind, id)?
            .ok_or_else(|| safety("Eintrag wurde nicht gespeichert"))?;
        if stored != doc {
            write_atomic(&kind.file(root, id), &stored, cipher)?;
        }
        self.set_base(&format!("{}:{id}", kind.prefix()), Some(&doc_hash(&stored)))
    }

    /// Ob der nächste Abgleich hier Einträge löschen würde (Löschmarke zu einem vorhandenen Eintrag).
    pub fn sync_would_delete_entries(&self, dir: &Path) -> StorageResult<bool> {
        let root = dir.join(LIBRARY_DIR);
        for kind in KINDS {
            if self
                .library_docs(kind)?
                .keys()
                .any(|id| kind.tombstone(&root, id).is_file() && !kind.file(&root, id).is_file())
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Gleicht die Sammlung ab und ergänzt den Bericht; offene Konflikte stehen danach in `still_open`.
    pub(super) fn sync_library(
        &mut self,
        dir: &Path,
        report: &mut SyncReport,
        still_open: &mut BTreeSet<String>,
    ) -> StorageResult<()> {
        let root = dir.join(LIBRARY_DIR);
        let cipher = self.cipher_for(dir)?;
        let c = cipher.as_deref();
        // Ohne eigene Einträge und ohne Unterordner gibt es nichts abzugleichen; dann wird auch keiner angelegt.
        let mut empty = !root.exists();
        for kind in KINDS {
            empty = empty && self.library_docs(kind)?.is_empty();
        }
        if empty {
            return Ok(());
        }
        std::fs::create_dir_all(&root).map_err(|e| safety(format!("Der Sync-Ordner ist nicht beschreibbar: {e}")))?;
        let names: Vec<String> = std::fs::read_dir(&root)
            .map_err(|e| safety(format!("Der Sync-Ordner ist nicht lesbar: {e}")))?
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        let base = self.base_hashes()?;
        let mut known: BTreeSet<&str> = BTreeSet::new();
        for kind in KINDS {
            let local = self.library_docs(kind)?;
            let prefix = format!("{}.", kind.prefix());
            let mut ids: BTreeSet<String> = local.keys().cloned().collect();
            for name in &names {
                let Some(rest) = name.strip_prefix(&prefix) else {
                    continue;
                };
                let stem = rest
                    .strip_suffix(".deleted.json")
                    .or_else(|| rest.strip_suffix(".json"));
                if let Some(id) = stem.filter(|s| normalize_id(s).is_ok_and(|n| n == *s)) {
                    ids.insert(id.to_owned());
                    known.insert(name);
                }
            }
            let base_prefix = format!("{}:", kind.prefix());
            ids.extend(
                base.keys()
                    .filter_map(|k| k.strip_prefix(&base_prefix))
                    .map(str::to_owned),
            );
            for id in ids {
                let key = format!("{}:{id}", kind.prefix());
                let l = local.get(&id);
                let b = base.get(&key).map(String::as_str);
                let r = read_remote(kind, &root, &id, c, &mut report.problems);
                let item = |doc: &str| SyncItem {
                    id: key.clone(),
                    title: title(kind, doc),
                };
                let outcome = (|| -> StorageResult<()> {
                    match (l, &r) {
                        (_, Remote::Unreadable) => {
                            // Ein offener Konflikt bleibt bestehen.
                            still_open.insert(key.clone());
                        }
                        (Some(ld), Remote::File(rd)) => {
                            let (lh, rh) = (doc_hash(ld), doc_hash(rd));
                            if lh == rh {
                                self.set_base(&key, Some(&lh))?;
                                report.unchanged += 1;
                            } else if b == Some(lh.as_str()) {
                                self.pull_library(kind, &root, &id, rd, c)?;
                                report.pulled.push(item(rd));
                            } else if b == Some(rh.as_str()) {
                                write_atomic(&kind.file(&root, &id), ld, c)?;
                                self.set_base(&key, Some(&lh))?;
                                report.pushed.push(item(ld));
                            } else {
                                self.record_conflict(&key, ConflictKind::BothChanged, Some(rd))?;
                                still_open.insert(key.clone());
                            }
                        }
                        (Some(ld), Remote::None) => {
                            write_atomic(&kind.file(&root, &id), ld, c)?;
                            self.set_base(&key, Some(&doc_hash(ld)))?;
                            report.pushed.push(item(ld));
                        }
                        (Some(ld), Remote::Tombstone) => {
                            if b == Some(doc_hash(ld).as_str()) {
                                self.remove_library(kind, &id)?;
                                self.set_base(&key, None)?;
                                report.removed.push(item(ld));
                            } else {
                                self.record_conflict(&key, ConflictKind::DeletedRemoteChangedLocal, None)?;
                                still_open.insert(key.clone());
                            }
                        }
                        (None, Remote::File(rd)) => match b {
                            Some(bh) if bh == doc_hash(rd) => {
                                write_tombstone(kind, &root, &id, c)?;
                                remove_file(&kind.file(&root, &id))?;
                                self.set_base(&key, None)?;
                                report.tombstoned.push(item(rd));
                            }
                            Some(_) => {
                                self.record_conflict(&key, ConflictKind::DeletedLocalChangedRemote, Some(rd))?;
                                still_open.insert(key.clone());
                            }
                            None => {
                                self.pull_library(kind, &root, &id, rd, c)?;
                                report.pulled.push(item(rd));
                            }
                        },
                        (None, Remote::Tombstone | Remote::None) => {
                            if b.is_some() {
                                self.set_base(&key, None)?;
                            }
                        }
                    }
                    Ok(())
                })();
                if let Err(e) = outcome {
                    report.problems.push(format!("{}.{id}: {e}", kind.prefix()));
                }
            }
        }
        let foreign = names
            .iter()
            .filter(|n| !n.starts_with('.') && !n.ends_with(".tmp") && !known.contains(n.as_str()))
            .count();
        report.foreign_files += u32::try_from(foreign).unwrap_or(u32::MAX);
        Ok(())
    }

    /// Angaben beider Seiten eines Konflikts in der Sammlung.
    pub(super) fn library_conflict(
        &self,
        key: &str,
        kind: ConflictKind,
        remote: Option<&str>,
        detected_at: String,
    ) -> StorageResult<Option<ConflictInfo>> {
        let Some((entry, id)) = parse_key(key) else {
            return Ok(None);
        };
        let local = self.library_doc(entry, &id)?;
        Ok(Some(ConflictInfo {
            project_id: key.to_owned(),
            kind,
            local_title: local.map(|d| title(entry, &d)),
            local_updated_at: None,
            remote_title: remote.map(|d| title(entry, d)),
            remote_updated_at: None,
            detected_at,
        }))
    }

    /// Entscheidet einen Konflikt in der Sammlung. Ohne Versionen: die nicht gewählte Fassung entfällt, ausser bei
    /// [`Choice::Both`].
    pub(super) fn resolve_library(&mut self, dir: &Path, key: &str, choice: Choice) -> StorageResult<ResolveReport> {
        let (entry, id) = parse_key(key).ok_or_else(|| safety("Unbekannter Eintrag"))?;
        let root = dir.join(LIBRARY_DIR);
        let cipher = self.cipher_for(dir)?;
        let c = cipher.as_deref();
        let row: Option<(String, Option<String>)> = self
            .conn
            .query_row(
                "SELECT kind, remote_document FROM sync_conflicts WHERE project_id = ?1",
                [key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let (kind, remote) = row.ok_or_else(|| safety("Für diesen Eintrag liegt kein offener Konflikt vor"))?;
        let kind = ConflictKind::parse(&kind).ok_or_else(|| safety("Unbekannte Art des Konflikts"))?;
        let local = self.library_doc(entry, &id)?;
        let mine = || local.clone().ok_or_else(|| safety("Der lokale Eintrag fehlt"));
        let theirs = || remote.clone().ok_or_else(|| safety("Die Fassung aus dem Ordner fehlt"));
        let mut report = ResolveReport::default();
        match (kind, choice) {
            (ConflictKind::BothChanged | ConflictKind::DeletedRemoteChangedLocal, Choice::Local) => {
                let ld = mine()?;
                write_atomic(&entry.file(&root, &id), &ld, c)?;
                remove_file(&entry.tombstone(&root, &id))?;
                self.set_base(key, Some(&doc_hash(&ld)))?;
            }
            (ConflictKind::BothChanged | ConflictKind::DeletedLocalChangedRemote, Choice::Remote) => {
                self.pull_library(entry, &root, &id, &theirs()?, c)?;
            }
            (ConflictKind::BothChanged, Choice::Both) => {
                let (ld, rd) = (mine()?, theirs()?);
                let copy = self.random_uuid()?;
                let mut value: Value = serde_json::from_str(&rd).map_err(|e| safety(e.to_string()))?;
                let field = entry.name_field();
                let name = value.get(field).and_then(Value::as_str).unwrap_or("?");
                // Unter der Längengrenze bleiben (120 Zeichen bei Orten und Formen).
                let name = format!("{} (Konfliktkopie)", name.chars().take(100).collect::<String>());
                value["id"] = Value::String(copy.clone());
                value[field] = Value::String(name);
                self.apply_library(entry, &value.to_string())?;
                write_atomic(&entry.file(&root, &id), &ld, c)?;
                self.set_base(key, Some(&doc_hash(&ld)))?;
                report.copy_id = Some(copy);
            }
            (ConflictKind::DeletedRemoteChangedLocal, Choice::Remote) => {
                self.remove_library(entry, &id)?;
                self.set_base(key, None)?;
            }
            (ConflictKind::DeletedLocalChangedRemote, Choice::Local) => {
                write_tombstone(entry, &root, &id, c)?;
                remove_file(&entry.file(&root, &id))?;
                self.set_base(key, None)?;
            }
            (_, Choice::Both) => {
                return Err(safety(
                    "«Beide behalten» gibt es nur, wenn beide Seiten den Eintrag geändert haben",
                ));
            }
        }
        self.conn
            .execute("DELETE FROM sync_conflicts WHERE project_id = ?1", [key])?;
        Ok(report)
    }
}
