//! Geländehorizont: höchster Höhenwinkel des Geländes je Azimut (Grundlage des 2D-Suchers, ADR-0009).
//!
//! Für jeden Azimut wird ein Strahl über das Höhenmodell gelegt (Kugelnäherung mit dem Gaussschen
//! Krümmungsradius für die Lage der Abtastpunkte, exakte Ellipsoid-Geometrie für den Höhenwinkel).
//! Refraktion: Höhenwinkel + k·s/(2R). Die Schrittweite wächst mit der Entfernung (mindestens die
//! Rasterweite, sonst 0,15 % der Entfernung), damit die Winkelauflösung etwa gleich bleibt.

use crate::dem::ElevationModel;
use crate::IMPLEMENTATION_VERSION;
use pp_core::coords::ecef::geodetic_to_ecef;
use pp_core::coords::ellipsoid::WGS84;
use pp_core::coords::enu::ecef_delta_to_enu;
use pp_core::coords::GeodeticPosition;
use pp_core::provenance::{
    units_map, CalculationResult, MethodInfo, Uncertainty, Warning, WarningCode, CALCULATION_RESULT_SCHEMA_VERSION,
};
use pp_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

/// Höchstzahl Azimute pro Aufruf.
pub const MAX_AZIMUTHS: usize = 3_600;

/// Ein Punkt des Horizonts.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HorizonPoint {
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Höhenwinkel der Horizontlinie [°] (mit Refraktion). −90°, wenn kein Gelände über dem Strahl liegt.
    pub elevation_deg: f64,
    /// Entfernung des horizontbildenden Geländepunkts [m].
    pub distance_m: f64,
    /// Bis zu dieser Entfernung lagen Höhendaten vor [m].
    pub coverage_m: f64,
}

/// Horizontprofil.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HorizonProfile {
    /// Punkte in Azimut-Reihenfolge.
    pub points: Vec<HorizonPoint>,
    /// Maximale Suchdistanz [m].
    pub max_distance_m: f64,
    /// `true`, wenn für alle Azimute bis zur maximalen Distanz Höhendaten vorlagen.
    pub complete: bool,
}

fn gaussian_radius(lat_rad: f64) -> f64 {
    let e2 = WGS84.e2();
    let w2 = 1.0 - e2 * lat_rad.sin().powi(2);
    let n = WGS84.a / w2.sqrt();
    let m = WGS84.a * (1.0 - e2) / (w2 * w2.sqrt());
    (m * n).sqrt()
}

/// Höhenwinkel des Geländehorizonts für einen Azimut.
fn horizon_for(
    camera: &GeodeticPosition,
    dem: &dyn ElevationModel,
    azimuth_rad: f64,
    max_distance_m: f64,
    k: f64,
) -> CoreResult<HorizonPoint> {
    let (lat1, lon1) = (camera.latitude().radians(), camera.longitude().radians());
    let r = gaussian_radius(lat1);
    let origin = geodetic_to_ecef(lat1, lon1, camera.height.meters, &WGS84);
    let spacing = dem.ground_spacing_m().max(1.0);
    let (sin_az, cos_az) = azimuth_rad.sin_cos();
    let (sin_lat1, cos_lat1) = lat1.sin_cos();

    let mut best = HorizonPoint {
        azimuth_deg: azimuth_rad.to_degrees().rem_euclid(360.0),
        elevation_deg: -90.0,
        distance_m: 0.0,
        coverage_m: 0.0,
    };
    let mut s = spacing;
    while s <= max_distance_m {
        let delta = s / r;
        let (sin_d, cos_d) = delta.sin_cos();
        let sin_lat2 = sin_lat1 * cos_d + cos_lat1 * sin_d * cos_az;
        let lat2 = sin_lat2.clamp(-1.0, 1.0).asin();
        let lon2 = lon1 + (sin_az * sin_d * cos_lat1).atan2(cos_d - sin_lat1 * sin_lat2);
        let Some(h) = dem.elevation_m(lat2.to_degrees(), lon2.to_degrees())? else {
            return Ok(best);
        };
        let p = geodetic_to_ecef(lat2, lon2, h, &WGS84);
        let enu = ecef_delta_to_enu(p - origin, lat1, lon1);
        let horizontal = enu.east.hypot(enu.north);
        let elevation = enu.up.atan2(horizontal) + k * horizontal / (2.0 * r);
        let elevation_deg = elevation.to_degrees();
        if elevation_deg > best.elevation_deg {
            best.elevation_deg = elevation_deg;
            best.distance_m = s;
        }
        best.coverage_m = s;
        s += spacing.max(s * 0.0015);
    }
    best.coverage_m = max_distance_m;
    Ok(best)
}

/// Berechnet den Geländehorizont von `camera` (absolute Höhe, gleicher Höhenbezug wie `dem`)
/// für Azimute von `from_deg` bis `to_deg` (im Uhrzeigersinn, auch über Nord) mit Schritt `step_deg`.
pub fn horizon_profile(
    camera: &GeodeticPosition,
    dem: &dyn ElevationModel,
    from_deg: f64,
    to_deg: f64,
    step_deg: f64,
    max_distance_m: f64,
    refraction_coefficient: f64,
) -> CoreResult<CalculationResult<HorizonProfile>> {
    if camera.height.reference != dem.vertical_reference() {
        return Err(CoreError::HeightReferenceMismatch {
            reference: camera.height.reference.as_str(),
            reason: "Kamera und Höhenmodell müssen denselben Höhenbezug haben",
        });
    }
    for (v, f) in [
        (from_deg, "fromDeg"),
        (to_deg, "toDeg"),
        (step_deg, "stepDeg"),
        (max_distance_m, "maxDistanceM"),
        (refraction_coefficient, "refractionCoefficient"),
    ] {
        if !v.is_finite() {
            return Err(CoreError::NonFiniteValue { field: f });
        }
    }
    if step_deg <= 0.0 || !(100.0..=300_000.0).contains(&max_distance_m) {
        return Err(CoreError::ValueOutOfRange {
            field: "horizon",
            reason: "Schritt > 0°, Distanz 100 m bis 300 km",
        });
    }
    let span = (to_deg - from_deg).rem_euclid(360.0);
    let span = if span == 0.0 && to_deg != from_deg { 360.0 } else { span };
    let count = (span / step_deg).floor() as usize + 1;
    if count > MAX_AZIMUTHS {
        return Err(CoreError::ValueOutOfRange {
            field: "stepDeg",
            reason: "zu viele Azimute (max. 3600)",
        });
    }
    let mut points = Vec::with_capacity(count);
    for i in 0..count {
        let az = (from_deg + i as f64 * step_deg).to_radians();
        points.push(horizon_for(camera, dem, az, max_distance_m, refraction_coefficient)?);
    }
    let complete = points.iter().all(|p| p.coverage_m >= max_distance_m);
    let mut warnings = Vec::new();
    if !complete {
        warnings.push(Warning::new(
            WarningCode::IncompleteData,
            "Für einzelne Richtungen fehlen Höhendaten vor der maximalen Distanz; der Horizont kann dort zu tief sein.",
        ));
    }
    if !camera.height.reference.is_ellipsoidal() {
        warnings.push(Warning::new(
            WarningCode::HeightNotTransformed,
            "Orthometrische Höhen ohne Geoidmodell als ellipsoidisch behandelt; Geoidneigung vernachlässigt.",
        ));
    }
    Ok(CalculationResult {
        schema_version: CALCULATION_RESULT_SCHEMA_VERSION,
        value: HorizonProfile {
            points,
            max_distance_m,
            complete,
        },
        units: units_map(&[
            ("points[].azimuthDeg", "deg"),
            ("points[].elevationDeg", "deg"),
            ("points[].distanceM", "m"),
            ("maxDistanceM", "m"),
        ]),
        method: MethodInfo {
            id: "geo.horizon.ray-march".into(),
            description: "Strahl je Azimut über das Höhenmodell, wachsende Schrittweite, Refraktion k·s/(2R)".into(),
            implementation_version: IMPLEMENTATION_VERSION.into(),
        },
        sources: vec![dem.source()],
        uncertainty: Uncertainty::unknown(
            "Abhängig von Rasterweite und Genauigkeit des Höhenmodells (Oberflächenmodell: inkl. Wald/Gebäude) und der Refraktion",
        ),
        warnings,
        calculated_at: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pp_core::coords::{Height, VerticalReference};
    use pp_core::provenance::DataSourceRef;

    /// Flaches Gelände mit einem 1000 m hohen Ring in 10 km Entfernung um (46,5° N, 8° E).
    struct Ring;
    impl ElevationModel for Ring {
        fn elevation_m(&self, lat: f64, lon: f64) -> CoreResult<Option<f64>> {
            let dy = (lat - 46.5).to_radians() * 6_367_000.0;
            let dx = (lon - 8.0).to_radians() * 6_389_000.0 * 46.5_f64.to_radians().cos();
            let d = dx.hypot(dy);
            Ok(Some(if (9_900.0..=10_100.0).contains(&d) {
                1_000.0
            } else {
                0.0
            }))
        }
        fn vertical_reference(&self) -> VerticalReference {
            VerticalReference::EllipsoidWgs84
        }
        fn ground_spacing_m(&self) -> f64 {
            20.0
        }
        fn source(&self) -> DataSourceRef {
            DataSourceRef {
                id: "synthetic-test-data".into(),
                version: "horizon-ring".into(),
            }
        }
    }

    #[test]
    fn ring_gives_constant_horizon() {
        let cam = GeodeticPosition::from_degrees(
            46.5,
            8.0,
            Height::new(0.0, VerticalReference::EllipsoidWgs84).expect("Höhe"),
        )
        .expect("Pos");
        let res = horizon_profile(&cam, &Ring, 350.0, 10.0, 5.0, 20_000.0, 0.0).expect("Horizont");
        assert_eq!(res.value.points.len(), 5);
        // Nächster Ringrand ≈ 9 900 m: atan((1000 − d²/2R)/d)
        let d: f64 = 9_900.0;
        let expected = ((1_000.0 - d * d / (2.0 * 6_378_000.0)) / d).atan().to_degrees();
        for p in &res.value.points {
            assert!((p.elevation_deg - expected).abs() < 0.05, "{p:?} vs {expected}");
            assert!((9_850.0..=10_150.0).contains(&p.distance_m));
        }
        assert!((res.value.points[0].azimuth_deg - 350.0).abs() < 1e-9);
        assert!(res.value.points[4].azimuth_deg.abs() < 1e-6 || (res.value.points[4].azimuth_deg - 10.0).abs() < 1e-6);
        assert!(res.value.complete);
    }

    #[test]
    fn refraction_raises_horizon() {
        let cam = GeodeticPosition::from_degrees(
            46.5,
            8.0,
            Height::new(0.0, VerticalReference::EllipsoidWgs84).expect("Höhe"),
        )
        .expect("Pos");
        let a = horizon_profile(&cam, &Ring, 0.0, 0.0, 1.0, 20_000.0, 0.0)
            .expect("ok")
            .value
            .points[0];
        let b = horizon_profile(&cam, &Ring, 0.0, 0.0, 1.0, 20_000.0, 0.13)
            .expect("ok")
            .value
            .points[0];
        let lift = (0.13 * a.distance_m / (2.0 * 6_378_000.0)).to_degrees();
        assert!((b.elevation_deg - a.elevation_deg - lift).abs() < 0.002);
    }
}
