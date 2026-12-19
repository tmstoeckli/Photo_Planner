//! T-12: Kalibrierung mit Landmarken (VIS-005, P5 Etappe 1).
//!
//! Als «Foto» dienen die unabhängig berechneten Bildlagen von T-05 (Eiger, Mönch, Jungfrau vom Männlichen,
//! `tests/reference/golden/T-05_viewfinder_landmarks.json`, Python-Rechnung): Die Kalibrierung bekommt nur die Pixellagen
//! und die Positionen der Gipfel und muss die Ausrichtung finden, mit der die Referenz gerechnet wurde (Achse auf den Mönch,
//! Roll 0° bzw. 5°). Ausserdem wird der ausgewiesene Fehler geprüft, wenn die Pixellagen auf ganze Pixel gerundet
//! oder einzelne Punkte verschoben sind.
#![allow(clippy::unwrap_used, missing_docs)]

use std::path::PathBuf;

use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_photo::calibration::CalibrationError;
use pp_photo::ActiveFrame;
use pp_viewfinder::calibration::{calibrate_photo, GeoLandmark};

const W: u32 = 6000;
const H: u32 = 4000;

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

/// Landmarken eines Falls mit den Pixellagen aus den Sollwerten; `shift` verschiebt die Pixel je Punkt.
fn landmarks(g: &serde_json::Value, focal: f64, roll: f64, round: bool, shift: &[(f64, f64)]) -> Vec<GeoLandmark> {
    let mut out = Vec::new();
    for c in g["cases"].as_array().unwrap() {
        if c["focalLengthMm"].as_f64().unwrap() != focal || c["rollDeg"].as_f64().unwrap() != roll {
            continue;
        }
        let name = c["landmark"].as_str().unwrap();
        let e = &c["expected"];
        let mut u = f64::from(W) / 2.0 + e["u"].as_f64().unwrap() * f64::from(W) / 2.0;
        let mut v = f64::from(H) / 2.0 - e["v"].as_f64().unwrap() * f64::from(H) / 2.0;
        if round {
            (u, v) = (u.round(), v.round());
        }
        let (du, dv) = shift.get(out.len()).copied().unwrap_or((0.0, 0.0));
        let l = g["landmarks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["name"] == name)
            .unwrap();
        out.push(GeoLandmark {
            label: name.into(),
            u_px: u + du,
            v_px: v + dv,
            position: pos(l),
        });
    }
    out
}

fn frame(focal: f64) -> ActiveFrame {
    ActiveFrame {
        width_mm: 36.0,
        height_mm: 24.0,
        focal_length_mm: focal,
        distortion: None,
    }
}

#[test]
fn t12_finds_the_reference_pointing_from_pixel_positions() {
    let g = golden();
    let k = g["refractionCoefficient"].as_f64().unwrap();
    let camera = pos(&g["camera"]);
    let (az, el) = (
        g["pointing"]["azimuthDeg"].as_f64().unwrap(),
        g["pointing"]["elevationDeg"].as_f64().unwrap(),
    );
    for (focal, roll) in [(24.0, 0.0), (35.0, 0.0), (24.0, 5.0)] {
        let lms = landmarks(&g, focal, roll, false, &[]);
        assert_eq!(lms.len(), 3);
        let r = calibrate_photo(&camera, &frame(focal), W, H, &lms, k, false).unwrap();
        assert!(
            (r.fit.azimuth_deg - az).abs() < 1e-5,
            "{focal}/{roll}: az {} gegen {az}",
            r.fit.azimuth_deg
        );
        assert!(
            (r.fit.elevation_deg - el).abs() < 1e-5,
            "{focal}/{roll}: el {}",
            r.fit.elevation_deg
        );
        assert!(
            (r.fit.roll_deg - roll).abs() < 1e-4,
            "{focal}/{roll}: roll {}",
            r.fit.roll_deg
        );
        assert!(r.fit.rms_px < 0.01, "{focal}/{roll}: {} px", r.fit.rms_px);
        assert_eq!(r.fit.degrees_of_freedom, 3);
        // Entfernungen: Eiger ≈ 6,6 km, Jungfrau ≈ 8,4 km, Mönch ≈ 6,7 km vom Männlichen.
        assert!(
            r.landmarks.iter().all(|l| (4_000.0..12_000.0).contains(&l.range_m)),
            "{:?}",
            r.landmarks
        );
    }
}

#[test]
fn t12_reports_the_size_of_rounding_and_pointing_errors_in_pixels_and_degrees() {
    let g = golden();
    let k = g["refractionCoefficient"].as_f64().unwrap();
    let camera = pos(&g["camera"]);
    // Auf ganze Pixel gerundet: Fehler unter einem Pixel; 1 px bei 24 mm auf 6000 px = 0,0057°.
    let r = calibrate_photo(
        &camera,
        &frame(24.0),
        W,
        H,
        &landmarks(&g, 24.0, 0.0, true, &[]),
        k,
        false,
    )
    .unwrap();
    assert!(
        r.fit.rms_px < 1.0 && r.fit.max_px < 1.5,
        "{} / {}",
        r.fit.rms_px,
        r.fit.max_px
    );
    assert!(r.fit.rms_deg < 0.01);
    // Ein um 40 px falsch gesetzter Punkt (entlang der fast waagrechten Gipfellinie) wird als Abweichung sichtbar: Ausgleichung verteilt den Fehler,
    // der Mittelwert liegt deutlich über 10 px und der Wert in Grad passt dazu (40 px ≈ 0,23°).
    let shifted = landmarks(&g, 24.0, 0.0, true, &[(0.0, 0.0), (0.0, 0.0), (40.0, 0.0)]);
    let r = calibrate_photo(&camera, &frame(24.0), W, H, &shifted, k, false).unwrap();
    assert!(r.fit.max_px > 10.0, "{}", r.fit.max_px);
    assert!(r.fit.rms_deg > 0.05 && r.fit.rms_deg < 0.3, "{}", r.fit.rms_deg);
    assert!((r.fit.rms_deg / r.fit.rms_px - r.fit.deg_per_px).abs() < 0.2 * r.fit.deg_per_px);
}

#[test]
fn t12_refuses_two_points_and_a_landmark_at_the_camera() {
    let g = golden();
    let k = g["refractionCoefficient"].as_f64().unwrap();
    let camera = pos(&g["camera"]);
    let two: Vec<_> = landmarks(&g, 24.0, 0.0, false, &[]).into_iter().take(2).collect();
    let e = calibrate_photo(&camera, &frame(24.0), W, H, &two, k, false).unwrap_err();
    assert_eq!(e, CalibrationError::TooFewPoints(2));

    let mut lms = landmarks(&g, 24.0, 0.0, false, &[]);
    lms[0].position = camera;
    let e = calibrate_photo(&camera, &frame(24.0), W, H, &lms, k, false).unwrap_err();
    assert_eq!(e.code(), "E_CALIBRATION_INPUT");
}
