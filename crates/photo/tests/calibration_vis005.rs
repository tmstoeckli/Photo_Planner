#![allow(missing_docs, clippy::unwrap_used)]
//! VIS-005 (P5 Etappe 1): Foto-Kalibrierung aus Landmarken.
//!
//! Sollwerte 1 sind von Hand gerechnet (Lochkamera, Blick nach Norden, waagrecht, f = 100 mm, Fenster 36 × 24 mm auf
//! 3600 × 2400 px, also 0,01 mm je Pixel): ein Punkt 10 mm rechts der Mitte liegt bei Azimut atan(10/100) = 5,7105931°,
//! ein Punkt 10 mm über der Mitte bei Elevation atan(10/100), ein Punkt 15 mm links bei Azimut −atan(15/100) =
//! −8,5307656°. Die weiteren Fälle erzeugen die Fotolagen aus einer bekannten Ausrichtung mit der Projektion des
//! Suchers und prüfen, dass die Kalibrierung sie zurückfindet.

use pp_core::units::Angle;
use pp_photo::calibration::{calibrate, CalibrationError, LandmarkObservation};
use pp_photo::{ActiveFrame, CameraPointing, FrameDistortion};

fn frame(f: f64) -> ActiveFrame {
    ActiveFrame {
        width_mm: 36.0,
        height_mm: 24.0,
        focal_length_mm: f,
        distortion: None,
    }
}

fn lm(label: &str, u: f64, v: f64, az: f64, el: f64) -> LandmarkObservation {
    LandmarkObservation {
        label: label.into(),
        u_px: u,
        v_px: v,
        azimuth_deg: az,
        elevation_deg: el,
    }
}

/// Fotolage (Pixel) einer Richtung für eine Ausrichtung.
fn pixel(frame: &ActiveFrame, w: f64, h: f64, pointing: &CameraPointing, az: f64, el: f64) -> (f64, f64) {
    let ip = pointing
        .project(frame, Angle::from_degrees(az), Angle::from_degrees(el))
        .unwrap();
    (
        ip.x_mm / frame.width_mm * w + w / 2.0,
        h / 2.0 - ip.y_mm / frame.height_mm * h,
    )
}

#[test]
fn hand_computed_case_recovers_north_level() {
    let pts = [
        lm("rechts", 2800.0, 1200.0, 5.710_593_1, 0.0),
        lm("oben", 1800.0, 200.0, 0.0, 5.710_593_1),
        lm("links", 300.0, 1200.0, -8.530_765_6, 0.0),
    ];
    let r = calibrate(&frame(100.0), 3600, 2400, &pts, false).unwrap();
    let az = if r.azimuth_deg > 180.0 {
        r.azimuth_deg - 360.0
    } else {
        r.azimuth_deg
    };
    assert!(az.abs() < 1e-4, "{az}");
    assert!(r.elevation_deg.abs() < 1e-4);
    assert!(r.roll_deg.abs() < 1e-4);
    assert!(r.rms_px < 0.01, "{}", r.rms_px);
    assert_eq!(r.degrees_of_freedom, 3);
    // 1 px = atan(0,01/100) = 0,00573°
    assert!((r.deg_per_px - 0.005_729_577_8).abs() < 1e-8);
}

#[test]
fn recovers_a_known_pointing_with_roll_from_five_points() {
    let f = frame(200.0);
    let truth = CameraPointing {
        azimuth: Angle::from_degrees(123.4),
        elevation: Angle::from_degrees(8.7),
        roll: Angle::from_degrees(2.3),
    };
    let (w, h) = (6000.0, 4000.0);
    // Richtungen, die im Bild liegen: über unproject aus Bildpunkten.
    let image = [(-12.0, 6.0), (10.0, 8.0), (3.0, -7.0), (-6.0, -9.0), (14.0, -2.0)];
    let pts: Vec<_> = image
        .iter()
        .enumerate()
        .map(|(i, (x, y))| {
            let (az, el) = truth.unproject(&f, *x, *y);
            let (u, v) = pixel(&f, w, h, &truth, az.degrees(), el.degrees());
            lm(&format!("P{i}"), u, v, az.degrees(), el.degrees())
        })
        .collect();
    let r = calibrate(&f, 6000, 4000, &pts, false).unwrap();
    assert!((r.azimuth_deg - 123.4).abs() < 1e-5, "{}", r.azimuth_deg);
    assert!((r.elevation_deg - 8.7).abs() < 1e-5);
    assert!((r.roll_deg - 2.3).abs() < 1e-5);
    assert!(r.rms_px < 1e-3);
    assert_eq!(r.degrees_of_freedom, 7);
}

#[test]
fn measurement_errors_show_up_as_residuals() {
    let f = frame(200.0);
    let truth = CameraPointing {
        azimuth: Angle::from_degrees(250.0),
        elevation: Angle::from_degrees(-3.0),
        roll: Angle::from_degrees(-1.0),
    };
    let (w, h) = (6000.0, 4000.0);
    let image = [
        (-12.0, 6.0),
        (10.0, 8.0),
        (3.0, -7.0),
        (-6.0, -9.0),
        (14.0, -2.0),
        (0.0, 1.0),
    ];
    let noise = [
        (2.0, -1.0),
        (-1.5, 2.5),
        (0.0, 0.0),
        (3.0, 1.0),
        (-2.0, -2.0),
        (1.0, 0.5),
    ];
    let pts: Vec<_> = image
        .iter()
        .zip(noise)
        .enumerate()
        .map(|(i, ((x, y), (nu, nv)))| {
            let (az, el) = truth.unproject(&f, *x, *y);
            let (u, v) = pixel(&f, w, h, &truth, az.degrees(), el.degrees());
            lm(&format!("P{i}"), u + nu, v + nv, az.degrees(), el.degrees())
        })
        .collect();
    let r = calibrate(&f, 6000, 4000, &pts, false).unwrap();
    // Die Ausrichtung weicht höchstens um die Messfehler ab (1 px = 0,0029°).
    assert!((r.azimuth_deg - 250.0).abs() < 0.01, "{}", r.azimuth_deg);
    assert!((r.elevation_deg + 3.0).abs() < 0.01);
    assert!((r.roll_deg + 1.0).abs() < 0.02);
    // Der Fehler wird ausgewiesen: von der Grösse der Messfehler (bis 3 px), nicht null.
    assert!(r.rms_px > 0.5 && r.rms_px < 4.0, "{}", r.rms_px);
    assert!(r.max_px >= r.rms_px);
    assert!(r.rms_deg > 0.0 && (r.rms_deg - r.rms_px * r.deg_per_px).abs() < 0.2 * r.rms_px * r.deg_per_px);
    assert!(r.residuals.iter().all(|x| x.error_px.is_finite() && x.error_deg > 0.0));
}

#[test]
fn focal_length_is_found_when_asked() {
    let truth_f = frame(300.0);
    let truth = CameraPointing {
        azimuth: Angle::from_degrees(40.0),
        elevation: Angle::from_degrees(12.0),
        roll: Angle::from_degrees(0.5),
    };
    let (w, h) = (6000.0, 4000.0);
    let image = [(-14.0, 7.0), (12.0, 9.0), (2.0, -8.0), (-8.0, -10.0)];
    let pts: Vec<_> = image
        .iter()
        .enumerate()
        .map(|(i, (x, y))| {
            let (az, el) = truth.unproject(&truth_f, *x, *y);
            let (u, v) = pixel(&truth_f, w, h, &truth, az.degrees(), el.degrees());
            lm(&format!("P{i}"), u, v, az.degrees(), el.degrees())
        })
        .collect();
    // Falsche Angabe 280 mm statt 300 mm.
    let r = calibrate(&frame(280.0), 6000, 4000, &pts, true).unwrap();
    assert!(r.focal_fitted);
    assert!((r.focal_length_mm - 300.0).abs() < 0.01, "{}", r.focal_length_mm);
    assert_eq!(r.degrees_of_freedom, 4);
    // Ohne Mitbestimmung bleibt dagegen ein deutlicher Fehler sichtbar.
    let fixed = calibrate(&frame(280.0), 6000, 4000, &pts, false).unwrap();
    assert!(fixed.rms_px > 20.0, "{}", fixed.rms_px);
}

#[test]
fn works_with_distortion_and_a_wide_angle() {
    let mut f = frame(24.0);
    f.distortion = Some(FrameDistortion {
        k1: -0.08,
        k2: 0.01,
        k3: 0.0,
        norm_radius_mm: 21.6,
    });
    let truth = CameraPointing {
        azimuth: Angle::from_degrees(310.0),
        elevation: Angle::from_degrees(4.0),
        roll: Angle::from_degrees(-4.0),
    };
    let (w, h) = (6000.0, 4000.0);
    let image = [(-15.0, 9.0), (14.0, 8.0), (1.0, -3.0), (-9.0, -10.0), (16.0, -9.0)];
    let pts: Vec<_> = image
        .iter()
        .enumerate()
        .map(|(i, (x, y))| {
            let (az, el) = truth.unproject(&f, *x, *y);
            let (u, v) = pixel(&f, w, h, &truth, az.degrees(), el.degrees());
            lm(&format!("P{i}"), u, v, az.degrees(), el.degrees())
        })
        .collect();
    let r = calibrate(&f, 6000, 4000, &pts, false).unwrap();
    assert!((r.azimuth_deg - 310.0).abs() < 1e-4, "{}", r.azimuth_deg);
    assert!((r.elevation_deg - 4.0).abs() < 1e-4);
    assert!((r.roll_deg + 4.0).abs() < 1e-4);
    assert!(r.rms_px < 0.01);
}

#[test]
fn a_strongly_rolled_camera_is_found() {
    let f = frame(100.0);
    for roll in [75.0, -120.0, 170.0] {
        let truth = CameraPointing {
            azimuth: Angle::from_degrees(90.0),
            elevation: Angle::from_degrees(20.0),
            roll: Angle::from_degrees(roll),
        };
        let image = [(-12.0, 6.0), (10.0, 8.0), (3.0, -7.0), (-6.0, -9.0)];
        let pts: Vec<_> = image
            .iter()
            .enumerate()
            .map(|(i, (x, y))| {
                let (az, el) = truth.unproject(&f, *x, *y);
                let (u, v) = pixel(&f, 3600.0, 2400.0, &truth, az.degrees(), el.degrees());
                lm(&format!("P{i}"), u, v, az.degrees(), el.degrees())
            })
            .collect();
        let r = calibrate(&f, 3600, 2400, &pts, false).unwrap();
        assert!(
            (r.roll_deg - roll).abs() < 1e-3 || ((r.roll_deg - roll).abs() - 360.0).abs() < 1e-3,
            "{roll}: {}",
            r.roll_deg
        );
        assert!(r.rms_px < 0.01, "{roll}: {}", r.rms_px);
    }
}

#[test]
fn fewer_than_three_or_collinear_points_are_refused() {
    let two = [lm("a", 1000.0, 1000.0, 0.0, 0.0), lm("b", 2000.0, 1500.0, 3.0, 1.0)];
    let e = calibrate(&frame(100.0), 3600, 2400, &two, false).unwrap_err();
    assert_eq!(e, CalibrationError::TooFewPoints(2));
    assert_eq!(e.code(), "E_CALIBRATION_POINTS");

    // Drei Punkte auf einer Geraden im Bild.
    let line = [
        lm("a", 500.0, 500.0, 0.0, 0.0),
        lm("b", 1500.0, 1000.0, 2.0, 1.0),
        lm("c", 2500.0, 1500.0, 4.0, 2.0),
    ];
    let e = calibrate(&frame(100.0), 3600, 2400, &line, false).unwrap_err();
    assert_eq!(e, CalibrationError::Collinear);
    assert_eq!(e.code(), "E_CALIBRATION_COLLINEAR");
}

#[test]
fn contradicting_points_report_a_large_error_not_a_guess() {
    // Drei Landmarken, deren Richtungen nicht zu ihren Bildlagen passen (Zuordnung vertauscht).
    let pts = [
        lm("a", 2800.0, 1200.0, 0.0, 6.0),
        lm("b", 1800.0, 200.0, 8.0, 0.0),
        lm("c", 300.0, 1200.0, -6.0, 0.0),
    ];
    let r = calibrate(&frame(100.0), 3600, 2400, &pts, false);
    match r {
        Ok(fit) => assert!(fit.rms_px > 50.0, "{}", fit.rms_px),
        Err(e) => assert_eq!(e, CalibrationError::NotConverged),
    }
}

#[test]
fn bad_input_is_refused() {
    let pts = [
        lm("a", f64::NAN, 1.0, 0.0, 0.0),
        lm("b", 2.0, 3.0, 1.0, 0.0),
        lm("c", 5.0, 9.0, 2.0, 1.0),
    ];
    assert!(matches!(
        calibrate(&frame(100.0), 3600, 2400, &pts, false),
        Err(CalibrationError::Invalid(_))
    ));
    let ok = [
        lm("a", 100.0, 100.0, 0.0, 0.0),
        lm("b", 2000.0, 300.0, 1.0, 0.0),
        lm("c", 900.0, 2000.0, 2.0, 1.0),
    ];
    assert!(matches!(
        calibrate(&frame(100.0), 0, 2400, &ok, false),
        Err(CalibrationError::Invalid(_))
    ));
    assert!(matches!(
        calibrate(&frame(0.0), 3600, 2400, &ok, false),
        Err(CalibrationError::Invalid(_))
    ));
}
