//! Koordinatenbasis (FR-002, GEO-003-Vorbereitung, Masterprompt §8.2).
//!
//! * [`ellipsoid`]: Referenzellipsoide WGS84, GRS80, Bessel 1841.
//! * [`geodetic`]: validierte geodätische Positionen mit explizitem Höhenbezug.
//! * [`ecef`] / [`enu`]: kartesische Erd- und lokale Horizontsysteme.
//! * [`lv95`]: Schweizer Landeskoordinaten LV95 (strenge Formeln nach swisstopo).

pub mod ecef;
pub mod ellipsoid;
pub mod enu;
pub mod geodetic;
pub mod lv95;

pub use ecef::Ecef;
pub use ellipsoid::Ellipsoid;
pub use enu::Enu;
pub use geodetic::{GeodeticPosition, Height, VerticalReference};
pub use lv95::Lv95Coordinate;
