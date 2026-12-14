//! Referenzfall 6 / GC-06: Bildwinkel einer Vollformatkamera bei 600 mm (VIS-001).
//!
//! Sollwerte analytisch und unabhängig berechnet (Python `math.atan`, 2026-12-14):
//! 2·atan(d / (2·f)) für 36 × 24 mm. Konzept GC-06 nennt «ca. 3,44° × 2,29°».

use pp_photo::camera::field_of_view;
use pp_photo::CameraRigV1;

const TOL_DEG: f64 = 1e-6;

fn rig(json_extra: &str) -> pp_photo::CameraRig {
    let json = format!(
        r#"{{"schemaVersion":1,"id":"9e4f0a2b-3c5d-4e6f-8a7b-2c3d4e5f6a01","label":"Test",
            "distortionProfileId":null,{json_extra}}}"#
    );
    CameraRigV1::from_json(&json).expect("gültiger CameraRig")
}

#[test]
fn gc06_full_frame_600mm() {
    let r = rig(
        r#""sensorWidthMm":36,"sensorHeightMm":24,"focalLengthMm":600,"cropMode":"FULL_SENSOR","orientation":"LANDSCAPE","rollDeg":0"#,
    );
    let fov = field_of_view(&r).value;
    assert!(
        (fov.horizontal_deg - 3.436716).abs() < TOL_DEG,
        "{}",
        fov.horizontal_deg
    );
    assert!((fov.vertical_deg - 2.291526).abs() < TOL_DEG, "{}", fov.vertical_deg);
    assert!((fov.diagonal_deg - 4.129868).abs() < TOL_DEG, "{}", fov.diagonal_deg);
    // Konzept GC-06: «ca. 3,44° × 2,29°»
    assert_eq!(
        format!("{:.2} × {:.2}", fov.horizontal_deg, fov.vertical_deg),
        "3.44 × 2.29"
    );
}

#[test]
fn full_frame_50mm() {
    let r = rig(
        r#""sensorWidthMm":36,"sensorHeightMm":24,"focalLengthMm":50,"cropMode":"FULL_SENSOR","orientation":"LANDSCAPE","rollDeg":0"#,
    );
    let fov = field_of_view(&r).value;
    assert!((fov.horizontal_deg - 39.597753).abs() < TOL_DEG);
    assert!((fov.vertical_deg - 26.991467).abs() < TOL_DEG);
    assert!((fov.diagonal_deg - 46.793003).abs() < TOL_DEG);
}

#[test]
fn portrait_swaps_axes() {
    let r = rig(
        r#""sensorWidthMm":36,"sensorHeightMm":24,"focalLengthMm":600,"cropMode":"FULL_SENSOR","orientation":"PORTRAIT","rollDeg":0"#,
    );
    let fov = field_of_view(&r).value;
    assert!((fov.horizontal_deg - 2.291526).abs() < TOL_DEG);
    assert!((fov.vertical_deg - 3.436716).abs() < TOL_DEG);
}

#[test]
fn aps_c_crop_on_full_frame_sensor() {
    // Fixture tests/contracts/valid/camera-rig.v1.json: 35,9 × 24 mm, APS-C, Hochformat, 200 mm.
    let json = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/contracts/valid/camera-rig.v1.json"
    ))
    .expect("Fixture lesbar");
    let r = CameraRigV1::from_json(&json).expect("Fixture gültig");
    let fov = field_of_view(&r).value;
    // Hochformat: horizontal = kurze Seite 24/1,5 = 16 mm → 2·atan(16/400)
    assert!((fov.horizontal_deg - 4.581220).abs() < 1e-5, "{}", fov.horizontal_deg);
    assert!((fov.vertical_deg - 6.848230).abs() < 1e-5, "{}", fov.vertical_deg);
}

#[test]
fn invalid_rigs_are_rejected() {
    let base =
        r#""sensorWidthMm":36,"sensorHeightMm":24,"cropMode":"FULL_SENSOR","orientation":"LANDSCAPE","rollDeg":0"#;
    for (extra, code) in [
        (format!(r#"{base},"focalLengthMm":0"#), "E_OUT_OF_RANGE"),
        (
            r#""sensorWidthMm":36,"sensorHeightMm":24,"focalLengthMm":50,"cropMode":"CUSTOM","orientation":"LANDSCAPE","rollDeg":0"#.to_owned(),
            "E_INVALID_CONTRACT",
        ),
        (format!(r#"{base},"focalLengthMm":50,"extra":1"#), "E_INVALID_CONTRACT"),
    ] {
        let json = format!(
            r#"{{"schemaVersion":1,"id":"9e4f0a2b-3c5d-4e6f-8a7b-2c3d4e5f6a01","label":"Test","distortionProfileId":null,{extra}}}"#
        );
        let err = CameraRigV1::from_json(&json).expect_err("muss abgelehnt werden");
        assert_eq!(err.code(), code, "{extra}");
    }
}
