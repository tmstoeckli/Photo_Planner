//! CAM-001: Bildwinkel aus Profilkombinationen (Konverter, Crop, Bildformat, Fokus-Breathing).
//!
//! Sollwerte analytisch und unabhängig berechnet (Python `math.atan`, 2026-12-15):
//! 2·atan(d / (2·f)).

use pp_photo::camera::field_of_view;
use pp_photo::CameraRigV1;

const TOL_DEG: f64 = 1e-6;

fn rig(extra: &str) -> Result<pp_photo::CameraRig, pp_core::CoreError> {
    let orientation = if extra.contains("\"orientation\"") {
        ""
    } else {
        r#""orientation":"LANDSCAPE","#
    };
    let json = format!(
        r#"{{"schemaVersion":1,"id":"9e4f0a2b-3c5d-4e6f-8a7b-2c3d4e5f6a01","label":"Test",
            "distortionProfileId":null,{orientation}"rollDeg":0,{extra}}}"#
    );
    CameraRigV1::from_json(&json)
}

/// UC-01: Sony α7R V (35,7 × 23,8 mm) mit 200–600 mm bei 600 mm und 1,4×-Konverter = 840 mm.
#[test]
fn sony_600mm_with_14x_converter() {
    let r = rig(
        r#""sensorWidthMm":35.7,"sensorHeightMm":23.8,"focalLengthMm":840,"cropMode":"FULL_SENSOR",
           "cameraBodyId":"5a0e1c00-0000-4000-8000-000000000010","lensId":"5a0e1c00-0000-4000-8000-000000000021",
           "teleconverterId":"5a0e1c00-0000-4000-8000-000000000030""#,
    )
    .expect("gültig");
    let fov = field_of_view(&r).value;
    assert!(
        (fov.horizontal_deg - 2.434704200).abs() < TOL_DEG,
        "{}",
        fov.horizontal_deg
    );
    assert!((fov.vertical_deg - 1.623271831).abs() < TOL_DEG, "{}", fov.vertical_deg);
}

#[test]
fn aps_c_crop_mode() {
    let r =
        rig(r#""sensorWidthMm":35.7,"sensorHeightMm":23.8,"focalLengthMm":600,"cropMode":"APS_C""#).expect("gültig");
    let fov = field_of_view(&r).value;
    assert!((fov.horizontal_deg - 2.272434656).abs() < TOL_DEG);
    assert!((fov.vertical_deg - 1.515066771).abs() < TOL_DEG);
}

#[test]
fn aspect_ratio_crops_the_frame() {
    let base = r#""sensorWidthMm":36,"sensorHeightMm":24,"focalLengthMm":50,"cropMode":"FULL_SENSOR""#;
    let wide = field_of_view(&rig(&format!(r#"{base},"aspectRatio":"16:9""#)).expect("gültig")).value;
    assert!((wide.frame.width_mm - 36.0).abs() < 1e-12);
    assert!((wide.frame.height_mm - 20.25).abs() < 1e-12);
    assert!((wide.horizontal_deg - 39.597752709).abs() < TOL_DEG);
    assert!((wide.vertical_deg - 22.895192527).abs() < TOL_DEG);
    let square = field_of_view(&rig(&format!(r#"{base},"aspectRatio":"1:1""#)).expect("gültig")).value;
    assert_eq!((square.frame.width_mm, square.frame.height_mm), (24.0, 24.0));
    let portrait = rig(&format!(r#"{base},"aspectRatio":"4:3","orientation":"PORTRAIT""#)).expect("gültig");
    let f = portrait.active_frame();
    assert_eq!((f.width_mm, f.height_mm), (24.0, 32.0));
    let native = field_of_view(&rig(&format!(r#"{base},"aspectRatio":"NATIVE""#)).expect("gültig")).value;
    assert_eq!((native.frame.width_mm, native.frame.height_mm), (36.0, 24.0));
}

#[test]
fn focus_breathing_thin_lens_and_measured() {
    let base = r#""sensorWidthMm":36,"sensorHeightMm":24,"focalLengthMm":50,"cropMode":"FULL_SENSOR""#;
    let thin = field_of_view(
        &rig(&format!(
            r#"{base},"focusDistanceM":1,"focusBreathing":{{"kind":"THIN_LENS"}}"#
        ))
        .expect("gültig"),
    );
    assert!((thin.value.frame.focal_length_mm - 52.631578947).abs() < 1e-6);
    assert!((thin.value.horizontal_deg - 37.761375931).abs() < TOL_DEG);
    assert!(thin.warnings.is_empty());

    let measured = r#""focusBreathing":{"kind":"MEASURED","scaleAtMinFocus":0.8,"minFocusDistanceM":2.4}"#;
    let at = |u: f64| {
        rig(&format!(r#"{base},"focusDistanceM":{u},{measured}"#))
            .expect("gültig")
            .effective_focal_length_mm()
    };
    assert!((at(2.4) - 40.0).abs() < 1e-9, "Naheinstellgrenze");
    assert!((at(4.8) - 45.0).abs() < 1e-9, "halbe Wirkung bei doppelter Distanz");
    assert!((at(1.0) - 40.0).abs() < 1e-9, "unter der Grenze nicht weiter");
    let infinity = rig(&format!("{base},{measured}")).expect("gültig");
    assert_eq!(infinity.effective_focal_length_mm(), 50.0);

    // Fokus gesetzt, Breathing unbekannt: Rechnung für Unendlich mit Warnung.
    let unknown = field_of_view(&rig(&format!(r#"{base},"focusDistanceM":3"#)).expect("gültig"));
    assert_eq!(unknown.value.frame.focal_length_mm, 50.0);
    assert_eq!(unknown.warnings.len(), 1);
}

#[test]
fn invalid_combinations_are_rejected() {
    let base = r#""sensorWidthMm":36,"sensorHeightMm":24,"focalLengthMm":600,"cropMode":"FULL_SENSOR""#;
    assert!(
        rig(&format!(r#"{base},"focusDistanceM":0.6"#)).is_err(),
        "Fokus näher als Brennweite"
    );
    assert!(rig(&format!(
        r#"{base},"teleconverterId":"5a0e1c00-0000-4000-8000-000000000030""#
    ))
    .is_err());
    assert!(rig(&format!(r#"{base},"aspectRatio":"5:4""#)).is_err());
    assert!(rig(&format!(
        r#"{base},"focusBreathing":{{"kind":"MEASURED","scaleAtMinFocus":0.8}}"#
    ))
    .is_err());
}
