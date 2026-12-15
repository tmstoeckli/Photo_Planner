//! Astronomische Refraktion in einer Standardatmosphäre (Näherung für den Sucher, P1).
//!
//! Sæmundsson (1986), Sky & Telescope 72, 70: R [′] = 1,02 / tan(h + 10,3 / (h + 5,11)),
//! h = wahre (airless) Höhe in Grad, skaliert mit (P / 1010 hPa) · (283 K / T).
//! Genauigkeit in Horizontnähe typisch ±0,1° bei normaler Schichtung; anomale Refraktion
//! (Inversion, Föhn) kann deutlich mehr ausmachen. Seit P2 Etappe 1 liegt die Formel in
//! `pp_core::atmosphere` (wählbares Modell, TER-005); diese Funktionen bleiben für die Standardatmosphäre.

use pp_core::atmosphere::{saemundsson_standard_deg, Atmosphere};
use pp_core::units::Angle;

pub use pp_core::atmosphere::{STANDARD_PRESSURE_HPA, STANDARD_TEMPERATURE_C};

/// Refraktion für die wahre Höhe `true_elevation`; 0 unterhalb von −2° (Körper weit unter dem Horizont).
pub fn refraction(true_elevation: Angle, pressure_hpa: f64, temperature_c: f64) -> Angle {
    let scale = (pressure_hpa / STANDARD_PRESSURE_HPA) * (283.0 / (273.0 + temperature_c));
    Angle::from_degrees(saemundsson_standard_deg(true_elevation.degrees()) * scale)
}

/// Scheinbare Höhe bei Standardatmosphäre.
pub fn apparent_elevation(true_elevation: Angle) -> Angle {
    Angle::from_degrees(Atmosphere::standard().apparent_elevation_deg(true_elevation.degrees()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arcmin(h_deg: f64) -> f64 {
        refraction(
            Angle::from_degrees(h_deg),
            STANDARD_PRESSURE_HPA,
            STANDARD_TEMPERATURE_C,
        )
        .degrees()
            * 60.0
    }

    #[test]
    fn known_values() {
        // Werte der Formel (unabhängig nachgerechnet): 0° → 28,98′, 10° → 5,41′, 45° → 1,01′ (Python, 2026-12-14).
        assert!((arcmin(0.0) - 28.98).abs() < 0.02, "{}", arcmin(0.0));
        assert!((arcmin(10.0) - 5.408).abs() < 0.02, "{}", arcmin(10.0));
        assert!((arcmin(45.0) - 1.013).abs() < 0.02, "{}", arcmin(45.0));
        assert!(arcmin(90.0).abs() < 0.01);
        assert_eq!(arcmin(-5.0), 0.0);
    }

    #[test]
    fn colder_and_higher_pressure_refracts_more() {
        let h = Angle::from_degrees(1.0);
        assert!(refraction(h, 1030.0, -10.0).radians() > refraction(h, 1010.0, 10.0).radians());
    }
}
