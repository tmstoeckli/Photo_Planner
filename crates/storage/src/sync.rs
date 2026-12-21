//! Ordner-Sync mit Konflikterkennung (PRJ-003, P4 Etappe 8, ADR-0036).
//!
//! Synchronisiert wird über einen frei wählbaren Ordner (Netzlaufwerk oder Ordner eines Cloud-Clients): **eine Datei je
//! Projekt** (`<id>.json`, der unveränderte Projekttext). Ein gelöschtes Projekt wird im Ordner als Löschmarke
//! `<id>.deleted.json` vermerkt statt stillschweigend entfernt. Das Programm hat kein eigenes Konto und keinen eigenen
//! Cloud-Dienst; Konflikte erkennt es mit einem **Dreiwegevergleich**: je Projekt merkt es sich den Hash der Fassung beim
//! letzten Abgleich (`sync_base`) und vergleicht lokal und im Ordner damit.
//!
//! | lokal | Ordner | gegenüber letztem Abgleich | Aktion |
//! |---|---|---|---|
//! | gleich | gleich | – | nichts (Stand merken) |
//! | unverändert | geändert | | Ordner → lokal (bisherige Fassung wird Version) |
//! | geändert | unverändert oder fehlt | | lokal → Ordner |
//! | geändert | geändert (oder nie abgeglichen und verschieden) | | **Konflikt**, nichts wird überschrieben |
//! | unverändert | Löschmarke | | lokal in den Papierkorb |
//! | geändert | Löschmarke | | **Konflikt** |
//! | gelöscht | unverändert | | Löschmarke schreiben |
//! | gelöscht | geändert | | **Konflikt** |
//!
//! Die eigene Sammlung (Ausrüstung, Vorlagen, Orte, Formen) gleicht das Modul `library` nach denselben Regeln ab.
//!
//! Ein Konflikt bleibt bestehen, bis er entschieden ist ([`ProjectStore::resolve_conflict`]); die jeweils unterlegene
//! Fassung bleibt dabei als Version erhalten, damit nichts still verloren geht.

use crate::safety::{add_version, move_to_trash, put_project, snapshot, NOW_SQL};
use crate::{inspect_project, normalize_id, ProjectStore, StorageError, StorageResult};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use uuid::Uuid;

mod library;
pub use library::LIBRARY_DIR;

const FOLDER_KEY: &str = "sync_folder";

fn safety(msg: impl Into<String>) -> StorageError {
    StorageError::Safety(msg.into())
}

/// Hash (SHA-256, hexadezimal) eines Projekttexts.
pub fn doc_hash(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Art eines Konflikts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ConflictKind {
    /// Lokal und im Ordner verschieden geändert.
    BothChanged,
    /// Im Ordner gelöscht, lokal geändert.
    DeletedRemoteChangedLocal,
    /// Lokal gelöscht, im Ordner geändert.
    DeletedLocalChangedRemote,
}

impl ConflictKind {
    fn as_str(self) -> &'static str {
        match self {
            ConflictKind::BothChanged => "BOTH_CHANGED",
            ConflictKind::DeletedRemoteChangedLocal => "DELETED_REMOTE_CHANGED_LOCAL",
            ConflictKind::DeletedLocalChangedRemote => "DELETED_LOCAL_CHANGED_REMOTE",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "BOTH_CHANGED" => ConflictKind::BothChanged,
            "DELETED_REMOTE_CHANGED_LOCAL" => ConflictKind::DeletedRemoteChangedLocal,
            "DELETED_LOCAL_CHANGED_REMOTE" => ConflictKind::DeletedLocalChangedRemote,
            _ => return None,
        })
    }
}

/// Entscheid zu einem Konflikt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Choice {
    /// Die lokale Fassung gilt (bei «lokal gelöscht»: bleibt gelöscht).
    Local,
    /// Die Fassung im Ordner gilt (bei einer Löschmarke: das Projekt wird lokal gelöscht).
    Remote,
    /// Beide behalten: die Fassung aus dem Ordner wird als eigene «Konfliktkopie» angelegt.
    Both,
}

/// Ein offener Konflikt mit den Angaben beider Seiten.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictInfo {
    /// Projekt-ID.
    pub project_id: String,
    /// Art.
    pub kind: ConflictKind,
    /// Titel lokal (leer: lokal nicht vorhanden).
    pub local_title: Option<String>,
    /// `updatedAt` lokal.
    pub local_updated_at: Option<String>,
    /// Titel im Ordner (leer: Löschmarke).
    pub remote_title: Option<String>,
    /// `updatedAt` im Ordner.
    pub remote_updated_at: Option<String>,
    /// Zeitpunkt der Erkennung (UTC).
    pub detected_at: String,
}

/// Ein abgeglichenes Projekt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncItem {
    /// Projekt-ID.
    pub id: String,
    /// Titel.
    pub title: String,
}

/// Ergebnis eines Abgleichs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    /// Lokal → Ordner geschrieben.
    pub pushed: Vec<SyncItem>,
    /// Ordner → lokal übernommen.
    pub pulled: Vec<SyncItem>,
    /// Lokal in den Papierkorb gelegt, weil im Ordner gelöscht.
    pub trashed: Vec<SyncItem>,
    /// Einträge der Sammlung, lokal gelöscht, weil im Ordner gelöscht (ohne Papierkorb).
    pub removed: Vec<SyncItem>,
    /// Löschmarke im Ordner geschrieben, weil lokal gelöscht.
    pub tombstoned: Vec<SyncItem>,
    /// Projekte ohne Unterschied.
    pub unchanged: u32,
    /// Offene Konflikte (nichts wurde überschrieben).
    pub conflicts: Vec<ConflictInfo>,
    /// Dateien im Ordner, die nicht gelesen oder nicht geschrieben werden konnten (nichts wurde verändert).
    pub problems: Vec<String>,
    /// Dateien im Ordner, die keine Projekte sind (z. B. Konfliktkopien eines Cloud-Clients); sie werden ignoriert.
    pub foreign_files: u32,
}

/// Ergebnis der Konfliktlösung.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ResolveReport {
    /// ID der angelegten Konfliktkopie (bei «Beide behalten»).
    pub copy_id: Option<String>,
}

#[derive(Debug)]
enum Remote {
    None,
    File {
        doc: String,
        hash: String,
    },
    Tombstone,
    /// Datei vorhanden, aber nicht lesbar: nichts tun, nie überschreiben.
    Unreadable,
}

fn project_path(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.json"))
}

fn tombstone_path(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.deleted.json"))
}

/// Schreibt über eine temporäre Datei und liest zur Kontrolle zurück.
fn write_atomic(path: &Path, text: &str) -> StorageResult<()> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| safety(format!("Schreiben in den Sync-Ordner fehlgeschlagen: {e}")))?;
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(safety(format!("Schreiben in den Sync-Ordner fehlgeschlagen: {e}")));
    }
    let back = std::fs::read_to_string(path).map_err(|e| safety(format!("Kontrolllesen fehlgeschlagen: {e}")))?;
    if back != text {
        return Err(safety("Die geschriebene Datei im Sync-Ordner weicht vom Original ab"));
    }
    Ok(())
}

fn read_remote(dir: &Path, id: &str, problems: &mut Vec<String>) -> Remote {
    let file = project_path(dir, id);
    if file.is_file() {
        return match std::fs::read_to_string(&file) {
            Ok(doc) => match inspect_project(&doc) {
                Ok(s) if s.id == id => {
                    let hash = doc_hash(&doc);
                    Remote::File { doc, hash }
                }
                Ok(_) => {
                    problems.push(format!(
                        "{id}.json: die ID im Dokument passt nicht zum Dateinamen; übersprungen"
                    ));
                    Remote::Unreadable
                }
                Err(e) => {
                    problems.push(format!("{id}.json: kein lesbares Projekt ({e}); übersprungen"));
                    Remote::Unreadable
                }
            },
            Err(e) => {
                problems.push(format!("{id}.json: nicht lesbar ({e}); übersprungen"));
                Remote::Unreadable
            }
        };
    }
    if tombstone_path(dir, id).is_file() {
        return Remote::Tombstone;
    }
    Remote::None
}

impl ProjectStore {
    /// Gewählter Sync-Ordner.
    pub fn sync_folder(&self) -> StorageResult<Option<String>> {
        self.setting_text(FOLDER_KEY)
    }

    /// Wählt den Sync-Ordner (`None`: Sync ausschalten). Der Ordner muss existieren und beschreibbar sein.
    pub fn set_sync_folder(&mut self, dir: Option<&Path>) -> StorageResult<()> {
        match dir {
            None => self.set_setting_text(FOLDER_KEY, None),
            Some(d) => {
                if !d.is_dir() {
                    return Err(safety("Der Sync-Ordner existiert nicht"));
                }
                let probe = d.join(".photoplanner-write-test");
                std::fs::write(&probe, b"x")
                    .map_err(|e| safety(format!("Der Sync-Ordner ist nicht beschreibbar: {e}")))?;
                let _ = std::fs::remove_file(&probe);
                let text = d
                    .to_str()
                    .ok_or_else(|| safety("Pfad des Sync-Ordners ist nicht lesbar"))?;
                self.set_setting_text(FOLDER_KEY, Some(text))
            }
        }
    }

    /// Zufällige UUID (Version 4) aus dem Zufallsgenerator von SQLite.
    fn random_uuid(&self) -> StorageResult<String> {
        let bytes: Vec<u8> = self.conn.query_row("SELECT randomblob(16)", [], |r| r.get(0))?;
        let arr: [u8; 16] = bytes.try_into().map_err(|_| safety("Zufallswert unbrauchbar"))?;
        Ok(uuid::Builder::from_random_bytes(arr)
            .into_uuid()
            .hyphenated()
            .to_string())
    }

    fn local_docs(&self) -> StorageResult<BTreeMap<String, String>> {
        let mut stmt = self.conn.prepare("SELECT id, document FROM projects")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        Ok(rows.collect::<Result<BTreeMap<_, _>, _>>()?)
    }

    fn base_hashes(&self) -> StorageResult<BTreeMap<String, String>> {
        let mut stmt = self.conn.prepare("SELECT project_id, base_hash FROM sync_base")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        Ok(rows.collect::<Result<BTreeMap<_, _>, _>>()?)
    }

    fn set_base(&self, id: &str, hash: Option<&str>) -> StorageResult<()> {
        match hash {
            Some(h) => self.conn.execute(
                &format!(
                    "INSERT INTO sync_base (project_id, base_hash, synced_at) VALUES (?1, ?2, {NOW_SQL})
                     ON CONFLICT(project_id) DO UPDATE SET base_hash = excluded.base_hash, synced_at = excluded.synced_at"
                ),
                params![id, h],
            )?,
            None => self.conn.execute("DELETE FROM sync_base WHERE project_id = ?1", [id])?,
        };
        Ok(())
    }

    fn record_conflict(&self, id: &str, kind: ConflictKind, remote_doc: Option<&str>) -> StorageResult<()> {
        let keep_time: Option<String> = self
            .conn
            .query_row(
                "SELECT detected_at FROM sync_conflicts WHERE project_id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?;
        self.conn.execute(
            &format!(
                "INSERT INTO sync_conflicts (project_id, kind, remote_document, detected_at)
                 VALUES (?1, ?2, ?3, COALESCE(?4, {NOW_SQL}))
                 ON CONFLICT(project_id) DO UPDATE SET kind = excluded.kind, remote_document = excluded.remote_document"
            ),
            params![id, kind.as_str(), remote_doc, keep_time],
        )?;
        Ok(())
    }

    fn pull(&mut self, id: &str, doc: &str, hash: &str, reason: &str) -> StorageResult<String> {
        let summary = inspect_project(doc)?;
        let keep = self.settings()?.versions_keep;
        let tx = self.conn.transaction()?;
        snapshot(&tx, id, Some(doc), reason, keep)?;
        put_project(&tx, &summary, doc)?;
        tx.commit()?;
        self.set_base(id, Some(hash))?;
        Ok(summary.title)
    }

    fn title_of(&self, id: &str) -> String {
        self.conn
            .query_row("SELECT title FROM projects WHERE id = ?1", [id], |r| {
                r.get::<_, String>(0)
            })
            .or_else(|_| {
                self.conn
                    .query_row("SELECT title FROM trash WHERE id = ?1", [id], |r| r.get::<_, String>(0))
            })
            .unwrap_or_else(|_| id.to_owned())
    }

    /// Gleicht alle Projekte mit dem Sync-Ordner ab (siehe Modulbeschreibung). Einzelne Fehler (unlesbare Datei, Schreibfehler)
    /// werden gemeldet und lassen die übrigen Projekte unberührt.
    pub fn sync_with(&mut self, dir: &Path) -> StorageResult<SyncReport> {
        if !dir.is_dir() {
            return Err(safety("Der Sync-Ordner ist nicht erreichbar"));
        }
        let mut report = SyncReport::default();
        let local = self.local_docs()?;
        let base = self.base_hashes()?;
        let mut remote_ids: BTreeSet<String> = BTreeSet::new();
        let entries = std::fs::read_dir(dir).map_err(|e| safety(format!("Der Sync-Ordner ist nicht lesbar: {e}")))?;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let stem = name
                .strip_suffix(".deleted.json")
                .or_else(|| name.strip_suffix(".json"));
            match stem.and_then(|s| Uuid::parse_str(s).ok().map(|u| (s, u))) {
                Some((s, u)) if u.hyphenated().to_string() == s => {
                    remote_ids.insert(s.to_owned());
                }
                _ => {
                    if !name.starts_with('.') && !name.ends_with(".tmp") && name != library::LIBRARY_DIR {
                        report.foreign_files += 1;
                    }
                }
            }
        }
        let ids: BTreeSet<String> = local
            .keys()
            .cloned()
            .chain(base.keys().filter(|k| !library::is_library_key(k)).cloned())
            .chain(remote_ids)
            .collect();
        let mut still_open: BTreeSet<String> = BTreeSet::new();

        for id in ids {
            let l = local.get(&id).map(|d| (d.as_str(), doc_hash(d)));
            let b = base.get(&id).map(String::as_str);
            let r = read_remote(dir, &id, &mut report.problems);
            let outcome = (|| -> StorageResult<()> {
                match (l, &r) {
                    // Gemeldet ist es schon; ein offener Konflikt bleibt bestehen.
                    (_, Remote::Unreadable) => {
                        still_open.insert(id.clone());
                    }
                    (Some((ld, lh)), Remote::File { doc: rd, hash: rh }) => {
                        if lh == *rh {
                            self.set_base(&id, Some(&lh))?;
                            report.unchanged += 1;
                        } else if b == Some(lh.as_str()) {
                            let title = self.pull(&id, rd, rh, "Aus dem Sync-Ordner übernommen")?;
                            report.pulled.push(SyncItem { id: id.clone(), title });
                        } else if b == Some(rh.as_str()) {
                            write_atomic(&project_path(dir, &id), ld)?;
                            self.set_base(&id, Some(&lh))?;
                            report.pushed.push(SyncItem {
                                id: id.clone(),
                                title: self.title_of(&id),
                            });
                        } else {
                            self.record_conflict(&id, ConflictKind::BothChanged, Some(rd))?;
                            still_open.insert(id.clone());
                        }
                    }
                    (Some((ld, lh)), Remote::None) => {
                        write_atomic(&project_path(dir, &id), ld)?;
                        self.set_base(&id, Some(&lh))?;
                        report.pushed.push(SyncItem {
                            id: id.clone(),
                            title: self.title_of(&id),
                        });
                    }
                    (Some((_, lh)), Remote::Tombstone) => {
                        if b == Some(lh.as_str()) {
                            let title = self.title_of(&id);
                            let tx = self.conn.transaction()?;
                            move_to_trash(&tx, &id, "Auf einem anderen Gerät gelöscht (Sync)")?;
                            tx.commit()?;
                            self.set_base(&id, None)?;
                            report.trashed.push(SyncItem { id: id.clone(), title });
                        } else {
                            self.record_conflict(&id, ConflictKind::DeletedRemoteChangedLocal, None)?;
                            still_open.insert(id.clone());
                        }
                    }
                    (None, Remote::File { doc: rd, hash: rh }) => match b {
                        Some(bh) if bh == rh => {
                            let title = self.title_of(&id);
                            let stone = serde_json::json!({ "id": id, "title": title, "lastHash": rh });
                            write_atomic(&tombstone_path(dir, &id), &stone.to_string())?;
                            std::fs::remove_file(project_path(dir, &id))
                                .map_err(|e| safety(format!("Entfernen im Sync-Ordner fehlgeschlagen: {e}")))?;
                            self.set_base(&id, None)?;
                            report.tombstoned.push(SyncItem { id: id.clone(), title });
                        }
                        Some(_) => {
                            self.record_conflict(&id, ConflictKind::DeletedLocalChangedRemote, Some(rd))?;
                            still_open.insert(id.clone());
                        }
                        None => {
                            let title = self.pull(&id, rd, rh, "Neu aus dem Sync-Ordner")?;
                            report.pulled.push(SyncItem { id: id.clone(), title });
                        }
                    },
                    (None, Remote::Tombstone) | (None, Remote::None) => {
                        if b.is_some() {
                            self.set_base(&id, None)?;
                        }
                    }
                }
                Ok(())
            })();
            if let Err(e) = outcome {
                report.problems.push(format!("{id}: {e}"));
            }
        }
        self.sync_library(dir, &mut report, &mut still_open)?;
        // Konflikte, die nicht mehr bestehen (z. B. beide Seiten wurden angeglichen), entfernen.
        let known: Vec<String> = {
            let mut stmt = self.conn.prepare("SELECT project_id FROM sync_conflicts")?;
            let rows = stmt.query_map([], |r| r.get(0))?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        for id in known.into_iter().filter(|i| !still_open.contains(i)) {
            self.conn
                .execute("DELETE FROM sync_conflicts WHERE project_id = ?1", [id])?;
        }
        report.conflicts = self.sync_conflicts()?;
        Ok(report)
    }

    /// Offene Konflikte mit den Angaben beider Seiten.
    pub fn sync_conflicts(&self) -> StorageResult<Vec<ConflictInfo>> {
        let mut stmt = self
            .conn
            .prepare("SELECT project_id, kind, remote_document, detected_at FROM sync_conflicts ORDER BY detected_at, project_id")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, kind, remote, detected_at) = row?;
            let Some(kind) = ConflictKind::parse(&kind) else {
                continue;
            };
            if library::is_library_key(&id) {
                out.extend(self.library_conflict(&id, kind, remote.as_deref(), detected_at)?);
                continue;
            }
            let local: Option<(String, String)> = self
                .conn
                .query_row("SELECT title, updated_at FROM projects WHERE id = ?1", [&id], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })
                .optional()?
                .or(self
                    .conn
                    .query_row("SELECT title, updated_at FROM trash WHERE id = ?1", [&id], |r| {
                        Ok((r.get(0)?, r.get(1)?))
                    })
                    .optional()?);
            let remote_summary = remote.as_deref().and_then(|d| inspect_project(d).ok());
            out.push(ConflictInfo {
                project_id: id,
                kind,
                local_title: local.as_ref().map(|l| l.0.clone()),
                local_updated_at: local.as_ref().map(|l| l.1.clone()),
                remote_title: remote_summary.as_ref().map(|s| s.title.clone()),
                remote_updated_at: remote_summary.as_ref().map(|s| s.updated_at.clone()),
                detected_at,
            });
        }
        Ok(out)
    }

    /// Entscheidet einen Konflikt (siehe [`Choice`]). Die unterlegene Fassung bleibt als Version erhalten.
    pub fn resolve_conflict(&mut self, dir: &Path, project_id: &str, choice: Choice) -> StorageResult<ResolveReport> {
        if !dir.is_dir() {
            return Err(safety("Der Sync-Ordner ist nicht erreichbar"));
        }
        if library::is_library_key(project_id) {
            return self.resolve_library(dir, project_id, choice);
        }
        let id = normalize_id(project_id)?;
        let row: Option<(String, Option<String>)> = self
            .conn
            .query_row(
                "SELECT kind, remote_document FROM sync_conflicts WHERE project_id = ?1",
                [&id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let (kind, remote_doc) = row.ok_or_else(|| safety("Für dieses Projekt liegt kein offener Konflikt vor"))?;
        let kind = ConflictKind::parse(&kind).ok_or_else(|| safety("Unbekannte Art des Konflikts"))?;
        let keep = self.settings()?.versions_keep;
        let local: Option<String> = self
            .conn
            .query_row("SELECT document FROM projects WHERE id = ?1", [&id], |r| r.get(0))
            .optional()?;
        let mut report = ResolveReport::default();
        match (kind, choice) {
            (ConflictKind::BothChanged, Choice::Local | Choice::Both) => {
                let ld = local.ok_or_else(|| safety("Das lokale Projekt fehlt"))?;
                let rd = remote_doc.ok_or_else(|| safety("Die Fassung aus dem Ordner fehlt"))?;
                let rs = inspect_project(&rd)?;
                let copy_id = if choice == Choice::Both {
                    Some(self.random_uuid()?)
                } else {
                    None
                };
                let tx = self.conn.transaction()?;
                if let Some(copy) = copy_id {
                    let mut value: serde_json::Value = serde_json::from_str(&rd).map_err(|e| safety(e.to_string()))?;
                    value["id"] = serde_json::Value::String(copy.clone());
                    value["title"] = serde_json::Value::String(format!("{} (Konfliktkopie)", rs.title));
                    let text = serde_json::to_string_pretty(&value).map_err(|e| safety(e.to_string()))?;
                    put_project(&tx, &inspect_project(&text)?, &text)?;
                    report.copy_id = Some(copy);
                } else {
                    add_version(
                        &tx,
                        &id,
                        &rs.title,
                        &rs.updated_at,
                        &rd,
                        "Fassung aus dem Sync-Ordner (verworfen)",
                        keep,
                    )?;
                }
                tx.commit()?;
                write_atomic(&project_path(dir, &id), &ld)?;
                self.set_base(&id, Some(&doc_hash(&ld)))?;
            }
            (ConflictKind::BothChanged, Choice::Remote) => {
                let rd = remote_doc.ok_or_else(|| safety("Die Fassung aus dem Ordner fehlt"))?;
                let hash = doc_hash(&rd);
                self.pull(&id, &rd, &hash, "Vor Übernahme der Fassung aus dem Sync-Ordner")?;
            }
            (ConflictKind::DeletedRemoteChangedLocal, Choice::Local) => {
                let ld = local.ok_or_else(|| safety("Das lokale Projekt fehlt"))?;
                write_atomic(&project_path(dir, &id), &ld)?;
                let _ = std::fs::remove_file(tombstone_path(dir, &id));
                self.set_base(&id, Some(&doc_hash(&ld)))?;
            }
            (ConflictKind::DeletedRemoteChangedLocal, Choice::Remote) => {
                let tx = self.conn.transaction()?;
                move_to_trash(&tx, &id, "Auf einem anderen Gerät gelöscht (Sync)")?;
                tx.commit()?;
                self.set_base(&id, None)?;
            }
            (ConflictKind::DeletedLocalChangedRemote, Choice::Local) => {
                let rd = remote_doc.ok_or_else(|| safety("Die Fassung aus dem Ordner fehlt"))?;
                let rs = inspect_project(&rd)?;
                let tx = self.conn.transaction()?;
                add_version(
                    &tx,
                    &id,
                    &rs.title,
                    &rs.updated_at,
                    &rd,
                    "Fassung aus dem Sync-Ordner (verworfen)",
                    keep,
                )?;
                tx.commit()?;
                let stone = serde_json::json!({ "id": id, "title": rs.title, "lastHash": doc_hash(&rd) });
                write_atomic(&tombstone_path(dir, &id), &stone.to_string())?;
                let _ = std::fs::remove_file(project_path(dir, &id));
                self.set_base(&id, None)?;
            }
            (ConflictKind::DeletedLocalChangedRemote, Choice::Remote) => {
                let rd = remote_doc.ok_or_else(|| safety("Die Fassung aus dem Ordner fehlt"))?;
                let hash = doc_hash(&rd);
                self.pull(&id, &rd, &hash, "Aus dem Sync-Ordner wiederhergestellt")?;
            }
            (_, Choice::Both) => {
                return Err(safety(
                    "«Beide behalten» gibt es nur, wenn beide Seiten das Projekt geändert haben",
                ));
            }
        }
        self.conn
            .execute("DELETE FROM sync_conflicts WHERE project_id = ?1", [&id])?;
        Ok(report)
    }
}
