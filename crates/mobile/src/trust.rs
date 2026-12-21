//! Vertrauensindikator (VIS-006, P6 Etappe 5): wie verlässlich die Ausrichtung gerade ist, mit Gründen.
//! Kompass und Lagesensor sind nur eine Startschätzung; «gut» gibt es deshalb erst nach der Nachkalibrierung.

use serde::{Deserialize, Serialize};

/// Ab dieser vom Sensor geschätzten Richtungsungenauigkeit [°] ist die Ausrichtung unbrauchbar.
pub const POOR_HEADING_DEG: f64 = 15.0;
/// Abweichung des gemessenen vom erwarteten Magnetfeld (Anteil), ab der eine Störung gemeldet wird.
pub const DISTURBED_FIELD: f64 = 0.25;
/// Nachkalibrierung gilt so lange als frisch [s].
pub const FRESH_CALIBRATION_S: f64 = 900.0;
/// Ortswechsel, nach dem die Nachkalibrierung nicht mehr als frisch gilt [m].
pub const CALIBRATION_DISTANCE_M: f64 = 200.0;
/// Ab dieser Standortungenauigkeit [m] wird gewarnt.
pub const COARSE_LOCATION_M: f64 = 100.0;

/// Zustand der Sensoren, wie ihn die App misst.
#[derive(Debug, Default, Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct Quality {
    /// Gibt es einen Lagesensor? Ohne ihn wird nur von Hand ausgerichtet.
    pub rotation_sensor: bool,
    /// Vom Sensor geschätzte Richtungsgenauigkeit [°].
    pub heading_accuracy_deg: Option<f64>,
    /// Kalibrierzustand des Magnetfeldsensors (Android: 0 unbrauchbar … 3 gut).
    pub compass_status: Option<u8>,
    /// Gemessene Feldstärke [µT].
    pub field_measured_ut: Option<f64>,
    /// Am Standort erwartete Feldstärke [µT].
    pub field_expected_ut: Option<f64>,
    /// Standortgenauigkeit [m]; fehlt, solange der Ersatzstandort gilt.
    pub location_accuracy_m: Option<f64>,
    /// Alter der Nachkalibrierung [s]; fehlt ohne Nachkalibrierung.
    pub calibration_age_s: Option<f64>,
    /// Entfernung vom Ort der Nachkalibrierung [m].
    pub calibration_distance_m: Option<f64>,
}

/// Stufe, aufsteigend schlechter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    /// Nachkalibriert, keine Auffälligkeit.
    Good,
    /// Brauchbar, mit einigen Grad Abweichung rechnen.
    Medium,
    /// Nicht verlassen.
    Poor,
}

/// Bewertung.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trust {
    /// Stufe (die schlechteste aller Gründe).
    pub level: Level,
    /// Gründe als Text, die schwerwiegendsten zuerst.
    pub reasons: Vec<String>,
}

/// Bewertet den Sensorzustand.
pub fn assess(q: &Quality, near_vertical: bool) -> Trust {
    let mut found: Vec<(Level, String)> = Vec::new();
    let mut add = |level: Level, text: &str| found.push((level, text.to_owned()));

    match q.location_accuracy_m {
        None => add(Level::Poor, "Kein Standort: es gilt der Ersatzstandort Bern"),
        Some(m) if m > COARSE_LOCATION_M => add(Level::Medium, "Standort ungenau"),
        Some(_) => {}
    }
    let calibrated = q.calibration_age_s.is_some();
    if !q.rotation_sensor {
        if calibrated {
            add(
                Level::Medium,
                "Kein Lagesensor: von Hand ausgerichtet, folgt Bewegungen nicht",
            );
        } else {
            add(Level::Poor, "Kein Lagesensor: bitte von Hand ausrichten");
        }
    } else {
        if near_vertical {
            add(Level::Poor, "Kamera fast senkrecht: Richtung unbestimmt");
        }
        let disturbed = matches!(
            (q.field_measured_ut, q.field_expected_ut),
            (Some(m), Some(e)) if e > 0.0 && ((m - e) / e).abs() > DISTURBED_FIELD
        );
        if disturbed {
            let level = if calibrated { Level::Medium } else { Level::Poor };
            add(level, "Magnetfeld gestört (Metall oder Elektrik in der Nähe)");
        }
        match q.calibration_age_s {
            Some(age) => {
                if age > FRESH_CALIBRATION_S {
                    add(Level::Medium, "Nachkalibrierung älter als 15 Minuten");
                }
                if q.calibration_distance_m.is_some_and(|d| d > CALIBRATION_DISTANCE_M) {
                    add(Level::Medium, "Standort seit der Nachkalibrierung gewechselt");
                }
            }
            None => {
                if q.compass_status.is_some_and(|s| s <= 1) {
                    add(Level::Poor, "Kompass nicht kalibriert: Telefon in Achten bewegen");
                }
                if q.heading_accuracy_deg.is_some_and(|d| d > POOR_HEADING_DEG) {
                    add(Level::Poor, "Sensor meldet grosse Unsicherheit");
                }
                add(Level::Medium, "Nur Kompass: noch nicht nachkalibriert");
            }
        }
    }
    found.sort_by_key(|(level, _)| std::cmp::Reverse(*level));
    Trust {
        level: found.first().map_or(Level::Good, |f| f.0),
        reasons: found.into_iter().map(|f| f.1).collect(),
    }
}
