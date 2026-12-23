//! Radiale Verzeichnung des Kamerabilds (VIS-006, Restumfang; Modell wie VIS-002 im Desktop, `pp_photo::distortion`).
//!
//! `r_d = r_u · (1 + k1·r_u² + k2·r_u⁴ + k3·r_u⁶)`, `r` normiert mit der halben Bilddiagonale (`r = 1` in der Bildecke).
//! Negativ = tonnenförmig, positiv = kissenförmig. Die Rechnung steht hier noch einmal in kurzer Form, damit die
//! Android-Bibliothek nicht die Foto-Bibliothek mit EXIF-Leser und Zeitbibliothek einbinden muss; ein Test vergleicht
//! sie mit der Desktop-Fassung.

use crate::pose::invalid;
use crate::MobileError;
use serde::Deserialize;

/// Bis zu diesem normierten Radius gilt das Polynom; darüber geradlinige Fortsetzung (damit die Kurve nicht umkippt).
const R_MODEL: f64 = 1.5;
/// Kleinste zulässige Steigung bis [`R_MODEL`] (Umkehrbarkeit).
const MIN_SLOPE: f64 = 0.05;

/// Koeffizienten der Verzeichnung, wie sie die App aus den Kameraangaben oder vom Regler übergibt.
#[derive(Debug, Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Lens {
    /// Koeffizient k1.
    pub k1: f64,
    /// Koeffizient k2.
    #[serde(default)]
    pub k2: f64,
    /// Koeffizient k3.
    #[serde(default)]
    pub k3: f64,
}

impl Lens {
    /// Prüft die Werte: endlich, |k| ≤ 1, bis über die Bildecke streng steigend.
    pub fn checked(self) -> Result<Self, MobileError> {
        if ![self.k1, self.k2, self.k3]
            .iter()
            .all(|k| k.is_finite() && k.abs() <= 1.0)
        {
            return Err(invalid("Verzeichnung: Koeffizienten ungültig"));
        }
        let steps = 300;
        let ok = (0..=steps).all(|i| self.slope(R_MODEL * f64::from(i) / f64::from(steps)) >= MIN_SLOPE);
        if !ok || self.poly(R_MODEL) < 1.0 {
            return Err(invalid("Verzeichnung: Abbildung nicht umkehrbar"));
        }
        Ok(self)
    }

    fn poly(&self, r: f64) -> f64 {
        let r2 = r * r;
        r * (1.0 + r2 * (self.k1 + r2 * (self.k2 + r2 * self.k3)))
    }

    fn slope(&self, r: f64) -> f64 {
        let s = r * r;
        1.0 + s * (3.0 * self.k1 + s * (5.0 * self.k2 + s * 7.0 * self.k3))
    }

    /// Normierter Radius mit Verzeichnung zu `r_u`.
    pub fn distort_radius(&self, r_u: f64) -> f64 {
        if r_u <= R_MODEL {
            self.poly(r_u)
        } else {
            self.poly(R_MODEL) + self.slope(R_MODEL) * (r_u - R_MODEL)
        }
    }

    /// Umkehrung von [`Lens::distort_radius`] (Newton mit Bisektion als Sicherung).
    pub fn undistort_radius(&self, r_d: f64) -> f64 {
        let edge = self.poly(R_MODEL);
        if r_d <= 0.0 {
            return 0.0;
        }
        if r_d > edge {
            return R_MODEL + (r_d - edge) / self.slope(R_MODEL);
        }
        let (mut lo, mut hi) = (0.0_f64, R_MODEL);
        let mut r = r_d.min(R_MODEL);
        for _ in 0..100 {
            let f = self.poly(r) - r_d;
            if f.abs() < 1e-15 {
                break;
            }
            if f > 0.0 {
                hi = r;
            } else {
                lo = r;
            }
            let next = r - f / self.slope(r);
            r = if next > lo && next < hi { next } else { 0.5 * (lo + hi) };
            if hi - lo < 1e-16 {
                break;
            }
        }
        r
    }

    /// Punkt der Bildebene nach dem Lochkameramodell → Punkt mit Verzeichnung; `norm` = halbe Bilddiagonale (gleiche Einheit).
    pub fn distort(&self, x: f64, y: f64, norm: f64) -> (f64, f64) {
        let r = x.hypot(y) / norm;
        if r == 0.0 {
            return (x, y);
        }
        let s = self.distort_radius(r) / r;
        (x * s, y * s)
    }

    /// Umkehrung von [`Lens::distort`].
    pub fn undistort(&self, x: f64, y: f64, norm: f64) -> (f64, f64) {
        let r = x.hypot(y) / norm;
        if r == 0.0 {
            return (x, y);
        }
        let s = self.undistort_radius(r) / r;
        (x * s, y * s)
    }
}
