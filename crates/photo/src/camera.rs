//! Kamera-Objektiv-Kombination und Bildwinkel (VIS-001, Konzept §8, Referenzfall GC-06).

use pp_core::provenance::CALCULATION_RESULT_SCHEMA_VERSION;
use pp_core::provenance::{units_map, CalculationResult, MethodInfo, Uncertainty, UncertaintyStatus};
use pp_core::units::Angle;
use pp_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Aktuelle Schemaversion des CameraRig-Vertrags.
pub const CAMERA_RIG_SCHEMA_VERSION: u32 = 1;

/// Crop-Faktor für `APS_C`. Der Vertrag legt den Wert nicht fest; 1,5 gilt für Sony und Nikon
/// (Konflikt K-9). Andere Faktoren (z. B. Canon 1,6) über `CUSTOM`.
pub const APS_C_CROP_FACTOR: f64 = 1.5;

/// Aktives Aufnahmefenster relativ zum Sensor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CropMode {
    /// Ganzer Sensor.
    FullSensor,
    /// APS-C-Ausschnitt mit Faktor [`APS_C_CROP_FACTOR`].
    ApsC,
    /// Eigener Crop-Faktor (`customCropFactor`).
    Custom,
}

/// Bildausrichtung.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Orientation {
    /// Querformat: lange Seite horizontal.
    Landscape,
    /// Hochformat: lange Seite vertikal.
    Portrait,
}

/// Vertrag `CameraRig` v1 (führend: `packages/contracts/src/camera-rig.ts`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CameraRigV1 {
    /// Schemaversion, muss 1 sein.
    pub schema_version: u32,
    /// Eindeutige ID.
    pub id: Uuid,
    /// Anzeigename.
    pub label: String,
    /// Sensorbreite [mm].
    pub sensor_width_mm: f64,
    /// Sensorhöhe [mm].
    pub sensor_height_mm: f64,
    /// Brennweite [mm].
    pub focal_length_mm: f64,
    /// Crop-Modus.
    pub crop_mode: CropMode,
    /// Nur bei `CUSTOM`: Crop-Faktor ≥ 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_crop_factor: Option<f64>,
    /// Hoch- oder Querformat.
    pub orientation: Orientation,
    /// Roll der Kamera [°] (siehe [`crate::projection::CameraPointing`]).
    pub roll_deg: f64,
    /// Verzeichnungsprofil (noch nicht ausgewertet).
    pub distortion_profile_id: Option<Uuid>,
}

/// Validierte Kamera-Objektiv-Kombination.
#[derive(Debug, Clone, PartialEq)]
pub struct CameraRig {
    /// ID.
    pub id: Uuid,
    /// Anzeigename.
    pub label: String,
    /// Sensorbreite [mm].
    pub sensor_width_mm: f64,
    /// Sensorhöhe [mm].
    pub sensor_height_mm: f64,
    /// Brennweite [mm].
    pub focal_length_mm: f64,
    /// Wirksamer Crop-Faktor (1 = ganzer Sensor).
    pub crop_factor: f64,
    /// Hoch- oder Querformat.
    pub orientation: Orientation,
    /// Roll [°].
    pub roll_deg: f64,
}

fn invalid(reason: impl Into<String>) -> CoreError {
    CoreError::InvalidContract {
        contract: "CameraRig",
        reason: reason.into(),
    }
}

fn check_range(value: f64, field: &'static str, min_exclusive: f64, max: f64) -> CoreResult<()> {
    if !value.is_finite() {
        return Err(CoreError::NonFiniteValue { field });
    }
    if value <= min_exclusive || value > max {
        return Err(CoreError::ValueOutOfRange {
            field,
            reason: "ausserhalb des Vertragsbereichs (siehe camera-rig.ts)",
        });
    }
    Ok(())
}

impl CameraRigV1 {
    /// Liest einen CameraRig aus JSON und validiert ihn.
    pub fn from_json(json: &str) -> CoreResult<CameraRig> {
        let dto: CameraRigV1 = serde_json::from_str(json).map_err(|e| invalid(e.to_string()))?;
        dto.validate()
    }

    /// Validiert den Vertrag (gleiche Regeln wie Zod) und erzeugt das Domain-Objekt.
    pub fn validate(self) -> CoreResult<CameraRig> {
        if self.schema_version != CAMERA_RIG_SCHEMA_VERSION {
            return Err(CoreError::UnsupportedSchemaVersion {
                contract: "CameraRig",
                found: self.schema_version,
                supported: CAMERA_RIG_SCHEMA_VERSION,
            });
        }
        if self.label.trim().is_empty() || self.label.chars().count() > 200 {
            return Err(invalid("label muss 1–200 Zeichen enthalten"));
        }
        check_range(self.sensor_width_mm, "sensorWidthMm", 0.0, 100.0)?;
        check_range(self.sensor_height_mm, "sensorHeightMm", 0.0, 100.0)?;
        check_range(self.focal_length_mm, "focalLengthMm", 0.0, 5000.0)?;
        if !self.roll_deg.is_finite() {
            return Err(CoreError::NonFiniteValue { field: "rollDeg" });
        }
        if !(-180.0..=180.0).contains(&self.roll_deg) {
            return Err(CoreError::ValueOutOfRange {
                field: "rollDeg",
                reason: "zulässig: −180° bis 180°",
            });
        }
        let crop_factor = match (self.crop_mode, self.custom_crop_factor) {
            (CropMode::FullSensor, None) => 1.0,
            (CropMode::ApsC, None) => APS_C_CROP_FACTOR,
            (CropMode::Custom, Some(f)) => {
                if !f.is_finite() || !(1.0..=10.0).contains(&f) {
                    return Err(CoreError::ValueOutOfRange {
                        field: "customCropFactor",
                        reason: "zulässig: 1 bis 10",
                    });
                }
                f
            }
            _ => {
                return Err(invalid(
                    "customCropFactor ist genau dann anzugeben, wenn cropMode = CUSTOM",
                ))
            }
        };
        Ok(CameraRig {
            id: self.id,
            label: self.label,
            sensor_width_mm: self.sensor_width_mm,
            sensor_height_mm: self.sensor_height_mm,
            focal_length_mm: self.focal_length_mm,
            crop_factor,
            orientation: self.orientation,
            roll_deg: self.roll_deg,
        })
    }
}

/// Aktives Aufnahmefenster in Bildkoordinaten (nach Crop und Ausrichtung).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveFrame {
    /// Breite des Fensters (horizontal im Bild) [mm].
    pub width_mm: f64,
    /// Höhe des Fensters (vertikal im Bild) [mm].
    pub height_mm: f64,
    /// Brennweite [mm].
    pub focal_length_mm: f64,
}

impl CameraRig {
    /// Aktives Aufnahmefenster: Sensor geteilt durch den Crop-Faktor; im Hochformat
    /// sind Breite und Höhe vertauscht.
    pub fn active_frame(&self) -> ActiveFrame {
        let w = self.sensor_width_mm / self.crop_factor;
        let h = self.sensor_height_mm / self.crop_factor;
        let (long, short) = if w >= h { (w, h) } else { (h, w) };
        let (width_mm, height_mm) = match self.orientation {
            Orientation::Landscape => (long, short),
            Orientation::Portrait => (short, long),
        };
        ActiveFrame {
            width_mm,
            height_mm,
            focal_length_mm: self.focal_length_mm,
        }
    }
}

/// Bildwinkel des aktiven Aufnahmefensters [°].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldOfView {
    /// Horizontaler Bildwinkel [°].
    pub horizontal_deg: f64,
    /// Vertikaler Bildwinkel [°].
    pub vertical_deg: f64,
    /// Diagonaler Bildwinkel [°].
    pub diagonal_deg: f64,
    /// Aktives Aufnahmefenster.
    pub frame: ActiveFrame,
}

/// Bildwinkel für eine Abmessung: 2·atan(d / (2·f)).
pub fn angle_of_view(dimension_mm: f64, focal_length_mm: f64) -> Angle {
    Angle::from_radians(2.0 * (dimension_mm / (2.0 * focal_length_mm)).atan())
}

/// Bildwinkel nach dem Lochkameramodell (Fokus auf Unendlich, ohne Verzeichnung).
pub fn field_of_view(rig: &CameraRig) -> CalculationResult<FieldOfView> {
    let frame = rig.active_frame();
    let f = frame.focal_length_mm;
    let value = FieldOfView {
        horizontal_deg: angle_of_view(frame.width_mm, f).degrees(),
        vertical_deg: angle_of_view(frame.height_mm, f).degrees(),
        diagonal_deg: angle_of_view(frame.width_mm.hypot(frame.height_mm), f).degrees(),
        frame,
    };
    CalculationResult {
        schema_version: CALCULATION_RESULT_SCHEMA_VERSION,
        value,
        units: units_map(&[
            ("horizontalDeg", "deg"),
            ("verticalDeg", "deg"),
            ("diagonalDeg", "deg"),
            ("frame.widthMm", "mm"),
            ("frame.heightMm", "mm"),
            ("frame.focalLengthMm", "mm"),
        ]),
        method: MethodInfo {
            id: "photo.fov.pinhole".into(),
            description: "Lochkameramodell: 2·atan(Sensormass / (2·Brennweite)), Fokus auf Unendlich".into(),
            implementation_version: crate::IMPLEMENTATION_VERSION.into(),
        },
        sources: Vec::new(),
        uncertainty: Uncertainty {
            status: UncertaintyStatus::Estimated,
            magnitude: Some(3.0),
            unit: Some("%".into()),
            note: "Rechnung exakt; reale Brennweite weicht von der Nennbrennweite typisch um wenige Prozent ab. \
                   Verzeichnung und Fokus-Breathing nicht modelliert."
                .into(),
        },
        warnings: Vec::new(),
        calculated_at: None,
    }
}
