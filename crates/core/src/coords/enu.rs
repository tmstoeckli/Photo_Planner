//! Lokales Horizontsystem East-North-Up (ENU) um einen Beobachter.
//!
//! Grundlage für spätere Sichtlinien (TER-002) und Richtungen (GEO-003).
//! Azimut: von Nord im Uhrzeigersinn; Elevation: über der *geometrischen*
//! Horizontebene des Ellipsoids, ohne Refraktion.

use super::ecef::Ecef;
use crate::units::Angle;
use serde::{Deserialize, Serialize};

/// ENU-Vektor [m].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Enu {
    /// Ost [m].
    pub east: f64,
    /// Nord [m].
    pub north: f64,
    /// Oben (Ellipsoidnormale) [m].
    pub up: f64,
}

impl Enu {
    /// Azimut (0 = Nord, π/2 = Ost), normalisiert auf [0, 2π).
    pub fn azimuth(&self) -> Angle {
        Angle::from_radians(self.east.atan2(self.north)).normalized_positive()
    }

    /// Geometrische Elevation über der lokalen Horizontebene.
    pub fn elevation(&self) -> Angle {
        Angle::from_radians(self.up.atan2(self.east.hypot(self.north)))
    }

    /// Schrägdistanz [m].
    pub fn range(&self) -> f64 {
        (self.east * self.east + self.north * self.north + self.up * self.up).sqrt()
    }
}

/// ECEF-Differenzvektor → ENU am Ursprung (φ0, λ0 in Radiant, geodätisch).
pub fn ecef_delta_to_enu(delta: Ecef, origin_lat_rad: f64, origin_lon_rad: f64) -> Enu {
    let (sl, cl) = origin_lat_rad.sin_cos();
    let (so, co) = origin_lon_rad.sin_cos();
    Enu {
        east: -so * delta.x + co * delta.y,
        north: -sl * co * delta.x - sl * so * delta.y + cl * delta.z,
        up: cl * co * delta.x + cl * so * delta.y + sl * delta.z,
    }
}

/// ENU → ECEF-Differenzvektor (Umkehrung von [`ecef_delta_to_enu`]).
pub fn enu_to_ecef_delta(enu: Enu, origin_lat_rad: f64, origin_lon_rad: f64) -> Ecef {
    let (sl, cl) = origin_lat_rad.sin_cos();
    let (so, co) = origin_lon_rad.sin_cos();
    Ecef {
        x: -so * enu.east - sl * co * enu.north + cl * co * enu.up,
        y: co * enu.east - sl * so * enu.north + cl * so * enu.up,
        z: cl * enu.north + sl * enu.up,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coords::ecef::geodetic_to_ecef;
    use crate::coords::ellipsoid::WGS84;

    #[test]
    fn point_above_origin_is_up() {
        let (lat, lon) = (46.5f64.to_radians(), 8.0f64.to_radians());
        let o = geodetic_to_ecef(lat, lon, 0.0, &WGS84);
        let p = geodetic_to_ecef(lat, lon, 1000.0, &WGS84);
        let enu = ecef_delta_to_enu(p - o, lat, lon);
        assert!(enu.east.abs() < 1e-6 && enu.north.abs() < 1e-6);
        assert!((enu.up - 1000.0).abs() < 1e-6);
        assert!((enu.elevation().degrees() - 90.0).abs() < 1e-9);
    }

    #[test]
    fn azimuth_cardinal_directions() {
        let n = Enu {
            east: 0.0,
            north: 1.0,
            up: 0.0,
        };
        let e = Enu {
            east: 1.0,
            north: 0.0,
            up: 0.0,
        };
        let s = Enu {
            east: 0.0,
            north: -1.0,
            up: 0.0,
        };
        let w = Enu {
            east: -1.0,
            north: 0.0,
            up: 0.0,
        };
        assert!(n.azimuth().degrees().abs() < 1e-12);
        assert!((e.azimuth().degrees() - 90.0).abs() < 1e-12);
        assert!((s.azimuth().degrees() - 180.0).abs() < 1e-12);
        assert!((w.azimuth().degrees() - 270.0).abs() < 1e-12);
    }

    #[test]
    fn enu_roundtrip() {
        let (lat, lon) = (46.5f64.to_radians(), 8.0f64.to_radians());
        let v = Enu {
            east: 1234.5,
            north: -987.6,
            up: 42.0,
        };
        let back = ecef_delta_to_enu(enu_to_ecef_delta(v, lat, lon), lat, lon);
        assert!((back.east - v.east).abs() < 1e-9);
        assert!((back.north - v.north).abs() < 1e-9);
        assert!((back.up - v.up).abs() < 1e-9);
    }
}
