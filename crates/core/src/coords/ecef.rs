//! Erdzentrierte, erdfeste kartesische Koordinaten (ECEF).

use super::ellipsoid::Ellipsoid;
use crate::error::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

/// ECEF-Koordinaten [m].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Ecef {
    /// X [m] (Schnitt Äquator / Nullmeridian).
    pub x: f64,
    /// Y [m] (90° Ost).
    pub y: f64,
    /// Z [m] (Nordpol).
    pub z: f64,
}

impl std::ops::Add for Ecef {
    type Output = Ecef;
    /// Vektorsumme.
    fn add(self, o: Ecef) -> Ecef {
        Ecef {
            x: self.x + o.x,
            y: self.y + o.y,
            z: self.z + o.z,
        }
    }
}

impl std::ops::Sub for Ecef {
    type Output = Ecef;
    /// Vektordifferenz.
    fn sub(self, o: Ecef) -> Ecef {
        Ecef {
            x: self.x - o.x,
            y: self.y - o.y,
            z: self.z - o.z,
        }
    }
}

impl Ecef {
    /// Euklidische Norm [m].
    pub fn norm(self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }
}

/// Geodätische (φ, λ in Radiant; h ellipsoidisch in m) → ECEF.
pub fn geodetic_to_ecef(lat_rad: f64, lon_rad: f64, h_m: f64, ell: &Ellipsoid) -> Ecef {
    let n = ell.prime_vertical_radius(lat_rad);
    let (sin_lat, cos_lat) = lat_rad.sin_cos();
    let (sin_lon, cos_lon) = lon_rad.sin_cos();
    Ecef {
        x: (n + h_m) * cos_lat * cos_lon,
        y: (n + h_m) * cos_lat * sin_lon,
        z: (n * (1.0 - ell.e2()) + h_m) * sin_lat,
    }
}

/// ECEF → geodätisch (φ, λ in Radiant; h ellipsoidisch in m).
///
/// Iteratives Verfahren mit der polstabilen Höhenformel
/// h = p·cos φ + z·sin φ − a·√(1 − e² sin² φ). Abbruch bei |Δφ| < 1e−14 rad.
pub fn ecef_to_geodetic(p: Ecef, ell: &Ellipsoid) -> CoreResult<(f64, f64, f64)> {
    const MAX_ITER: usize = 30;
    let e2 = ell.e2();
    let lon = p.y.atan2(p.x);
    let rho = p.x.hypot(p.y);
    let mut lat = p.z.atan2(rho * (1.0 - e2));
    for _ in 0..MAX_ITER {
        let n = ell.prime_vertical_radius(lat);
        let h = rho * lat.cos() + p.z * lat.sin() - ell.a * (1.0 - e2 * lat.sin().powi(2)).sqrt();
        let next = p.z.atan2(rho * (1.0 - e2 * n / (n + h)));
        if (next - lat).abs() < 1e-14 {
            let h = rho * next.cos() + p.z * next.sin() - ell.a * (1.0 - e2 * next.sin().powi(2)).sqrt();
            return Ok((next, lon, h));
        }
        lat = next;
    }
    Err(CoreError::ConvergenceFailure {
        method: "ecef_to_geodetic",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coords::ellipsoid::{BESSEL_1841, WGS84};

    #[test]
    fn equator_prime_meridian() {
        let p = geodetic_to_ecef(0.0, 0.0, 0.0, &WGS84);
        assert!((p.x - WGS84.a).abs() < 1e-9 && p.y.abs() < 1e-9 && p.z.abs() < 1e-9);
    }

    #[test]
    fn north_pole() {
        let p = geodetic_to_ecef(90f64.to_radians(), 0.0, 0.0, &WGS84);
        assert!((p.z - WGS84.b()).abs() < 1e-6);
        let (lat, _, h) = ecef_to_geodetic(p, &WGS84).expect("konvergiert");
        assert!((lat.to_degrees() - 90.0).abs() < 1e-12);
        assert!(h.abs() < 1e-6);
    }

    #[test]
    fn roundtrip_grid() {
        for ell in [WGS84, BESSEL_1841] {
            for lat in (-89..=89).step_by(7) {
                for lon in (-180..=180).step_by(23) {
                    for h in [-400.0, 0.0, 4_800.0, 8_848.0] {
                        let (la, lo) = (f64::from(lat).to_radians(), f64::from(lon).to_radians());
                        let p = geodetic_to_ecef(la, lo, h, &ell);
                        let (la2, lo2, h2) = ecef_to_geodetic(p, &ell).expect("konvergiert");
                        let back = geodetic_to_ecef(la2, lo2, h2, &ell);
                        assert!((back - p).norm() < 1e-6, "Roundtrip > 1 µm bei {lat},{lon},{h}");
                    }
                }
            }
        }
    }
}
