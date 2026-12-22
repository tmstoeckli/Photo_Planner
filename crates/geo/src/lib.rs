//! # pp-geo – Geodäsie und Gelände (Masterprompt §4.3, TER-001, TER-002)
//!
//! * [`dem`]: Port [`dem::ElevationModel`] für Geländehöhen und das Rastermodell
//!   [`dem::GridDem`] (regelmässiges Breiten-/Längengitter, bilineare Interpolation, NoData).
//! * [`line_of_sight`]: Sichtlinie zwischen Kamera und Ziel mit Erdkrümmung und
//!   Refraktionskoeffizient; Profil, erste Abschattung, minimale Freiheit, freie Abschnitte.
//!
//! * [`geodesic`]: geodätische Distanz/Azimut (Vincenty), Schrägdistanz, Höhenwinkel (GEO-003).
//! * [`horizon`]: Geländehorizont je Azimut für den Sucher und 360°-Horizontmaske mit Refraktionsband (TER-003, TER-005).
//! * [`geotiff`] / [`dem_set`]: Copernicus-Kacheln einlesen und zu einem Modell zusammensetzen.
//! * [`obstacles`]: Hindernis-Ebenen Gebäude und Bewuchs mit ausgewiesener Abdeckung (TER-004).
//!
//! Fehlen Höhendaten, wird ein Fehler (`E_DEM_NO_DATA`) geliefert – nie erfundenes Gelände (GEO-005).

pub mod copernicus;
pub mod dem;
pub mod dem_set;
pub mod geodesic;
pub mod geotiff;
pub mod horizon;
pub mod layered;
pub mod line_of_sight;
pub mod obstacles;
pub mod shapes;

pub use dem::{ElevationModel, GridDem};
pub use dem_set::DemSet;
pub use geodesic::{geodesic_inverse, measure, Geodesic, Measurement};
pub use geotiff::{lv95_bounds, read_geotiff, read_geotiff_lv95, read_geotiff_window, window_bytes, GridWindow};
pub use horizon::{horizon_mask, horizon_profile, HorizonMask, HorizonMaskPoint, HorizonPoint, HorizonProfile};
pub use layered::{LayeredDem, LazyTiles, TileBounds};
pub use line_of_sight::{
    line_of_sight, refraction_variants, LineOfSight, LineOfSightSettings, ProfileSample, RefractionVariant,
    SightEndpoint,
};

/// Version dieses Crates für die Provenienz.
pub const IMPLEMENTATION_VERSION: &str = env!("CARGO_PKG_VERSION");
