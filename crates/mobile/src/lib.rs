//! # pp-mobile – Schnittstelle des Rechenkerns für die Android-App (VIS-006, ADR-0043)
//!
//! Die App ruft den Kern über Text: eine JSON-Anfrage hinein, eine JSON-Antwort heraus. Diese Schicht enthält
//! kein `unsafe` und keine Android-Kenntnis; die Brücke zur Java-Maschine liegt allein in `pp-mobile-jni`.
//! Die Oberfläche der App rechnet nichts Astronomisches selbst (ADR-0001).

pub mod pose;

pub use pose::camera_pose;

use pp_astro::{apparent_topocentric, Body, EarthOrientation, SofaEphemeris};
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::time::UtcInstant;
use serde::{Deserialize, Serialize};

/// Version dieser Schnittstelle (Anfrage- und Antwortform).
pub const INTERFACE_VERSION: u32 = 1;

/// Anfrage «Stand von Sonne und Mond».
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SkyRequest {
    /// Zeitpunkt als Unix-Sekunden (UTC).
    pub unix_seconds: f64,
    /// Geografische Breite [°].
    pub latitude_deg: f64,
    /// Geografische Länge [°], Ost positiv.
    pub longitude_deg: f64,
    /// Höhe über dem WGS84-Ellipsoid [m] (so liefert sie Android; 0, wenn unbekannt).
    #[serde(default)]
    pub height_m: f64,
}

/// Richtung eines Himmelskörpers.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Direction {
    /// Azimut von Nord über Ost [°].
    pub azimuth_deg: f64,
    /// Scheinbare Elevation ohne Refraktion [°].
    pub elevation_deg: f64,
    /// Scheinbarer Winkeldurchmesser [°].
    pub angular_diameter_deg: f64,
}

/// Antwort «Stand von Sonne und Mond».
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SkyResponse {
    /// Version der Schnittstelle.
    pub interface_version: u32,
    /// Sonne.
    pub sun: Direction,
    /// Mond.
    pub moon: Direction,
    /// Hinweise des Kerns (z. B. fehlende Refraktion, Gültigkeitszeitraum), als Text.
    pub warnings: Vec<String>,
}

/// Fehler einer Anfrage, als lesbarer Text mit Code.
#[derive(Debug, PartialEq, Eq)]
pub struct MobileError {
    /// Stabiler Code (`E_MOBILE_REQUEST` für ungültige Eingaben, `E_MOBILE_CORE` für Fehler des Kerns).
    pub code: &'static str,
    /// Meldung.
    pub message: String,
}

impl std::fmt::Display for MobileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for MobileError {}

fn core_error(e: impl std::fmt::Display) -> MobileError {
    MobileError {
        code: "E_MOBILE_CORE",
        message: e.to_string(),
    }
}

/// Rechnet Sonne und Mond für Zeit und Standort. Eingabe und Ausgabe sind JSON-Text.
pub fn sky_now(request_json: &str) -> Result<String, MobileError> {
    let request: SkyRequest = serde_json::from_str(request_json).map_err(|e| MobileError {
        code: "E_MOBILE_REQUEST",
        message: format!("Anfrage ungültig: {e}"),
    })?;
    let response = sky(&request)?;
    serde_json::to_string(&response).map_err(core_error)
}

fn sky(request: &SkyRequest) -> Result<SkyResponse, MobileError> {
    let height = Height::new(request.height_m, VerticalReference::EllipsoidWgs84).map_err(core_error)?;
    let observer =
        GeodeticPosition::from_degrees(request.latitude_deg, request.longitude_deg, height).map_err(|e| {
            MobileError {
                code: "E_MOBILE_REQUEST",
                message: e.to_string(),
            }
        })?;
    let instant = UtcInstant::from_unix_seconds(request.unix_seconds).map_err(|e| MobileError {
        code: "E_MOBILE_REQUEST",
        message: e.to_string(),
    })?;
    let ephemeris = SofaEphemeris;
    let mut warnings = Vec::new();
    let mut direction = |body: Body| -> Result<Direction, MobileError> {
        let result = apparent_topocentric(&ephemeris, body, &observer, instant, EarthOrientation::default())
            .map_err(core_error)?;
        for w in &result.warnings {
            let text = w.message.clone();
            if !warnings.contains(&text) {
                warnings.push(text);
            }
        }
        let p = result.value;
        Ok(Direction {
            azimuth_deg: p.azimuth.degrees(),
            elevation_deg: p.elevation_airless.degrees(),
            angular_diameter_deg: p.angular_diameter.degrees(),
        })
    };
    let sun = direction(Body::Sun)?;
    let moon = direction(Body::Moon)?;
    Ok(SkyResponse {
        interface_version: INTERFACE_VERSION,
        sun,
        moon,
        warnings,
    })
}
