//! Projekt vom Desktop auf dem Telefon (VIS-006, ADR-0055): das Dateiformat und was die App daraus anzeigt.
//!
//! Die Datei enthält Standorte (mit Kamerahöhe und dem Umriss von Gebäuden und Bäumen, am Desktop gerechnet) und
//! Ziele. Die App rechnet daraus Richtung und Höhenwinkel der Ziele vom jetzigen Standort aus; der Umriss gilt nur
//! nahe beim Standort, für den er gerechnet wurde.

use crate::MobileError;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_geo::geodesic::measure;
use pp_geo::obstacles::Coverage;
use serde::{Deserialize, Serialize};

/// Kennung des Dateiformats.
pub const FORMAT: &str = "photoplanner-mobile";
/// Version des Dateiformats.
pub const VERSION: u32 = 1;
/// Grösste angenommene Datei [Byte].
pub const MAX_FILE_BYTES: usize = 4_000_000;
/// Höchstzahl Standorte bzw. Ziele.
pub const MAX_ITEMS: usize = 100;
/// Schritt des Umrisses in der Datei [°].
pub const STEP_DEG: f64 = 0.5;
/// Höhenwinkel «hier steht nichts» [°].
pub const NOTHING_DEG: f64 = -90.0;
/// Bis zu diesem Abstand vom Standort gilt dessen Umriss immer [m].
pub const NEAR_M: f64 = 30.0;
/// Weiter als so weit gilt er nie, auch bei ungenauem Standort [m].
pub const NEAR_LIMIT_M: f64 = 60.0;
/// Refraktionsbeiwert über dem Gelände.
const K: f64 = 0.13;

/// Ein Standort der Datei.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectObserver {
    /// Name.
    pub name: String,
    /// Breite [°].
    pub latitude_deg: f64,
    /// Länge [°].
    pub longitude_deg: f64,
    /// Kamerahöhe über Meer [m, EGM2008].
    pub camera_height_m: f64,
    /// Oberkante von Gebäuden und Bäumen `[Azimut, Höhenwinkel]`, alle [`STEP_DEG`], 0° bis 360°.
    pub obstacles: Vec<[f64; 2]>,
    /// Abdeckung der Gebäudedaten.
    pub buildings: Coverage,
    /// Abdeckung der Bewuchsdaten.
    pub vegetation: Coverage,
}

/// Ein Ziel der Datei.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectTarget {
    /// Name.
    pub name: String,
    /// Breite [°].
    pub latitude_deg: f64,
    /// Länge [°].
    pub longitude_deg: f64,
    /// Höhe über Meer [m, EGM2008].
    pub height_m: f64,
}

/// Die Datei.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MobileProject {
    /// [`FORMAT`].
    pub format: String,
    /// [`VERSION`].
    pub version: u32,
    /// Titel des Projekts.
    pub title: String,
    /// Standorte.
    pub observers: Vec<ProjectObserver>,
    /// Ziele.
    pub targets: Vec<ProjectTarget>,
}

/// Verdichtet einen feinen Umriss `(Azimut, Höhenwinkel)` auf [`STEP_DEG`]: je Schritt der höchste Wert, damit
/// nichts Schmales verloren geht. Der erste Punkt steht bei 360° nochmals.
pub fn coarse_skyline(points: impl IntoIterator<Item = (f64, f64)>) -> Vec<[f64; 2]> {
    let n = (360.0 / STEP_DEG).round() as usize;
    let mut top = vec![NOTHING_DEG; n];
    for (azimuth, elevation) in points {
        let i = (azimuth.rem_euclid(360.0) / STEP_DEG).round() as usize % n;
        // Werte unter −89° bedeuten «kein Hindernis».
        if elevation > -89.0 {
            top[i] = top[i].max((elevation * 100.0).round() / 100.0);
        }
    }
    (0..=n).map(|i| [i as f64 * STEP_DEG, top[i % n]]).collect()
}

/// Anfrage: Datei und jetziger Standort.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectRequest {
    /// Inhalt der Datei.
    pub file: String,
    /// Jetzige Breite [°]; ohne Standort wird die Datei nur geprüft.
    #[serde(default)]
    pub latitude_deg: Option<f64>,
    /// Jetzige Länge [°].
    #[serde(default)]
    pub longitude_deg: Option<f64>,
    /// Genauigkeit des Standorts [m].
    #[serde(default)]
    pub accuracy_m: Option<f64>,
    /// Kamerahöhe über Meer [m], falls bekannt (Gelände + Augenhöhe, sonst GPS).
    #[serde(default)]
    pub height_m: Option<f64>,
}

/// Der nächstgelegene Standort des Projekts.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NearestObserver {
    /// Name.
    pub name: String,
    /// Abstand [m].
    pub distance_m: f64,
    /// `true`: nahe genug, sein Umriss und seine Kamerahöhe gelten.
    pub applies: bool,
    /// Lesbarer Zustand der Verdeckung durch Gebäude und Bäume.
    pub note: String,
}

/// Lage eines Ziels vom jetzigen Standort aus.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetDirection {
    /// Name.
    pub name: String,
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Höhenwinkel mit Refraktion [°].
    pub elevation_deg: f64,
    /// Entfernung [m].
    pub distance_m: f64,
}

/// Antwort.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectResponse {
    /// Titel.
    pub title: String,
    /// Anzahl Standorte.
    pub observer_count: usize,
    /// Anzahl Ziele.
    pub target_count: usize,
    /// Nächster Standort (nur mit jetzigem Standort).
    pub observer: Option<NearestObserver>,
    /// Ziele (nur mit jetzigem Standort).
    pub targets: Vec<TargetDirection>,
    /// Umriss für [`crate::pose`]; leer, wenn kein Standort nahe genug ist.
    pub obstacles: Vec<[f64; 2]>,
}

fn invalid(message: impl Into<String>) -> MobileError {
    MobileError {
        code: "E_MOBILE_PROJECT",
        message: message.into(),
    }
}

fn position(latitude: f64, longitude: f64, height: f64) -> Result<GeodeticPosition, MobileError> {
    Height::new(height, VerticalReference::Egm2008)
        .and_then(|h| GeodeticPosition::from_degrees(latitude, longitude, h))
        .map_err(|e| invalid(format!("Position ungültig: {e}")))
}

/// Liest und prüft eine Datei.
pub fn parse(file: &str) -> Result<MobileProject, MobileError> {
    if file.len() > MAX_FILE_BYTES {
        return Err(invalid("Datei zu gross"));
    }
    let p: MobileProject =
        serde_json::from_str(file).map_err(|_| invalid("keine Projektdatei für das Telefon (oder beschädigt)"))?;
    if p.format != FORMAT || p.version != VERSION {
        return Err(invalid("Format oder Version wird nicht unterstützt"));
    }
    if p.observers.is_empty() || p.observers.len() > MAX_ITEMS || p.targets.len() > MAX_ITEMS {
        return Err(invalid("1 bis 100 Standorte und höchstens 100 Ziele"));
    }
    let points = (360.0 / STEP_DEG).round() as usize + 1;
    for o in &p.observers {
        position(o.latitude_deg, o.longitude_deg, o.camera_height_m)?;
        if o.obstacles.len() > points || o.obstacles.iter().flatten().any(|v| !v.is_finite()) {
            return Err(invalid("Umriss ungültig"));
        }
    }
    for t in &p.targets {
        position(t.latitude_deg, t.longitude_deg, t.height_m)?;
    }
    Ok(p)
}

fn note(o: &ProjectObserver, applies: bool) -> String {
    if !applies {
        return "Gebäude/Bäume: nicht angewandt (zu weit vom Standort)".into();
    }
    let part = |c: Coverage, name: &str| match c {
        Coverage::Complete => format!("{name} erfasst"),
        Coverage::Partial => format!("{name} nur teilweise"),
        Coverage::None => format!("{name} ohne Daten"),
    };
    format!(
        "Verdeckung: {}, {}",
        part(o.buildings, "Gebäude"),
        part(o.vegetation, "Bäume")
    )
}

/// Was die App am jetzigen Standort aus der Datei anzeigt.
pub fn view(request: &ProjectRequest) -> Result<ProjectResponse, MobileError> {
    let p = parse(&request.file)?;
    let mut response = ProjectResponse {
        title: p.title,
        observer_count: p.observers.len(),
        target_count: p.targets.len(),
        observer: None,
        targets: Vec::new(),
        obstacles: Vec::new(),
    };
    let (Some(latitude), Some(longitude)) = (request.latitude_deg, request.longitude_deg) else {
        return Ok(response);
    };
    let flat = position(latitude, longitude, 0.0)?;
    let mut nearest: Option<(f64, &ProjectObserver)> = None;
    for o in &p.observers {
        let there = position(o.latitude_deg, o.longitude_deg, 0.0)?;
        let d = measure(&flat, &there, K)
            .map_err(|e| invalid(e.to_string()))?
            .value
            .geodesic_distance_m;
        if nearest.is_none_or(|(best, _)| d < best) {
            nearest = Some((d, o));
        }
    }
    let Some((distance_m, o)) = nearest else {
        return Ok(response);
    };
    let accuracy = request.accuracy_m.filter(|a| a.is_finite()).unwrap_or(0.0);
    let applies = distance_m <= accuracy.clamp(NEAR_M, NEAR_LIMIT_M);
    let height = if applies {
        o.camera_height_m
    } else {
        request.height_m.unwrap_or(o.camera_height_m)
    };
    let here = position(latitude, longitude, height)?;
    for t in &p.targets {
        let there = position(t.latitude_deg, t.longitude_deg, t.height_m)?;
        let m = measure(&here, &there, K).map_err(|e| invalid(e.to_string()))?.value;
        // Ein Ziel am eigenen Standort hat keine Richtung.
        if m.geodesic_distance_m < 1.0 {
            continue;
        }
        response.targets.push(TargetDirection {
            name: t.name.clone(),
            azimuth_deg: m.azimuth_deg,
            elevation_deg: m.elevation_apparent_deg,
            distance_m: m.geodesic_distance_m,
        });
    }
    if applies {
        response.obstacles = o.obstacles.clone();
    }
    response.observer = Some(NearestObserver {
        name: o.name.clone(),
        distance_m,
        applies,
        note: note(o, applies),
    });
    Ok(response)
}

/// Wie [`view`], mit JSON-Text hinein und heraus.
pub fn project(request_json: &str) -> Result<String, MobileError> {
    let request: ProjectRequest =
        serde_json::from_str(request_json).map_err(|e| invalid(format!("Anfrage ungültig: {e}")))?;
    serde_json::to_string(&view(&request)?).map_err(|e| invalid(e.to_string()))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn sample() -> String {
        serde_json::to_string(&MobileProject {
            format: FORMAT.into(),
            version: VERSION,
            title: "Test".into(),
            observers: vec![ProjectObserver {
                name: "Wiese".into(),
                latitude_deg: 46.95,
                longitude_deg: 7.45,
                camera_height_m: 540.0,
                obstacles: coarse_skyline([(90.0, 12.0), (90.1, 15.0), (200.0, -90.0)]),
                buildings: Coverage::Complete,
                vegetation: Coverage::None,
            }],
            targets: vec![ProjectTarget {
                name: "Nord".into(),
                latitude_deg: 47.04,
                longitude_deg: 7.45,
                height_m: 1540.0,
            }],
        })
        .unwrap()
    }

    fn at(latitude: f64, accuracy: f64) -> ProjectResponse {
        view(&ProjectRequest {
            file: sample(),
            latitude_deg: Some(latitude),
            longitude_deg: Some(7.45),
            accuracy_m: Some(accuracy),
            height_m: Some(600.0),
        })
        .unwrap()
    }

    #[test]
    fn coarse_skyline_keeps_the_highest_value_and_closes_the_circle() {
        let s = coarse_skyline([(90.0, 12.0), (90.1, 15.0), (359.9, 3.0), (200.0, -90.0)]);
        assert_eq!(s.len(), 721);
        assert_eq!(s[180], [90.0, 15.0]);
        assert_eq!(s[400], [200.0, NOTHING_DEG]);
        assert_eq!((s[0][1], s[720][1]), (3.0, 3.0));
    }

    #[test]
    fn near_the_observer_its_height_and_skyline_apply() {
        let r = at(46.950_09, 5.0); // rund 10 m nördlich
        let o = r.observer.unwrap();
        assert!(o.applies && (o.distance_m - 10.0).abs() < 1.0, "{}", o.distance_m);
        assert_eq!(o.note, "Verdeckung: Gebäude erfasst, Bäume ohne Daten");
        assert_eq!(r.obstacles.len(), 721);
        let t = &r.targets[0];
        // 0,09° Breite = rund 10,0 km; 1000 m höher, abzüglich Krümmung mit Refraktion rund 5,3°.
        assert!((t.distance_m - 10_004.0).abs() < 20.0, "{}", t.distance_m);
        assert!(
            t.azimuth_deg.abs() < 0.01 && (t.elevation_deg - 5.67).abs() < 0.05,
            "{}",
            t.elevation_deg
        );
    }

    #[test]
    fn far_from_the_observer_only_the_targets_remain() {
        let r = at(46.96, 500.0); // rund 1,1 km: auch ungenaue Ortung zählt höchstens 60 m
        assert!(!r.observer.unwrap().applies);
        assert!(r.obstacles.is_empty());
        assert_eq!(r.targets.len(), 1);
    }

    #[test]
    fn rejects_other_files() {
        assert!(parse("{}").is_err());
        assert!(parse(&sample().replace(FORMAT, "etwas")).is_err());
        let only = view(&ProjectRequest {
            file: sample(),
            latitude_deg: None,
            longitude_deg: None,
            accuracy_m: None,
            height_m: None,
        })
        .unwrap();
        assert_eq!((only.observer_count, only.target_count), (1, 1));
        assert!(only.observer.is_none() && only.targets.is_empty());
    }
}
