//! Messung (P9): Rechenzeit der Szene mit echten Umrissen gegen die mit Ellipsen allein. Läuft nur auf Anforderung:
//! `cargo test -p pp-viewfinder --test contours_timing -- --ignored --nocapture`.
#![allow(missing_docs)]

use pp_core::atmosphere::RefractionModel;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::provenance::DataSourceRef;
use pp_core::time::UtcInstant;
use pp_core::CoreResult;
use pp_geo::ElevationModel;
use pp_photo::CameraRigV1;
use pp_sky::SkyData;
use pp_viewfinder::sky::{compose_sky, SkyInput, SkyOptions};
use pp_viewfinder::{compose, SceneInput};
use std::time::Instant;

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
            version: "timing".into(),
        }
    }
}

fn input(az: f64, el: f64, focal: f64) -> SceneInput {
    SceneInput {
        camera: GeodeticPosition::from_degrees(46.95, 7.45, Height::new(501.6, VerticalReference::Egm2008).expect("h"))
            .expect("Ort"),
        target: None,
        rig: CameraRigV1::from_json(&format!(
            r#"{{"schemaVersion":1,"id":"9e4f0a2b-3c5d-4e6f-8a7b-2c3d4e5f6a01","label":"Test",
            "sensorWidthMm":36,"sensorHeightMm":24,"focalLengthMm":{focal},"cropMode":"FULL_SENSOR",
            "orientation":"LANDSCAPE","rollDeg":0,"distortionProfileId":null}}"#
        ))
        .expect("Rig"),
        pointing: Some((az, el)),
        instant: UtcInstant::parse_iso8601("2026-12-20T22:00:00Z").expect("Zeit"),
        max_distance_m: 10_000.0,
        refraction: RefractionModel::Geometric,
    }
}

#[test]
#[ignore = "Messung, kein Prüffall"]
fn contours_cost_little_next_to_the_scene() {
    let with = SkyData::embedded().as_ref().expect("Daten");
    let mut without = with.clone();
    without.deep_sky = with.deep_sky.without_outlines();
    let options = SkyOptions {
        deep_sky_magnitude: 16.0,
        ..SkyOptions::default()
    };
    // Orion (Süden, hoch), Nordamerikanebel im Schwan (Nordwesten am Abend), weit und eng.
    for (name, az, el, focal) in [
        ("Orion 24 mm", 180.0, 40.0, 24.0),
        ("Orion 100 mm", 180.0, 40.0, 100.0),
        ("Schwan 24 mm", 300.0, 30.0, 24.0),
        ("Schwan 14 mm", 300.0, 30.0, 14.0),
    ] {
        let i = input(az, el, focal);
        let scene = compose(&i, &Flat).expect("Szene").value;
        let run = |data: &SkyData| {
            let mut best = f64::MAX;
            let mut shown = (0, 0);
            for _ in 0..15 {
                let t = Instant::now();
                let v = compose_sky(
                    &i,
                    &scene,
                    &Flat,
                    &SkyInput {
                        data,
                        catalog: None,
                        options,
                        target_id: None,
                    },
                )
                .expect("Himmel");
                best = best.min(t.elapsed().as_secs_f64() * 1000.0);
                shown = (
                    v.deep_sky.len(),
                    v.deep_sky.iter().filter(|d| !d.contours.is_empty()).count(),
                );
            }
            (best, shown)
        };
        let (t_with, (n, with_contours)) = run(with);
        let (t_without, _) = run(&without);
        eprintln!(
            "{name}: {n} Deep-Sky-Objekte im Bild, davon {with_contours} mit Umrissen; ohne Umrisse {t_without:.2} ms, mit {t_with:.2} ms (Differenz {:.2} ms)",
            t_with - t_without
        );
    }
}
