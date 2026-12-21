//! Geodätische Messungen zwischen zwei Punkten (GEO-003).
//!
//! * **Geodätische Distanz und Azimute** auf dem WGS84-Ellipsoid: Inverse Aufgabe nach
//!   T. Vincenty (1975), «Direct and inverse solutions of geodesics on the ellipsoid with
//!   application of nested equations», Survey Review 23(176). Genauigkeit ≈ 0,5 mm; für nahezu
//!   antipodische Punkte konvergiert das Verfahren nicht (Fehler `E_CONVERGENCE`), in Europa
//!   ist das ausgeschlossen.
//! * **Schrägdistanz, Höhenunterschied, Höhenwinkel**: gerade Verbindung im Raum (ECEF) und
//!   lokales Horizontsystem (ENU) des Startpunkts, mit den Höhen beider Punkte.
//! * **Scheinbarer Höhenwinkel** optional mit terrestrischer Refraktion k·s/(2R).
//!
//! Eingaben: Breite/Länge in Grad (WGS84), Höhen in Metern über demselben Bezug.
//! Ausgaben: Meter und Grad; Azimut ab Nord im Uhrzeigersinn, 0…360°.

use pp_core::coords::ecef::geodetic_to_ecef;
use pp_core::coords::ellipsoid::WGS84;
use pp_core::coords::enu::ecef_delta_to_enu;
use pp_core::coords::GeodeticPosition;
use pp_core::geoid::{geoid_offset_m, is_transformed};
use pp_core::provenance::{
    units_map, CalculationResult, MethodInfo, Uncertainty, Warning, WarningCode, CALCULATION_RESULT_SCHEMA_VERSION,
};
use pp_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

use crate::IMPLEMENTATION_VERSION;

/// Lösung der inversen geodätischen Aufgabe.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Geodesic {
    /// Länge der Geodäte auf dem Ellipsoid [m].
    pub distance_m: f64,
    /// Azimut am Startpunkt [°], 0…360. Bei identischen Punkten 0.
    pub azimuth_deg: f64,
    /// Azimut am Endpunkt in Vorwärtsrichtung [°], 0…360. Bei identischen Punkten 0.
    pub reverse_azimuth_deg: f64,
}

const MAX_ITERATIONS: usize = 200;

/// Inverse Aufgabe nach Vincenty auf WGS84 (Höhen werden ignoriert).
pub fn geodesic_inverse(lat1_deg: f64, lon1_deg: f64, lat2_deg: f64, lon2_deg: f64) -> CoreResult<Geodesic> {
    for (v, field) in [
        (lat1_deg, "lat1Deg"),
        (lon1_deg, "lon1Deg"),
        (lat2_deg, "lat2Deg"),
        (lon2_deg, "lon2Deg"),
    ] {
        if !v.is_finite() {
            return Err(CoreError::NonFiniteValue { field });
        }
    }
    let a = WGS84.a;
    let f = WGS84.flattening();
    let b = WGS84.b();
    let l = (lon2_deg - lon1_deg).to_radians();
    let u1 = ((1.0 - f) * lat1_deg.to_radians().tan()).atan();
    let u2 = ((1.0 - f) * lat2_deg.to_radians().tan()).atan();
    let (sin_u1, cos_u1) = u1.sin_cos();
    let (sin_u2, cos_u2) = u2.sin_cos();

    let mut lambda = l;
    let mut converged = false;
    let (mut sin_sigma, mut cos_sigma, mut sigma) = (0.0, 0.0, 0.0);
    let (mut cos2_alpha, mut cos_2sigma_m) = (0.0, 0.0);
    for _ in 0..MAX_ITERATIONS {
        let (sin_lambda, cos_lambda) = lambda.sin_cos();
        sin_sigma = (cos_u2 * sin_lambda).hypot(cos_u1 * sin_u2 - sin_u1 * cos_u2 * cos_lambda);
        if sin_sigma == 0.0 {
            // Identische Punkte.
            return Ok(Geodesic {
                distance_m: 0.0,
                azimuth_deg: 0.0,
                reverse_azimuth_deg: 0.0,
            });
        }
        cos_sigma = sin_u1 * sin_u2 + cos_u1 * cos_u2 * cos_lambda;
        sigma = sin_sigma.atan2(cos_sigma);
        let sin_alpha = cos_u1 * cos_u2 * sin_lambda / sin_sigma;
        cos2_alpha = 1.0 - sin_alpha * sin_alpha;
        // Auf dem Äquator ist cos²α = 0 und cos2σm unbestimmt; Vincenty setzt dann 0.
        cos_2sigma_m = if cos2_alpha == 0.0 {
            0.0
        } else {
            cos_sigma - 2.0 * sin_u1 * sin_u2 / cos2_alpha
        };
        let c = f / 16.0 * cos2_alpha * (4.0 + f * (4.0 - 3.0 * cos2_alpha));
        let previous = lambda;
        lambda = l
            + (1.0 - c)
                * f
                * sin_alpha
                * (sigma + c * sin_sigma * (cos_2sigma_m + c * cos_sigma * (-1.0 + 2.0 * cos_2sigma_m.powi(2))));
        if (lambda - previous).abs() < 1e-12 {
            converged = true;
            break;
        }
    }
    if !converged {
        return Err(CoreError::ConvergenceFailure {
            method: "Vincenty (inverse geodätische Aufgabe)",
        });
    }
    let u_sq = cos2_alpha * (a * a - b * b) / (b * b);
    let big_a = 1.0 + u_sq / 16_384.0 * (4096.0 + u_sq * (-768.0 + u_sq * (320.0 - 175.0 * u_sq)));
    let big_b = u_sq / 1024.0 * (256.0 + u_sq * (-128.0 + u_sq * (74.0 - 47.0 * u_sq)));
    let delta_sigma = big_b
        * sin_sigma
        * (cos_2sigma_m
            + big_b / 4.0
                * (cos_sigma * (-1.0 + 2.0 * cos_2sigma_m.powi(2))
                    - big_b / 6.0
                        * cos_2sigma_m
                        * (-3.0 + 4.0 * sin_sigma.powi(2))
                        * (-3.0 + 4.0 * cos_2sigma_m.powi(2))));
    let distance_m = b * big_a * (sigma - delta_sigma);
    let (sin_lambda, cos_lambda) = lambda.sin_cos();
    let azimuth = (cos_u2 * sin_lambda).atan2(cos_u1 * sin_u2 - sin_u1 * cos_u2 * cos_lambda);
    let reverse = (cos_u1 * sin_lambda).atan2(-sin_u1 * cos_u2 + cos_u1 * sin_u2 * cos_lambda);
    Ok(Geodesic {
        distance_m,
        azimuth_deg: azimuth.to_degrees().rem_euclid(360.0),
        reverse_azimuth_deg: reverse.to_degrees().rem_euclid(360.0),
    })
}

/// Messung von einem Standort zu einem Punkt (GEO-003).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Measurement {
    /// Geodätische Distanz auf dem Ellipsoid [m].
    pub geodesic_distance_m: f64,
    /// Azimut der Geodäte am Standort [°].
    pub azimuth_deg: f64,
    /// Azimut der Geodäte am Ziel in Vorwärtsrichtung [°].
    pub reverse_azimuth_deg: f64,
    /// Höhe Ziel − Höhe Standort [m].
    pub height_difference_m: f64,
    /// Gerade Verbindung im Raum [m].
    pub slant_distance_m: f64,
    /// Höhenwinkel ohne Refraktion [°].
    pub elevation_geometric_deg: f64,
    /// Höhenwinkel mit terrestrischer Refraktion [°].
    pub elevation_apparent_deg: f64,
    /// Verwendeter Refraktionskoeffizient.
    pub refraction_coefficient: f64,
}

/// Misst Distanz, Azimut, Höhenunterschied, Schrägdistanz und Höhenwinkel.
///
/// Beide Höhen müssen denselben Bezug haben. Orthometrische Höhen (z. B. EGM2008) werden ohne
/// Geoidmodell wie ellipsoidische behandelt (Warnung `HEIGHT_NOT_TRANSFORMED`).
pub fn measure(
    from: &GeodeticPosition,
    to: &GeodeticPosition,
    refraction_coefficient: f64,
) -> CoreResult<CalculationResult<Measurement>> {
    if from.height.reference != to.height.reference {
        return Err(CoreError::HeightReferenceMismatch {
            reference: to.height.reference.as_str(),
            reason: "Start und Ziel müssen denselben Höhenbezug haben",
        });
    }
    if !refraction_coefficient.is_finite() {
        return Err(CoreError::NonFiniteValue {
            field: "refractionCoefficient",
        });
    }
    let (lat1, lon1) = (from.latitude().radians(), from.longitude().radians());
    let (lat2, lon2) = (to.latitude().radians(), to.longitude().radians());
    let g = geodesic_inverse(
        lat1.to_degrees(),
        lon1.to_degrees(),
        lat2.to_degrees(),
        lon2.to_degrees(),
    )?;
    let ellipsoidal = |p: &GeodeticPosition, lat: f64, lon: f64| {
        p.height.meters + geoid_offset_m(p.height.reference, lat.to_degrees(), lon.to_degrees())
    };
    let p1 = geodetic_to_ecef(lat1, lon1, ellipsoidal(from, lat1, lon1), &WGS84);
    let p2 = geodetic_to_ecef(lat2, lon2, ellipsoidal(to, lat2, lon2), &WGS84);
    let enu = ecef_delta_to_enu(p2 - p1, lat1, lon1);
    let slant = enu.range();
    let elevation = if slant > 0.0 { enu.elevation().degrees() } else { 0.0 };
    let horizontal = enu.east.hypot(enu.north);
    let refraction = (refraction_coefficient * horizontal / (2.0 * gaussian_radius(lat1))).to_degrees();

    let mut warnings = Vec::new();
    let reference = from.height.reference;
    if !(is_transformed(reference, lat1.to_degrees(), lon1.to_degrees())
        && is_transformed(reference, lat2.to_degrees(), lon2.to_degrees()))
    {
        warnings.push(Warning::new(
            WarningCode::HeightNotTransformed,
            "Orthometrische Höhen ohne Geoidmodell als ellipsoidisch behandelt (Wirkung siehe Test T-04b).",
        ));
    }
    Ok(CalculationResult {
        schema_version: CALCULATION_RESULT_SCHEMA_VERSION,
        value: Measurement {
            geodesic_distance_m: g.distance_m,
            azimuth_deg: g.azimuth_deg,
            reverse_azimuth_deg: g.reverse_azimuth_deg,
            height_difference_m: to.height.meters - from.height.meters,
            slant_distance_m: slant,
            elevation_geometric_deg: elevation,
            elevation_apparent_deg: elevation + refraction,
            refraction_coefficient,
        },
        units: units_map(&[
            ("geodesicDistanceM", "m"),
            ("azimuthDeg", "deg"),
            ("reverseAzimuthDeg", "deg"),
            ("heightDifferenceM", "m"),
            ("slantDistanceM", "m"),
            ("elevationGeometricDeg", "deg"),
            ("elevationApparentDeg", "deg"),
        ]),
        method: MethodInfo {
            id: "geo.measure.vincenty-ecef".into(),
            description:
                "Geodäte nach Vincenty (1975) auf WGS84; Schrägdistanz/Höhenwinkel über ECEF/ENU; Refraktion k·s/(2R)"
                    .into(),
            implementation_version: IMPLEMENTATION_VERSION.into(),
        },
        sources: Vec::new(),
        uncertainty: Uncertainty::bounded(
            0.001,
            "m",
            "Rechengenauigkeit der Geodäte (Vincenty ≈ 0,5 mm); Eingabekoordinaten und Höhen nicht enthalten",
        ),
        warnings,
        calculated_at: None,
    })
}

/// Gausscher Krümmungsradius √(M·N) [m].
fn gaussian_radius(lat_rad: f64) -> f64 {
    let e2 = WGS84.e2();
    let w2 = 1.0 - e2 * lat_rad.sin().powi(2);
    let n = WGS84.a / w2.sqrt();
    let m = WGS84.a * (1.0 - e2) / (w2 * w2.sqrt());
    (m * n).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_points_have_zero_distance() {
        let g = geodesic_inverse(46.6, 7.9, 46.6, 7.9).expect("Geodäte");
        assert_eq!(g.distance_m, 0.0);
    }

    #[test]
    fn quarter_meridian_matches_known_length() {
        // Meridianquadrant WGS84: 10 001 965,729 m (Lehrbuchwert).
        let g = geodesic_inverse(0.0, 0.0, 90.0, 0.0).expect("Geodäte");
        assert!((g.distance_m - 10_001_965.729).abs() < 0.001, "{}", g.distance_m);
        assert!(g.azimuth_deg.abs() < 1e-9);
    }

    #[test]
    fn non_finite_input_is_rejected() {
        assert!(geodesic_inverse(f64::NAN, 0.0, 1.0, 1.0).is_err());
    }
}
