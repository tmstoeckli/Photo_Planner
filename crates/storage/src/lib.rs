//! # pp-storage – Lokale Projektspeicherung (FR-001, ADR-0011)
//!
//! Projekte werden als unveränderter JSON-Text (Vertrag `Project`) in einer SQLite-Datei gespeichert.
//! Lesen liefert exakt den gespeicherten Text zurück. Die vollständige Vertragsprüfung macht Zod
//! (ADR-0005); hier wird nur die Hülle geprüft (Objekt, Schemaversion, UUID, Titel, `updatedAt`).

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use thiserror::Error;
use uuid::Uuid;

/// Unterstützte Schemaversion des Projektvertrags.
pub const PROJECT_SCHEMA_VERSION: u64 = 1;

/// Datenbank-Migrationen. Index + 1 = `PRAGMA user_version` nach der Migration.
/// Bestehende Einträge werden nie geändert, nur neue angehängt.
const MIGRATIONS: &[&str] = &["CREATE TABLE projects (
        id             TEXT PRIMARY KEY NOT NULL,
        schema_version INTEGER NOT NULL,
        title          TEXT NOT NULL,
        updated_at     TEXT NOT NULL,
        document       TEXT NOT NULL
    ) STRICT;
    CREATE INDEX projects_updated_at ON projects(updated_at);"];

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
    /// Fehler von SQLite.
    #[error("Datenbankfehler: {0}")]
    Database(#[from] rusqlite::Error),
}

impl StorageError {
    /// Stabiler Fehlercode (siehe `docs/fehlercodes.md`).
    pub fn code(&self) -> &'static str {
        match self {
            StorageError::Core(e) => e.code(),
            StorageError::NewerDatabase { .. } => "E_STORAGE_NEWER_DATABASE",
            StorageError::Database(_) => "E_STORAGE_DATABASE",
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
    Ok(ProjectSummary {
        id: id.hyphenated().to_string(),
        title: title.to_owned(),
        schema_version,
        updated_at: updated_at.to_owned(),
    })
}

/// Projektspeicher in einer SQLite-Datei.
pub struct ProjectStore {
    conn: Connection,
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
        Ok(ProjectStore { conn })
    }

    /// Version der geöffneten Datenbank.
    pub fn database_version(&self) -> StorageResult<u32> {
        Ok(self.conn.pragma_query_value(None, "user_version", |r| r.get(0))?)
    }

    /// Speichert ein Projekt (neu oder Überschreiben derselben ID). Der Text wird unverändert abgelegt.
    pub fn save_project(&mut self, json: &str) -> StorageResult<ProjectSummary> {
        let summary = inspect_project(json)?;
        let tx = self.conn.transaction()?;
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

    /// Alle Projekte, zuletzt geänderte zuerst.
    pub fn list_projects(&self) -> StorageResult<Vec<ProjectSummary>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, title, schema_version, updated_at FROM projects ORDER BY updated_at DESC, id")?;
        let rows = stmt.query_map([], |r| {
            Ok(ProjectSummary {
                id: r.get(0)?,
                title: r.get(1)?,
                schema_version: r.get::<_, i64>(2)? as u64,
                updated_at: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Löscht ein Projekt. `true`, wenn es existierte.
    pub fn delete_project(&mut self, id: &str) -> StorageResult<bool> {
        let id = normalize_id(id)?;
        Ok(self.conn.execute("DELETE FROM projects WHERE id = ?1", [id])? > 0)
    }
}

fn normalize_id(id: &str) -> StorageResult<String> {
    Ok(Uuid::parse_str(id)
        .map_err(|_| invalid("id ist keine UUID"))?
        .hyphenated()
        .to_string())
}
