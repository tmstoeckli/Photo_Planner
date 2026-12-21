//! Gelände auf dem Telefon (VIS-006, P6 Etappe 4): welche Höhenkacheln gebraucht werden und der Geländehorizont
//! daraus. Geladen werden die Kacheln von der App (nur auf Wunsch); dieses Modul liest sie nur. Gerechnet wird mit
//! demselben Horizontverfahren wie am Desktop (`pp_geo::horizon_profile`).

use crate::{MobileError, INTERFACE_VERSION};
use pp_core::atmosphere::STANDARD_TERRAIN_K;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::provenance::DataSourceRef;
use pp_geo::{horizon_profile, read_geotiff_window, DemSet, ElevationModel, GridDem};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::BufReader;

/// Kleinste und grösste Sichtweite [m].
pub const RADIUS_RANGE_M: (f64, f64) = (5_000.0, 100_000.0);
/// Augenhöhe über Grund [m].
pub const EYE_HEIGHT_M: f64 = 1.6;
/// Azimutschritt des Horizonts [°].
pub const HORIZON_STEP_DEG: f64 = 0.5;
/// Ungefähre Grösse einer Kachel [MB], für die Rückfrage vor dem Laden.
pub const TILE_SIZE_MB: u32 = 40;
/// Meter je Breitengrad.
const METRES_PER_DEGREE: f64 = 111_132.0;

/// Anfrage an das Geländemodul; `op` wählt die Aufgabe.
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum TerrainRequest {
    /// Welche Kacheln braucht der Umkreis?
    #[serde(rename_all = "camelCase")]
    Tiles {
        /// Breite [°].
        latitude_deg: f64,
        /// Länge [°].
        longitude_deg: f64,
        /// Sichtweite [m].
        radius_m: f64,
    },
    /// Geländehorizont aus den vorhandenen Kacheln.
    #[serde(rename_all = "camelCase")]
    Horizon {
        /// Breite [°].
        latitude_deg: f64,
        /// Länge [°].
        longitude_deg: f64,
        /// Sichtweite [m].
        radius_m: f64,
        /// Pfade der Kacheldateien (GeoTIFF).
        files: Vec<String>,
    },
}

/// Eine benötigte Kachel.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Tile {
    /// Name ohne Endung.
    pub name: String,
    /// Adresse (HTTPS).
    pub url: String,
}

/// Antwort «Kacheln».
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TilesResponse {
    /// Version der Schnittstelle.
    pub interface_version: u32,
    /// Kacheln, die den Umkreis berühren (die am Standort zuerst).
    pub tiles: Vec<Tile>,
    /// Ungefähre Grösse je Kachel [MB].
    pub tile_size_mb: u32,
}

/// Antwort «Horizont».
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HorizonResponse {
    /// Version der Schnittstelle.
    pub interface_version: u32,
    /// Geländehöhe am Standort [m, EGM2008] – nicht die GPS-Höhe.
    pub ground_height_m: f64,
    /// Sichtweite [m].
    pub radius_m: f64,
    /// `true`, wenn in jeder Richtung bis zur Sichtweite Höhendaten vorlagen.
    pub complete: bool,
    /// Kürzeste Reichweite der Daten über alle Richtungen [m].
    pub min_coverage_m: f64,
    /// `[Azimut, Höhenwinkel]` [°] mit Erdkrümmung und Geländerefraktion, alle 0,5°, erster Punkt am Ende wiederholt.
    pub points: Vec<[f64; 2]>,
}

fn invalid(message: impl Into<String>) -> MobileError {
    MobileError {
        code: "E_MOBILE_REQUEST",
        message: message.into(),
    }
}

fn failed(message: impl std::fmt::Display) -> MobileError {
    MobileError {
        code: "E_MOBILE_TERRAIN",
        message: message.to_string(),
    }
}

/// Umkreis als Rechteck (Süd, West, Nord, Ost).
fn bounds(latitude: f64, longitude: f64, radius_m: f64) -> Result<(f64, f64, f64, f64), MobileError> {
    if !(-80.0..=80.0).contains(&latitude) || !(-180.0..=180.0).contains(&longitude) {
        return Err(invalid("Standort ausserhalb des unterstützten Bereichs (±80° Breite)"));
    }
    if !(RADIUS_RANGE_M.0..=RADIUS_RANGE_M.1).contains(&radius_m) {
        return Err(invalid("Sichtweite ausserhalb 5 km bis 100 km"));
    }
    let dlat = radius_m / METRES_PER_DEGREE;
    let dlon = dlat / latitude.to_radians().cos();
    Ok((latitude - dlat, longitude - dlon, latitude + dlat, longitude + dlon))
}

fn tiles(latitude: f64, longitude: f64, radius_m: f64) -> Result<TilesResponse, MobileError> {
    let (south, west, north, east) = bounds(latitude, longitude, radius_m)?;
    let home = (latitude.floor() as i32, longitude.floor() as i32);
    let mut corners = Vec::new();
    for lat in south.floor() as i32..=north.floor() as i32 {
        for lon in west.floor() as i32..=east.floor() as i32 {
            // Über die Datumsgrenze hinweg auf −180…179 falten.
            corners.push((lat, (lon + 180).rem_euclid(360) - 180));
        }
    }
    corners.sort_by_key(|c| (*c != home, *c));
    let tiles = corners
        .into_iter()
        .map(|(lat, lon)| {
            let name = pp_geo::copernicus::tile_name(lat, lon);
            let url = pp_geo::copernicus::tile_url(&name);
            Tile { name, url }
        })
        .collect();
    Ok(TilesResponse {
        interface_version: INTERFACE_VERSION,
        tiles,
        tile_size_mb: TILE_SIZE_MB,
    })
}

fn horizon(latitude: f64, longitude: f64, radius_m: f64, files: &[String]) -> Result<HorizonResponse, MobileError> {
    let (south, west, north, east) = bounds(latitude, longitude, radius_m)?;
    let mut dem = DemSet::new();
    for path in files {
        let file = File::open(path).map_err(failed)?;
        // Nur den Ausschnitt um den Standort lesen (spart Speicher); Kacheln ausserhalb werden übergangen.
        let window = match read_geotiff_window(BufReader::new(file), south, west, north, east) {
            Ok(w) => w,
            Err(e) if e.to_string().contains("ausserhalb des Rasters") => continue,
            Err(e) => return Err(failed(format!("Kachel nicht lesbar ({e})"))),
        };
        let tile = GridDem::new(
            window.south_deg,
            window.west_deg,
            window.step_lat_deg,
            window.step_lon_deg,
            window.rows,
            window.cols,
            window.values,
            VerticalReference::Egm2008,
            DataSourceRef {
                id: "copernicus-dem".into(),
                version: "GLO-30".into(),
            },
        )
        .map_err(failed)?;
        dem.add(tile).map_err(failed)?;
    }
    if dem.is_empty() {
        return Err(failed("Keine Höhendaten für diesen Standort geladen."));
    }
    let ground = dem
        .elevation_m(latitude, longitude)
        .map_err(failed)?
        .ok_or_else(|| failed("Keine Höhendaten am Standort."))?;
    let height = Height::new(ground + EYE_HEIGHT_M, VerticalReference::Egm2008).map_err(failed)?;
    let observer = GeodeticPosition::from_degrees(latitude, longitude, height).map_err(failed)?;
    let profile = horizon_profile(
        &observer,
        &dem,
        0.0,
        360.0 - HORIZON_STEP_DEG,
        HORIZON_STEP_DEG,
        radius_m,
        STANDARD_TERRAIN_K,
    )
    .map_err(failed)?
    .value;
    let min_coverage_m = profile.points.iter().map(|p| p.coverage_m).fold(radius_m, f64::min);
    let mut points: Vec<[f64; 2]> = profile
        .points
        .iter()
        .map(|p| [p.azimuth_deg, p.elevation_deg.max(-90.0)])
        .collect();
    if let Some(first) = points.first().copied() {
        points.push(first);
    }
    Ok(HorizonResponse {
        interface_version: INTERFACE_VERSION,
        ground_height_m: ground,
        radius_m,
        complete: profile.complete,
        min_coverage_m,
        points,
    })
}

/// Beantwortet eine Geländeanfrage, JSON-Text hinein und heraus.
pub fn terrain(request_json: &str) -> Result<String, MobileError> {
    let request: TerrainRequest =
        serde_json::from_str(request_json).map_err(|e| invalid(format!("Anfrage ungültig: {e}")))?;
    match request {
        TerrainRequest::Tiles {
            latitude_deg,
            longitude_deg,
            radius_m,
        } => serde_json::to_string(&tiles(latitude_deg, longitude_deg, radius_m)?),
        TerrainRequest::Horizon {
            latitude_deg,
            longitude_deg,
            radius_m,
            files,
        } => serde_json::to_string(&horizon(latitude_deg, longitude_deg, radius_m, &files)?),
    }
    .map_err(|e| MobileError {
        code: "E_MOBILE_CORE",
        message: e.to_string(),
    })
}
