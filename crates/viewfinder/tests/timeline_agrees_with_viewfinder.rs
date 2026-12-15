//! Abnahme AST-002: «Zeitleiste und Sucher zeigen bei identischem UTC-Zeitpunkt dieselbe Position.»
//!
//! Die Zeitleiste zeichnet die Bahnkurven aus [`day_events`] (`timeline`), der Sucher die Körper aus
//! [`compose`]. Für Zeitpunkte auf dem Raster der Zeitleiste müssen Azimut und Höhe (ohne und mit
//! Refraktion) übereinstimmen, und das Helligkeitsband der Zeitleiste muss die Sonnenhöhe im Sucher
//! enthalten. Synthetisches, flaches Gelände (gekennzeichnet als `synthetic-test-data`).
#![allow(missing_docs)]

use pp_core::atmosphere::RefractionModel;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::provenance::DataSourceRef;
use pp_core::time::UtcInstant;
use pp_core::CoreResult;
use pp_geo::ElevationModel;
use pp_photo::CameraRigV1;
use pp_viewfinder::events::{day_events, TIMELINE_STEP_S};
use pp_viewfinder::{compose, SceneInput};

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

#[test]
fn timeline_and_viewfinder_show_the_same_position_at_the_same_utc() {
    // Seit P2 Etappe 1 (TER-005) für jedes Refraktionsmodell.
    for model in [
        RefractionModel::Standard,
        RefractionModel::Geometric,
        RefractionModel::Manual {
            pressure_hpa: 850.0,
            temperature_c: -15.0,
            terrain_k: 0.2,
        },
    ] {
        same_position(model);
    }
}

fn same_position(model: RefractionModel) {
    let camera = GeodeticPosition::from_degrees(46.6, 7.9, Height::new(501.6, VerticalReference::Egm2008).expect("h"))
        .expect("p");
    let rig = CameraRigV1::from_json(
        r#"{"schemaVersion":1,"id":"9e4f0a2b-3c5d-4e6f-8a7b-2c3d4e5f6a01","label":"Test",
            "sensorWidthMm":36,"sensorHeightMm":24,"focalLengthMm":50,"cropMode":"FULL_SENSOR",
            "orientation":"LANDSCAPE","rollDeg":0,"distortionProfileId":null}"#,
    )
    .expect("Rig");
    let from = UtcInstant::parse_iso8601("2027-03-19T23:00:00Z").expect("utc");
    let to = from.plus_seconds(86_400.0).expect("Ende");
    let day = day_events(&camera, &Flat, from, to, from, 5_000.0, &[10.0], model)
        .expect("Tag")
        .value;
    assert_eq!(day.timeline.len(), 2);
    assert_eq!(day.timeline[0].points.len(), 145);

    let mut checked = 0;
    for k in [0_usize, 31, 36, 42, 66, 72, 108, 114, 144] {
        let instant = from.plus_seconds(k as f64 * TIMELINE_STEP_S).expect("t");
        let scene = compose(
            &SceneInput {
                camera,
                target: None,
                rig: rig.clone(),
                pointing: Some((90.0, 0.0)),
                instant,
                max_distance_m: 5_000.0,
                refraction: model,
            },
            &Flat,
        )
        .expect("Szene")
        .value;
        for curve in &day.timeline {
            let p = &curve.points[k];
            assert_eq!(p.utc, instant);
            let b = scene.bodies.iter().find(|b| b.body == curve.body).expect("Körper");
            assert!((p.azimuth_deg - b.azimuth_deg).abs() < 1e-9, "{} {k}", curve.body);
            assert!(
                (p.elevation_airless_deg - b.elevation_airless_deg).abs() < 1e-9,
                "{} {k}",
                curve.body
            );
            assert!(
                (p.elevation_observed_deg - b.elevation_apparent_deg).abs() < 1e-9,
                "{} {k}",
                curve.body
            );
            checked += 1;
        }
        // Das Band der Zeitleiste zu diesem Zeitpunkt enthält die Sonnenhöhe des Suchers.
        let sun = scene.bodies.iter().find(|b| b.body == "sun").expect("Sonne");
        let t = instant.unix_seconds();
        let main = day
            .sun_bands
            .iter()
            .filter(|b| b.start.unix_seconds() <= t && (t < b.end.unix_seconds() || b.ends_after_window))
            .find(|b| !matches!(b.band, pp_astro::SunBand::BlueHour | pp_astro::SunBand::GoldenHour))
            .expect("Band");
        assert!(
            (main.lower_deg - 1e-6..main.upper_deg + 1e-6).contains(&sun.elevation_airless_deg),
            "{:?} bei {k}: {}",
            main.band,
            sun.elevation_airless_deg
        );
    }
    assert_eq!(checked, 18);
    // Freie Höhe 10°: morgens und abends.
    assert_eq!(day.sun_elevation_crossings.len(), 2);
}
