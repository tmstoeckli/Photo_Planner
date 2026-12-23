//! # pp-storage – Lokale Projektspeicherung (FR-001, ADR-0011)
//!
//! Projekte werden als unveränderter JSON-Text (Vertrag `Project`) in einer SQLite-Datei gespeichert.
//! Lesen liefert exakt den gespeicherten Text zurück. Die vollständige Vertragsprüfung macht Zod
//! (ADR-0005); hier wird nur die Hülle geprüft (Objekt, Schemaversion, UUID, Titel, `updatedAt`).
//!
//! Seit P2 Etappe 2 (Datenbankversion 2) liegt hier auch die Profilbibliothek (CAM-001): eigene und
//! importierte Kamera-, Objektiv- und Konverterprofile, vollständig geprüft (`pp_photo::equipment`).
//! Mitgelieferte Profile stehen im Programm, nicht in der Datenbank.
//!
//! Seit P3 Etappe 6 (Datenbankversion 3, PRJ-001): Die Projektliste nennt Ordner, Kategorie, Tags, Favorit und
//! die Zahl der Einsätze (aus dem Dokument gelesen); dazu die Bibliothek der Checklisten-Vorlagen.
//!
//! Seit P3 Etappe 9 (Datenbankversion 4, CAM-003): eigene Korrekturprofile für Fotos (Zeitversatz der Kamera,
//! Richtungskorrektur).

use crate::sync::library::Kind;
use pp_photo::equipment::{is_builtin, EquipmentLibrary, EquipmentProfile, SourceKind};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use thiserror::Error;
use uuid::Uuid;

mod history;
pub use history::{LibraryTrashItem, LibraryVersion, VERSIONS_KEEP};
pub mod places;
pub mod safety;
pub mod search_jobs;
pub mod shapes;
pub mod sync;

/// Unterstützte Schemaversion des Projektvertrags.
pub const PROJECT_SCHEMA_VERSION: u64 = 1;

/// Datenbank-Migrationen. Index + 1 = `PRAGMA user_version` nach der Migration.
/// Bestehende Einträge werden nie geändert, nur neue angehängt.
const MIGRATIONS: &[&str] = &[
    "CREATE TABLE projects (
        id             TEXT PRIMARY KEY NOT NULL,
        schema_version INTEGER NOT NULL,
        title          TEXT NOT NULL,
        updated_at     TEXT NOT NULL,
        document       TEXT NOT NULL
    ) STRICT;
    CREATE INDEX projects_updated_at ON projects(updated_at);",
    // 2: Profilbibliothek (CAM-001, P2 Etappe 2).
    "CREATE TABLE equipment (
        id       TEXT PRIMARY KEY NOT NULL,
        kind     TEXT NOT NULL,
        label    TEXT NOT NULL,
        document TEXT NOT NULL
    ) STRICT;",
    // 3: Checklisten-Vorlagen (PRJ-001, P3 Etappe 6).
    "CREATE TABLE checklist_templates (
        id       TEXT PRIMARY KEY NOT NULL,
        label    TEXT NOT NULL,
        document TEXT NOT NULL
    ) STRICT;",
    // 4: Korrekturprofile für Fotos (CAM-003, P3 Etappe 9).
    "CREATE TABLE correction_profiles (
        id       TEXT PRIMARY KEY NOT NULL,
        label    TEXT NOT NULL,
        document TEXT NOT NULL
    ) STRICT;",
    // 5: Suchaufträge im Hintergrund und Erinnerungen (SRCH-004, P4 Etappe 3, ADR-0031).
    "CREATE TABLE search_jobs (
        id           TEXT PRIMARY KEY NOT NULL,
        project_id   TEXT,
        label        TEXT NOT NULL,
        state        TEXT NOT NULL,
        request      TEXT NOT NULL,
        chunks_total INTEGER NOT NULL,
        chunks_done  INTEGER NOT NULL,
        result       TEXT,
        error        TEXT,
        created_at   TEXT NOT NULL,
        updated_at   TEXT NOT NULL,
        queue_order  INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX search_jobs_queue ON search_jobs(state, queue_order);
    CREATE TABLE reminders (
        id           TEXT PRIMARY KEY NOT NULL,
        job_id       TEXT,
        project_id   TEXT,
        title        TEXT NOT NULL,
        description  TEXT,
        location     TEXT,
        latitude     REAL,
        longitude    REAL,
        event_utc    TEXT NOT NULL,
        remind_utc   TEXT NOT NULL,
        dismissed_at TEXT,
        created_at   TEXT NOT NULL
    ) STRICT;
    CREATE INDEX reminders_due ON reminders(remind_utc);",
    // 6: Versionen, Papierkorb, Sync-Stand und Einstellungen (PRJ-003, P4 Etappe 8, ADR-0036).
    "CREATE TABLE project_versions (
        project_id TEXT NOT NULL,
        version_no INTEGER NOT NULL,
        saved_at   TEXT NOT NULL,
        title      TEXT NOT NULL,
        updated_at TEXT NOT NULL,
        reason     TEXT NOT NULL,
        document   TEXT NOT NULL,
        PRIMARY KEY (project_id, version_no)
    ) STRICT;
    CREATE TABLE trash (
        id         TEXT PRIMARY KEY NOT NULL,
        title      TEXT NOT NULL,
        updated_at TEXT NOT NULL,
        deleted_at TEXT NOT NULL,
        reason     TEXT NOT NULL,
        document   TEXT NOT NULL
    ) STRICT;
    CREATE TABLE sync_base (
        project_id TEXT PRIMARY KEY NOT NULL,
        base_hash  TEXT NOT NULL,
        synced_at  TEXT NOT NULL
    ) STRICT;
    CREATE TABLE sync_conflicts (
        project_id      TEXT PRIMARY KEY NOT NULL,
        kind            TEXT NOT NULL,
        remote_document TEXT,
        detected_at     TEXT NOT NULL
    ) STRICT;
    CREATE TABLE settings (
        key   TEXT PRIMARY KEY NOT NULL,
        value TEXT NOT NULL
    ) STRICT;",
    // 7: Gemerkte Orte und Verlauf der Ortssuche (GEO-002, P7 Etappe C1).
    "CREATE TABLE places (
        id          TEXT PRIMARY KEY NOT NULL,
        name        TEXT NOT NULL,
        latitude    REAL NOT NULL,
        longitude   REAL NOT NULL,
        elevation_m REAL,
        note        TEXT NOT NULL,
        updated_at  TEXT NOT NULL
    ) STRICT;
    CREATE TABLE recent_places (
        seq         INTEGER PRIMARY KEY AUTOINCREMENT,
        name        TEXT NOT NULL,
        latitude    REAL NOT NULL,
        longitude   REAL NOT NULL,
        elevation_m REAL
    ) STRICT;",
    // 8: Gezeichnete Linien und Flächen (GEO-002, P7 Etappe C2).
    "CREATE TABLE shapes (
        id         TEXT PRIMARY KEY NOT NULL,
        name       TEXT NOT NULL,
        kind       TEXT NOT NULL,
        points     TEXT NOT NULL,
        updated_at TEXT NOT NULL
    ) STRICT;",
    // 9: Form einem Projekt zuordnen (GEO-002, P9); ohne Eintrag gilt sie für alle Projekte.
    "ALTER TABLE shapes ADD COLUMN project_id TEXT;",
    // 10: Versionen und Papierkorb für Einträge der Sammlung (PRJ-003, ADR-0058).
    "CREATE TABLE library_versions (
        kind       TEXT NOT NULL,
        entry_id   TEXT NOT NULL,
        version_no INTEGER NOT NULL,
        saved_at   TEXT NOT NULL,
        title      TEXT NOT NULL,
        reason     TEXT NOT NULL,
        document   TEXT NOT NULL,
        PRIMARY KEY (kind, entry_id, version_no)
    ) STRICT;
    CREATE TABLE library_trash (
        kind       TEXT NOT NULL,
        entry_id   TEXT NOT NULL,
        title      TEXT NOT NULL,
        deleted_at TEXT NOT NULL,
        reason     TEXT NOT NULL,
        document   TEXT NOT NULL,
        PRIMARY KEY (kind, entry_id)
    ) STRICT;",
];

/// Aktuelle Datenbankversion.
pub const DATABASE_VERSION: u32 = MIGRATIONS.len() as u32;

/// Fehler der Speicherschicht.
#[derive(Debug, Error)]
pub enum StorageError {
    /// Der Projektvertrag ist ungültig.
    #[error(transparent)]
    Core(#[from] pp_core::CoreError),
    /// Die Datenbank stammt aus einer neueren Programmversion.
    #[error("Datenbankversion {found} ist neuer als unterstützt ({supported}); bitte Programm aktualisieren")]
    NewerDatabase {
        /// Gefundene Version.
        found: u32,
        /// Unterstützte Version.
        supported: u32,
    },
    /// Mitgelieferte Profile sind schreibgeschützt.
    #[error("Mitgeliefertes Profil {0} kann nicht geändert oder gelöscht werden; bitte duplizieren")]
    BuiltinProfile(String),
    /// Fehler von SQLite.
    #[error("Datenbankfehler: {0}")]
    Database(#[from] rusqlite::Error),
    /// Suchauftrag fehlt oder ist im falschen Zustand für die Aktion.
    #[error("{0}")]
    SearchJob(String),
    /// Sicherung, Version, Papierkorb oder Sync-Ordner (PRJ-003).
    #[error("{0}")]
    Safety(String),
    /// Gemerkter Ort, Verlauf oder gezeichnete Form (GEO-002).
    #[error("{0}")]
    Place(String),
    /// Der Sync-Ordner ist verschlüsselt, und die Passphrase wurde noch nicht eingegeben.
    #[error("Der Sync-Ordner ist verschlüsselt; die Passphrase wird gebraucht")]
    SyncLocked,
}

impl StorageError {
    /// Stabiler Fehlercode (siehe `docs/fehlercodes.md`).
    pub fn code(&self) -> &'static str {
        match self {
            StorageError::Core(e) => e.code(),
            StorageError::NewerDatabase { .. } => "E_STORAGE_NEWER_DATABASE",
            StorageError::BuiltinProfile(_) => "E_STORAGE_BUILTIN_PROFILE",
            StorageError::Database(_) => "E_STORAGE_DATABASE",
            StorageError::SearchJob(_) => "E_SEARCH_JOB",
            StorageError::Safety(_) => "E_SAFETY",
            StorageError::Place(_) => "E_PLACE",
            StorageError::SyncLocked => "E_SYNC_LOCKED",
        }
    }
}

/// Ergebnis-Alias.
pub type StorageResult<T> = Result<T, StorageError>;

/// Kurzinfo zu einem gespeicherten Projekt (für Listen).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    /// Projekt-ID.
    pub id: String,
    /// Titel.
    pub title: String,
    /// Schemaversion des Dokuments.
    pub schema_version: u64,
    /// Letzte Änderung (aus dem Dokument).
    pub updated_at: String,
    /// Ordnerpfad (PRJ-001), z. B. «Landschaft/Berner Oberland».
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// Kategorie (PRJ-001).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// Favorit (PRJ-001).
    #[serde(default)]
    pub favorite: bool,
    /// Tags.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Anzahl Fotoeinsätze (PRJ-001).
    #[serde(default)]
    pub sessions: u32,
}

fn invalid(reason: impl Into<String>) -> StorageError {
    StorageError::Core(pp_core::CoreError::InvalidContract {
        contract: "Project",
        reason: reason.into(),
    })
}

/// Prüft die Hülle eines Projektdokuments und liefert die Kurzinfo.
pub fn inspect_project(json: &str) -> StorageResult<ProjectSummary> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|e| invalid(e.to_string()))?;
    let obj = value
        .as_object()
        .ok_or_else(|| invalid("Projekt muss ein JSON-Objekt sein"))?;
    let schema_version = obj
        .get("schemaVersion")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| invalid("schemaVersion fehlt"))?;
    if schema_version != PROJECT_SCHEMA_VERSION {
        return Err(StorageError::Core(pp_core::CoreError::UnsupportedSchemaVersion {
            contract: "Project",
            found: u32::try_from(schema_version).unwrap_or(u32::MAX),
            supported: PROJECT_SCHEMA_VERSION as u32,
        }));
    }
    let id = obj
        .get("id")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| invalid("id fehlt"))?;
    let id = Uuid::parse_str(id).map_err(|_| invalid("id ist keine UUID"))?;
    let title = obj
        .get("title")
        .and_then(serde_json::Value::as_str)
        .filter(|t| !t.trim().is_empty())
        .ok_or_else(|| invalid("title fehlt oder ist leer"))?;
    let updated_at = obj
        .get("updatedAt")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| invalid("updatedAt fehlt"))?;
    let text = |k: &str| {
        obj.get(k)
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    Ok(ProjectSummary {
        id: id.hyphenated().to_string(),
        title: title.to_owned(),
        schema_version,
        updated_at: updated_at.to_owned(),
        folder: text("folder"),
        category: text("category"),
        favorite: obj
            .get("favorite")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        tags: obj
            .get("tags")
            .and_then(serde_json::Value::as_array)
            .map(|a| a.iter().filter_map(|t| t.as_str().map(str::to_owned)).collect())
            .unwrap_or_default(),
        sessions: obj
            .get("sessions")
            .and_then(serde_json::Value::as_array)
            .map_or(0, |a| u32::try_from(a.len()).unwrap_or(u32::MAX)),
    })
}

/// Projektspeicher in einer SQLite-Datei.
pub struct ProjectStore {
    conn: Connection,
    /// Schlüssel des verschlüsselten Sync-Ordners, solange er entsperrt ist (nur im Arbeitsspeicher).
    sync_cipher: Option<std::sync::Arc<sync::SyncCipher>>,
    /// Anlass für die Version oder den Papierkorbeintrag, den die laufende Änderung der Sammlung hinterlässt (sonst «Geändert»).
    history_reason: Option<&'static str>,
}

impl ProjectStore {
    /// Öffnet (oder erstellt) die Datenbank und führt ausstehende Migrationen aus.
    pub fn open(path: impl AsRef<Path>) -> StorageResult<Self> {
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        Self::init(conn)
    }

    /// Datenbank nur im Arbeitsspeicher (Tests).
    pub fn open_in_memory() -> StorageResult<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> StorageResult<Self> {
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let found: u32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if found > DATABASE_VERSION {
            return Err(StorageError::NewerDatabase {
                found,
                supported: DATABASE_VERSION,
            });
        }
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(found as usize) {
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", i as u32 + 1)?;
            tx.commit()?;
        }
        Ok(ProjectStore {
            conn,
            sync_cipher: None,
            history_reason: None,
        })
    }

    /// Version der geöffneten Datenbank.
    pub fn database_version(&self) -> StorageResult<u32> {
        Ok(self.conn.pragma_query_value(None, "user_version", |r| r.get(0))?)
    }

    /// Speichert ein Projekt (neu oder Überschreiben derselben ID). Der Text wird unverändert abgelegt.
    pub fn save_project(&mut self, json: &str) -> StorageResult<ProjectSummary> {
        let summary = inspect_project(json)?;
        let keep = self.settings()?.versions_keep;
        let tx = self.conn.transaction()?;
        // PRJ-003: Die bisherige Fassung bleibt als Version erhalten (wenn sie sich unterscheidet).
        safety::snapshot(&tx, &summary.id, Some(json), "Speichern", keep)?;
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
        tx.commit()?;
        Ok(summary)
    }

    /// Lädt den exakt gespeicherten Text eines Projekts.
    pub fn load_project(&self, id: &str) -> StorageResult<Option<String>> {
        let id = normalize_id(id)?;
        Ok(self
            .conn
            .query_row("SELECT document FROM projects WHERE id = ?1", [id], |r| r.get(0))
            .optional()?)
    }

    /// Alle Projekte, zuletzt geänderte zuerst. Ordner, Kategorie, Tags, Favorit und Einsätze stammen aus
    /// dem Dokument; ein Dokument, das sich nicht mehr lesen lässt, erscheint mit den Grunddaten.
    pub fn list_projects(&self) -> StorageResult<Vec<ProjectSummary>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, title, schema_version, updated_at, document FROM projects ORDER BY updated_at DESC, id",
        )?;
        let rows = stmt.query_map([], |r| {
            let base = ProjectSummary {
                id: r.get(0)?,
                title: r.get(1)?,
                schema_version: r.get::<_, i64>(2)? as u64,
                updated_at: r.get(3)?,
                folder: None,
                category: None,
                favorite: false,
                tags: Vec::new(),
                sessions: 0,
            };
            let doc: String = r.get(4)?;
            Ok(match inspect_project(&doc) {
                Ok(s) => ProjectSummary {
                    folder: s.folder,
                    category: s.category,
                    favorite: s.favorite,
                    tags: s.tags,
                    sessions: s.sessions,
                    ..base
                },
                Err(_) => base,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Löscht ein Projekt: Es wandert in den Papierkorb (PRJ-003) und lässt sich dort wiederherstellen.
    /// `true`, wenn es existierte.
    pub fn delete_project(&mut self, id: &str) -> StorageResult<bool> {
        let id = normalize_id(id)?;
        let tx = self.conn.transaction()?;
        let moved = safety::move_to_trash(&tx, &id, "Gelöscht")?;
        // Formen dieses Projekts gelten danach für alle Projekte; nichts geht verloren.
        let sql = format!(
            "UPDATE shapes SET project_id = NULL, updated_at = {} WHERE project_id = ?1",
            safety::NOW_SQL
        );
        tx.execute(&sql, [&id])?;
        tx.commit()?;
        Ok(moved)
    }
}

/// Ergebnis eines Profil-Imports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    /// Neu angelegt.
    pub added: u32,
    /// Bestehende eigene Profile mit derselben ID ersetzt.
    pub replaced: u32,
    /// Übersprungen (IDs mitgelieferter Profile), mit Namen.
    pub skipped_builtin: Vec<String>,
}

impl ProjectStore {
    /// Speichert ein eigenes oder importiertes Profil (neu oder Überschreiben derselben ID).
    pub fn save_equipment(&mut self, profile: EquipmentProfile) -> StorageResult<EquipmentProfile> {
        let profile = profile.validate()?;
        if is_builtin(profile.id()) || profile.source().kind == SourceKind::Builtin {
            return Err(StorageError::BuiltinProfile(profile.label().to_owned()));
        }
        let id = profile.id().hyphenated().to_string();
        let before = self.library_doc(Kind::Equipment, &id)?;
        upsert_equipment(&self.conn, &profile)?;
        self.keep_library_version(Kind::Equipment, &id, before)?;
        Ok(profile)
    }

    /// Alle Profile der Bibliothek (ohne mitgelieferte), nach Art und Name.
    pub fn list_equipment(&self) -> StorageResult<Vec<EquipmentProfile>> {
        let mut stmt = self
            .conn
            .prepare("SELECT document FROM equipment ORDER BY kind, label COLLATE NOCASE, id")?;
        let docs = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        docs.iter()
            .map(|d| EquipmentProfile::from_json(d).map_err(StorageError::from))
            .collect()
    }

    /// Löscht ein Profil. `true`, wenn es existierte.
    pub fn delete_equipment(&mut self, id: &str) -> StorageResult<bool> {
        let uuid = Uuid::parse_str(id).map_err(|_| invalid("id ist keine UUID"))?;
        if is_builtin(uuid) {
            return Err(StorageError::BuiltinProfile(id.to_owned()));
        }
        let id = uuid.hyphenated().to_string();
        let before = self.library_doc(Kind::Equipment, &id)?;
        let gone = self.conn.execute("DELETE FROM equipment WHERE id = ?1", [&id])? > 0;
        if let Some(doc) = before.filter(|_| gone) {
            self.trash_library_entry(Kind::Equipment, &id, &doc)?;
        }
        Ok(gone)
    }

    /// Übernimmt eine Austauschdatei (alles oder nichts). Profile mit IDs mitgelieferter Profile
    /// werden übersprungen; alle übernommenen erhalten die Herkunft `IMPORTED`.
    pub fn import_equipment(&mut self, json: &str) -> StorageResult<ImportReport> {
        let lib = EquipmentLibrary::from_json(json)?;
        let mut replaced: Vec<(String, Option<String>)> = Vec::new();
        for p in &lib.profiles {
            if !is_builtin(p.id()) {
                let id = p.id().hyphenated().to_string();
                let before = self.library_doc(Kind::Equipment, &id)?;
                replaced.push((id, before));
            }
        }
        let tx = self.conn.transaction()?;
        let mut report = ImportReport::default();
        for mut p in lib.profiles {
            if is_builtin(p.id()) {
                report.skipped_builtin.push(p.label().to_owned());
                continue;
            }
            p.source_mut().kind = SourceKind::Imported;
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM equipment WHERE id = ?1)",
                [p.id().hyphenated().to_string()],
                |r| r.get(0),
            )?;
            upsert_equipment(&tx, &p)?;
            if exists {
                report.replaced += 1;
            } else {
                report.added += 1;
            }
        }
        tx.commit()?;
        for (id, before) in replaced {
            self.keep_library_version(Kind::Equipment, &id, before)?;
        }
        Ok(report)
    }
}

/// Kurzinfo zu einer Checklisten-Vorlage oder einem Korrekturprofil (ID, Name, Dokument).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChecklistTemplateInfo {
    /// ID.
    pub id: String,
    /// Name.
    pub label: String,
    /// Dokument (Vertrag `ChecklistTemplate`, unverändert).
    pub document: String,
}

/// Prüft die Hülle einer Checklisten-Vorlage (die vollständige Prüfung macht Zod).
fn inspect_template(json: &str) -> StorageResult<(String, String)> {
    let bad = |r: &str| {
        StorageError::Core(pp_core::CoreError::InvalidContract {
            contract: "ChecklistTemplate",
            reason: r.to_owned(),
        })
    };
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| bad(&e.to_string()))?;
    if v.get("schemaVersion").and_then(serde_json::Value::as_u64) != Some(1) {
        return Err(bad("schemaVersion muss 1 sein"));
    }
    let id = v
        .get("id")
        .and_then(serde_json::Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| bad("id ist keine UUID"))?;
    let label = v
        .get("label")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| bad("label fehlt"))?;
    let items = v
        .get("items")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| bad("items fehlt"))?;
    if items.is_empty() {
        return Err(bad("items ist leer"));
    }
    Ok((id.hyphenated().to_string(), label.to_owned()))
}

/// Prüft die Hülle eines Korrekturprofils (CAM-003; die vollständige Prüfung macht Zod): Schemaversion, ID,
/// Name und die drei Korrekturwerte in ihren Grenzen.
fn inspect_correction(json: &str) -> StorageResult<(String, String)> {
    let bad = |r: &str| {
        StorageError::Core(pp_core::CoreError::InvalidContract {
            contract: "CorrectionProfile",
            reason: r.to_owned(),
        })
    };
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| bad(&e.to_string()))?;
    if v.get("schemaVersion").and_then(serde_json::Value::as_u64) != Some(1) {
        return Err(bad("schemaVersion muss 1 sein"));
    }
    let id = v
        .get("id")
        .and_then(serde_json::Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| bad("id ist keine UUID"))?;
    let label = v
        .get("label")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.chars().count() <= 200)
        .ok_or_else(|| bad("label: 1–200 Zeichen"))?;
    let num = |k: &str, max: f64| {
        v.get(k)
            .and_then(serde_json::Value::as_f64)
            .filter(|x| x.abs() <= max)
            .ok_or_else(|| bad(&format!("{k} fehlt oder ausserhalb ±{max}")))
    };
    num("clockOffsetS", 31_622_400.0)?;
    num("compassOffsetDeg", 180.0)?;
    if !v.get("magneticToTrue").is_some_and(serde_json::Value::is_boolean) {
        return Err(bad("magneticToTrue fehlt"));
    }
    Ok((id.hyphenated().to_string(), label.to_owned()))
}

impl ProjectStore {
    /// Speichert ein Korrekturprofil (neu oder Überschreiben derselben ID).
    pub fn save_correction_profile(&mut self, json: &str) -> StorageResult<ChecklistTemplateInfo> {
        let (id, label) = inspect_correction(json)?;
        let before = self.library_doc(Kind::Correction, &id)?;
        self.conn.execute(
            "INSERT INTO correction_profiles (id, label, document) VALUES (?1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET label = excluded.label, document = excluded.document",
            params![id, label, json],
        )?;
        self.keep_library_version(Kind::Correction, &id, before)?;
        Ok(ChecklistTemplateInfo {
            id,
            label,
            document: json.to_owned(),
        })
    }

    /// Alle Korrekturprofile nach Name.
    pub fn list_correction_profiles(&self) -> StorageResult<Vec<ChecklistTemplateInfo>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, label, document FROM correction_profiles ORDER BY label COLLATE NOCASE, id")?;
        let rows = stmt.query_map([], |r| {
            Ok(ChecklistTemplateInfo {
                id: r.get(0)?,
                label: r.get(1)?,
                document: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Löscht ein Korrekturprofil. `true`, wenn es es gab.
    pub fn delete_correction_profile(&mut self, id: &str) -> StorageResult<bool> {
        let id = normalize_id(id)?;
        let before = self.library_doc(Kind::Correction, &id)?;
        let gone = self
            .conn
            .execute("DELETE FROM correction_profiles WHERE id = ?1", [&id])?
            > 0;
        if let Some(doc) = before.filter(|_| gone) {
            self.trash_library_entry(Kind::Correction, &id, &doc)?;
        }
        Ok(gone)
    }

    /// Speichert eine Checklisten-Vorlage (neu oder Überschreiben derselben ID).
    pub fn save_checklist_template(&mut self, json: &str) -> StorageResult<ChecklistTemplateInfo> {
        let (id, label) = inspect_template(json)?;
        let before = self.library_doc(Kind::Checklist, &id)?;
        self.conn.execute(
            "INSERT INTO checklist_templates (id, label, document) VALUES (?1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET label = excluded.label, document = excluded.document",
            params![id, label, json],
        )?;
        self.keep_library_version(Kind::Checklist, &id, before)?;
        Ok(ChecklistTemplateInfo {
            id,
            label,
            document: json.to_owned(),
        })
    }

    /// Alle Checklisten-Vorlagen nach Name.
    pub fn list_checklist_templates(&self) -> StorageResult<Vec<ChecklistTemplateInfo>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, label, document FROM checklist_templates ORDER BY label COLLATE NOCASE, id")?;
        let rows = stmt.query_map([], |r| {
            Ok(ChecklistTemplateInfo {
                id: r.get(0)?,
                label: r.get(1)?,
                document: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Löscht eine Checklisten-Vorlage. `true`, wenn es sie gab.
    pub fn delete_checklist_template(&mut self, id: &str) -> StorageResult<bool> {
        let id = normalize_id(id)?;
        let before = self.library_doc(Kind::Checklist, &id)?;
        let gone = self
            .conn
            .execute("DELETE FROM checklist_templates WHERE id = ?1", [&id])?
            > 0;
        if let Some(doc) = before.filter(|_| gone) {
            self.trash_library_entry(Kind::Checklist, &id, &doc)?;
        }
        Ok(gone)
    }
}

fn upsert_equipment(conn: &Connection, p: &EquipmentProfile) -> StorageResult<()> {
    let doc = serde_json::to_string(p).map_err(|e| invalid(e.to_string()))?;
    conn.execute(
        "INSERT INTO equipment (id, kind, label, document) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(id) DO UPDATE SET kind = excluded.kind, label = excluded.label, document = excluded.document",
        params![p.id().hyphenated().to_string(), p.kind(), p.label(), doc],
    )?;
    Ok(())
}

fn normalize_id(id: &str) -> StorageResult<String> {
    Ok(Uuid::parse_str(id)
        .map_err(|_| invalid("id ist keine UUID"))?
        .hyphenated()
        .to_string())
}
