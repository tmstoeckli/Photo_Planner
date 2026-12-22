//! «Folgen» eines Satelliten: Seine Richtung zur eingestellten Zeit kommt auch dann, wenn er hinter der Kamera steht.
#![allow(missing_docs, clippy::unwrap_used)]

use pp_astro::satellites::parse_tle_text;
use pp_core::atmosphere::RefractionModel;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::provenance::DataSourceRef;
use pp_core::time::UtcInstant;
use pp_core::CoreResult;
use pp_geo::ElevationModel;
use pp_photo::CameraRigV1;
use pp_viewfinder::skyobjects::{sky_objects_view, SkyObjectsInput};
use pp_viewfinder::{compose, SceneInput};

const LAT: f64 = 46.95;
const LON: f64 = 7.45;

/// Flaches Gelände (500 m); mit `wall_m` ab 2 km Entfernung eine Wand dieser Höhe.
struct Ground {
    wall_m: Option<f64>,
}
impl ElevationModel for Ground {
    fn elevation_m(&self, lat: f64, lon: f64) -> CoreResult<Option<f64>> {
        let dy = (lat - LAT) * 111_200.0;
        let dx = (lon - LON) * 111_200.0 * LAT.to_radians().cos();
        Ok(Some(match self.wall_m {
            Some(w) if dx.hypot(dy) > 2_000.0 => w,
            _ => 500.0,
        }))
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
            version: "sky".into(),
        }
    }
}

fn input(pointing: Option<(f64, f64)>, model: RefractionModel, focal: f64) -> SceneInput {
    SceneInput {
        camera: GeodeticPosition::from_degrees(LAT, LON, Height::new(501.6, VerticalReference::Egm2008).expect("h"))
            .expect("Ort"),
        target: None,
        rig: CameraRigV1::from_json(&format!(
            r#"{{"schemaVersion":1,"id":"9e4f0a2b-3c5d-4e6f-8a7b-2c3d4e5f6a01","label":"Test",
            "sensorWidthMm":36,"sensorHeightMm":24,"focalLengthMm":{focal},"cropMode":"FULL_SENSOR",
            "orientation":"LANDSCAPE","rollDeg":0,"distortionProfileId":null}}"#
        ))
        .expect("Rig"),
        pointing,
        instant: UtcInstant::parse_iso8601("2026-12-20T22:00:00Z").expect("Zeit"),
        max_distance_m: 10_000.0,
        refraction: model,
    }
}

#[test]
fn the_direction_of_a_satellite_is_reported_even_behind_the_camera() {
    let flat = Ground { wall_m: None };
    let (sats, problems) = parse_tle_text(include_str!("../../../tests/reference/golden/P4-07_sky/stations.tle"));
    assert!(problems.is_empty() && !sats.is_empty(), "{problems:?}");
    let layer = |pointing: (f64, f64)| {
        let i = input(Some(pointing), RefractionModel::Geometric, 50.0);
        let scene = compose(&i, &flat).unwrap().value;
        let objects = SkyObjectsInput {
            satellite: Some((&sats[0], None)),
            comets: &[],
            radiants: false,
        };
        sky_objects_view(&i, &scene, &objects).unwrap().satellite.unwrap()
    };
    let now = layer((0.0, 0.0)).now.unwrap();
    // Einmal auf den Satelliten, einmal genau entgegengesetzt: dieselbe Richtung, im Rücken ohne Bildpunkt.
    let towards = layer((now.azimuth_deg, now.elevation_deg.clamp(-88.0, 88.0)));
    let away = layer((
        (now.azimuth_deg + 180.0).rem_euclid(360.0),
        (-now.elevation_deg).clamp(-88.0, 88.0),
    ));
    assert_eq!(towards.now, away.now);
    assert!(away.points.iter().all(|p| p.offset_s != 0.0));
}

/// Unter dem Horizont bleibt die Bahn im Bild: Der Sucher zeichnet den verdeckten Körper blass über dem Gelände.
#[test]
fn a_satellite_below_the_horizon_keeps_its_image_point() {
    let flat = Ground { wall_m: None };
    let (sats, _) = parse_tle_text(include_str!("../../../tests/reference/golden/P4-07_sky/stations.tle"));
    let view = |sat: &pp_astro::satellites::Satellite, pointing: Option<(f64, f64)>| {
        let i = input(pointing, RefractionModel::Geometric, 50.0);
        let scene = compose(&i, &flat).unwrap().value;
        let objects = SkyObjectsInput {
            satellite: Some((sat, None)),
            comets: &[],
            radiants: false,
        };
        sky_objects_view(&i, &scene, &objects).unwrap().satellite.unwrap()
    };
    // Ein Satellit, der zur eingestellten Zeit deutlich unter dem Horizont steht.
    let (sat, now) = sats
        .iter()
        .filter_map(|s| view(s, Some((0.0, 0.0))).now.map(|n| (s, n)))
        .find(|(_, n)| n.elevation_deg < -5.0 && n.elevation_deg > -80.0)
        .expect("mindestens ein Satellit unter dem Horizont");
    let v = view(sat, Some((now.azimuth_deg, now.elevation_deg)));
    let p = v
        .points
        .iter()
        .find(|p| p.offset_s == 0.0)
        .expect("Punkt zur eingestellten Zeit");
    assert!(p.elevation_deg < -5.0);
    // Genau in der Bildmitte, weil der Sucher auf ihn zielt.
    assert!(p.image.u.abs() < 0.02 && p.image.v.abs() < 0.02, "{:?}", p.image);
    // Die Bahn davor und danach reicht ebenfalls unter den Horizont.
    assert!(v.points.iter().any(|q| q.elevation_deg < 0.0 && q.offset_s != 0.0));
}
