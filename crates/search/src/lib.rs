//! # pp-search – Rückwärtssuche (SRCH-001/002/003, P2 Etappe 3)
//!
//! Sucht für ein Ziel (z. B. Eigergipfel) und Sonne oder Mond
//! * **Termine** an einem festen Standort ([`SearchMode::Dates`]) oder
//! * **Standorte** in einem Suchgebiet mit Ausschlusszonen ([`SearchMode::Locations`]),
//!
//! an denen der Körper in der gewünschten Lage zum Ziel steht (Kompositionsziel: Versatz in
//! Scheibendurchmessern, Toleranz). Grob-zu-fein nach Entwicklungskonzept §9:
//! 1. Vorauswahl über die interpolierte Himmelsbahn (Stundenraster) und Richtungs-/Höhenfenster,
//! 2. Raumfilter: Suchgebiet, Ausschlusszonen, Distanz, Höhendaten,
//! 3. Präzisierung: exakte Ephemeride am Standort, Sichtlinie mit Refraktionsband, Geländekante hinter dem Ziel,
//! 4. Bewertung: gewichtete, normierte Einzel-Scores (transparent, deterministisch),
//! 5. Ausweis aller verworfenen Kandidaten mit Grund – keine erfundenen Treffer (SRCH-002, T-08).
//!
//! Erreichbarkeit und Wetter sind als Kriterien vorgesehen, haben aber noch keine Daten (Gewicht wirkt nicht,
//! Ausweis «nicht verfügbar»).

pub mod jobs;
pub mod path;
mod solver;

pub use solver::{run_search, run_search_with_access};

use pp_astro::Body;
use pp_core::atmosphere::RefractionModel;
use pp_core::{CoreError, CoreResult};
use pp_photo::CameraRigV1;
use pp_viewfinder::BodyVisibility;
use serde::{Deserialize, Serialize};

/// Version dieses Crates für die Provenienz.
pub const IMPLEMENTATION_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Längster Suchzeitraum [Tage].
pub const MAX_SPAN_DAYS: f64 = 3.0 * 366.0;

/// Suchmodus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SearchMode {
    /// Fester Standort, gesucht sind Zeitpunkte.
    Dates,
    /// Gesucht sind Standorte (und Zeitpunkte) im Suchgebiet.
    Locations,
}

/// Punkt in WGS84.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Vertex {
    /// Breite [°].
    pub latitude_deg: f64,
    /// Länge [°].
    pub longitude_deg: f64,
}

/// Ziel (Motivpunkt). Ohne Höhe gilt das Höhenmodell am Punkt.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TargetPoint {
    /// Breite [°].
    pub latitude_deg: f64,
    /// Länge [°].
    pub longitude_deg: f64,
    /// Absolute Höhe [m] im Höhenbezug des Höhenmodells; `None` = Höhenmodell.
    #[serde(default)]
    pub height_m: Option<f64>,
}

/// Fester Standort (Terminsuche).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ObserverPoint {
    /// Breite [°].
    pub latitude_deg: f64,
    /// Länge [°].
    pub longitude_deg: f64,
    /// Kamerahöhe über Grund [m].
    pub height_above_ground_m: f64,
}

/// Kompositionsziel: Lage der Scheibenmitte relativ zum Zielpunkt in Scheibendurchmessern.
/// `vertical = 0` Mitte auf dem Ziel, `0,5` Scheibe sitzt auf dem Ziel, `1` eine halbe Scheibe Luft.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Composition {
    /// Versatz nach rechts [Durchmesser], −5 … 5.
    pub horizontal_diameters: f64,
    /// Versatz nach oben [Durchmesser], −5 … 5.
    pub vertical_diameters: f64,
    /// Zulässige Abweichung [Durchmesser], 0,05 … 10.
    pub tolerance_diameters: f64,
}

/// Bedingungen (SRCH-002). Sichtlinie zum Ziel und Sichtbarkeit des Körpers vor dem Gelände werden immer geprüft.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Constraints {
    /// Mindestbeleuchtung des Mondes (0…1).
    #[serde(default)]
    pub min_illumination: Option<f64>,
    /// Bereich der Sonnenhöhe (Mittelpunkt, ohne Refraktion) [°].
    #[serde(default)]
    pub sun_elevation_deg: Option<[f64; 2]>,
    /// Distanz Standort–Ziel [m].
    #[serde(default)]
    pub distance_m: Option<[f64; 2]>,
    /// Sichtlinie muss im ganzen Refraktionsband frei sein (sonst genügt das gewählte Modell).
    #[serde(default)]
    pub clear_in_band: bool,
    /// Scheibe und Ziel müssen gemeinsam ins Bildfeld der Kamera passen.
    #[serde(default)]
    pub fit_in_frame: bool,
}

/// Gewichte je Kriterium (SRCH-003), 0…1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Weights {
    /// Komposition (Abweichung vom Kompositionsziel).
    pub composition: f64,
    /// Sicht (Sichtlinie, Robustheit im Refraktionsband, Freiheit).
    pub sight: f64,
    /// Astronomische Bedingungen (Mondbeleuchtung, Sonnenhöhe in der Mitte des gewünschten Bereichs).
    pub astronomy: f64,
    /// Erreichbarkeit (Gehzeit über das Wegnetz; wirkt nur mit `access`).
    pub accessibility: f64,
    /// Wetter (noch keine Daten).
    pub weather: f64,
}

impl Default for Weights {
    fn default() -> Self {
        Weights {
            composition: 0.5,
            sight: 0.3,
            astronomy: 0.2,
            accessibility: 0.0,
            weather: 0.0,
        }
    }
}

/// Erreichbarkeit zu Fuss (SRCH-002): Gehzeit vom Ausgangspunkt über das Wegnetz der Grundkarte.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccessRequest {
    /// Ausgangspunkt, Breite WGS84 [°].
    pub start_latitude_deg: f64,
    /// Ausgangspunkt, Länge WGS84 [°].
    pub start_longitude_deg: f64,
    /// Längste zulässige Gehzeit [min], 5…600.
    pub max_minutes: f64,
}

/// Gehzeit zu einem Punkt (vom Ausgangspunkt der Anfrage aus), berechnet ausserhalb der Suche.
pub trait AccessField: Sync {
    /// Gehzeit [min] oder `None`, wenn der Punkt über das Wegnetz nicht erreichbar ist.
    fn walking_minutes(&self, latitude_deg: f64, longitude_deg: f64) -> Option<f64>;
}

/// Suchauftrag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SearchRequest {
    /// Modus.
    pub mode: SearchMode,
    /// Körper.
    pub body: Body,
    /// Ziel.
    pub target: TargetPoint,
    /// Standort (nur Terminsuche).
    #[serde(default)]
    pub observer: Option<ObserverPoint>,
    /// Suchgebiet (nur Standortsuche), 3–200 Ecken.
    #[serde(default)]
    pub search_area: Option<Vec<Vertex>>,
    /// Ausschlusszonen (Standortsuche).
    #[serde(default)]
    pub exclusion_areas: Vec<Vec<Vertex>>,
    /// Kamerahöhe über Grund im Suchgebiet [m].
    #[serde(default = "default_camera_height")]
    pub camera_height_m: f64,
    /// Beginn (UTC, ISO 8601).
    pub start_utc: String,
    /// Ende (UTC, ISO 8601).
    pub end_utc: String,
    /// Kompositionsziel.
    pub composition: Composition,
    /// Bedingungen.
    #[serde(default)]
    pub constraints: Constraints,
    /// Gewichte.
    #[serde(default)]
    pub weights: Weights,
    /// Erreichbarkeit zu Fuss als Bedingung und Kriterium.
    #[serde(default)]
    pub access: Option<AccessRequest>,
    /// Refraktionsmodell.
    #[serde(default)]
    pub refraction: RefractionModel,
    /// Kamera für «passt ins Bildfeld».
    #[serde(default)]
    pub camera_rig: Option<CameraRigV1>,
    /// Höchstzahl Treffer (1–200).
    #[serde(default = "default_max_results")]
    pub max_results: usize,
}

fn default_camera_height() -> f64 {
    1.6
}

fn default_max_results() -> usize {
    50
}

fn range(v: f64, field: &'static str, min: f64, max: f64) -> CoreResult<()> {
    if !v.is_finite() {
        return Err(CoreError::NonFiniteValue { field });
    }
    if v < min || v > max {
        return Err(CoreError::ValueOutOfRange {
            field,
            reason: "ausserhalb des zulässigen Bereichs der Suche",
        });
    }
    Ok(())
}

fn check_polygon(poly: &[Vertex], field: &'static str) -> CoreResult<()> {
    if poly.len() < 3 || poly.len() > 200 {
        return Err(CoreError::ValueOutOfRange {
            field,
            reason: "Polygon mit 3 bis 200 Ecken",
        });
    }
    for v in poly {
        range(v.latitude_deg, field, -90.0, 90.0)?;
        range(v.longitude_deg, field, -180.0, 180.0)?;
    }
    Ok(())
}

impl SearchRequest {
    /// Prüft den Auftrag.
    pub fn validate(&self) -> CoreResult<()> {
        if self.body.is_planet() {
            return Err(CoreError::InvalidContract {
                contract: "SearchRequest",
                reason: "Rückwärtssuche nur für Sonne und Mond (Vertrag SearchQuery v1)".into(),
            });
        }
        range(self.target.latitude_deg, "target.latitudeDeg", -90.0, 90.0)?;
        range(self.target.longitude_deg, "target.longitudeDeg", -180.0, 180.0)?;
        if let Some(h) = self.target.height_m {
            range(h, "target.heightM", -500.0, 9000.0)?;
        }
        let c = self.composition;
        range(c.horizontal_diameters, "composition.horizontalDiameters", -5.0, 5.0)?;
        range(c.vertical_diameters, "composition.verticalDiameters", -5.0, 5.0)?;
        range(c.tolerance_diameters, "composition.toleranceDiameters", 0.05, 10.0)?;
        range(self.camera_height_m, "cameraHeightM", 0.0, 500.0)?;
        let k = &self.constraints;
        if let Some(m) = k.min_illumination {
            range(m, "constraints.minIllumination", 0.0, 1.0)?;
            if self.body != Body::Moon {
                return Err(CoreError::InvalidContract {
                    contract: "SearchRequest",
                    reason: "minIllumination nur für den Mond".into(),
                });
            }
        }
        if let Some([a, b]) = k.sun_elevation_deg {
            range(a, "constraints.sunElevationDeg", -90.0, 90.0)?;
            range(b, "constraints.sunElevationDeg", -90.0, 90.0)?;
            if a > b {
                return Err(CoreError::ValueOutOfRange {
                    field: "constraints.sunElevationDeg",
                    reason: "Minimum grösser als Maximum",
                });
            }
        }
        if let Some([a, b]) = k.distance_m {
            range(a, "constraints.distanceM", 0.0, 200_000.0)?;
            range(b, "constraints.distanceM", 0.0, 200_000.0)?;
            if a > b {
                return Err(CoreError::ValueOutOfRange {
                    field: "constraints.distanceM",
                    reason: "Minimum grösser als Maximum",
                });
            }
        }
        if k.fit_in_frame && self.camera_rig.is_none() {
            return Err(CoreError::InvalidContract {
                contract: "SearchRequest",
                reason: "fitInFrame braucht cameraRig".into(),
            });
        }
        let w = self.weights;
        for (v, f) in [
            (w.composition, "weights.composition"),
            (w.sight, "weights.sight"),
            (w.astronomy, "weights.astronomy"),
            (w.accessibility, "weights.accessibility"),
            (w.weather, "weights.weather"),
        ] {
            range(v, f, 0.0, 1.0)?;
        }
        if let Some(a) = &self.access {
            range(a.start_latitude_deg, "access.startLatitudeDeg", -90.0, 90.0)?;
            range(a.start_longitude_deg, "access.startLongitudeDeg", -180.0, 180.0)?;
            range(a.max_minutes, "access.maxMinutes", 5.0, 600.0)?;
        }
        if self.max_results == 0 || self.max_results > 200 {
            return Err(CoreError::ValueOutOfRange {
                field: "maxResults",
                reason: "1 bis 200",
            });
        }
        self.refraction.validate()?;
        if let Some(r) = &self.camera_rig {
            r.clone().validate()?;
        }
        match self.mode {
            SearchMode::Dates => {
                let o = self.observer.ok_or(CoreError::InvalidContract {
                    contract: "SearchRequest",
                    reason: "Terminsuche braucht observer".into(),
                })?;
                range(o.latitude_deg, "observer.latitudeDeg", -90.0, 90.0)?;
                range(o.longitude_deg, "observer.longitudeDeg", -180.0, 180.0)?;
                range(o.height_above_ground_m, "observer.heightAboveGroundM", 0.0, 500.0)?;
            }
            SearchMode::Locations => {
                let area = self.search_area.as_ref().ok_or(CoreError::InvalidContract {
                    contract: "SearchRequest",
                    reason: "Standortsuche braucht searchArea".into(),
                })?;
                check_polygon(area, "searchArea")?;
                if self.exclusion_areas.len() > 50 {
                    return Err(CoreError::ValueOutOfRange {
                        field: "exclusionAreas",
                        reason: "höchstens 50 Ausschlusszonen",
                    });
                }
                for z in &self.exclusion_areas {
                    check_polygon(z, "exclusionAreas")?;
                }
            }
        }
        Ok(())
    }
}

/// Kriterium der Bewertung.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Criterion {
    /// `composition`, `sight`, `astronomy`, `accessibility`, `weather`.
    pub id: String,
    /// Anzeigename.
    pub label: String,
    /// Eingestelltes Gewicht.
    pub weight: f64,
    /// Wirksames Gewicht (normiert, Summe 1; 0 bei fehlenden Daten).
    pub effective_weight: f64,
    /// `false`, wenn keine Daten vorliegen.
    pub available: bool,
    /// Wie der Einzel-Score entsteht.
    pub explanation: String,
}

/// Einzel-Score eines Treffers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CriterionScore {
    /// Kriterium.
    pub id: String,
    /// Einzel-Score 0…1.
    pub score: f64,
    /// Beitrag zum Gesamtscore = wirksames Gewicht · Score.
    pub contribution: f64,
    /// Begründung mit Zahlen.
    pub detail: String,
}

/// Sichtlinie zum Ziel.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SightSummary {
    /// Im gewählten Modell frei.
    pub visible: bool,
    /// Im ganzen Refraktionsband frei.
    pub clear_in_band: bool,
    /// Kleinste Freiheit [m].
    pub min_clearance_m: f64,
}

/// Treffer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    /// Rang (1 = bester).
    pub rank: usize,
    /// Gesamtscore 0…1.
    pub score: f64,
    /// Beste Zeit (UTC).
    pub utc: String,
    /// Zeitfenster, in dem die Toleranz eingehalten ist (UTC).
    pub window_utc: [String; 2],
    /// Standort.
    pub observer: Vertex,
    /// Geländehöhe am Standort [m].
    pub ground_m: f64,
    /// Distanz zum Ziel [m].
    pub distance_m: f64,
    /// Richtung zum Ziel [°] (Azimut, scheinbare Höhe).
    pub target_azimuth_deg: f64,
    /// Scheinbare Höhe des Ziels [°].
    pub target_elevation_deg: f64,
    /// Azimut des Körpers [°].
    pub body_azimuth_deg: f64,
    /// Beobachtete Höhe der Scheibenmitte [°].
    pub body_elevation_deg: f64,
    /// Scheinbarer Durchmesser [°].
    pub body_diameter_deg: f64,
    /// Lage der Scheibenmitte relativ zum Ziel [Durchmesser]: rechts, oben.
    pub offset_diameters: [f64; 2],
    /// Abweichung vom Kompositionsziel [Durchmesser].
    pub error_diameters: f64,
    /// Mondbeleuchtung (0…1), nur Mond.
    pub illumination: Option<f64>,
    /// Sonnenhöhe (Mitte, ohne Refraktion) [°].
    pub sun_elevation_deg: f64,
    /// Sichtlinie zum Ziel.
    pub sight: SightSummary,
    /// Körper vor der Geländekante.
    pub body_visibility: BodyVisibility,
    /// Höhe der Geländekante in Körperrichtung [°].
    pub terrain_edge_deg: f64,
    /// Passt ins Bildfeld (nur mit Kamera).
    pub fits_in_frame: Option<bool>,
    /// Gehzeit vom Ausgangspunkt [min] (nur mit Erreichbarkeit).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub walking_minutes: Option<f64>,
    /// Einzel-Scores.
    pub scores: Vec<CriterionScore>,
}

/// Verworfene Kandidaten je Bedingung (SRCH-002: nicht erfüllbare Bedingungen werden ausgewiesen).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rejection {
    /// Stabiler Code, z. B. `ILLUMINATION`.
    pub code: String,
    /// Anzeigetext.
    pub label: String,
    /// Anzahl verworfener Kandidaten.
    pub count: usize,
    /// Bester verworfener Wert bzw. Begründung.
    pub detail: String,
}

/// Rechenaufwand.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SearchStats {
    /// Exakte Bahnstützpunkte.
    pub ephemeris_samples: usize,
    /// Kandidaten nach Vorauswahl.
    pub raw_candidates: usize,
    /// Kandidaten nach Ausdünnung (Raster 150 m je Ereignis) und günstigen Bedingungen.
    pub after_prefilter: usize,
    /// Geprüfte Kandidaten (Sichtlinie usw.).
    pub evaluated: usize,
    /// Rechenzeit [ms].
    pub duration_ms: u64,
}

/// Ergebnis der Suche.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchReport {
    /// Modus.
    pub mode: SearchMode,
    /// Körper.
    pub body: Body,
    /// Refraktionsmodell.
    pub refraction: RefractionModel,
    /// Zielhöhe, mit der gerechnet wurde [m].
    pub target_height_m: f64,
    /// Treffer, bester zuerst.
    pub candidates: Vec<Candidate>,
    /// Kandidaten, die eine Bedingung verletzten.
    pub rejections: Vec<Rejection>,
    /// Erklärung, insbesondere bei null Treffern.
    pub explanation: Vec<String>,
    /// Kriterien und Gewichte.
    pub criteria: Vec<Criterion>,
    /// Aufwand.
    pub stats: SearchStats,
}
