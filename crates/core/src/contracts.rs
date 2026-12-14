//! Versionierte Datenverträge, die die Engine konsumiert (Masterprompt §11).
//!
//! Die *führende* Vertragsdefinition liegt in `packages/contracts` (Zod → JSON Schema).
//! Dieser Modul spiegelt die Verträge, die der Rust-Kern direkt verarbeitet. Gegen
//! Abweichungen (Drift) schützen gemeinsame Fixtures in `tests/contracts/`, die von
//! beiden Seiten geprüft werden.

use crate::coords::{GeodeticPosition, Height, VerticalReference};
use crate::error::{ensure_finite, CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Aktuelle Schemaversion des Observer-Vertrags.
pub const OBSERVER_SCHEMA_VERSION: u32 = 1;

/// Beobachter-/Kamerastandort (Vertrag `Observer` v1).
///
/// Winkel stehen an dieser Schnittstelle in Grad (Feldname mit Suffix `Deg`),
/// Längen in Meter (Suffix `M`); intern wird in Radiant gerechnet (ADR-0005).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ObserverV1 {
    /// Schemaversion, muss 1 sein.
    pub schema_version: u32,
    /// Eindeutige ID.
    pub id: Uuid,
    /// Anzeigename.
    pub label: String,
    /// Breite WGS84 [°].
    pub latitude_deg: f64,
    /// Länge WGS84 [°].
    pub longitude_deg: f64,
    /// Geländehöhe am Standort [m].
    pub ground_height_m: f64,
    /// Bezug der Geländehöhe.
    pub vertical_reference: VerticalReference,
    /// Kamerahöhe über Grund [m].
    pub camera_height_above_ground_m: f64,
}

/// Validierter Beobachter im Domain-Modell.
#[derive(Debug, Clone, PartialEq)]
pub struct Observer {
    /// ID.
    pub id: Uuid,
    /// Anzeigename.
    pub label: String,
    /// Position des Geländepunkts.
    pub ground: GeodeticPosition,
    /// Kamerahöhe über Grund [m].
    pub camera_height_above_ground_m: f64,
}

impl ObserverV1 {
    /// Liest einen Observer aus JSON und validiert ihn.
    pub fn from_json(json: &str) -> CoreResult<Observer> {
        let dto: ObserverV1 = serde_json::from_str(json).map_err(|e| CoreError::InvalidContract {
            contract: "Observer",
            reason: e.to_string(),
        })?;
        dto.validate()
    }

    /// Validiert den Vertrag und erzeugt das Domain-Objekt.
    pub fn validate(self) -> CoreResult<Observer> {
        if self.schema_version != OBSERVER_SCHEMA_VERSION {
            return Err(CoreError::UnsupportedSchemaVersion {
                contract: "Observer",
                found: self.schema_version,
                supported: OBSERVER_SCHEMA_VERSION,
            });
        }
        if self.label.trim().is_empty() || self.label.chars().count() > 200 {
            return Err(CoreError::InvalidContract {
                contract: "Observer",
                reason: "label muss 1–200 Zeichen enthalten".into(),
            });
        }
        ensure_finite(self.camera_height_above_ground_m, "cameraHeightAboveGroundM")?;
        if !(0.0..=500.0).contains(&self.camera_height_above_ground_m) {
            return Err(CoreError::ValueOutOfRange {
                field: "cameraHeightAboveGroundM",
                reason: "zulässig: 0 m bis 500 m",
            });
        }
        let height = Height::new(self.ground_height_m, self.vertical_reference)?;
        let ground = GeodeticPosition::from_degrees(self.latitude_deg, self.longitude_deg, height)?;
        Ok(Observer {
            id: self.id,
            label: self.label,
            ground,
            camera_height_above_ground_m: self.camera_height_above_ground_m,
        })
    }
}
