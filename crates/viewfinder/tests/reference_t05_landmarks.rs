//! T-05: Referenzlandmarken im Sucher (VIS-001).
//!
//! Eiger, Mönch und Jungfrau vom Männlichen aus, Kameraachse auf den Mönch. Referenz:
//! `tests/reference/golden/T-05_viewfinder_landmarks.json`, unabhängig berechnet mit
//! `tests/reference/tools/make_landmarks_t05.py`. Geprüft werden Richtung (Azimut, scheinbare
//! Höhe mit k = 0,13) und Lage im Bild (mm) bei 24, 35 und 200 mm sowie mit 5° Roll.
//! Toleranzen: Winkel 1e-7°, Bildlage 1 µm.
#![allow(clippy::unwrap_used, missing_docs)]

use std::path::PathBuf;

use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::units::Angle;
use pp_photo::{ActiveFrame, CameraPointing};
use pp_viewfinder::direction_to;

fn golden() -> serde_json::Value {
    let p =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/reference/golden/T-05_viewfinder_landmarks.json");
    serde_json::from_str(&std::fs::read_to_string(p).expect("Golden-Datei")).expect("JSON")
}

fn pos(v: &serde_json::Value) -> GeodeticPosition {
    GeodeticPosition::from_degrees(
        v["latitudeDeg"].as_f64().unwrap(),
        v["longitudeDeg"].as_f64().unwrap(),
        Height::new(v["heightM"].as_f64().unwrap(), VerticalReference::EllipsoidWgs84).unwrap(),
    )
    .unwrap()
}

#[test]
fn t05_landmarks_appear_where_independent_calculation_puts_them() {
    let g = golden();
    let k = g["refractionCoefficient"].as_f64().unwrap();
    let camera = pos(&g["camera"]);
    let landmark = |name: &str| {
        g["landmarks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["name"] == name)
            .map(pos)
            .unwrap()
    };
    let (axis_az, axis_el, _) = direction_to(&camera, &landmark("Mönch"), k);
    assert!((axis_az - g["pointing"]["azimuthDeg"].as_f64().unwrap()).abs() < 1e-7);
    assert!((axis_el - g["pointing"]["elevationDeg"].as_f64().unwrap()).abs() < 1e-7);

    let (w, h) = (
        g["sensorMm"]["width"].as_f64().unwrap(),
        g["sensorMm"]["height"].as_f64().unwrap(),
    );
    let cases = g["cases"].as_array().unwrap();
    for c in cases {
        let name = c["landmark"].as_str().unwrap();
        let e = &c["expected"];
        let (az, el, _) = direction_to(&camera, &landmark(name), k);
        assert!(
            (az - e["azimuthDeg"].as_f64().unwrap()).abs() < 1e-7,
            "{name}: Azimut {az}"
        );
        assert!(
            (el - e["elevationApparentDeg"].as_f64().unwrap()).abs() < 1e-7,
            "{name}: Höhe {el}"
        );
        let frame = ActiveFrame {
            width_mm: w,
            height_mm: h,
            focal_length_mm: c["focalLengthMm"].as_f64().unwrap(),
            distortion: None,
        };
        let pointing = CameraPointing {
            azimuth: Angle::from_degrees(axis_az),
            elevation: Angle::from_degrees(axis_el),
            roll: Angle::from_degrees(c["rollDeg"].as_f64().unwrap()),
        };
        let p = pointing
            .project(&frame, Angle::from_degrees(az), Angle::from_degrees(el))
            .unwrap();
        let label = format!("{name} f={} roll={}", c["focalLengthMm"], c["rollDeg"]);
        assert!(
            (p.x_mm - e["xMm"].as_f64().unwrap()).abs() < 1e-3,
            "{label}: x {}",
            p.x_mm
        );
        assert!(
            (p.y_mm - e["yMm"].as_f64().unwrap()).abs() < 1e-3,
            "{label}: y {}",
            p.y_mm
        );
        assert_eq!(p.in_frame, e["inFrame"].as_bool().unwrap(), "{label}: im Bild");
    }
    // Plausibilität der Szene: Eiger links, Jungfrau rechts vom Mönch; alle drei bei 24 mm im Bild.
    println!("T-05: {} Fälle geprüft", cases.len());
}
