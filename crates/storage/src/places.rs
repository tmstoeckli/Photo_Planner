//! Gemerkte Orte und Verlauf der Ortssuche (GEO-002). Bleibt nur in der lokalen Datenbank: in den Sicherungen
//! enthalten; die gemerkten Orte (nicht der Verlauf) gleicht auch der Ordner-Sync ab.

use crate::sync::library::Kind;
use crate::{normalize_id, ProjectStore, StorageError, StorageResult};
use rusqlite::{params, Row};
use serde::{Deserialize, Serialize};

/// Längster Name eines Ortes (Zeichen).
pub const MAX_PLACE_NAME: usize = 120;
/// Längste Notiz (Zeichen).
pub const MAX_PLACE_NOTE: usize = 2000;
/// So viele zuletzt verwendete Orte bleiben erhalten.
pub const RECENT_PLACES_KEPT: usize = 20;

/// Ort mit Lage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacePoint {
    /// Name.
    pub name: String,
    /// Breite [°], WGS84.
    pub latitude_deg: f64,
    /// Länge [°], WGS84.
    pub longitude_deg: f64,
    /// Höhe laut Quelle [m], nur zur Anzeige.
    #[serde(default)]
    pub elevation_m: Option<f64>,
}

/// Gemerkter Ort (Favorit) mit Notiz.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPlace {
    /// UUID.
    pub id: String,
    /// Lage und Name.
    #[serde(flatten)]
    pub point: PlacePoint,
    /// Freie Notiz.
    #[serde(default)]
    pub note: String,
}

fn invalid(reason: &str) -> StorageError {
    StorageError::Place(reason.to_owned())
}

fn checked(point: &PlacePoint) -> StorageResult<PlacePoint> {
    let name = point.name.trim();
    if name.is_empty() || name.chars().count() > MAX_PLACE_NAME {
        return Err(invalid("Name muss 1 bis 120 Zeichen lang sein"));
    }
    if !(-90.0..=90.0).contains(&point.latitude_deg) || !(-180.0..=180.0).contains(&point.longitude_deg) {
        return Err(invalid("Koordinate ausserhalb des gültigen Bereichs"));
    }
    if point.elevation_m.is_some_and(|e| !e.is_finite()) {
        return Err(invalid("Höhe ist keine Zahl"));
    }
    Ok(PlacePoint {
        name: name.to_owned(),
        ..point.clone()
    })
}

fn point_from(row: &Row<'_>) -> rusqlite::Result<PlacePoint> {
    Ok(PlacePoint {
        name: row.get("name")?,
        latitude_deg: row.get("latitude")?,
        longitude_deg: row.get("longitude")?,
        elevation_m: row.get("elevation_m")?,
    })
}

impl ProjectStore {
    /// Gemerkte Orte, nach Name sortiert.
    pub fn saved_places(&self) -> StorageResult<Vec<SavedPlace>> {
        let mut stmt = self
            .conn
            .prepare("SELECT * FROM places ORDER BY name COLLATE NOCASE, id")?;
        let rows = stmt.query_map([], |r| {
            Ok(SavedPlace {
                id: r.get("id")?,
                point: point_from(r)?,
                note: r.get("note")?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Merkt einen Ort oder ändert ihn (gleiche ID). Die ID vergibt wie bei Projekten die Oberfläche (UUID).
    pub fn save_place(&mut self, place: &SavedPlace, now: &str) -> StorageResult<SavedPlace> {
        let point = checked(&place.point)?;
        let note = place.note.trim().to_owned();
        if note.chars().count() > MAX_PLACE_NOTE {
            return Err(invalid("Notiz ist länger als 2000 Zeichen"));
        }
        let id = normalize_id(&place.id)?;
        let before = self.library_doc(Kind::Place, &id)?;
        self.conn.execute(
            "INSERT INTO places (id, name, latitude, longitude, elevation_m, note, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, latitude = excluded.latitude,
                 longitude = excluded.longitude, elevation_m = excluded.elevation_m, note = excluded.note,
                 updated_at = excluded.updated_at",
            params![
                id,
                point.name,
                point.latitude_deg,
                point.longitude_deg,
                point.elevation_m,
                note,
                now
            ],
        )?;
        self.keep_library_version(Kind::Place, &id, before)?;
        Ok(SavedPlace { id, point, note })
    }

    /// Entfernt einen gemerkten Ort.
    pub fn delete_place(&mut self, id: &str) -> StorageResult<()> {
        let id = normalize_id(id)?;
        let before = self.library_doc(Kind::Place, &id)?;
        let gone = self.conn.execute("DELETE FROM places WHERE id = ?1", [&id])? > 0;
        if let Some(doc) = before.filter(|_| gone) {
            self.trash_library_entry(Kind::Place, &id, &doc)?;
        }
        Ok(())
    }

    /// Zuletzt verwendete Orte, neuester zuerst.
    pub fn recent_places(&self) -> StorageResult<Vec<PlacePoint>> {
        let mut stmt = self.conn.prepare("SELECT * FROM recent_places ORDER BY seq DESC")?;
        let rows = stmt.query_map([], point_from)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Nimmt einen verwendeten Ort in den Verlauf auf. Gleicher Name am gleichen Punkt rückt nach vorn.
    pub fn remember_place(&mut self, point: &PlacePoint) -> StorageResult<()> {
        let point = checked(point)?;
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM recent_places WHERE name = ?1 AND latitude = ?2 AND longitude = ?3",
            params![point.name, point.latitude_deg, point.longitude_deg],
        )?;
        tx.execute(
            "INSERT INTO recent_places (name, latitude, longitude, elevation_m) VALUES (?1, ?2, ?3, ?4)",
            params![point.name, point.latitude_deg, point.longitude_deg, point.elevation_m],
        )?;
        tx.execute(
            "DELETE FROM recent_places WHERE seq NOT IN (SELECT seq FROM recent_places ORDER BY seq DESC LIMIT ?1)",
            [RECENT_PLACES_KEPT as i64],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Löscht den Verlauf.
    pub fn clear_recent_places(&mut self) -> StorageResult<()> {
        self.conn.execute("DELETE FROM recent_places", [])?;
        Ok(())
    }
}
