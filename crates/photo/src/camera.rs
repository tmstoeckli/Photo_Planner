//! Kamera-Objektiv-Kombination und Bildwinkel (VIS-001, Konzept §8, Referenzfall GC-06).

use crate::distortion::FrameDistortion;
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

/// Bildformat (Seitenverhältnis des Aufnahmefensters, CAM-001). `NATIVE` = Sensorformat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AspectRatio {
    /// Seitenverhältnis des Sensors.
    #[default]
    #[serde(rename = "NATIVE")]
    Native,
    /// 3:2.
    #[serde(rename = "3:2")]
    R3x2,
    /// 4:3.
    #[serde(rename = "4:3")]
    R4x3,
    /// 16:9.
    #[serde(rename = "16:9")]
    R16x9,
    /// 1:1.
    #[serde(rename = "1:1")]
    R1x1,
}

impl AspectRatio {
    /// Verhältnis lange / kurze Seite; `None` = Sensorformat.
    pub fn ratio(self) -> Option<f64> {
        match self {
            AspectRatio::Native => None,
            AspectRatio::R3x2 => Some(1.5),
            AspectRatio::R4x3 => Some(4.0 / 3.0),
            AspectRatio::R16x9 => Some(16.0 / 9.0),
            AspectRatio::R1x1 => Some(1.0),
        }
    }
}

/// Fokus-Breathing (CAM-001): Änderung des Abbildungsmassstabs beim Fokussieren.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub enum FocusBreathing {
    /// Dünne Linse mit Auszug (Einstellfokus): wirksame Brennweite f·u/(u − f).
    ThinLens,
    /// Gemessen: Abbildungsmassstab bei Naheinstellgrenze relativ zu Unendlich (> 1 = engerer Bildwinkel),
    /// dazwischen linear in 1/Distanz.
    #[serde(rename_all = "camelCase")]
    Measured {
        /// Massstabsverhältnis bei der Naheinstellgrenze, 0,5 … 2.
        scale_at_min_focus: f64,
        /// Naheinstellgrenze [m].
        min_focus_distance_m: f64,
    },
}

impl FocusBreathing {
    /// Prüft die Werte.
    pub fn validate(self) -> CoreResult<Self> {
        if let FocusBreathing::Measured {
            scale_at_min_focus,
            min_focus_distance_m,
        } = self
        {
            if !scale_at_min_focus.is_finite() || !(0.5..=2.0).contains(&scale_at_min_focus) {
                return Err(CoreError::ValueOutOfRange {
                    field: "focusBreathing.scaleAtMinFocus",
                    reason: "zulässig: 0,5 bis 2",
                });
            }
            if !min_focus_distance_m.is_finite() || !(0.01..=100.0).contains(&min_focus_distance_m) {
                return Err(CoreError::ValueOutOfRange {
                    field: "focusBreathing.minFocusDistanceM",
                    reason: "zulässig: 0,01 m bis 100 m",
                });
            }
        }
        Ok(self)
    }

    /// Faktor auf die Brennweite bei Fokusdistanz `u_m` (Brennweite `f_mm`).
    pub fn scale(self, f_mm: f64, u_m: f64) -> f64 {
        match self {
            FocusBreathing::ThinLens => {
                let u = u_m * 1000.0;
                u / (u - f_mm)
            }
            FocusBreathing::Measured {
                scale_at_min_focus,
                min_focus_distance_m,
            } => 1.0 + (scale_at_min_focus - 1.0) * (min_focus_distance_m / u_m).min(1.0),
        }
    }
}

/// Verzeichnung der Kombination (VIS-002, seit P3 Etappe 9): Kopie der Werte aus dem Objektivprofil für die
/// eingestellte Brennweite. Modell siehe [`crate::distortion`]; normiert mit der halben Sensordiagonale.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RigDistortion {
    /// Koeffizient k1.
    pub k1: f64,
    /// Koeffizient k2.
    pub k2: f64,
    /// Koeffizient k3.
    pub k3: f64,
    /// Brennweite des Objektivs [mm], für die die Werte gelten.
    pub lens_focal_length_mm: f64,
    /// `true`, wenn zwischen zwei Einträgen des Profils linear interpoliert wurde.
    pub interpolated: bool,
    /// Im Sucher und in allen Rechnungen angewendet («Profil ein/aus»).
    pub enabled: bool,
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
    /// Verzeichnungsprofil (Altfeld, nicht ausgewertet; die Werte stehen seit P3 Etappe 9 in `distortion`).
    pub distortion_profile_id: Option<Uuid>,
    /// Kameraprofil, aus dem Sensor und Format stammen (CAM-001, seit P2 Etappe 2, optional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera_body_id: Option<Uuid>,
    /// Objektivprofil (optional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lens_id: Option<Uuid>,
    /// Telekonverter (optional); `focalLengthMm` enthält den Konverter bereits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub teleconverter_id: Option<Uuid>,
    /// Bildformat (optional, Standard Sensorformat).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aspect_ratio: Option<AspectRatio>,
    /// Fokusdistanz [m]; fehlt = Unendlich.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus_distance_m: Option<f64>,
    /// Fokus-Breathing des Objektivs (Kopie aus dem Profil); fehlt = unbekannt, Bildwinkel für Unendlich.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus_breathing: Option<FocusBreathing>,
    /// Zubehör (CAM-002, seit P3 Etappe 1): Filter, Filterhalter, Stativ/Kopf, Startracker, Adapter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accessory_ids: Option<Vec<Uuid>>,
    /// Gewähltes Aufnahmeprofil (CAM-002).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shooting_profile_id: Option<Uuid>,
    /// Verzeichnung (VIS-002, seit P3 Etappe 9, optional); fehlt = keine Angabe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distortion: Option<RigDistortion>,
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
    /// Bildformat.
    pub aspect_ratio: AspectRatio,
    /// Fokusdistanz [m] (`None` = Unendlich).
    pub focus_distance_m: Option<f64>,
    /// Fokus-Breathing (`None` = unbekannt).
    pub focus_breathing: Option<FocusBreathing>,
    /// Kameraprofil (optional).
    pub camera_body_id: Option<Uuid>,
    /// Objektivprofil (optional).
    pub lens_id: Option<Uuid>,
    /// Telekonverter (optional).
    pub teleconverter_id: Option<Uuid>,
    /// Zubehör (leer = keines).
    pub accessory_ids: Vec<Uuid>,
    /// Aufnahmeprofil (optional).
    pub shooting_profile_id: Option<Uuid>,
    /// Verzeichnung (`None` = keine Angabe).
    pub distortion: Option<RigDistortion>,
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
        if let Some(u) = self.focus_distance_m {
            if !u.is_finite() {
                return Err(CoreError::NonFiniteValue {
                    field: "focusDistanceM",
                });
            }
            if u * 1000.0 <= 1.05 * self.focal_length_mm || u > 1.0e6 {
                return Err(CoreError::ValueOutOfRange {
                    field: "focusDistanceM",
                    reason: "muss grösser als die Brennweite sein (höchstens 1000 km)",
                });
            }
        }
        if self.teleconverter_id.is_some() && self.lens_id.is_none() {
            return Err(invalid("teleconverterId nur zusammen mit lensId"));
        }
        let focus_breathing = self.focus_breathing.map(FocusBreathing::validate).transpose()?;
        let accessory_ids = self.accessory_ids.unwrap_or_default();
        if accessory_ids.len() > 20 {
            return Err(invalid("accessoryIds: höchstens 20"));
        }
        if accessory_ids.iter().collect::<std::collections::HashSet<_>>().len() != accessory_ids.len() {
            return Err(invalid("accessoryIds ohne Wiederholungen"));
        }
        if let Some(d) = self.distortion {
            crate::distortion::check_coefficients(d.k1, d.k2, d.k3, "distortion")?;
            check_range(d.lens_focal_length_mm, "distortion.lensFocalLengthMm", 0.0, 5000.0)?;
        }
        Ok(CameraRig {
            id: self.id,
            label: self.label,
            sensor_width_mm: self.sensor_width_mm,
            sensor_height_mm: self.sensor_height_mm,
            focal_length_mm: self.focal_length_mm,
            crop_factor,
            orientation: self.orientation,
            roll_deg: self.roll_deg,
            aspect_ratio: self.aspect_ratio.unwrap_or_default(),
            focus_distance_m: self.focus_distance_m,
            focus_breathing,
            camera_body_id: self.camera_body_id,
            lens_id: self.lens_id,
            teleconverter_id: self.teleconverter_id,
            accessory_ids,
            shooting_profile_id: self.shooting_profile_id,
            distortion: self.distortion,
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
    /// Radiale Verzeichnung (VIS-002), wenn angegeben und eingeschaltet; sonst Lochkamera.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distortion: Option<FrameDistortion>,
}

impl ActiveFrame {
    /// Bildpunkt nach dem Lochkameramodell → tatsächlicher Bildpunkt (mit Verzeichnung, falls angegeben).
    pub fn distort(&self, x_mm: f64, y_mm: f64) -> (f64, f64) {
        match &self.distortion {
            Some(d) => d.distort(x_mm, y_mm),
            None => (x_mm, y_mm),
        }
    }

    /// Umkehrung von [`ActiveFrame::distort`].
    pub fn undistort(&self, x_mm: f64, y_mm: f64) -> (f64, f64) {
        match &self.distortion {
            Some(d) => d.undistort(x_mm, y_mm),
            None => (x_mm, y_mm),
        }
    }

    /// Dasselbe Fenster ohne Verzeichnung (Lochkamera).
    pub fn pinhole(&self) -> ActiveFrame {
        ActiveFrame {
            distortion: None,
            ..*self
        }
    }
}

impl CameraRig {
    /// Wirksame Brennweite [mm] nach Fokus-Breathing (Unendlich oder Breathing unbekannt: Nennbrennweite).
    pub fn effective_focal_length_mm(&self) -> f64 {
        match (self.focus_distance_m, self.focus_breathing) {
            (Some(u), Some(b)) => self.focal_length_mm * b.scale(self.focal_length_mm, u),
            _ => self.focal_length_mm,
        }
    }

    /// Aktives Aufnahmefenster: Sensor geteilt durch den Crop-Faktor, auf das Bildformat beschnitten
    /// (lange Seite bleibt, wenn das Format breiter ist als der Sensor, sonst die kurze); im Hochformat
    /// sind Breite und Höhe vertauscht. Brennweite = wirksame Brennweite.
    pub fn active_frame(&self) -> ActiveFrame {
        let w = self.sensor_width_mm / self.crop_factor;
        let h = self.sensor_height_mm / self.crop_factor;
        let (mut long, mut short) = if w >= h { (w, h) } else { (h, w) };
        if let Some(a) = self.aspect_ratio.ratio() {
            if a > long / short {
                short = long / a;
            } else {
                long = short * a;
            }
        }
        let (width_mm, height_mm) = match self.orientation {
            Orientation::Landscape => (long, short),
            Orientation::Portrait => (short, long),
        };
        ActiveFrame {
            width_mm,
            height_mm,
            focal_length_mm: self.effective_focal_length_mm(),
            distortion: self.distortion.filter(|d| d.enabled).map(|d| FrameDistortion {
                k1: d.k1,
                k2: d.k2,
                k3: d.k3,
                norm_radius_mm: self.sensor_width_mm.hypot(self.sensor_height_mm) / 2.0,
            }),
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

/// Bildwinkel nach dem Lochkameramodell (Fokus-Breathing, falls angegeben); mit eingeschalteter Verzeichnung
/// der tatsächliche Bildwinkel: Bildrand bzw. -ecke werden zuerst auf das Lochkameramodell zurückgerechnet.
pub fn field_of_view(rig: &CameraRig) -> CalculationResult<FieldOfView> {
    let frame = rig.active_frame();
    let f = frame.focal_length_mm;
    let (hw, hh) = (frame.width_mm / 2.0, frame.height_mm / 2.0);
    let (ux, _) = frame.undistort(hw, 0.0);
    let (_, uy) = frame.undistort(0.0, hh);
    let (cx, cy) = frame.undistort(hw, hh);
    let value = FieldOfView {
        horizontal_deg: angle_of_view(2.0 * ux, f).degrees(),
        vertical_deg: angle_of_view(2.0 * uy, f).degrees(),
        diagonal_deg: angle_of_view(2.0 * cx.hypot(cy), f).degrees(),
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
            description: "Lochkameramodell: 2·atan(Sensormass / (2·wirksame Brennweite)); Bildformat-Beschnitt, Fokus-Breathing falls bekannt; radiale Verzeichnung (Brown-Conrady), falls angegeben und eingeschaltet".into(),
            implementation_version: crate::IMPLEMENTATION_VERSION.into(),
        },
        sources: Vec::new(),
        uncertainty: Uncertainty {
            status: UncertaintyStatus::Estimated,
            magnitude: Some(3.0),
            unit: Some("%".into()),
            note: "Rechnung exakt; reale Brennweite weicht von der Nennbrennweite typisch um wenige Prozent ab. \
                   Verzeichnung nur, wenn eigene Werte im Objektivprofil stehen und eingeschaltet sind; Fokus-Breathing nur, \
                   wenn im Objektivprofil angegeben."
                .into(),
        },
        warnings: {
            let mut w = Vec::new();
            if let (Some(_), None) = (rig.focus_distance_m, rig.focus_breathing) {
                w.push(pp_core::provenance::Warning::new(
                    pp_core::provenance::WarningCode::ApproximateModel,
                    "Fokus-Breathing des Objektivs unbekannt: Bildwinkel für Fokus auf Unendlich gerechnet.",
                ));
            }
            if rig.distortion.is_some_and(|d| d.enabled && d.interpolated) {
                w.push(pp_core::provenance::Warning::new(
                    pp_core::provenance::WarningCode::ApproximateModel,
                    "Verzeichnung zwischen zwei Brennweiten des Objektivprofils linear interpoliert.",
                ));
            }
            w
        },
        calculated_at: None,
    }
}
