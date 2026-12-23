//! Messmodus (VIS-006, Restumfang «Genauigkeit am Gerät»): Auswertung von Messpunkten.
//!
//! Der Anwender tippt im Kamerabild auf ein bekanntes Ziel (Gipfel, Sonne, Mond …). Die App hält fest, in welcher
//! Himmelsrichtung der Kern das angetippte Pixel sieht, einmal nur nach den Sensoren («roh») und einmal mit der
//! Nachkalibrierung, und wo das Ziel wirklich steht. Hier werden daraus Abweichungen und Streuung gerechnet; die
//! Quellen der Fehler (Standort, Bildrand) werden getrennt ausgewiesen.

use crate::pose::invalid;
use crate::MobileError;
use serde::{Deserialize, Serialize};

/// Höchstzahl der Messpunkte einer Auswertung.
pub const MAX_SAMPLES: usize = 2000;
/// Bildradius (0 = Mitte, 1 = Ecke), bis zu dem ein Punkt zur Bildmitte zählt.
const CENTRE_RADIUS: f64 = 0.35;
/// Ab diesem Bildradius zählt ein Punkt zum Bildrand.
const EDGE_RADIUS: f64 = 0.6;
/// Mindestzahl je Gruppe für den Vergleich Mitte gegen Rand.
const MIN_GROUP: usize = 3;

/// Ein Messpunkt, wie ihn die App festhält.
#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sample {
    /// Name des Ziels.
    pub label: String,
    /// Wahre Richtung des Ziels (Azimut geografisch, Höhe) [°].
    pub expected_azimuth_deg: f64,
    /// Wahre Höhe des Ziels [°].
    pub expected_elevation_deg: f64,
    /// Richtung unter dem angetippten Pixel nur nach den Sensoren `[Azimut, Höhe]` [°].
    pub raw: [f64; 2],
    /// Dieselbe Richtung mit der Nachkalibrierung.
    pub corrected: [f64; 2],
    /// Angetipptes Pixel `[x, y]`, ±1 sind die Ränder.
    pub image: [f64; 2],
    /// Entfernung des Ziels [m]; fehlt bei Himmelskörpern (unendlich).
    #[serde(default)]
    pub distance_m: Option<f64>,
    /// Standortgenauigkeit [m].
    #[serde(default)]
    pub location_accuracy_m: Option<f64>,
    /// Kalibrierzustand des Kompasses (0 … 3).
    #[serde(default)]
    pub compass_status: Option<u8>,
    /// Hat die Messung eine Nachkalibrierung?
    #[serde(default)]
    pub has_correction: bool,
}

/// Anfrage «Auswertung».
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MeasureRequest {
    /// Messpunkte.
    pub samples: Vec<Sample>,
}

/// Kennzahlen einer Reihe von Abweichungen [°].
#[derive(Debug, Serialize, PartialEq, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    /// Mittlere seitliche Abweichung (Messung − Wirklichkeit), positiv = Anzeige zu weit rechts/östlich.
    pub mean_azimuth_deg: f64,
    /// Mittlere Höhenabweichung, positiv = Anzeige zu hoch.
    pub mean_elevation_deg: f64,
    /// Streuung der seitlichen Abweichung (Stichprobe), 0 bei einem Punkt.
    pub std_azimuth_deg: f64,
    /// Streuung der Höhenabweichung.
    pub std_elevation_deg: f64,
    /// Quadratisches Mittel des Winkelfehlers.
    pub rms_deg: f64,
    /// Grösster Winkelfehler.
    pub max_deg: f64,
}

/// Fehler eines einzelnen Punkts [°].
#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PointError {
    /// Name des Ziels.
    pub label: String,
    /// Seitlich (mit cos der Höhe), roh.
    pub raw_azimuth_deg: f64,
    /// Höhe, roh.
    pub raw_elevation_deg: f64,
    /// Seitlich mit Nachkalibrierung.
    pub corrected_azimuth_deg: f64,
    /// Höhe mit Nachkalibrierung.
    pub corrected_elevation_deg: f64,
    /// Bildradius, 0 = Mitte, 1 = Ecke.
    pub image_radius: f64,
}

/// Antwort «Auswertung».
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MeasureReport {
    /// Anzahl der Punkte.
    pub count: usize,
    /// Fehler nur nach den Sensoren.
    pub raw: Stats,
    /// Fehler mit Nachkalibrierung (nur Punkte, die eine hatten).
    pub corrected: Option<Stats>,
    /// Fehler der einzelnen Punkte.
    pub points: Vec<PointError>,
    /// Streuung (quadratisches Mittel um den Mittelwert, roh) in der Bildmitte; `None` bei zu wenigen Punkten.
    pub centre_spread_deg: Option<f64>,
    /// Dasselbe am Bildrand.
    pub edge_spread_deg: Option<f64>,
    /// Grösster Beitrag der Standortungenauigkeit zum Winkelfehler [°] (`atan(Genauigkeit / Entfernung)`).
    pub position_bound_deg: Option<f64>,
    /// Hinweise in Worten.
    pub notes: Vec<String>,
}

fn wrap180(deg: f64) -> f64 {
    let d = deg.rem_euclid(360.0);
    if d > 180.0 {
        d - 360.0
    } else {
        d
    }
}

/// Fehler `(seitlich, Höhe)` einer gemessenen gegen die wahre Richtung; seitlich mit `cos(Höhe)`, damit er ein Winkel am Himmel ist.
fn error(measured: [f64; 2], azimuth: f64, elevation: f64) -> (f64, f64) {
    (
        wrap180(measured[0] - azimuth) * elevation.to_radians().cos(),
        measured[1] - elevation,
    )
}

fn stats(errors: &[(f64, f64)]) -> Stats {
    let n = errors.len() as f64;
    let (ma, me) = (
        errors.iter().map(|e| e.0).sum::<f64>() / n,
        errors.iter().map(|e| e.1).sum::<f64>() / n,
    );
    let spread = |m: f64, f: &dyn Fn(&(f64, f64)) -> f64| {
        if errors.len() < 2 {
            0.0
        } else {
            (errors.iter().map(|e| (f(e) - m).powi(2)).sum::<f64>() / (n - 1.0)).sqrt()
        }
    };
    let total = |e: &(f64, f64)| e.0.hypot(e.1);
    Stats {
        mean_azimuth_deg: ma,
        mean_elevation_deg: me,
        std_azimuth_deg: spread(ma, &|e| e.0),
        std_elevation_deg: spread(me, &|e| e.1),
        rms_deg: (errors.iter().map(|e| total(e).powi(2)).sum::<f64>() / n).sqrt(),
        max_deg: errors.iter().map(total).fold(0.0, f64::max),
    }
}

/// Rechnet die Auswertung.
pub fn evaluate(request: &MeasureRequest) -> Result<MeasureReport, MobileError> {
    let samples = &request.samples;
    if samples.is_empty() || samples.len() > MAX_SAMPLES {
        return Err(invalid("Keine oder zu viele Messpunkte"));
    }
    let finite = samples.iter().all(|s| {
        [
            s.expected_azimuth_deg,
            s.expected_elevation_deg,
            s.raw[0],
            s.raw[1],
            s.corrected[0],
            s.corrected[1],
            s.image[0],
            s.image[1],
        ]
        .iter()
        .all(|v| v.is_finite())
    });
    if !finite {
        return Err(invalid("Messpunkt mit ungültigen Zahlen"));
    }
    let raw: Vec<(f64, f64)> = samples
        .iter()
        .map(|s| error(s.raw, s.expected_azimuth_deg, s.expected_elevation_deg))
        .collect();
    let corrected: Vec<(f64, f64)> = samples
        .iter()
        .filter(|s| s.has_correction)
        .map(|s| error(s.corrected, s.expected_azimuth_deg, s.expected_elevation_deg))
        .collect();
    let radius = |s: &Sample| s.image[0].hypot(s.image[1]) / std::f64::consts::SQRT_2;
    let points: Vec<PointError> = samples
        .iter()
        .zip(&raw)
        .map(|(s, r)| {
            let c = error(s.corrected, s.expected_azimuth_deg, s.expected_elevation_deg);
            PointError {
                label: s.label.clone(),
                raw_azimuth_deg: r.0,
                raw_elevation_deg: r.1,
                corrected_azimuth_deg: c.0,
                corrected_elevation_deg: c.1,
                image_radius: radius(s),
            }
        })
        .collect();
    let raw_stats = stats(&raw);
    // Streuung um den Mittelwert, getrennt nach Bildmitte und Rand: bleibt der Rand deutlich schlechter, sprechen
    // Verzeichnung oder falscher Bildwinkel; ein gemeinsamer Versatz (Kompass) hebt sich so heraus.
    let spread = |keep: &dyn Fn(f64) -> bool| -> Option<f64> {
        let group: Vec<(f64, f64)> = samples
            .iter()
            .zip(&raw)
            .filter(|(s, _)| keep(radius(s)))
            .map(|(_, r)| (r.0 - raw_stats.mean_azimuth_deg, r.1 - raw_stats.mean_elevation_deg))
            .collect();
        (group.len() >= MIN_GROUP)
            .then(|| (group.iter().map(|e| e.0.hypot(e.1).powi(2)).sum::<f64>() / group.len() as f64).sqrt())
    };
    let centre_spread_deg = spread(&|r| r < CENTRE_RADIUS);
    let edge_spread_deg = spread(&|r| r >= EDGE_RADIUS);
    let position_bound_deg = samples
        .iter()
        .filter_map(|s| match (s.location_accuracy_m, s.distance_m) {
            (Some(a), Some(d)) if a >= 0.0 && d > 0.0 => Some((a / d).atan().to_degrees()),
            _ => None,
        })
        .fold(None, |m: Option<f64>, v| Some(m.map_or(v, |m| m.max(v))));

    let mut notes = Vec::new();
    if samples.len() < 5 {
        notes.push("Weniger als 5 Messpunkte: Mittelwert und Streuung sind wenig belastbar.".to_string());
    }
    if raw_stats.mean_azimuth_deg.abs() > 2.0 * raw_stats.std_azimuth_deg.max(0.1) && samples.len() >= 3 {
        notes.push(format!(
            "Gleichbleibender seitlicher Versatz von {:+.1}° (Kompass, Missweisung oder Haltung); «Ausrichten» gleicht ihn aus.",
            raw_stats.mean_azimuth_deg
        ));
    }
    if let (Some(c), Some(e)) = (centre_spread_deg, edge_spread_deg) {
        if e > c * 1.5 && e - c > 0.3 {
            notes.push(format!(
                "Am Bildrand streuen die Punkte stärker ({e:.1}° gegen {c:.1}° in der Mitte): Verzeichnung oder Bildwinkel prüfen."
            ));
        }
    }
    if let Some(p) = position_bound_deg {
        if p > raw_stats.rms_deg * 0.5 && p > 0.05 {
            notes.push(format!(
                "Die Standortungenauigkeit erklärt bis zu {p:.2}° des Fehlers; ein weiter entferntes Ziel misst genauer."
            ));
        }
    }
    let poor = samples
        .iter()
        .filter(|s| s.compass_status.is_some_and(|c| c < 2))
        .count();
    if poor > 0 {
        notes.push(format!("{poor} Punkt(e) mit schlecht kalibriertem Kompass gemessen."));
    }
    Ok(MeasureReport {
        count: samples.len(),
        raw: raw_stats,
        corrected: (!corrected.is_empty()).then(|| stats(&corrected)),
        points,
        centre_spread_deg,
        edge_spread_deg,
        position_bound_deg,
        notes,
    })
}

/// Schnittstelle der App: JSON hinein, JSON heraus.
pub fn measure(request_json: &str) -> Result<String, MobileError> {
    let request: MeasureRequest =
        serde_json::from_str(request_json).map_err(|e| invalid(format!("Anfrage ungültig: {e}")))?;
    serde_json::to_string(&evaluate(&request)?).map_err(|e| MobileError {
        code: "E_MOBILE_CORE",
        message: e.to_string(),
    })
}
