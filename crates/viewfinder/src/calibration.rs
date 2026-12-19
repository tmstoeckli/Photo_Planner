//! Foto-Kalibrierung mit geografischen Landmarken (VIS-005, P5 Etappe 1, ADR-0037): verbindet die Ausgleichung in
//! [`pp_photo::calibration`] mit der Geodäsie. Aus Standort, Landmarkenposition und Refraktionskoeffizient ergibt
//! sich die Richtung jeder Landmarke (wie im Sucher, [`crate::direction_to`]); die Ausgleichung bestimmt damit die
//! Blickrichtung des Fotos.

use crate::direction_to;
use pp_core::coords::GeodeticPosition;
use pp_photo::calibration::{calibrate, CalibrationError, CalibrationFit, LandmarkObservation};
use pp_photo::ActiveFrame;
use serde::{Deserialize, Serialize};

/// Kleinste Entfernung einer Landmarke [m]; näher liegende Punkte machen die Richtung unsicher.
pub const MIN_LANDMARK_RANGE_M: f64 = 100.0;

/// Landmarke mit Lage im Foto und Position auf der Erde.
#[derive(Debug, Clone, PartialEq)]
pub struct GeoLandmark {
    /// Name.
    pub label: String,
    /// Horizontale Lage im Foto [px] ab dem linken Rand.
    pub u_px: f64,
    /// Vertikale Lage im Foto [px] ab dem oberen Rand.
    pub v_px: f64,
    /// Position mit absoluter Höhe im Höhenbezug des Standorts.
    pub position: GeodeticPosition,
}

/// Richtung einer Landmarke vom Standort.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LandmarkGeometry {
    /// Name.
    pub label: String,
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Scheinbarer Höhenwinkel mit Refraktion [°].
    pub elevation_deg: f64,
    /// Schrägdistanz [m].
    pub range_m: f64,
}

/// Ergebnis der Kalibrierung mit den benutzten Richtungen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotoCalibration {
    /// Ausgleichung: Ausrichtung, Brennweite und Abweichungen.
    pub fit: CalibrationFit,
    /// Verwendetes Aufnahmefenster (mit der Brennweite der Eingabe).
    pub frame: ActiveFrame,
    /// Richtung und Entfernung jeder Landmarke.
    pub landmarks: Vec<LandmarkGeometry>,
    /// Verwendeter Refraktionskoeffizient des Geländes.
    pub refraction_k: f64,
}

/// Kalibriert ein Foto aus Landmarken. `k` ist der terrestrische Refraktionskoeffizient (wie im Sucher).
pub fn calibrate_photo(
    camera: &GeodeticPosition,
    frame: &ActiveFrame,
    width_px: u32,
    height_px: u32,
    landmarks: &[GeoLandmark],
    k: f64,
    fit_focal_length: bool,
) -> Result<PhotoCalibration, CalibrationError> {
    let mut geometry = Vec::with_capacity(landmarks.len());
    let mut observations = Vec::with_capacity(landmarks.len());
    for lm in landmarks {
        let (azimuth_deg, elevation_deg, range_m) = direction_to(camera, &lm.position, k);
        if !range_m.is_finite() || range_m < MIN_LANDMARK_RANGE_M {
            return Err(CalibrationError::Invalid(format!(
                "Landmarke «{}» ist weniger als {MIN_LANDMARK_RANGE_M:.0} m vom Standort entfernt",
                lm.label
            )));
        }
        geometry.push(LandmarkGeometry {
            label: lm.label.clone(),
            azimuth_deg,
            elevation_deg,
            range_m,
        });
        observations.push(LandmarkObservation {
            label: lm.label.clone(),
            u_px: lm.u_px,
            v_px: lm.v_px,
            azimuth_deg,
            elevation_deg,
        });
    }
    let fit = calibrate(frame, width_px, height_px, &observations, fit_focal_length)?;
    Ok(PhotoCalibration {
        fit,
        frame: *frame,
        landmarks: geometry,
        refraction_k: k,
    })
}
