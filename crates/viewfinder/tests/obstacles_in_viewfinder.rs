//! TER-004 im Sucher: Gebäude- und Bewuchskanten im Bild, Sonne hinter einem Gebäude, Aussage ohne Daten.
//! Gelände und Hindernisse SYNTHETISCH; Sollwerte: Sonnenrichtung aus der Szene (SOFA, P1/P2 geprüft) und
//! Höhenwinkel der Mauer aus der exakten Ellipsoid-Rechnung (ECEF → ENU).
#![allow(missing_docs)]

use pp_core::atmosphere::RefractionModel;
use pp_core::coords::ecef::geodetic_to_ecef;
use pp_core::coords::ellipsoid::WGS84;
use pp_core::coords::enu::ecef_delta_to_enu;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::provenance::DataSourceRef;
use pp_core::time::UtcInstant;
use pp_core::CoreResult;
use pp_geo::obstacles::{obstacle_horizon, BuildingLayer, Coverage, Footprint};
use pp_geo::ElevationModel;
use pp_photo::CameraRigV1;
use pp_viewfinder::obstacles::{obstacle_view, Blocker};
use pp_viewfinder::{compose, BodyVisibility, SceneInput};

const LAT: f64 = 46.95;
const LON: f64 = 7.45;

struct Flat;
impl ElevationModel for Flat {
    fn elevation_m(&self, _: f64, _: f64) -> CoreResult<Option<f64>> {
        Ok(Some(500.0))
    }
    fn vertical_reference(&self) -> VerticalReference {
        VerticalReference::Egm2008
    }
    fn ground_spacing_m(&self) -> f64 {
        100.0
    }
    fn source(&self) -> DataSourceRef {
        DataSourceRef {
            id: "synthetic-test-data".into(),
            version: "obstacles".into(),
        }
    }
}

fn camera() -> GeodeticPosition {
    GeodeticPosition::from_degrees(LAT, LON, Height::new(501.6, VerticalReference::Egm2008).expect("h")).expect("Ort")
}

fn input() -> SceneInput {
    SceneInput {
        camera: camera(),
        target: None,
        rig: CameraRigV1::from_json(
            r#"{"schemaVersion":1,"id":"9e4f0a2b-3c5d-4e6f-8a7b-2c3d4e5f6a01","label":"Test",
            "sensorWidthMm":36,"sensorHeightMm":24,"focalLengthMm":50,"cropMode":"FULL_SENSOR",
            "orientation":"LANDSCAPE","rollDeg":0,"distortionProfileId":null}"#,
        )
        .expect("Rig"),
        pointing: None,
        instant: UtcInstant::parse_iso8601("2026-12-20T14:00:00Z").expect("Zeit"),
        max_distance_m: 10_000.0,
        refraction: RefractionModel::default(),
    }
}

/// Punkt `d` Meter in Richtung `az` (lokale Ebene).
fn towards(az_deg: f64, d: f64) -> (f64, f64) {
    let (s, c) = az_deg.to_radians().sin_cos();
    (
        LAT + (d * c / 6_367_000.0).to_degrees(),
        LON + (d * s / (6_389_000.0 * LAT.to_radians().cos())).to_degrees(),
    )
}

/// Quaderförmiges Gebäude 40 m breit, 10 m tief, quer zur Richtung `az`, Vorderkante in 100 m.
fn block(az: f64, height: f64) -> BuildingLayer {
    let (s, c) = az.to_radians().sin_cos();
    let corner = |along: f64, across: f64| {
        let (e, n) = (along * s + across * c, along * c - across * s);
        towards(e.atan2(n).to_degrees(), e.hypot(n))
    };
    BuildingLayer {
        footprints: vec![Footprint {
            ring: vec![
                corner(100.0, -20.0),
                corner(100.0, 20.0),
                corner(110.0, 20.0),
                corner(110.0, -20.0),
            ],
            height_m: height,
            estimated: false,
        }],
        covered: vec![[LAT - 0.1, LON - 0.1, LAT + 0.1, LON + 0.1]],
        source: DataSourceRef {
            id: "synthetic-test-data".into(),
            version: "obstacles".into(),
        },
    }
}

#[test]
fn sun_behind_building_and_silhouette_in_frame() {
    let i = input();
    let scene = compose(&i, &Flat).expect("Szene").value;
    let sun = scene.bodies.iter().find(|b| b.body == "sun").expect("Sonne").clone();
    assert!(sun.elevation_apparent_deg > 5.0 && sun.visibility == BodyVisibility::Visible);
    let model = RefractionModel::default();
    let k = model.atmosphere().terrain_k;
    // Gebäude so hoch, dass die Oberkante 3° über der Sonnenmitte liegt.
    let tall = 100.0 * (sun.elevation_apparent_deg + 3.0).to_radians().tan() + 1.6;
    let h =
        obstacle_horizon(&camera(), &Flat, Some(&block(sun.azimuth_deg, tall)), None, 0.1, model).expect("Horizont");
    let view = obstacle_view(&scene, &h.value, None);
    let b = view.bodies.iter().find(|b| b.body == "sun").expect("Sonne");
    assert_eq!(b.visibility, BodyVisibility::Hidden);
    assert_eq!(b.blocked_by, Some(Blocker::Building));
    // Kante in Sonnenrichtung gegen die exakte Rechnung (Vorderkante 100 m, Oberkante 500 m + tall)
    let (la, lo) = towards(sun.azimuth_deg, b.obstacle_distance_m);
    let o = geodetic_to_ecef(LAT.to_radians(), LON.to_radians(), 501.6, &WGS84);
    let p = geodetic_to_ecef(la.to_radians(), lo.to_radians(), 500.0 + tall, &WGS84);
    let enu = ecef_delta_to_enu(p - o, LAT.to_radians(), LON.to_radians());
    let hor = enu.east.hypot(enu.north);
    let exact = (enu.up.atan2(hor) + k * hor / (2.0 * 6_378_000.0)).to_degrees();
    assert!(
        (b.obstacle_elevation_deg - exact).abs() < 0.01,
        "{} statt {exact}",
        b.obstacle_elevation_deg
    );
    assert!((b.obstacle_distance_m - 100.0).abs() < 1.0);
    // Auf die Sonne gerichtet: Gebäudekante im Bild, oberhalb der Bildmitte
    let mut i2 = input();
    i2.pointing = Some((sun.azimuth_deg, sun.elevation_apparent_deg));
    let s2 = compose(&i2, &Flat).expect("Szene").value;
    let v2 = obstacle_view(&s2, &h.value, None);
    assert!(!v2.buildings.is_empty());
    let mid = v2
        .buildings
        .iter()
        .min_by(|a, b| {
            (a.azimuth_deg - sun.azimuth_deg)
                .abs()
                .total_cmp(&(b.azimuth_deg - sun.azimuth_deg).abs())
        })
        .expect("Punkt");
    assert!(
        mid.image.y_mm > 0.0,
        "Kante über der Bildmitte (Sonne) liegt oben: {}",
        mid.image.y_mm
    );
    assert_eq!(v2.buildings_coverage, Coverage::Complete);
    assert_eq!(v2.vegetation_coverage, Coverage::None);
    assert!(v2.statement.contains("nicht garantiert"));

    // Niedriges Gebäude (Oberkante 3° unter der Sonne): frei
    let low = 100.0 * (sun.elevation_apparent_deg - 3.0).to_radians().tan() + 1.6;
    let h = obstacle_horizon(&camera(), &Flat, Some(&block(sun.azimuth_deg, low)), None, 0.1, model).expect("Horizont");
    let view = obstacle_view(&scene, &h.value, None);
    let b = view.bodies.iter().find(|b| b.body == "sun").expect("Sonne");
    assert_eq!((b.visibility, b.blocked_by), (BodyVisibility::Visible, None));
}
