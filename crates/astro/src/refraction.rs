//! Astronomische Refraktion in einer Standardatmosphäre (Näherung für den Sucher, P1).
//!
//! Sæmundsson (1986), Sky & Telescope 72, 70: R [′] = 1,02 / tan(h + 10,3 / (h + 5,11)),
//! h = wahre (airless) Höhe in Grad, skaliert mit (P / 1010 hPa) · (283 K / T).
//! Genauigkeit in Horizontnähe typisch ±0,1° bei normaler Schichtung; anomale Refraktion
//! (Inversion, Föhn) kann deutlich mehr ausmachen. Das vollständige Modell folgt mit TER-005 (P2).

use pp_core::units::Angle;

/// Druck der Standardatmosphäre [hPa].
pub const STANDARD_PRESSURE_HPA: f64 = 1010.0;
/// Temperatur der Standardatmosphäre [°C].
pub const STANDARD_TEMPERATURE_C: f64 = 10.0;

/// Refraktion für die wahre Höhe `true_elevation`; 0 unterhalb von −2° (Körper weit unter dem Horizont).
pub fn refraction(true_elevation: Angle, pressure_hpa: f64, temperature_c: f64) -> Angle {
    let h = true_elevation.degrees();
    if !h.is_finite() || h < -2.0 {
        return Angle::from_radians(0.0);
    }
    let arcmin = 1.02 / (h + 10.3 / (h + 5.11)).to_radians().tan();
    let scale = (pressure_hpa / STANDARD_PRESSURE_HPA) * (283.0 / (273.0 + temperature_c));
    Angle::from_degrees((arcmin * scale / 60.0).max(0.0))
}

/// Scheinbare Höhe bei Standardatmosphäre.
pub fn apparent_elevation(true_elevation: Angle) -> Angle {
    Angle::from_radians(
        true_elevation.radians() + refraction(true_elevation, STANDARD_PRESSURE_HPA, STANDARD_TEMPERATURE_C).radians(),
    )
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
