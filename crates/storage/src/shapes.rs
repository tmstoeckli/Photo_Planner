//! Gezeichnete Linien und Flächen (GEO-002). Wie die gemerkten Orte in den Sicherungen und im Ordner-Sync.

use crate::sync::library::Kind;
use crate::{normalize_id, ProjectStore, StorageError, StorageResult};
use pp_geo::shapes::{ShapePoint, MAX_SHAPE_POINTS};
use rusqlite::params;
use serde::{Deserialize, Serialize};

/// Linie oder Fläche.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShapeKind {
    /// Offener Linienzug.
    Line,
    /// Geschlossene Fläche.
    Area,
}

/// Gespeicherte Form.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shape {
    /// UUID, von der Oberfläche vergeben.
    pub id: String,
    /// Name.
    pub name: String,
    /// Art.
    pub kind: ShapeKind,
    /// Stützpunkte.
    pub points: Vec<ShapePoint>,
    /// Projekt, dem die Form gehört; ohne Angabe gilt sie für alle Projekte. Wird nur geschrieben, wenn gesetzt, damit
    /// Formen für alle Projekte im Sync unverändert bleiben.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
}

fn invalid(reason: &str) -> StorageError {
    StorageError::Place(reason.to_owned())
}

impl ProjectStore {
    /// Alle Formen, nach Name sortiert. Unlesbare Einträge werden als Fehler gemeldet.
    pub fn shapes(&self) -> StorageResult<Vec<Shape>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, kind, points, project_id FROM shapes ORDER BY name COLLATE NOCASE, id")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
            ))
        })?;
        rows.map(|row| {
            let (id, name, kind, points, project_id) = row?;
            Ok(Shape {
                id,
                name,
                kind: if kind == "area" {
                    ShapeKind::Area
                } else {
                    ShapeKind::Line
                },
                points: serde_json::from_str(&points).map_err(|_| invalid("Form ist beschädigt"))?,
                project_id,
            })
        })
        .collect()
    }

    /// Speichert eine Form neu oder ersetzt die mit gleicher ID.
    pub fn save_shape(&mut self, shape: &Shape, now: &str) -> StorageResult<Shape> {
        let id = normalize_id(&shape.id)?;
        let name = shape.name.trim();
        if name.is_empty() || name.chars().count() > crate::places::MAX_PLACE_NAME {
            return Err(invalid("Name muss 1 bis 120 Zeichen lang sein"));
        }
        let (kind, minimum) = match shape.kind {
            ShapeKind::Line => ("line", 2),
            ShapeKind::Area => ("area", 3),
        };
        if shape.points.len() < minimum || shape.points.len() > MAX_SHAPE_POINTS {
            return Err(invalid("Eine Linie braucht 2, eine Fläche 3 bis 500 Punkte"));
        }
        // Prüft auch den Wertebereich jedes Punkts.
        pp_geo::shapes::measure(&shape.points, shape.kind == ShapeKind::Area)?;
        let points = serde_json::to_string(&shape.points).map_err(|_| invalid("Punkte nicht speicherbar"))?;
        // Ein leeres Feld heisst «alle Projekte»; sonst muss es eine gültige ID sein.
        let project_id = match shape.project_id.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(p) => Some(normalize_id(p)?),
        };
        let before = self.library_doc(Kind::Shape, &id)?;
        self.conn.execute(
            "INSERT INTO shapes (id, name, kind, points, updated_at, project_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, kind = excluded.kind, points = excluded.points,
                 updated_at = excluded.updated_at, project_id = excluded.project_id",
            params![id, name, kind, points, now, project_id],
        )?;
        self.keep_library_version(Kind::Shape, &id, before)?;
        Ok(Shape {
            id,
            name: name.to_owned(),
            project_id,
            ..shape.clone()
        })
    }

    /// Entfernt eine Form.
    pub fn delete_shape(&mut self, id: &str) -> StorageResult<()> {
        let id = normalize_id(id)?;
        let before = self.library_doc(Kind::Shape, &id)?;
        let gone = self.conn.execute("DELETE FROM shapes WHERE id = ?1", [&id])? > 0;
        if let Some(doc) = before.filter(|_| gone) {
            self.trash_library_entry(Kind::Shape, &id, &doc)?;
        }
        Ok(())
    }
}
