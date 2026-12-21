//! Geländehorizont: höchster Höhenwinkel des Geländes je Azimut (Grundlage des 2D-Suchers, ADR-0009).
//!
//! Für jeden Azimut wird ein Strahl über das Höhenmodell gelegt (Kugelnäherung mit dem Gaussschen
//! Krümmungsradius für die Lage der Abtastpunkte, exakte Ellipsoid-Geometrie für den Höhenwinkel).
//! Refraktion: Höhenwinkel + k·s/(2R). Die Schrittweite wächst mit der Entfernung (mindestens die
//! Rasterweite, sonst 0,15 % der Entfernung), damit die Winkelauflösung etwa gleich bleibt.

use crate::dem::ElevationModel;
use crate::IMPLEMENTATION_VERSION;
use pp_core::atmosphere::RefractionModel;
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

/// Höhenwinkel des Geländehorizonts für einen Azimut, gleichzeitig für mehrere Refraktionskoeffizienten
/// (ein Strahl, eine Höhenabfrage je Schritt; der horizontbildende Punkt kann je k ein anderer sein).
fn horizon_for(
    camera: &GeodeticPosition,
    dem: &dyn ElevationModel,
    azimuth_rad: f64,
    max_distance_m: f64,
    ks: &[f64],
) -> CoreResult<Vec<HorizonPoint>> {
    let (lat1, lon1) = (camera.latitude().radians(), camera.longitude().radians());
    let r = gaussian_radius(lat1);
    let reference = camera.height.reference;
    let eye = camera.height.meters + geoid_offset_m(reference, lat1.to_degrees(), lon1.to_degrees());
    let origin = geodetic_to_ecef(lat1, lon1, eye, &WGS84);
    let spacing = dem.ground_spacing_m().max(1.0);
    let (sin_az, cos_az) = azimuth_rad.sin_cos();
    let (sin_lat1, cos_lat1) = lat1.sin_cos();

    let empty = HorizonPoint {
        azimuth_deg: azimuth_rad.to_degrees().rem_euclid(360.0),
        elevation_deg: -90.0,
        distance_m: 0.0,
        coverage_m: 0.0,
    };
    let mut best = vec![empty; ks.len()];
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
        let h = h + geoid_offset_m(reference, lat2.to_degrees(), lon2.to_degrees());
        let p = geodetic_to_ecef(lat2, lon2, h, &WGS84);
        let enu = ecef_delta_to_enu(p - origin, lat1, lon1);
        let horizontal = enu.east.hypot(enu.north);
        let geometric = enu.up.atan2(horizontal);
        for (b, k) in best.iter_mut().zip(ks) {
            let elevation_deg = (geometric + k * horizontal / (2.0 * r)).to_degrees();
            if elevation_deg > b.elevation_deg {
                b.elevation_deg = elevation_deg;
                b.distance_m = s;
            }
            b.coverage_m = s;
        }
        s += spacing.max(s * 0.0015);
    }
    for b in &mut best {
        b.coverage_m = max_distance_m;
    }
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
        let mut p = horizon_for(camera, dem, az, max_distance_m, &[refraction_coefficient])?;
        points.push(p.remove(0));
    }
    let complete = points.iter().all(|p| p.coverage_m >= max_distance_m);
    let mut warnings = Vec::new();
    if !complete {
        warnings.push(Warning::new(
            WarningCode::IncompleteData,
            "Für einzelne Richtungen fehlen Höhendaten vor der maximalen Distanz; der Horizont kann dort zu tief sein.",
        ));
    }
    if !is_transformed(
        camera.height.reference,
        camera.latitude().radians().to_degrees(),
        camera.longitude().radians().to_degrees(),
    ) {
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

/// Punkt der 360°-Horizontmaske (TER-003) mit Unsicherheitsband der terrestrischen Refraktion.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HorizonMaskPoint {
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Höhenwinkel der Geländekante im gewählten Modell [°]; −90°, wenn kein Gelände über dem Strahl liegt.
    pub elevation_deg: f64,
    /// Entfernung des horizontbildenden Geländepunkts [m].
    pub distance_m: f64,
    /// Bis zu dieser Entfernung lagen Höhendaten vor [m].
    pub coverage_m: f64,
    /// Tiefster und höchster Höhenwinkel im Unsicherheitsband [°] (`None` beim geometrischen Modell).
    pub elevation_band_deg: Option<[f64; 2]>,
}

/// 360°-Horizontmaske um den Beobachter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HorizonMask {
    /// Punkte von 0° bis 360° − Schritt.
    pub points: Vec<HorizonMaskPoint>,
    /// Azimutschritt [°].
    pub step_deg: f64,
    /// Maximale Suchdistanz [m].
    pub max_distance_m: f64,
    /// `true`, wenn für alle Azimute bis zur Suchdistanz Höhendaten vorlagen.
    pub complete: bool,
    /// Verwendetes Refraktionsmodell.
    pub refraction: RefractionModel,
}

/// Winkelaufgelöste Horizontmaske rund um `camera` (TER-003) im Refraktionsmodell `model` (TER-005).
/// Jeder Strahl wird einmal abgetastet und für das Modell und die Grenzfälle des Bands ausgewertet.
pub fn horizon_mask(
    camera: &GeodeticPosition,
    dem: &dyn ElevationModel,
    step_deg: f64,
    max_distance_m: f64,
    model: RefractionModel,
) -> CoreResult<CalculationResult<HorizonMask>> {
    let model = model.validate()?;
    if camera.height.reference != dem.vertical_reference() {
        return Err(CoreError::HeightReferenceMismatch {
            reference: camera.height.reference.as_str(),
            reason: "Kamera und Höhenmodell müssen denselben Höhenbezug haben",
        });
    }
    if !step_deg.is_finite() || !max_distance_m.is_finite() {
        return Err(CoreError::NonFiniteValue { field: "horizonMask" });
    }
    if !(0.05..=10.0).contains(&step_deg) || !(100.0..=300_000.0).contains(&max_distance_m) {
        return Err(CoreError::ValueOutOfRange {
            field: "horizonMask",
            reason: "Schritt 0,05° bis 10°, Distanz 100 m bis 300 km",
        });
    }
    let count = (360.0 / step_deg).round() as usize;
    let atmosphere = model.atmosphere();
    let band = model.band();
    let ks: Vec<f64> = match band {
        Some(b) => vec![atmosphere.terrain_k, b.high.terrain_k, b.low.terrain_k],
        None => vec![atmosphere.terrain_k],
    };
    let mut points = Vec::with_capacity(count);
    for i in 0..count {
        let az = i as f64 * 360.0 / count as f64;
        let rays = horizon_for(camera, dem, az.to_radians(), max_distance_m, &ks)?;
        let p = rays[0];
        points.push(HorizonMaskPoint {
            azimuth_deg: az,
            elevation_deg: p.elevation_deg,
            distance_m: p.distance_m,
            coverage_m: p.coverage_m,
            elevation_band_deg: (rays.len() == 3).then(|| [rays[1].elevation_deg, rays[2].elevation_deg]),
        });
    }
    let complete = points.iter().all(|p| p.coverage_m >= max_distance_m);
    let mut warnings = Vec::new();
    if !complete {
        warnings.push(Warning::new(
            WarningCode::IncompleteData,
            "Für einzelne Richtungen fehlen Höhendaten vor der maximalen Distanz; der Horizont kann dort zu tief sein.",
        ));
    }
    if !is_transformed(
        camera.height.reference,
        camera.latitude().radians().to_degrees(),
        camera.longitude().radians().to_degrees(),
    ) {
        warnings.push(Warning::new(
            WarningCode::HeightNotTransformed,
            "Orthometrische Höhen ohne Geoidmodell als ellipsoidisch behandelt; Geoidneigung vernachlässigt.",
        ));
    }
    if model == RefractionModel::Geometric {
        warnings.push(Warning::new(
            WarningCode::NoRefraction,
            "Geometrisches Modell: Geländekanten ohne Refraktion (k = 0), kein Unsicherheitsband.",
        ));
    }
    Ok(CalculationResult {
        schema_version: CALCULATION_RESULT_SCHEMA_VERSION,
        value: HorizonMask {
            points,
            step_deg: 360.0 / count as f64,
            max_distance_m,
            complete,
            refraction: model,
        },
        units: units_map(&[
            ("points[].azimuthDeg", "deg"),
            ("points[].elevationDeg", "deg"),
            ("points[].elevationBandDeg", "deg"),
            ("points[].distanceM", "m"),
            ("maxDistanceM", "m"),
        ]),
        method: MethodInfo {
            id: "geo.horizon-mask.ray-march".into(),
            description: format!(
                "360°-Strahlen über das Höhenmodell, Refraktion k·s/(2R); Modell {}; Band k ± {}",
                model.describe(),
                pp_core::atmosphere::BAND_TERRAIN_K_DELTA
            ),
            implementation_version: IMPLEMENTATION_VERSION.into(),
        },
        sources: vec![dem.source()],
        uncertainty: Uncertainty::unknown(
            "Abhängig von Rasterweite und Genauigkeit des Höhenmodells (Oberflächenmodell: inkl. Wald/Gebäude); Refraktion als Band",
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

    /// Kegelberg (SYNTHETISCH): Spitze 2 000 m bei (46,6° N, 8,0° E), Basisradius 3 km, sonst 0 m.
    struct Cone;
    const PEAK: (f64, f64, f64) = (46.6, 8.0, 2_000.0);
    impl ElevationModel for Cone {
        fn elevation_m(&self, lat: f64, lon: f64) -> CoreResult<Option<f64>> {
            let dy = (lat - PEAK.0).to_radians() * 6_367_000.0;
            let dx = (lon - PEAK.1).to_radians() * 6_389_000.0 * PEAK.0.to_radians().cos();
            Ok(Some((PEAK.2 * (1.0 - dx.hypot(dy) / 3_000.0)).max(0.0)))
        }
        fn vertical_reference(&self) -> VerticalReference {
            VerticalReference::EllipsoidWgs84
        }
        fn ground_spacing_m(&self) -> f64 {
            10.0
        }
        fn source(&self) -> DataSourceRef {
            DataSourceRef {
                id: "synthetic-test-data".into(),
                version: "horizon-cone".into(),
            }
        }
    }

    /// TER-003 Winkeltest: Die 360°-Maske zeigt den Kegel in der Richtung und unter dem Höhenwinkel,
    /// die die Geometrie Kamera → Spitze ergibt (ECEF/ENU, unabhängig vom Strahlverfahren).
    #[test]
    fn mask_finds_synthetic_peak_direction_and_angle() {
        let cam = GeodeticPosition::from_degrees(
            46.5,
            7.95,
            Height::new(500.0, VerticalReference::EllipsoidWgs84).expect("Höhe"),
        )
        .expect("Pos");
        let res = horizon_mask(&cam, &Cone, 0.1, 30_000.0, RefractionModel::Geometric).expect("Maske");
        assert_eq!(res.value.points.len(), 3_600);
        assert!(res.value.complete);
        let top = res
            .value
            .points
            .iter()
            .max_by(|a, b| a.elevation_deg.total_cmp(&b.elevation_deg))
            .expect("Punkte");
        let (lat, lon) = (cam.latitude().radians(), cam.longitude().radians());
        let o = geodetic_to_ecef(lat, lon, 500.0, &WGS84);
        let p = geodetic_to_ecef(PEAK.0.to_radians(), PEAK.1.to_radians(), PEAK.2, &WGS84);
        let enu = ecef_delta_to_enu(p - o, lat, lon);
        let (az, el) = (enu.azimuth().degrees(), enu.elevation().degrees());
        assert!(
            (top.azimuth_deg - az).abs() <= 0.06,
            "Azimut {} vs {az}",
            top.azimuth_deg
        );
        // Abtastung 10 m bzw. 0,15 % der Distanz: Spitze höchstens um eine Rastermasche verfehlt.
        assert!(
            (top.elevation_deg - el).abs() < 0.03,
            "Höhe {} vs {el}",
            top.elevation_deg
        );
        assert!(top.elevation_band_deg.is_none());
        // Rückseite: kein Gelände über dem Strahl
        let back = res
            .value
            .points
            .iter()
            .find(|p| (p.azimuth_deg - 180.0).abs() < 1e-9)
            .expect("Süd");
        assert!(back.elevation_deg < -0.1);
    }

    /// TER-005: Band umschliesst das Modell; Wechsel geometrisch → Standard hebt die Kante um k·s/(2R).
    #[test]
    fn mask_band_and_model_switch() {
        let cam = GeodeticPosition::from_degrees(
            46.5,
            8.0,
            Height::new(0.0, VerticalReference::EllipsoidWgs84).expect("Höhe"),
        )
        .expect("Pos");
        let geo = horizon_mask(&cam, &Ring, 5.0, 20_000.0, RefractionModel::Geometric)
            .expect("ok")
            .value;
        let std = horizon_mask(&cam, &Ring, 5.0, 20_000.0, RefractionModel::Standard)
            .expect("ok")
            .value;
        assert_eq!(geo.points.len(), 72);
        for (g, s) in geo.points.iter().zip(&std.points) {
            let lift = (0.13 * g.distance_m / (2.0 * 6_378_000.0)).to_degrees();
            assert!((s.elevation_deg - g.elevation_deg - lift).abs() < 0.002);
            let [lo, hi] = s.elevation_band_deg.expect("Band");
            assert!(lo < s.elevation_deg && s.elevation_deg < hi);
            let half = (0.1 * s.distance_m / (2.0 * 6_378_000.0)).to_degrees();
            assert!((hi - s.elevation_deg - half).abs() < 0.002);
        }
        // Gleiche Profilpunkte wie horizon_profile mit demselben k.
        let p = horizon_profile(&cam, &Ring, 0.0, 0.0, 1.0, 20_000.0, 0.13)
            .expect("ok")
            .value
            .points[0];
        assert!((p.elevation_deg - std.points[0].elevation_deg).abs() < 1e-12);
        assert!(horizon_mask(&cam, &Ring, 0.01, 20_000.0, RefractionModel::Standard).is_err());
    }
}
