//! VIS-002 (P3 Etappe 9): radiale Verzeichnung nach Brown-Conrady im Kameramodell.
//!
//! Referenzen unabhängig vom Code unter Test:
//! * Vorwärts: Formel r_d = r_u·(1 + k1·r_u² + k2·r_u⁴ + k3·r_u⁶) direkt auf den Lochkamera-Bildpunkt.
//! * Rückwärts (nur k1): Wurzel der Kubik k1·r³ + r − r_d = 0 geschlossen nach Cardano bzw. trigonometrisch.
//! * Abnahme «Profil ein/aus zeigt erwartete, reproduzierbare Projektion»: aus = Lochkamera Bit für Bit,
//!   ein = Formel, zweimal gerechnet identisch.
#![allow(missing_docs)]

use pp_core::units::Angle;
use pp_photo::camera::field_of_view;
use pp_photo::distortion::FrameDistortion;
use pp_photo::{aim_for_image_point, CameraPointing, CameraRig, CameraRigV1};

fn rig(focal: f64, portrait: bool, distortion: Option<(f64, f64, f64, bool)>) -> CameraRig {
    let d = distortion.map_or(String::new(), |(k1, k2, k3, on)| {
        format!(
            r#","distortion":{{"k1":{k1},"k2":{k2},"k3":{k3},"lensFocalLengthMm":{focal},"interpolated":false,"enabled":{on}}}"#
        )
    });
    CameraRigV1::from_json(&format!(
        r#"{{"schemaVersion":1,"id":"9e4f0a2b-3c5d-4e6f-8a7b-2c3d4e5f6a01","label":"Test",
        "sensorWidthMm":36,"sensorHeightMm":24,"focalLengthMm":{focal},"cropMode":"FULL_SENSOR",
        "orientation":"{}","rollDeg":0,"distortionProfileId":null{d}}}"#,
        if portrait { "PORTRAIT" } else { "LANDSCAPE" }
    ))
    .expect("Rig")
}

const R_NORM: f64 = 21.633_307_652_783_937; // hypot(36, 24) / 2

fn pointing(az: f64, el: f64, roll: f64) -> CameraPointing {
    CameraPointing {
        azimuth: Angle::from_degrees(az),
        elevation: Angle::from_degrees(el),
        roll: Angle::from_degrees(roll),
    }
}

/// Reelle Wurzel von k·r³ + r − d = 0 in [0, Ecke] (unabhängig: Cardano für k > 0, trigonometrisch für k < 0).
fn cubic_root(k: f64, d: f64) -> f64 {
    if k == 0.0 {
        return d;
    }
    // r³ + p·r + q = 0 mit p = 1/k, q = −d/k
    let (p, q) = (1.0 / k, -d / k);
    let disc = (q / 2.0).powi(2) + (p / 3.0).powi(3);
    if disc >= 0.0 {
        let s = disc.sqrt();
        (-q / 2.0 + s).cbrt() + (-q / 2.0 - s).cbrt()
    } else {
        // drei reelle Wurzeln; gesucht ist die kleinste positive
        let m = 2.0 * (-p / 3.0).sqrt();
        let theta = ((3.0 * q) / (p * m)).acos() / 3.0;
        (0..3)
            .map(|j| m * (theta - 2.0 * std::f64::consts::PI * f64::from(j) / 3.0).cos())
            .filter(|r| *r >= 0.0)
            .fold(f64::INFINITY, f64::min)
    }
}

#[test]
fn forward_projection_follows_brown_conrady() {
    let (k1, k2, k3) = (-0.0375, 0.005, -0.001);
    let on = rig(20.0, false, Some((k1, k2, k3, true))).active_frame();
    let pin = rig(20.0, false, None).active_frame();
    let p = pointing(140.0, 12.0, 7.0);
    let mut n = 0;
    for da in [-38.0, -20.0, -5.0, 0.0, 9.0, 31.0, 40.0] {
        for de in [-26.0, -11.0, 0.0, 4.0, 22.0, 27.0] {
            let (a, e) = (Angle::from_degrees(140.0 + da), Angle::from_degrees(12.0 + de));
            let (Some(u), Some(d)) = (p.project(&pin, a, e), p.project(&on, a, e)) else {
                continue;
            };
            let r = u.x_mm.hypot(u.y_mm) / R_NORM;
            if r > 1.0 {
                continue; // jenseits der Sensorecke gilt die geradlinige Fortsetzung
            }
            let f = 1.0 + k1 * r.powi(2) + k2 * r.powi(4) + k3 * r.powi(6);
            assert!((d.x_mm - u.x_mm * f).abs() < 1e-12, "x bei {da}/{de}");
            assert!((d.y_mm - u.y_mm * f).abs() < 1e-12, "y bei {da}/{de}");
            n += 1;
        }
    }
    assert!(n >= 25, "zu wenige Punkte: {n}");
}

#[test]
fn inverse_matches_closed_form_for_k1() {
    for k1 in [-0.14, -0.1, -0.02, 0.015, 0.08, 0.3] {
        let d = FrameDistortion {
            k1,
            k2: 0.0,
            k3: 0.0,
            norm_radius_mm: R_NORM,
        };
        for i in 0..=100 {
            let r_u = f64::from(i) / 100.0;
            let r_d = r_u * (1.0 + k1 * r_u * r_u);
            let closed = cubic_root(k1, r_d);
            assert!((closed - r_u).abs() < 1e-12, "Referenz k1 = {k1}, r = {r_u}: {closed}");
            assert!((d.undistort_radius(r_d) - closed).abs() < 1e-13, "k1 = {k1}, r = {r_u}");
        }
    }
}

#[test]
fn unproject_inverts_project_and_aim_lands_on_point() {
    for (focal, portrait, roll) in [(14.0, false, 0.0), (20.0, true, -12.0), (50.0, false, 30.0)] {
        let r = rig(focal, portrait, Some((-0.06, 0.012, -0.002, true)));
        let frame = r.active_frame();
        let p = pointing(200.0, 8.0, roll);
        let (hw, hh) = (frame.width_mm / 2.0, frame.height_mm / 2.0);
        for (u, v) in [
            (0.0, 0.0),
            (1.0 / 3.0, 1.0 / 3.0),
            (-0.9, 0.95),
            (0.999, -0.999),
            (-0.236, 0.236),
        ] {
            let (a, e) = p.unproject(&frame, u * hw, v * hh);
            let back = p.project(&frame, a, e).expect("vor der Kamera");
            assert!(
                (back.u - u).abs() < 1e-11 && (back.v - v).abs() < 1e-11,
                "{focal} mm ({u}, {v}): {back:?}"
            );
            // dieselbe Richtung auf den Drittelpunkt unten rechts legen
            let (tx, ty) = (hw / 3.0, -hh / 3.0);
            let aim = aim_for_image_point(&frame, p.roll, a, e, tx, ty)
                .unwrap_or_else(|| panic!("erreichbar: {focal} mm, ({u}, {v})"));
            let at = aim.project(&frame, a, e).expect("vor der Kamera");
            assert!(
                (at.x_mm - tx).abs() < 1e-9 && (at.y_mm - ty).abs() < 1e-9,
                "Ziel {u}/{v}"
            );
        }
    }
}

#[test]
fn field_of_view_uses_true_edge() {
    // k1 = −0,05 (Tonne): der Bildrand bildet einen grösseren Winkel ab als die Lochkamera.
    let k1 = -0.05;
    let result = field_of_view(&rig(20.0, false, Some((k1, 0.0, 0.0, true))));
    assert!(result.warnings.is_empty());
    let fov = result.value;
    let pin = field_of_view(&rig(20.0, false, None)).value;
    let half = |mm: f64| {
        let r_u = cubic_root(k1, mm / R_NORM) * R_NORM;
        2.0 * (r_u / 20.0).atan().to_degrees()
    };
    assert!(
        (fov.horizontal_deg - half(18.0)).abs() < 1e-10,
        "{}",
        fov.horizontal_deg
    );
    assert!((fov.vertical_deg - half(12.0)).abs() < 1e-10);
    assert!((fov.diagonal_deg - half(R_NORM)).abs() < 1e-10);
    assert!(fov.horizontal_deg > pin.horizontal_deg);
    // Ecke: −5 % → Lochkamera-Radius r_u mit r_u·(1 − 0,05·r_u²) = 1
    assert!((pin.diagonal_deg - 2.0 * (R_NORM / 20.0).atan().to_degrees()).abs() < 1e-12);
}

#[test]
fn profile_off_is_pinhole_and_on_is_reproducible() {
    let off = rig(24.0, false, Some((-0.04, 0.0, 0.0, false))).active_frame();
    let none = rig(24.0, false, None).active_frame();
    assert_eq!(off, none, "ausgeschaltet = Lochkamera");
    let on1 = rig(24.0, false, Some((-0.04, 0.0, 0.0, true))).active_frame();
    let on2 = rig(24.0, false, Some((-0.04, 0.0, 0.0, true))).active_frame();
    let p = pointing(10.0, 3.0, 0.0);
    let (a, e) = (Angle::from_degrees(42.0), Angle::from_degrees(15.0));
    let (x, y) = (p.project(&on1, a, e).expect("x"), p.project(&on2, a, e).expect("y"));
    assert_eq!(x, y);
    // Bildmitte und Massstab dort unverändert
    let c = p
        .project(&on1, Angle::from_degrees(10.0), Angle::from_degrees(3.0))
        .expect("Mitte");
    assert!(c.x_mm.abs() < 1e-12 && c.y_mm.abs() < 1e-12);
    // Ecke: −4 %
    let d = on1.distortion.expect("ein");
    assert!((d.corner_percent() + 4.0).abs() < 1e-12);
    let (cx, cy) = d.distort(18.0, 12.0);
    assert!((cx.hypot(cy) - 0.96 * R_NORM).abs() < 1e-12);
}

#[test]
fn rig_contract_checks_distortion() {
    let bad = CameraRigV1::from_json(
        r#"{"schemaVersion":1,"id":"9e4f0a2b-3c5d-4e6f-8a7b-2c3d4e5f6a01","label":"Test",
        "sensorWidthMm":36,"sensorHeightMm":24,"focalLengthMm":20,"cropMode":"FULL_SENSOR",
        "orientation":"LANDSCAPE","rollDeg":0,"distortionProfileId":null,
        "distortion":{"k1":-0.4,"k2":0,"k3":0,"lensFocalLengthMm":20,"interpolated":false,"enabled":true}}"#,
    );
    assert_eq!(bad.expect_err("nicht umkehrbar").code(), "E_OUT_OF_RANGE");
    let unknown = CameraRigV1::from_json(
        r#"{"schemaVersion":1,"id":"9e4f0a2b-3c5d-4e6f-8a7b-2c3d4e5f6a01","label":"Test",
        "sensorWidthMm":36,"sensorHeightMm":24,"focalLengthMm":20,"cropMode":"FULL_SENSOR",
        "orientation":"LANDSCAPE","rollDeg":0,"distortionProfileId":null,
        "distortion":{"k1":-0.04,"k2":0,"k3":0,"lensFocalLengthMm":20,"interpolated":false,"enabled":true,"x":1}}"#,
    );
    assert!(unknown.is_err());
}
