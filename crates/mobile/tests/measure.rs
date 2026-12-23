//! Messmodus (VIS-006): Auswertung der Messpunkte mit bekannten Fehlern.
#![allow(missing_docs, clippy::unwrap_used)]

use pp_mobile::measure::{evaluate, measure, MeasureRequest, Sample};

fn sample(label: &str, expected: (f64, f64), raw: (f64, f64), image: [f64; 2]) -> Sample {
    Sample {
        label: label.into(),
        expected_azimuth_deg: expected.0,
        expected_elevation_deg: expected.1,
        raw: [raw.0, raw.1],
        corrected: [expected.0, expected.1],
        image,
        distance_m: None,
        location_accuracy_m: None,
        compass_status: None,
        has_correction: false,
    }
}

fn request(samples: Vec<Sample>) -> MeasureRequest {
    MeasureRequest { samples }
}

#[test]
fn a_constant_compass_offset_shows_as_bias_with_small_spread() {
    // Anzeige 3° zu weit östlich, Höhe 0,5° zu tief; kleine Streuung.
    let noise = [0.0, 0.2, -0.2, 0.1, -0.1, 0.0];
    let samples = noise
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let az = 100.0 + 30.0 * i as f64;
            sample("Z", (az, 10.0), (az + 3.0 + n, 9.5), [0.0, 0.0])
        })
        .collect();
    let r = evaluate(&request(samples)).unwrap();
    let cos10 = 10f64.to_radians().cos();
    assert_eq!(r.count, 6);
    assert!((r.raw.mean_azimuth_deg - 3.0 * cos10).abs() < 1e-9);
    assert!((r.raw.mean_elevation_deg + 0.5).abs() < 1e-9);
    assert!(r.raw.std_azimuth_deg < 0.2 && r.raw.std_elevation_deg < 1e-9);
    assert!(r.corrected.is_none());
    assert!(
        r.notes.iter().any(|n| n.contains("seitlicher Versatz")),
        "{:?}",
        r.notes
    );
}

#[test]
fn the_north_jump_does_not_create_a_false_error() {
    let r = evaluate(&request(vec![sample("N", (359.5, 0.0), (0.5, 0.0), [0.0, 0.0])])).unwrap();
    assert!((r.raw.mean_azimuth_deg - 1.0).abs() < 1e-12);
    assert_eq!(r.raw.std_azimuth_deg, 0.0); // ein Punkt: keine Streuung
    assert!(r.notes.iter().any(|n| n.contains("Weniger als 5")));
}

#[test]
fn the_correction_is_scored_separately_and_only_for_points_that_had_one() {
    let mut a = sample("A", (100.0, 5.0), (104.0, 5.0), [0.0, 0.0]);
    a.has_correction = true;
    a.corrected = [100.5, 5.0];
    let b = sample("B", (200.0, 5.0), (203.0, 5.0), [0.0, 0.0]);
    let r = evaluate(&request(vec![a, b])).unwrap();
    let corrected = r.corrected.unwrap();
    assert!((corrected.rms_deg - 0.5 * 5f64.to_radians().cos()).abs() < 1e-9);
    assert!(r.raw.rms_deg > 3.0);
    assert_eq!(r.points.len(), 2);
}

#[test]
fn a_worse_spread_at_the_edge_points_to_distortion() {
    let mut samples = Vec::new();
    for i in 0..4 {
        samples.push(sample(
            "M",
            (100.0, 5.0),
            (100.0 + 0.05 * f64::from(i) - 0.075, 5.0),
            [0.05 * f64::from(i), 0.0],
        ));
    }
    for i in 0..4 {
        let off = if i % 2 == 0 { 1.0 } else { -1.0 };
        samples.push(sample(
            "R",
            (100.0, 5.0),
            (100.0 + off, 5.0),
            [0.9, 0.9 * f64::from(i % 2) - 0.45],
        ));
    }
    let r = evaluate(&request(samples)).unwrap();
    assert!(r.edge_spread_deg.unwrap() > 3.0 * r.centre_spread_deg.unwrap());
    assert!(r.notes.iter().any(|n| n.contains("Bildrand")), "{:?}", r.notes);
}

#[test]
fn the_position_error_bound_comes_from_accuracy_and_distance() {
    let mut s = sample("Gipfel", (10.0, 3.0), (10.2, 3.0), [0.0, 0.0]);
    s.distance_m = Some(5000.0);
    s.location_accuracy_m = Some(10.0);
    let mut t = s.clone();
    t.distance_m = None; // Himmelskörper: kein Beitrag
    let r = evaluate(&request(vec![s, t])).unwrap();
    assert!((r.position_bound_deg.unwrap() - (10.0f64 / 5000.0).atan().to_degrees()).abs() < 1e-12);
}

#[test]
fn bad_input_is_refused_with_a_code() {
    assert_eq!(evaluate(&request(vec![])).unwrap_err().code, "E_MOBILE_REQUEST");
    let mut s = sample("x", (1.0, 1.0), (1.0, 1.0), [0.0, 0.0]);
    s.raw[0] = f64::NAN;
    assert_eq!(evaluate(&request(vec![s])).unwrap_err().code, "E_MOBILE_REQUEST");
    assert_eq!(measure("{}").unwrap_err().code, "E_MOBILE_REQUEST");
    let ok = r#"{"samples":[{"label":"x","expectedAzimuthDeg":10,"expectedElevationDeg":0,"raw":[11,0],"corrected":[10,0],"image":[0,0]}]}"#;
    assert!(measure(ok).unwrap().contains("\"count\":1"));
}
