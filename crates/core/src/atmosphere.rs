//! Refraktionsmodell (TER-005, P2 Etappe 1): eine gemeinsame Einstellung für Gelände und Himmelskörper.
//!
//! * **Terrestrische Refraktion** (Sichtlinie, Geländehorizont, Ziel): Lichtweg als Kreisbogen mit
//!   Krümmung k/R (Gauss). Der Koeffizient k hängt vor allem vom Temperaturgradienten in Bodennähe ab,
//!   kaum vom absoluten Druck oder der Temperatur; er wird deshalb direkt angegeben.
//! * **Astronomische Refraktion** (Sonne, Mond): Sæmundsson (1986), Sky & Telescope 72, 70:
//!   R [′] = 1,02 / tan(h + 10,3 / (h + 5,11)), h = wahre Höhe in Grad, skaliert mit
//!   (P / 1010 hPa) · (283 K / T).
//!
//! Modelle: **geometrisch** (k = 0, keine astronomische Refraktion), **Standardatmosphäre**
//! (k = 0,13; 1010 hPa; 10 °C – identisch mit P1) und **manuell** (Druck, Temperatur, k).
//!
//! **Unsicherheitsband** für aussergewöhnliche Refraktion (Inversion, Föhn, Überhitzung am Boden):
//! zwei Grenzfälle «tief» und «hoch» um das gewählte Modell mit k ± [`BAND_TERRAIN_K_DELTA`] und
//! astronomischer Refraktion × (1 ∓ [`BAND_ASTRONOMICAL_RELATIVE`]). Die beiden Grenzfälle sind
//! gegensinnig kombiniert (Himmelskörper tief und Gelände hoch bzw. umgekehrt) und damit konservativ.
//! Die Bandbreiten sind eine dokumentierte Annahme (ADR-0013), keine Messung.

use crate::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

/// Druck der Standardatmosphäre [hPa].
pub const STANDARD_PRESSURE_HPA: f64 = 1010.0;
/// Temperatur der Standardatmosphäre [°C].
pub const STANDARD_TEMPERATURE_C: f64 = 10.0;
/// Üblicher terrestrischer Refraktionskoeffizient (Gauss).
pub const STANDARD_TERRAIN_K: f64 = 0.13;
/// Halbe Breite des Unsicherheitsbands für k.
pub const BAND_TERRAIN_K_DELTA: f64 = 0.1;
/// Relative halbe Breite des Unsicherheitsbands der astronomischen Refraktion.
pub const BAND_ASTRONOMICAL_RELATIVE: f64 = 0.2;

/// Gewähltes Refraktionsmodell (Vertrag `Scenario.refraction`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub enum RefractionModel {
    /// Ohne Refraktion: gerade Sichtlinie, Himmelskörper «airless».
    Geometric,
    /// Standardatmosphäre: k = 0,13; 1010 hPa; 10 °C (wie P1).
    #[default]
    Standard,
    /// Eigene Werte.
    #[serde(rename_all = "camelCase")]
    Manual {
        /// Luftdruck am Standort [hPa], 500 … 1100.
        pressure_hpa: f64,
        /// Lufttemperatur am Standort [°C], −50 … 50.
        temperature_c: f64,
        /// Terrestrischer Refraktionskoeffizient k, −0,5 … 1.
        terrain_k: f64,
    },
}

/// Aufgelöste Parameter eines Modells bzw. eines Grenzfalls.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Atmosphere {
    /// Terrestrischer Refraktionskoeffizient k.
    pub terrain_k: f64,
    /// Faktor auf die Sæmundsson-Refraktion der Standardatmosphäre (0 = keine astronomische Refraktion).
    pub astronomical_scale: f64,
}

/// Grenzfälle des Unsicherheitsbands.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefractionBand {
    /// Himmelskörper tiefer, Gelände höher (k + Δk, astronomisch × (1 − r)).
    pub low: Atmosphere,
    /// Himmelskörper höher, Gelände tiefer (k − Δk, astronomisch × (1 + r)).
    pub high: Atmosphere,
}

impl RefractionModel {
    /// Prüft die Eingaben eines manuellen Modells.
    pub fn validate(self) -> CoreResult<Self> {
        if let RefractionModel::Manual {
            pressure_hpa,
            temperature_c,
            terrain_k,
        } = self
        {
            for (v, f) in [
                (pressure_hpa, "refraction.pressureHpa"),
                (temperature_c, "refraction.temperatureC"),
                (terrain_k, "refraction.terrainK"),
            ] {
                if !v.is_finite() {
                    return Err(CoreError::NonFiniteValue { field: f });
                }
            }
            if !(500.0..=1100.0).contains(&pressure_hpa) {
                return Err(CoreError::ValueOutOfRange {
                    field: "refraction.pressureHpa",
                    reason: "zulässig: 500 hPa bis 1100 hPa",
                });
            }
            if !(-50.0..=50.0).contains(&temperature_c) {
                return Err(CoreError::ValueOutOfRange {
                    field: "refraction.temperatureC",
                    reason: "zulässig: −50 °C bis 50 °C",
                });
            }
            if !(-0.5..=1.0).contains(&terrain_k) {
                return Err(CoreError::ValueOutOfRange {
                    field: "refraction.terrainK",
                    reason: "zulässig: −0,5 bis 1",
                });
            }
        }
        Ok(self)
    }

    /// Aufgelöste Parameter.
    pub fn atmosphere(self) -> Atmosphere {
        match self {
            RefractionModel::Geometric => Atmosphere {
                terrain_k: 0.0,
                astronomical_scale: 0.0,
            },
            RefractionModel::Standard => Atmosphere::standard(),
            RefractionModel::Manual {
                pressure_hpa,
                temperature_c,
                terrain_k,
            } => Atmosphere {
                terrain_k,
                astronomical_scale: (pressure_hpa / STANDARD_PRESSURE_HPA) * (283.0 / (273.0 + temperature_c)),
            },
        }
    }

    /// Unsicherheitsband; `None` beim geometrischen Modell (Vergleichsfall ohne Atmosphäre).
    pub fn band(self) -> Option<RefractionBand> {
        let a = self.atmosphere();
        match self {
            RefractionModel::Geometric => None,
            _ => Some(RefractionBand {
                low: Atmosphere {
                    terrain_k: (a.terrain_k + BAND_TERRAIN_K_DELTA).min(1.0),
                    astronomical_scale: a.astronomical_scale * (1.0 - BAND_ASTRONOMICAL_RELATIVE),
                },
                high: Atmosphere {
                    terrain_k: (a.terrain_k - BAND_TERRAIN_K_DELTA).max(-0.5),
                    astronomical_scale: a.astronomical_scale * (1.0 + BAND_ASTRONOMICAL_RELATIVE),
                },
            }),
        }
    }

    /// Kurzbeschreibung für Warnungen und Ergebnisdetails.
    pub fn describe(self) -> String {
        match self {
            RefractionModel::Geometric => "geometrisch (ohne Refraktion)".into(),
            RefractionModel::Standard => "Standardatmosphäre (k = 0,13; 1010 hPa; 10 °C)".into(),
            RefractionModel::Manual {
                pressure_hpa,
                temperature_c,
                terrain_k,
            } => format!("manuell (k = {terrain_k}; {pressure_hpa} hPa; {temperature_c} °C)"),
        }
    }
}

/// Sæmundsson-Refraktion der Standardatmosphäre [°] für die wahre Höhe `h_deg`; 0 unter −2°.
pub fn saemundsson_standard_deg(h_deg: f64) -> f64 {
    if !h_deg.is_finite() || h_deg < -2.0 {
        return 0.0;
    }
    let arcmin = 1.02 / (h_deg + 10.3 / (h_deg + 5.11)).to_radians().tan();
    (arcmin / 60.0).max(0.0)
}

impl Atmosphere {
    /// Standardatmosphäre.
    pub const fn standard() -> Self {
        Atmosphere {
            terrain_k: STANDARD_TERRAIN_K,
            astronomical_scale: 1.0,
        }
    }

    /// Astronomische Refraktion [°] für die wahre Höhe `h_deg`.
    pub fn astronomical_refraction_deg(&self, h_deg: f64) -> f64 {
        if self.astronomical_scale == 0.0 {
            return 0.0;
        }
        saemundsson_standard_deg(h_deg) * self.astronomical_scale
    }

    /// Beobachtete Höhe [°] aus der wahren Höhe [°].
    pub fn apparent_elevation_deg(&self, h_deg: f64) -> f64 {
        h_deg + self.astronomical_refraction_deg(h_deg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_reproduces_p1_values() {
        // Gleiche Sollwerte wie pp_astro::refraction (P1): 0° → 28,98′, 10° → 5,41′.
        let a = RefractionModel::Standard.atmosphere();
        assert!((a.astronomical_refraction_deg(0.0) * 60.0 - 28.98).abs() < 0.02);
        assert!((a.astronomical_refraction_deg(10.0) * 60.0 - 5.408).abs() < 0.02);
        assert_eq!(a.terrain_k, 0.13);
    }

    #[test]
    fn geometric_has_no_refraction_and_no_band() {
        let a = RefractionModel::Geometric.atmosphere();
        assert_eq!(a.apparent_elevation_deg(0.3), 0.3);
        assert_eq!(a.terrain_k, 0.0);
        assert!(RefractionModel::Geometric.band().is_none());
    }

    #[test]
    fn manual_with_standard_values_equals_standard() {
        let m = RefractionModel::Manual {
            pressure_hpa: 1010.0,
            temperature_c: 10.0,
            terrain_k: 0.13,
        };
        let (a, b) = (m.atmosphere(), Atmosphere::standard());
        assert!((a.astronomical_scale - b.astronomical_scale).abs() < 1e-15);
        assert_eq!(a.terrain_k, b.terrain_k);
    }

    #[test]
    fn cold_high_pressure_refracts_more() {
        let cold = RefractionModel::Manual {
            pressure_hpa: 1030.0,
            temperature_c: -10.0,
            terrain_k: 0.13,
        }
        .atmosphere();
        // Faktor (1030/1010)·(283/263) = 1,0974
        assert!((cold.astronomical_scale - 1030.0 / 1010.0 * 283.0 / 263.0).abs() < 1e-12);
        assert!(cold.astronomical_refraction_deg(1.0) > Atmosphere::standard().astronomical_refraction_deg(1.0));
    }

    #[test]
    fn band_brackets_the_model() {
        let b = RefractionModel::Standard.band().expect("Band");
        assert!((b.low.terrain_k - 0.23).abs() < 1e-12);
        assert!((b.high.terrain_k - 0.03).abs() < 1e-12);
        assert!((b.low.astronomical_scale - 0.8).abs() < 1e-12);
        assert!((b.high.astronomical_scale - 1.2).abs() < 1e-12);
        let extreme = RefractionModel::Manual {
            pressure_hpa: 1010.0,
            temperature_c: 10.0,
            terrain_k: 0.95,
        }
        .band()
        .expect("Band");
        assert_eq!(extreme.low.terrain_k, 1.0);
    }

    #[test]
    fn manual_values_are_validated() {
        let bad = |p, t, k| {
            RefractionModel::Manual {
                pressure_hpa: p,
                temperature_c: t,
                terrain_k: k,
            }
            .validate()
            .is_err()
        };
        assert!(bad(300.0, 10.0, 0.13));
        assert!(bad(1010.0, 80.0, 0.13));
        assert!(bad(1010.0, 10.0, 2.0));
        assert!(bad(f64::NAN, 10.0, 0.13));
        assert!(!bad(850.0, -5.0, 0.2));
    }

    #[test]
    fn json_form_is_stable() {
        let m: RefractionModel =
            serde_json::from_str(r#"{"kind":"MANUAL","pressureHpa":850,"temperatureC":-5,"terrainK":0.2}"#)
                .expect("JSON");
        assert_eq!(
            m,
            RefractionModel::Manual {
                pressure_hpa: 850.0,
                temperature_c: -5.0,
                terrain_k: 0.2
            }
        );
        assert_eq!(
            serde_json::to_string(&RefractionModel::Standard).expect("json"),
            r#"{"kind":"STANDARD"}"#
        );
        // Unbekannte Felder im manuellen Modell werden abgewiesen (Zod prüft zusätzlich streng).
        assert!(serde_json::from_str::<RefractionModel>(
            r#"{"kind":"MANUAL","pressureHpa":850,"temperatureC":-5,"terrainK":0.2,"x":1}"#
        )
        .is_err());
    }
}
