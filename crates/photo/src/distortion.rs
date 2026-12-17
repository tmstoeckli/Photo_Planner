//! Radiale Verzeichnung nach Brown-Conrady (VIS-002, P3 Etappe 9).
//!
//! Modell (nur radial, eigene Werte aus dem Objektivprofil; ohne Werte gilt «keine Angabe»):
//!
//! ```text
//! r_d = r_u · (1 + k1·r_u² + k2·r_u⁴ + k3·r_u⁶)
//! ```
//!
//! * `r_u`: Abstand des Bildpunkts von der Bildmitte nach dem Lochkameramodell (ohne Verzeichnung),
//! * `r_d`: Abstand mit Verzeichnung (wo der Punkt im Bild tatsächlich liegt),
//! * beide normiert mit der **halben Sensordiagonale** des Kameraprofils (`r = 1` in der Sensorecke).
//!
//! Negative Werte = tonnenförmig, positive = kissenförmig. Die Verzeichnung bei `r_u = 1` beträgt
//! `(k1 + k2 + k3) · 100 %` («% in der Sensorecke»). Damit die Abbildung umkehrbar ist und die Sensorecke
//! sicher abdeckt, muss `r_d(r_u)` bis [`R_MODEL`] = 1,5 streng steigen (Steigung ≥ [`MIN_SLOPE`]) und dort
//! mindestens 1 erreichen (bei starker Tonne liegt die Bildecke bei `r_u > 1`). Jenseits von `R_MODEL` (nur
//! Punkte weit neben dem Bild, z. B. Linien, die ins Bild hineinreichen) wird die Kurve mit ihrer Steigung
//! geradlinig fortgesetzt, damit sie nicht umkippt.

use pp_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

/// Kleinste zulässige Steigung dr_d/dr_u bis [`R_MODEL`] (Umkehrbarkeit).
pub const MIN_SLOPE: f64 = 0.05;
/// Bis zu diesem normierten Radius `r_u` gilt das Polynom; darüber geradlinige Fortsetzung.
pub const R_MODEL: f64 = 1.5;

/// Verzeichnung eines Aufnahmefensters (Kopie der Werte aus dem Kameraprofil, siehe
/// [`crate::camera::RigDistortion`]).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameDistortion {
    /// Koeffizient k1.
    pub k1: f64,
    /// Koeffizient k2.
    pub k2: f64,
    /// Koeffizient k3.
    pub k3: f64,
    /// Normierungsradius = halbe Sensordiagonale [mm].
    pub norm_radius_mm: f64,
}

/// Kleinste Steigung `1 + 3k1·s + 5k2·s² + 7k3·s³` für `s = r² ∈ [0, R_MODEL²]` (geschlossen: Ränder und
/// Nullstellen der Ableitung).
pub fn min_slope(k1: f64, k2: f64, k3: f64) -> f64 {
    let s_max = R_MODEL * R_MODEL;
    let p = |s: f64| 1.0 + 3.0 * k1 * s + 5.0 * k2 * s * s + 7.0 * k3 * s * s * s;
    let mut m = p(0.0).min(p(s_max));
    // p'(s) = 3k1 + 10k2·s + 21k3·s²
    let (a, b, c) = (21.0 * k3, 10.0 * k2, 3.0 * k1);
    let mut roots = Vec::new();
    if a.abs() < 1e-15 {
        if b.abs() > 1e-15 {
            roots.push(-c / b);
        }
    } else {
        let disc = b * b - 4.0 * a * c;
        if disc >= 0.0 {
            let q = disc.sqrt();
            roots.push((-b + q) / (2.0 * a));
            roots.push((-b - q) / (2.0 * a));
        }
    }
    for s in roots {
        if (0.0..=s_max).contains(&s) {
            m = m.min(p(s));
        }
    }
    m
}

/// `r_d` bei [`R_MODEL`] (muss ≥ 1 sein, damit die Sensorecke im Polynom liegt).
pub fn edge_value(k1: f64, k2: f64, k3: f64) -> f64 {
    let s = R_MODEL * R_MODEL;
    R_MODEL * (1.0 + s * (k1 + s * (k2 + s * k3)))
}

/// Prüft Koeffizienten (endlich, |k| ≤ 1, bis über die Sensorecke umkehrbar).
pub fn check_coefficients(k1: f64, k2: f64, k3: f64, field: &'static str) -> CoreResult<()> {
    for k in [k1, k2, k3] {
        if !k.is_finite() {
            return Err(CoreError::NonFiniteValue { field });
        }
        if !(-1.0..=1.0).contains(&k) {
            return Err(CoreError::ValueOutOfRange {
                field,
                reason: "k1, k2, k3: −1 bis 1",
            });
        }
    }
    if min_slope(k1, k2, k3) < MIN_SLOPE || edge_value(k1, k2, k3) < 1.0 {
        return Err(CoreError::ValueOutOfRange {
            field,
            reason: "Verzeichnung nicht umkehrbar (r_d muss bis 1,5 × Sensorecke steigen und die Ecke erreichen)",
        });
    }
    Ok(())
}

impl FrameDistortion {
    /// Prüft die Werte.
    pub fn validate(self) -> CoreResult<Self> {
        check_coefficients(self.k1, self.k2, self.k3, "distortion")?;
        if !self.norm_radius_mm.is_finite() || self.norm_radius_mm <= 0.0 {
            return Err(CoreError::ValueOutOfRange {
                field: "distortion.normRadiusMm",
                reason: "muss positiv sein",
            });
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

    /// Normierter Radius mit Verzeichnung zu `r_u` (≥ 0).
    pub fn distort_radius(&self, r_u: f64) -> f64 {
        if r_u <= R_MODEL {
            self.poly(r_u)
        } else {
            self.poly(R_MODEL) + self.slope(R_MODEL) * (r_u - R_MODEL)
        }
    }

    /// Umkehrung von [`FrameDistortion::distort_radius`]: Newton mit Bisektion als Sicherung bis
    /// [`R_MODEL`], geschlossen darüber (Genauigkeit 10⁻¹⁴).
    pub fn undistort_radius(&self, r_d: f64) -> f64 {
        let edge = self.poly(R_MODEL);
        if r_d <= 0.0 {
            return 0.0;
        }
        if r_d > edge {
            return R_MODEL + (r_d - edge) / self.slope(R_MODEL);
        }
        // r_d(r_u) steigt streng auf [0, R_MODEL] → genau eine Lösung in [lo, hi].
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

    /// Bildpunkt [mm] nach dem Lochkameramodell → Bildpunkt mit Verzeichnung [mm].
    pub fn distort(&self, x_mm: f64, y_mm: f64) -> (f64, f64) {
        let r = x_mm.hypot(y_mm) / self.norm_radius_mm;
        if r == 0.0 {
            return (x_mm, y_mm);
        }
        let s = self.distort_radius(r) / r;
        (x_mm * s, y_mm * s)
    }

    /// Bildpunkt mit Verzeichnung [mm] → Bildpunkt nach dem Lochkameramodell [mm].
    pub fn undistort(&self, x_mm: f64, y_mm: f64) -> (f64, f64) {
        let r = x_mm.hypot(y_mm) / self.norm_radius_mm;
        if r == 0.0 {
            return (x_mm, y_mm);
        }
        let s = self.undistort_radius(r) / r;
        (x_mm * s, y_mm * s)
    }

    /// Verzeichnung bei `r_u = 1` [%] (`(k1 + k2 + k3) · 100`, «% in der Sensorecke»).
    pub fn corner_percent(&self) -> f64 {
        (self.k1 + self.k2 + self.k3) * 100.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(k1: f64, k2: f64, k3: f64) -> FrameDistortion {
        FrameDistortion {
            k1,
            k2,
            k3,
            norm_radius_mm: 21.633,
        }
    }

    #[test]
    fn slope_check_finds_inner_minimum() {
        // 1 + 3·0,6·s − 5·0,9·s²: bei s = 1 schon 1 + 1,8 − 4,5 < 0
        assert!(min_slope(0.6, -0.9, 0.0) < 0.0);
        assert!((min_slope(0.0, 0.0, 0.0) - 1.0).abs() < 1e-15);
        // k1 = −0,1: Steigung bei r = 1,5: 1 − 0,3·2,25 = 0,325
        assert!((min_slope(-0.1, 0.0, 0.0) - 0.325).abs() < 1e-12);
        // Grenze für reines k1: 1 + 3·k1·2,25 = 0,05 → k1 = −0,1407…
        assert!(check_coefficients(-0.140, 0.0, 0.0, "t").is_ok());
        assert!(check_coefficients(-0.141, 0.0, 0.0, "t").is_err());
        assert!(check_coefficients(-0.05, 0.01, 0.0, "t").is_ok());
        assert!(check_coefficients(0.3, 0.0, 0.0, "t").is_ok());
    }

    #[test]
    fn round_trip_inside_and_outside() {
        for dist in [d(-0.05, 0.01, -0.002), d(0.03, 0.0, 0.0), d(-0.12, 0.01, 0.0)] {
            assert!(check_coefficients(dist.k1, dist.k2, dist.k3, "t").is_ok());
            for i in 0..=300 {
                let r = f64::from(i) * 0.01;
                let back = dist.undistort_radius(dist.distort_radius(r));
                assert!((back - r).abs() < 1e-13, "{dist:?} r = {r}: {back}");
            }
        }
    }
}
