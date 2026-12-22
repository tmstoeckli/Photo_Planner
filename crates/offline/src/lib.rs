//! # pp-offline – Offline-Pakete (OFF-001/002, P2 Etappe 4)
//!
//! * [`store`]: Paketspeicher im App-Datenordner (Manifest `DataPackage` v1, SHA-256 je Datei,
//!   Quote, sichere Bereinigung). Neue oder ersetzte Pakete entstehen in einem Arbeitsordner und
//!   werden erst nach erfolgreicher Prüfung atomar übernommen – ein abgebrochener Download lässt
//!   bestehende Pakete und Projekte unverändert.
//! * [`fetch`]: Byte-Bereiche aus HTTP oder Datei; Datei-Download mit Fortsetzen (`Range`).
//! * [`pmtiles`]: PMTiles v3 lesen, Gebietsauszug planen und schreiben (Grundkarte Protomaps, ODbL).
//! * [`copernicus`]: Kachelnamen und Adressen des Copernicus DEM GLO-30 (AWS Open Data).
//! * [`relief`]: Schummerung und Höhenlinien als PNG-Kacheln aus dem lokalen Höhenmodell.
//! * [`mvt`], [`walking`]: Vektorkacheln lesen und die Gehzeit über das Wegnetz der Grundkarte rechnen.
//! * [`canopy`]: Gebietsauszug der Vegetationshöhe (ETH Global Canopy Height, Range-Anfragen, TER-004).
//! * [`providers`]: Online-Dienste mit Freigabe, Tageskontingent und Ersatz (EXT-001, P4 Etappe 4).
//! * [`datalog`]: Aktualisierungsprotokoll; [`lifecycle`]: Datenübersicht mit Alter und Gültigkeit;
//!   [`leapseconds`]: Schaltsekundentabelle als Paket (OFF-003, P4 Etappe 4).
//!
//! Netzwerk wird nur in [`fetch`] benutzt und nur, wenn die Oberfläche einen Download auslöst.

pub mod canopy;
pub mod copernicus;
pub mod datalog;
pub mod fetch;
pub mod jobs;
pub mod leapseconds;
pub mod lifecycle;
pub mod lightpollution;
pub mod mvt;
pub mod orbits;
pub mod pmtiles;
pub mod providers;
pub mod relief;
pub mod stars;
pub mod store;
pub mod swissalti;
pub mod swisssurface;
pub mod walking;
pub mod weather;

use std::fmt;

/// Implementierungsversion (Provenienz).
pub const IMPLEMENTATION_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Fehler mit stabilem Code (`docs/fehlercodes.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfflineError {
    /// Stabiler Code, z. B. `E_DOWNLOAD`.
    pub code: &'static str,
    /// Verständliche Meldung.
    pub message: String,
}

impl OfflineError {
    /// Neuer Fehler.
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        OfflineError {
            code,
            message: message.into(),
        }
    }
    /// Abbruch durch den Benutzer.
    pub fn cancelled() -> Self {
        OfflineError::new("E_CANCELLED", "Download abgebrochen")
    }
    /// Fehler im Paketspeicher.
    pub fn package(message: impl Into<String>) -> Self {
        OfflineError::new("E_PACKAGE", message)
    }
}

impl fmt::Display for OfflineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for OfflineError {}

impl From<std::io::Error> for OfflineError {
    fn from(e: std::io::Error) -> Self {
        OfflineError::package(format!("Dateisystem: {e}"))
    }
}

impl From<pp_core::CoreError> for OfflineError {
    fn from(e: pp_core::CoreError) -> Self {
        OfflineError::new(e.code(), e.to_string())
    }
}

/// Ergebnis mit [`OfflineError`].
pub type OfflineResult<T> = Result<T, OfflineError>;

/// Fortschritt (erledigte Bytes, Gesamtbytes, Phase); Rückgabe `false` bricht ab.
pub type Progress<'a> = &'a (dyn Fn(u64, u64, &str) -> bool + Sync);

/// Gebiet in WGS84-Grad.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BBox {
    /// Südrand [°].
    pub min_latitude_deg: f64,
    /// Westrand [°].
    pub min_longitude_deg: f64,
    /// Nordrand [°].
    pub max_latitude_deg: f64,
    /// Ostrand [°].
    pub max_longitude_deg: f64,
}

impl BBox {
    /// Prüft Wertebereiche und Reihenfolge; höchstens `max_extent_deg` Kantenlänge.
    pub fn validate(&self, max_extent_deg: f64) -> OfflineResult<()> {
        let ok = [self.min_latitude_deg, self.max_latitude_deg]
            .iter()
            .all(|v| v.is_finite() && (-85.0..=85.0).contains(v))
            && [self.min_longitude_deg, self.max_longitude_deg]
                .iter()
                .all(|v| v.is_finite() && (-180.0..=180.0).contains(v))
            && self.min_latitude_deg < self.max_latitude_deg
            && self.min_longitude_deg < self.max_longitude_deg;
        if !ok {
            return Err(OfflineError::new(
                "E_OUT_OF_RANGE",
                "Gebiet ungültig (Süd < Nord, West < Ost, |Breite| ≤ 85°)",
            ));
        }
        if self.max_latitude_deg - self.min_latitude_deg > max_extent_deg
            || self.max_longitude_deg - self.min_longitude_deg > max_extent_deg
        {
            return Err(OfflineError::new(
                "E_OUT_OF_RANGE",
                format!("Gebiet zu gross (höchstens {max_extent_deg}° Kantenlänge)"),
            ));
        }
        Ok(())
    }
}
