//! # pp-viewfinder – Sucher-Szene (VIS-001, ADR-0009)
//!
//! Setzt die Ergebnisse der Fach-Crates zu einer Szene zusammen, die die Oberfläche nur noch
//! zeichnet: Bildfeld der Kamera, Geländehorizont im Bild, Sonne und Mond massstabsgetreu mit
//! Verdeckung durch das Gelände, Zielpunkt.
//!
//! Konventionen: Gelände-Höhenwinkel mit terrestrischer Refraktion (k = 0,13), Sonne/Mond mit
//! astronomischer Refraktion der Standardatmosphäre (`pp_astro::refraction`).

pub mod events;

pub use events::{day_events, BodyEvents, DayEvents};

use pp_astro::{apparent_topocentric, refraction, track, Body, EarthOrientation, SofaEphemeris};
use pp_core::coords::ecef::geodetic_to_ecef;
use pp_core::coords::ellipsoid::WGS84;
use pp_core::coords::enu::ecef_delta_to_enu;
use pp_core::coords::GeodeticPosition;
use pp_core::provenance::{
    units_map, CalculationResult, DataSourceRef, MethodInfo, Uncertainty, Warning, WarningCode,
    CALCULATION_RESULT_SCHEMA_VERSION,
};
use pp_core::time::UtcInstant;
use pp_core::units::Angle;
use pp_core::{CoreError, CoreResult};
use pp_geo::{horizon_profile, ElevationModel};
use pp_photo::camera::{field_of_view, FieldOfView};
use pp_photo::projection::image_size_mm;
use pp_photo::{CameraPointing, CameraRig, ImagePoint};
use serde::{Deserialize, Serialize};

/// Terrestrischer Refraktionskoeffizient für Gelände und Ziel.
pub const TERRAIN_REFRACTION_K: f64 = 0.13;
/// Anzahl Horizont-Abtastungen über die Bildbreite.
const HORIZON_SAMPLES_ACROSS_FRAME: f64 = 400.0;

/// Eingaben der Szene.
#[derive(Debug, Clone)]
pub struct SceneInput {
    /// Kameraposition mit absoluter Höhe (Gelände + Stativ), Höhenbezug wie das Höhenmodell.
    pub camera: GeodeticPosition,
    /// Zielpunkt mit absoluter Höhe (optional).
    pub target: Option<GeodeticPosition>,
    /// Kamera-Objektiv-Kombination.
    pub rig: CameraRig,
    /// Blickrichtung (Azimut, Elevation in Grad). `None` = auf das Ziel, sonst auf den Mond.
    pub pointing: Option<(f64, f64)>,
    /// Zeitpunkt.
    pub instant: UtcInstant,
    /// Suchdistanz des Horizonts [m].
    pub max_distance_m: f64,
}

/// Blickrichtung der Kamera.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pointing {
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Elevation [°].
    pub elevation_deg: f64,
    /// Roll [°].
    pub roll_deg: f64,
}

/// Punkt der Horizontlinie im Bild.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HorizonImagePoint {
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Höhenwinkel [°].
    pub elevation_deg: f64,
    /// Entfernung des Geländepunkts [m].
    pub distance_m: f64,
    /// Lage im Bild.
    pub image: ImagePoint,
}

/// Sichtbarkeit eines Himmelskörpers gegenüber dem Gelände.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BodyVisibility {
    /// Ganze Scheibe über der Geländekante.
    Visible,
    /// Scheibe teilweise hinter dem Gelände.
    PartlyHidden,
    /// Ganze Scheibe hinter dem Gelände.
    Hidden,
}

/// Sonne oder Mond in der Szene.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BodyView {
    /// `sun` oder `moon`.
    pub body: String,
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Höhe ohne Refraktion [°].
    pub elevation_airless_deg: f64,
    /// Scheinbare Höhe mit Refraktion (Standardatmosphäre) [°].
    pub elevation_apparent_deg: f64,
    /// Scheinbarer Durchmesser [°].
    pub angular_diameter_deg: f64,
    /// Höhenwinkel der Geländekante in Richtung des Körpers [°].
    pub terrain_elevation_deg: f64,
    /// Sichtbarkeit gegenüber dem Gelände.
    pub visibility: BodyVisibility,
    /// Lage des Mittelpunkts im Bild (`None`, wenn hinter der Kamera).
    pub image: Option<ImagePoint>,
    /// Radius der Scheibe auf dem Sensor [mm].
    pub radius_mm: f64,
}

/// Zielpunkt in der Szene.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetView {
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Scheinbarer Höhenwinkel (terrestrische Refraktion) [°].
    pub elevation_deg: f64,
    /// Schrägdistanz [m].
    pub distance_m: f64,
    /// Lage im Bild.
    pub image: Option<ImagePoint>,
}

/// Punkt der Bahn eines Körpers im Bild.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackImagePoint {
    /// Zeitpunkt (UTC).
    pub utc: UtcInstant,
    /// Minuten relativ zum Szenenzeitpunkt.
    pub offset_min: f64,
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Beobachtete Höhe (Standardatmosphäre) [°].
    pub elevation_deg: f64,
    /// Lage im Bild.
    pub image: ImagePoint,
}

/// Bahn eines Körpers um den Szenenzeitpunkt (AST-001 «Mondbahn»).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BodyTrack {
    /// `sun` oder `moon`.
    pub body: String,
    /// Punkte vor der Kamera, zeitlich sortiert.
    pub points: Vec<TrackImagePoint>,
}

/// Zeitspanne der Bahn vor und nach dem Szenenzeitpunkt [min].
pub const TRACK_SPAN_MIN: f64 = 180.0;
/// Abstand der Bahnpunkte [min].
pub const TRACK_STEP_MIN: f64 = 10.0;

/// Fertige Sucher-Szene.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scene {
    /// Bildwinkel und aktives Aufnahmefenster.
    pub field_of_view: FieldOfView,
    /// Blickrichtung.
    pub pointing: Pointing,
    /// Horizontlinie (nur Punkte vor der Kamera), von links nach rechts.
    pub horizon: Vec<HorizonImagePoint>,
    /// `true`, wenn der Horizont überall bis zur Suchdistanz auf Höhendaten beruht.
    pub horizon_complete: bool,
    /// Sonne und Mond.
    pub bodies: Vec<BodyView>,
    /// Ziel (falls angegeben).
    pub target: Option<TargetView>,
    /// Bahnen von Sonne und Mond ± 3 h (Punkte alle 10 min).
    pub tracks: Vec<BodyTrack>,
}

fn gaussian_radius(lat_rad: f64) -> f64 {
    let e2 = WGS84.e2();
    let w2 = 1.0 - e2 * lat_rad.sin().powi(2);
    let n = WGS84.a / w2.sqrt();
    let m = WGS84.a * (1.0 - e2) / (w2 * w2.sqrt());
    (m * n).sqrt()
}

/// Richtung Kamera → Punkt: (Azimut °, scheinbarer Höhenwinkel °, Schrägdistanz m).
pub fn direction_to(camera: &GeodeticPosition, point: &GeodeticPosition, k: f64) -> (f64, f64, f64) {
    let (lat, lon) = (camera.latitude().radians(), camera.longitude().radians());
    let o = geodetic_to_ecef(lat, lon, camera.height.meters, &WGS84);
    let p = geodetic_to_ecef(
        point.latitude().radians(),
        point.longitude().radians(),
        point.height.meters,
        &WGS84,
    );
    let enu = ecef_delta_to_enu(p - o, lat, lon);
    let horizontal = enu.east.hypot(enu.north);
    let refr = (k * horizontal / (2.0 * gaussian_radius(lat))).to_degrees();
    (enu.azimuth().degrees(), enu.elevation().degrees() + refr, enu.range())
}

fn push_unique(warnings: &mut Vec<Warning>, new: &[Warning]) {
    for w in new {
        if !warnings.iter().any(|x| x.code == w.code) {
            warnings.push(w.clone());
        }
    }
}

fn push_source(sources: &mut Vec<DataSourceRef>, new: &[DataSourceRef]) {
    for s in new {
        if !sources.contains(s) {
            sources.push(s.clone());
        }
    }
}

/// Setzt die Szene zusammen.
pub fn compose(input: &SceneInput, dem: &dyn ElevationModel) -> CoreResult<CalculationResult<Scene>> {
    let mut warnings: Vec<Warning> = Vec::new();
    let mut sources: Vec<DataSourceRef> = Vec::new();
    let fov_result = field_of_view(&input.rig);
    let fov = fov_result.value;
    let frame = fov.frame;

    // Sonne und Mond (airless) + Refraktion
    let mut astro = Vec::new();
    for body in [Body::Sun, Body::Moon] {
        let r = apparent_topocentric(
            &SofaEphemeris,
            body,
            &input.camera,
            input.instant,
            EarthOrientation::default(),
        )?;
        push_unique(&mut warnings, &r.warnings);
        push_source(&mut sources, &r.sources);
        astro.push((body, r.value));
    }
    warnings.retain(|w| w.code != WarningCode::NoRefraction);

    let target_dir = input
        .target
        .as_ref()
        .map(|t| direction_to(&input.camera, t, TERRAIN_REFRACTION_K));

    let (az0, el0) = match (input.pointing, target_dir) {
        (Some(p), _) => p,
        (None, Some((az, el, _))) => (az, el),
        (None, None) => {
            let moon = &astro[1].1;
            (
                moon.azimuth.degrees(),
                refraction::apparent_elevation(moon.elevation_airless).degrees(),
            )
        }
    };
    for (v, f) in [(az0, "pointing.azimuthDeg"), (el0, "pointing.elevationDeg")] {
        if !v.is_finite() {
            return Err(CoreError::NonFiniteValue { field: f });
        }
    }
    if !(-89.0..=89.0).contains(&el0) {
        return Err(CoreError::ValueOutOfRange {
            field: "pointing.elevationDeg",
            reason: "zulässig: −89° bis 89°",
        });
    }
    let pointing = CameraPointing {
        azimuth: Angle::from_degrees(az0),
        elevation: Angle::from_degrees(el0),
        roll: Angle::from_degrees(input.rig.roll_deg),
    };

    // Horizont über die Bildbreite (inkl. Diagonale für Roll) und etwas Rand.
    let half_span = (fov.diagonal_deg / 2.0 / el0.to_radians().cos().max(0.05)).min(179.0) * 1.1;
    let step = (2.0 * half_span / HORIZON_SAMPLES_ACROSS_FRAME).max(0.002);
    let horizon = horizon_profile(
        &input.camera,
        dem,
        az0 - half_span,
        az0 + half_span,
        step,
        input.max_distance_m,
        TERRAIN_REFRACTION_K,
    )?;
    push_unique(&mut warnings, &horizon.warnings);
    push_source(&mut sources, &horizon.sources);
    let horizon_points: Vec<HorizonImagePoint> = horizon
        .value
        .points
        .iter()
        .filter(|p| p.elevation_deg > -89.0)
        .filter_map(|p| {
            pointing
                .project(
                    &frame,
                    Angle::from_degrees(p.azimuth_deg),
                    Angle::from_degrees(p.elevation_deg),
                )
                .map(|image| HorizonImagePoint {
                    azimuth_deg: p.azimuth_deg,
                    elevation_deg: p.elevation_deg,
                    distance_m: p.distance_m,
                    image,
                })
        })
        .collect();

    // Sonne/Mond gegen die Geländekante in ihrer Richtung.
    let mut bodies = Vec::new();
    for (body, pos) in &astro {
        let az = pos.azimuth.degrees();
        let apparent = refraction::apparent_elevation(pos.elevation_airless);
        let edge = horizon_profile(
            &input.camera,
            dem,
            az,
            az,
            1.0,
            input.max_distance_m,
            TERRAIN_REFRACTION_K,
        )?;
        push_unique(&mut warnings, &edge.warnings);
        let terrain = edge.value.points.first().map_or(-90.0, |p| p.elevation_deg);
        let radius_deg = pos.angular_diameter.degrees() / 2.0;
        let e = apparent.degrees();
        let visibility = if e - radius_deg >= terrain {
            BodyVisibility::Visible
        } else if e + radius_deg <= terrain {
            BodyVisibility::Hidden
        } else {
            BodyVisibility::PartlyHidden
        };
        bodies.push(BodyView {
            body: body.as_str().to_owned(),
            azimuth_deg: az,
            elevation_airless_deg: pos.elevation_airless.degrees(),
            elevation_apparent_deg: e,
            angular_diameter_deg: pos.angular_diameter.degrees(),
            terrain_elevation_deg: terrain,
            visibility,
            image: pointing.project(&frame, pos.azimuth, apparent),
            radius_mm: image_size_mm(&frame, pos.angular_diameter) / 2.0,
        });
    }
    warnings.push(Warning::new(
        WarningCode::ApproximateModel,
        "Refraktion: Gelände mit k = 0,13, Sonne/Mond mit Standardatmosphäre (10 °C, 1010 hPa); \
         in Horizontnähe sind Abweichungen von mehreren Bogenminuten möglich.",
    ));

    let mut tracks = Vec::new();
    let t0 = input.instant.unix_seconds();
    for body in [Body::Sun, Body::Moon] {
        let pts = track(
            &SofaEphemeris,
            body,
            &input.camera,
            input.instant.plus_seconds(-TRACK_SPAN_MIN * 60.0)?,
            input.instant.plus_seconds(TRACK_SPAN_MIN * 60.0)?,
            TRACK_STEP_MIN * 60.0,
        )?;
        let points = pts
            .into_iter()
            .filter_map(|p| {
                pointing
                    .project(
                        &frame,
                        Angle::from_degrees(p.azimuth_deg),
                        Angle::from_degrees(p.elevation_observed_deg),
                    )
                    .map(|image| TrackImagePoint {
                        offset_min: ((p.utc.unix_seconds() - t0) / 60.0).round(),
                        utc: p.utc,
                        azimuth_deg: p.azimuth_deg,
                        elevation_deg: p.elevation_observed_deg,
                        image,
                    })
            })
            .collect();
        tracks.push(BodyTrack {
            body: body.as_str().to_owned(),
            points,
        });
    }

    let target = target_dir.map(|(az, el, d)| TargetView {
        azimuth_deg: az,
        elevation_deg: el,
        distance_m: d,
        image: pointing.project(&frame, Angle::from_degrees(az), Angle::from_degrees(el)),
    });

    Ok(CalculationResult {
        schema_version: CALCULATION_RESULT_SCHEMA_VERSION,
        value: Scene {
            field_of_view: fov,
            pointing: Pointing {
                azimuth_deg: az0.rem_euclid(360.0),
                elevation_deg: el0,
                roll_deg: input.rig.roll_deg,
            },
            horizon: horizon_points,
            horizon_complete: horizon.value.complete,
            bodies,
            target,
            tracks,
        },
        units: units_map(&[
            ("pointing.azimuthDeg", "deg"),
            ("horizon[].image.xMm", "mm"),
            ("bodies[].azimuthDeg", "deg"),
            ("bodies[].radiusMm", "mm"),
            ("target.distanceM", "m"),
        ]),
        method: MethodInfo {
            id: "viewfinder.scene.2d".into(),
            description: "Lochkamera-Projektion von Geländehorizont, Sonne, Mond und Ziel (ADR-0009)".into(),
            implementation_version: env!("CARGO_PKG_VERSION").into(),
        },
        sources,
        uncertainty: Uncertainty::unknown(
            "Gelände: Rasterweite/Genauigkeit des Höhenmodells; Himmelskörper: Refraktionsnäherung in Horizontnähe",
        ),
        warnings,
        calculated_at: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pp_core::coords::{Height, VerticalReference};
    use pp_photo::CameraRigV1;

    struct Flat;
    impl ElevationModel for Flat {
        fn elevation_m(&self, _lat: f64, _lon: f64) -> CoreResult<Option<f64>> {
            Ok(Some(500.0))
        }
        fn vertical_reference(&self) -> VerticalReference {
            VerticalReference::Egm2008
        }
        fn ground_spacing_m(&self) -> f64 {
            200.0
        }
        fn source(&self) -> DataSourceRef {
            DataSourceRef {
                id: "synthetic-test-data".into(),
                version: "flat".into(),
            }
        }
    }

    fn rig() -> CameraRig {
        CameraRigV1::from_json(
            r#"{"schemaVersion":1,"id":"9e4f0a2b-3c5d-4e6f-8a7b-2c3d4e5f6a01","label":"Test",
                "sensorWidthMm":36,"sensorHeightMm":24,"focalLengthMm":600,"cropMode":"FULL_SENSOR",
                "orientation":"LANDSCAPE","rollDeg":0,"distortionProfileId":null}"#,
        )
        .expect("Rig")
    }

    fn pos(lat: f64, lon: f64, h: f64) -> GeodeticPosition {
        GeodeticPosition::from_degrees(lat, lon, Height::new(h, VerticalReference::Egm2008).expect("Höhe"))
            .expect("Pos")
    }

    #[test]
    fn pointing_at_target_centres_it_and_moon_size_is_to_scale() {
        let input = SceneInput {
            camera: pos(46.6, 7.9, 501.6),
            target: Some(pos(46.58, 8.0, 3_967.0)),
            rig: rig(),
            pointing: None,
            instant: UtcInstant::parse_iso8601("2026-01-03T17:00:00Z").expect("Zeit"),
            max_distance_m: 20_000.0,
        };
        let scene = compose(&input, &Flat).expect("Szene").value;
        let t = scene.target.expect("Ziel");
        let img = t.image.expect("im Bild");
        assert!(img.u.abs() < 1e-9 && img.v.abs() < 1e-9);
        assert_eq!(scene.bodies.len(), 2);
        let moon = scene.bodies.iter().find(|b| b.body == "moon").expect("Mond");
        // Mond ≈ 0,5° → bei 600 mm ≈ 2,6 mm Radius
        assert!((2.2..3.0).contains(&moon.radius_mm), "{}", moon.radius_mm);
        // Flaches Gelände 1,6 m unter der Kamera: Horizont knapp unter 0°.
        assert!(scene.horizon.is_empty() || scene.horizon.iter().all(|p| p.elevation_deg < 0.0));
        // Bahnen: beide Körper, Punkte zeitlich sortiert, der Punkt «jetzt» liegt beim Körper.
        assert_eq!(scene.tracks.len(), 2);
        let mt = scene.tracks.iter().find(|t| t.body == "moon").expect("Mondbahn");
        assert!(mt.points.windows(2).all(|w| w[0].offset_min < w[1].offset_min));
        if let (Some(now), Some(img)) = (mt.points.iter().find(|p| p.offset_min == 0.0), moon.image) {
            assert!((now.image.x_mm - img.x_mm).abs() < 1e-6 && (now.image.y_mm - img.y_mm).abs() < 1e-6);
        }
    }

    #[test]
    fn body_below_flat_horizon_is_hidden_and_explicit_pointing_is_used() {
        // Mitternacht im Juni: Sonne tief unter dem Horizont.
        let input = SceneInput {
            camera: pos(46.6, 7.9, 501.6),
            target: None,
            rig: rig(),
            pointing: Some((0.0, 5.0)),
            instant: UtcInstant::parse_iso8601("2026-06-21T23:00:00Z").expect("Zeit"),
            max_distance_m: 5_000.0,
        };
        let scene = compose(&input, &Flat).expect("Szene").value;
        assert_eq!(scene.pointing.azimuth_deg, 0.0);
        assert_eq!(scene.pointing.elevation_deg, 5.0);
        let sun = scene.bodies.iter().find(|b| b.body == "sun").expect("Sonne");
        assert!(sun.elevation_apparent_deg < -10.0);
        assert_eq!(sun.visibility, BodyVisibility::Hidden);
    }
}
