//! # pp-geo – Geodäsie und Gelände (Masterprompt §4.3, TER-001, TER-002)
//!
//! * [`dem`]: Port [`dem::ElevationModel`] für Geländehöhen und das Rastermodell
//!   [`dem::GridDem`] (regelmässiges Breiten-/Längengitter, bilineare Interpolation, NoData).
//! * [`line_of_sight`]: Sichtlinie zwischen Kamera und Ziel mit Erdkrümmung und
//!   Refraktionskoeffizient; Profil, erste Abschattung, minimale Freiheit, freie Abschnitte.
//!
//! * [`geodesic`]: geodätische Distanz/Azimut (Vincenty), Schrägdistanz, Höhenwinkel (GEO-003).
//! * [`horizon`]: Geländehorizont je Azimut für den Sucher.
//! * [`geotiff`] / [`dem_set`]: Copernicus-Kacheln einlesen und zu einem Modell zusammensetzen.
//!
//! Fehlen Höhendaten, wird ein Fehler (`E_DEM_NO_DATA`) geliefert – nie erfundenes Gelände (GEO-005).

pub mod dem;
pub mod dem_set;
pub mod geodesic;
pub mod geotiff;
pub mod horizon;
pub mod line_of_sight;

pub use dem::{ElevationModel, GridDem};
pub use dem_set::DemSet;
pub use geodesic::{geodesic_inverse, measure, Geodesic, Measurement};
pub use geotiff::read_geotiff;
pub use horizon::{horizon_profile, HorizonPoint, HorizonProfile};
pub use line_of_sight::{line_of_sight, LineOfSight, LineOfSightSettings, ProfileSample, SightEndpoint};

/// Version dieses Crates für die Provenienz.
pub const IMPLEMENTATION_VERSION: &str = env!("CARGO_PKG_VERSION");
