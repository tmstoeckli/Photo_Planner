//! Kamerapose (P6 Etappe 2): Matrizen aus bekannter Blickrichtung aufbauen und zurückrechnen; Vorzeichen gegen
//! die Abbildung des Desktops (`pp_photo::CameraPointing`) prüfen.
#![allow(missing_docs, clippy::unwrap_used)]

use pp_core::units::Angle;
use pp_mobile::camera_pose;
use pp_mobile::pose::{pose, PoseRequest, Target};

/// Matrix (zeilenweise, Welt = R · Gerät) eines Telefons im Hochformat, dessen Rückkamera nach (magnetischem)
/// Azimut/Elevation blickt und um `roll` gedreht ist – dieselbe Basis wie in `pp_photo::projection`.
fn matrix(az: f64, el: f64, roll: f64) -> [f64; 9] {
    let (sa, ca) = az.to_radians().sin_cos();
    let (se, ce) = el.to_radians().sin_cos();
    let (sr, cr) = roll.to_radians().sin_cos();
    let forward = [ce * sa, ce * ca, se];
    let right = [ca, -sa, 0.0];
    let up = [-sa * se, -ca * se, ce];
    let right_r: [f64; 3] = std::array::from_fn(|i| right[i] * cr - up[i] * sr);
    let up_r: [f64; 3] = std::array::from_fn(|i| up[i] * cr + right[i] * sr);
    let z = forward.map(|v| -v);
    [
        right_r[0], up_r[0], z[0], right_r[1], up_r[1], z[1], right_r[2], up_r[2], z[2],
    ]
}

fn request(rotation: [f64; 9], declination_deg: f64, targets: Vec<Target>) -> PoseRequest {
    PoseRequest {
        rotation,
        declination_deg,
        targets,
    }
}

fn close(a: f64, b: f64) -> bool {
    ((a - b + 180.0).rem_euclid(360.0) - 180.0).abs() < 1e-9
}

#[test]
fn pointing_and_roll_are_recovered_over_the_whole_sky() {
    for az in [0.0, 37.0, 90.0, 181.0, 270.0, 359.0] {
        for el in [-70.0, -10.0, 0.0, 25.0, 80.0] {
            for roll in [-150.0, -30.0, 0.0, 12.0, 90.0] {
                let p = pose(&request(matrix(az, el, roll), 0.0, vec![])).unwrap();
                assert!(close(p.azimuth_deg, az), "az {az} {el} {roll}: {}", p.azimuth_deg);
                assert!((p.elevation_deg - el).abs() < 1e-9, "el {el}: {}", p.elevation_deg);
                assert!(close(p.roll_deg, roll), "roll {az} {el} {roll}: {}", p.roll_deg);
                assert!(!p.near_vertical);
            }
        }
    }
}

#[test]
fn a_phone_held_upright_towards_magnetic_north_looks_at_the_declination() {
    // Hochformat, Kamera nach Norden: rechts = Ost, oben = Zenit, zum Benutzer = Süd.
    let north = [1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0];
    let p = pose(&request(north, 3.2, vec![])).unwrap();
    assert!(close(p.azimuth_deg, 3.2), "{}", p.azimuth_deg);
    assert!(p.elevation_deg.abs() < 1e-9 && p.roll_deg.abs() < 1e-9);
    // Flach auf dem Tisch: die Rückkamera blickt senkrecht nach unten.
    let flat = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let p = pose(&request(flat, 0.0, vec![])).unwrap();
    assert!(p.near_vertical && (p.elevation_deg + 90.0).abs() < 1e-9);
}

#[test]
fn offsets_to_targets_have_the_expected_signs_and_size() {
    let target = |name: &str, az: f64, el: f64| Target {
        name: name.into(),
        azimuth_deg: az,
        elevation_deg: el,
    };
    let p = pose(&request(
        matrix(350.0, 0.0, 0.0),
        0.0,
        vec![
            target("rechts", 10.0, 0.0),
            target("oben", 350.0, 15.0),
            target("hinten", 170.0, 0.0),
        ],
    ))
    .unwrap();
    assert!(close(p.targets[0].azimuth_difference_deg, 20.0) && (p.targets[0].separation_deg - 20.0).abs() < 1e-9);
    assert!((p.targets[1].elevation_difference_deg - 15.0).abs() < 1e-9);
    assert!((p.targets[2].separation_deg - 180.0).abs() < 1e-6);
}

#[test]
fn the_roll_sign_matches_the_desktop_projection() {
    // Oberkante nach rechts gekippt (positiver Roll): ein Punkt genau über der Achse erscheint links.
    let p = pose(&request(matrix(100.0, 10.0, 30.0), 0.0, vec![])).unwrap();
    assert!(close(p.roll_deg, 30.0));
    let desktop = pp_photo::projection::CameraPointing {
        azimuth: Angle::from_degrees(p.azimuth_deg),
        elevation: Angle::from_degrees(p.elevation_deg),
        roll: Angle::from_degrees(p.roll_deg),
    };
    let frame = pp_photo::ActiveFrame {
        width_mm: 36.0,
        height_mm: 24.0,
        focal_length_mm: 50.0,
        distortion: None,
    };
    let above = desktop
        .project(&frame, Angle::from_degrees(100.0), Angle::from_degrees(15.0))
        .unwrap();
    assert!(above.x_mm < 0.0, "x = {}", above.x_mm);
}

#[test]
fn invalid_requests_are_refused_with_a_code() {
    let mirrored = [-1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let zero = [0.0; 9];
    for bad in [mirrored, zero] {
        assert_eq!(pose(&request(bad, 0.0, vec![])).unwrap_err().code, "E_MOBILE_REQUEST");
    }
    assert_eq!(camera_pose("{}").unwrap_err().code, "E_MOBILE_REQUEST");
    let ok = r#"{"rotation":[1,0,0,0,0,-1,0,1,0],"declinationDeg":3.0}"#;
    assert!(camera_pose(ok).unwrap().contains("\"azimuthDeg\":3.0"));
}
