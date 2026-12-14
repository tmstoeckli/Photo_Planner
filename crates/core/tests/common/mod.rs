//! Gemeinsame Hilfsfunktionen der Integrationstests.
#![allow(dead_code, missing_docs)]

use std::path::PathBuf;

/// Repository-Wurzel (zwei Ebenen über dem Crate).
pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// Liest eine Datei relativ zur Repository-Wurzel.
pub fn read(rel: &str) -> String {
    let p = repo_root().join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{} nicht lesbar: {e}", p.display()))
}

/// Liest JSON relativ zur Repository-Wurzel.
pub fn read_json(rel: &str) -> serde_json::Value {
    serde_json::from_str(&read(rel)).unwrap_or_else(|e| panic!("{rel}: ungültiges JSON: {e}"))
}

/// Distanz zweier geodätischer Punkte auf kurze Distanz über ECEF [m].
pub fn ecef_distance_deg(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    use pp_core::coords::{ecef::geodetic_to_ecef, ellipsoid::WGS84};
    let a = geodetic_to_ecef(lat1.to_radians(), lon1.to_radians(), 0.0, &WGS84);
    let b = geodetic_to_ecef(lat2.to_radians(), lon2.to_radians(), 0.0, &WGS84);
    (a - b).norm()
}
