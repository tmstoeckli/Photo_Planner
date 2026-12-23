//! Kamerapose (P6 Etappe 2): Matrizen aus bekannter Blickrichtung aufbauen und zurückrechnen; Vorzeichen gegen
//! die Abbildung des Desktops (`pp_photo::CameraPointing`) prüfen.
#![allow(missing_docs, clippy::unwrap_used)]

use pp_core::units::Angle;
use pp_mobile::camera_pose;
use pp_mobile::lens::Lens;
use pp_mobile::pose::{pose, Correction, Drag, Line, PoseRequest, Target, View};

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
        view: None,
        lines: vec![],
        skyline: vec![],
        obstacles: vec![],
        correction: Correction::default(),
        drag: None,
        quality: None,
        screen_rotation_deg: 0,
        probe: None,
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

/// Sensor 8 × 6 mm, 4 mm Brennweite: im Hochformat ±0,75 waagrecht und ±1 senkrecht (Tangens).
const VIEW: View = View {
    sensor_long_mm: 8.0,
    sensor_short_mm: 6.0,
    focal_mm: 4.0,
    landscape: false,
    distortion: None,
};

#[test]
fn image_positions_match_the_desktop_projection_for_every_orientation() {
    for (az, el, roll, decl) in [
        (3.0, 0.0, 0.0, 0.0),
        (100.0, 20.0, 30.0, 3.7),
        (250.0, -15.0, -90.0, -5.0),
    ] {
        // Die Matrix gilt im magnetischen System; der geografische Azimut ist um die Missweisung grösser.
        let steps: [(f64, f64); 3] = [(5.0, 3.0), (-12.0, -8.0), (20.0, 15.0)];
        let targets = steps.map(|(da, de)| Target {
            name: "z".into(),
            azimuth_deg: az + decl + da,
            elevation_deg: el + de,
        });
        let mut r = request(matrix(az, el, roll), decl, targets.into());
        r.view = Some(VIEW);
        let p = pose(&r).unwrap();
        let desktop = pp_photo::projection::CameraPointing {
            azimuth: Angle::from_degrees(az + decl),
            elevation: Angle::from_degrees(el),
            roll: Angle::from_degrees(roll),
        };
        // Desktop-Bildfeld in mm: Breite 6, Höhe 8, Brennweite 4 – dieselbe Geometrie.
        let frame = pp_photo::ActiveFrame {
            width_mm: 6.0,
            height_mm: 8.0,
            focal_length_mm: 4.0,
            distortion: None,
        };
        for (offset, (da, de)) in p.targets.iter().zip(steps) {
            let d = desktop
                .project(
                    &frame,
                    Angle::from_degrees(az + decl + da),
                    Angle::from_degrees(el + de),
                )
                .unwrap();
            let [x, y] = offset.image.unwrap();
            assert!(
                (x - d.x_mm / 3.0).abs() < 1e-9 && (y - d.y_mm / 4.0).abs() < 1e-9,
                "{az} {el} {roll}: {x} {y}"
            );
        }
    }
}

#[test]
fn directions_behind_the_camera_are_not_drawn_and_lines_keep_their_length() {
    let mut r = request(matrix(0.0, 0.0, 0.0), 0.0, vec![]);
    r.view = Some(VIEW);
    r.lines = vec![Line {
        name: "horizont".into(),
        points: vec![[0.0, 0.0], [30.0, 0.0], [180.0, 0.0]],
    }];
    let p = pose(&r).unwrap();
    let points = &p.lines[0].points;
    assert_eq!(points.len(), 3);
    let [x, y] = points[0].unwrap();
    assert!(x.abs() < 1e-9 && y.abs() < 1e-9);
    assert!((points[1].unwrap()[0] - 30f64.to_radians().tan() / 0.75).abs() < 1e-9);
    assert!(points[2].is_none());
    // Ohne Kamera keine Bildkoordinaten.
    r.view = None;
    assert!(pose(&r).unwrap().lines[0].points.iter().all(Option::is_none));
}

#[test]
fn a_wide_sensor_is_cropped_to_four_by_three() {
    let mut r = request(matrix(0.0, 0.0, 0.0), 0.0, vec![]);
    // 16:9-Sensor: die lange Seite wird auf 4:3 der kurzen beschnitten.
    r.view = Some(View {
        sensor_long_mm: 16.0,
        sensor_short_mm: 9.0,
        focal_mm: 6.0,
        landscape: false,
        distortion: None,
    });
    let [w, h] = pose(&r).unwrap().field_of_view_deg.unwrap();
    assert!((w - 2.0 * (4.5f64 / 6.0).atan().to_degrees()).abs() < 1e-9);
    assert!((h - 2.0 * (6.0f64 / 6.0).atan().to_degrees()).abs() < 1e-9);
    r.view = Some(View {
        sensor_long_mm: 4.0,
        sensor_short_mm: 6.0,
        focal_mm: 4.0,
        landscape: false,
        distortion: None,
    });
    assert_eq!(pose(&r).unwrap_err().code, "E_MOBILE_REQUEST");
}

#[test]
fn what_lies_below_the_skyline_is_hidden() {
    let target = |az: f64, el: f64| Target {
        name: "z".into(),
        azimuth_deg: az,
        elevation_deg: el,
    };
    // Gelände: 10° hoch im Osten, flach im Norden und Süden, dazwischen geradlinig.
    let skyline = vec![[0.0, 0.0], [90.0, 10.0], [180.0, 0.0], [360.0, 0.0]];
    let mut r = request(
        matrix(90.0, 0.0, 0.0),
        0.0,
        vec![
            target(90.0, 9.0),
            target(90.0, 11.0),
            target(45.0, 4.0),
            target(45.0, 6.0),
            target(270.0, -1.0),
        ],
    );
    r.view = Some(VIEW);
    r.lines = vec![Line {
        name: "l".into(),
        points: vec![[90.0, 5.0], [90.0, 15.0]],
    }];
    r.skyline = skyline;
    let p = pose(&r).unwrap();
    let hidden: Vec<bool> = p.targets.iter().map(|t| t.hidden).collect();
    assert_eq!(hidden, [true, false, true, false, true]);
    assert_eq!(p.lines[0].hidden, [true, false]);
    assert_eq!(p.lines[1].name, "Gelände");
    assert_eq!(p.lines[1].points.len(), 4);
    // Ohne Gelände verdeckt nur der flache Horizont.
    r.skyline = vec![];
    let p = pose(&r).unwrap();
    assert_eq!(p.targets.iter().filter(|t| t.hidden).count(), 1);
    assert_eq!(p.lines.len(), 1);
}

#[test]
fn dragging_moves_the_picked_point_under_the_finger() {
    for (az, el, roll, decl) in [
        (30.0, 0.0, 0.0, 3.0),
        (200.0, 25.0, 40.0, -4.0),
        (359.0, -20.0, -90.0, 0.0),
    ] {
        let base = || {
            let mut r = request(matrix(az, el, roll), decl, vec![]);
            r.view = Some(VIEW);
            r
        };
        // Der Himmelspunkt unter `from` liegt bei unkorrigierter Kamera auf der Desktop-Abbildung.
        let target = Target {
            name: "g".into(),
            azimuth_deg: az + decl + 4.0,
            elevation_deg: el + 3.0,
        };
        let mut first = base();
        first.targets = vec![target];
        let from = pose(&first).unwrap().targets[0].image.unwrap();
        let to = [from[0] - 0.3, from[1] + 0.2];
        let mut dragged = base();
        dragged.drag = Some(Drag { from, to });
        let correction = pose(&dragged).unwrap().correction;
        assert!(correction != Correction::default());
        // Mit der gemeldeten Nachkalibrierung erscheint dasselbe Ziel unter dem Finger.
        let mut after = base();
        after.correction = correction;
        after.targets = vec![Target {
            name: "g".into(),
            azimuth_deg: az + decl + 4.0,
            elevation_deg: el + 3.0,
        }];
        let p = pose(&after).unwrap();
        let [x, y] = p.targets[0].image.unwrap();
        assert!(
            (x - to[0]).abs() < 1e-6 && (y - to[1]).abs() < 1e-6,
            "{az} {el} {roll}: {x} {y} {to:?}"
        );
        assert!(close(p.azimuth_deg, az + decl + correction.azimuth_deg));
    }
}

#[test]
fn a_correction_shifts_the_heading_and_is_limited_at_the_zenith() {
    let mut r = request(matrix(100.0, 0.0, 0.0), 0.0, vec![]);
    r.view = Some(VIEW);
    r.correction = Correction {
        azimuth_deg: -7.0,
        elevation_deg: 2.0,
    };
    let p = pose(&r).unwrap();
    assert!(close(p.azimuth_deg, 93.0) && (p.elevation_deg - 2.0).abs() < 1e-9);
    r.correction = Correction {
        azimuth_deg: 0.0,
        elevation_deg: 500.0,
    };
    assert!((pose(&r).unwrap().elevation_deg - 89.0).abs() < 1e-9);
    r.correction = Correction {
        azimuth_deg: f64::NAN,
        elevation_deg: 0.0,
    };
    assert_eq!(pose(&r).unwrap_err().code, "E_MOBILE_REQUEST");
}

#[test]
fn a_turned_screen_gives_the_same_picture_as_the_upright_one() {
    for (az, el, roll) in [(30.0, 0.0, 0.0), (200.0, 25.0, 40.0), (100.0, -30.0, -10.0)] {
        // Spalten der Matrix: Geräteachsen x, y, z in der Welt. Die Bildschirmachsen sollen die von `matrix` sein.
        let m = matrix(az, el, roll);
        let right = [m[0], m[3], m[6]];
        let up = [m[1], m[4], m[7]];
        let neg = |v: [f64; 3]| v.map(|c| -c);
        for (rotation, x, y) in [
            (0, right, up),
            (90, up, neg(right)),
            (180, neg(right), neg(up)),
            (270, neg(up), right),
        ] {
            let device = [x[0], y[0], m[2], x[1], y[1], m[5], x[2], y[2], m[8]];
            let mut r = request(device, 0.0, vec![]);
            r.screen_rotation_deg = rotation;
            let p = pose(&r).unwrap();
            assert!(
                close(p.azimuth_deg, az) && (p.elevation_deg - el).abs() < 1e-9,
                "{rotation}"
            );
            assert!(close(p.roll_deg, roll), "{rotation}: {}", p.roll_deg);
        }
    }
    let mut r = request(matrix(0.0, 0.0, 0.0), 0.0, vec![]);
    r.screen_rotation_deg = 45;
    assert_eq!(pose(&r).unwrap_err().code, "E_MOBILE_REQUEST");
}

#[test]
fn a_landscape_picture_matches_the_desktop_projection() {
    let target = Target {
        name: "z".into(),
        azimuth_deg: 62.0,
        elevation_deg: 15.0,
    };
    let mut r = request(matrix(50.0, 8.0, 12.0), 0.0, vec![target]);
    r.view = Some(View {
        landscape: true,
        ..VIEW
    });
    let p = pose(&r).unwrap();
    let [w, h] = p.field_of_view_deg.unwrap();
    assert!(w > h);
    let desktop = pp_photo::projection::CameraPointing {
        azimuth: Angle::from_degrees(50.0),
        elevation: Angle::from_degrees(8.0),
        roll: Angle::from_degrees(12.0),
    };
    let frame = pp_photo::ActiveFrame {
        width_mm: 8.0,
        height_mm: 6.0,
        focal_length_mm: 4.0,
        distortion: None,
    };
    let d = desktop
        .project(&frame, Angle::from_degrees(62.0), Angle::from_degrees(15.0))
        .unwrap();
    let [x, y] = p.targets[0].image.unwrap();
    assert!(
        (x - d.x_mm / 4.0).abs() < 1e-9 && (y - d.y_mm / 3.0).abs() < 1e-9,
        "{x} {y}"
    );
}

#[test]
fn buildings_and_trees_hide_in_addition_to_the_terrain() {
    let target = |az: f64, el: f64| Target {
        name: "z".into(),
        azimuth_deg: az,
        elevation_deg: el,
    };
    let mut r = request(
        matrix(90.0, 0.0, 0.0),
        0.0,
        vec![target(90.0, 15.0), target(90.0, 25.0), target(45.0, 4.0)],
    );
    r.view = Some(VIEW);
    r.skyline = vec![[0.0, 5.0], [360.0, 5.0]];
    // Haus im Osten bis 20°, sonst nichts.
    r.obstacles = vec![
        [0.0, -90.0],
        [80.0, -90.0],
        [81.0, 20.0],
        [99.0, 20.0],
        [100.0, -90.0],
        [360.0, -90.0],
    ];
    let p = pose(&r).unwrap();
    assert_eq!(
        p.targets.iter().map(|t| t.hidden).collect::<Vec<_>>(),
        [true, false, true]
    );
    let line = p.lines.iter().find(|l| l.name == "Gebäude und Bäume").unwrap();
    // Gezeichnet wird nur, was über das Gelände ragt.
    assert_eq!(
        line.points.iter().map(Option::is_some).collect::<Vec<_>>(),
        [false, false, true, true, false, false]
    );
}

fn lens_view(lens: Option<Lens>) -> View {
    View {
        distortion: lens,
        ..VIEW
    }
}

fn image_of(az: f64, el: f64, lens: Option<Lens>) -> Option<[f64; 2]> {
    let mut r = request(
        matrix(0.0, 0.0, 0.0),
        0.0,
        vec![Target {
            name: "z".into(),
            azimuth_deg: az,
            elevation_deg: el,
        }],
    );
    r.view = Some(lens_view(lens));
    pose(&r).unwrap().targets[0].image
}

#[test]
fn the_lens_model_equals_the_desktop_model() {
    for (k1, k2, k3) in [
        (-0.08, 0.01, 0.0),
        (0.05, -0.01, 0.002),
        (-0.2, 0.05, -0.01),
        (0.0, 0.0, 0.0),
    ] {
        let mobile = Lens { k1, k2, k3 }.checked().unwrap();
        let desktop = pp_photo::distortion::FrameDistortion {
            k1,
            k2,
            k3,
            norm_radius_mm: 5.0,
        };
        for r in [0.0, 0.1, 0.5, 1.0, 1.4, 2.0, 3.0] {
            assert!(
                (mobile.distort_radius(r) - desktop.distort_radius(r)).abs() < 1e-12,
                "{k1} {r}"
            );
        }
        for r in [0.0, 0.2, 0.9, 1.1, 2.5] {
            assert!(
                (mobile.undistort_radius(r) - desktop.undistort_radius(r)).abs() < 1e-9,
                "{k1} {r}"
            );
        }
        for r in [0.3, 1.0, 1.2] {
            assert!((mobile.undistort_radius(mobile.distort_radius(r)) - r).abs() < 1e-9);
        }
    }
}

#[test]
fn barrel_distortion_pulls_points_towards_the_centre_and_pincushion_pushes_them_out() {
    let plain = image_of(8.0, 6.0, None).unwrap();
    let barrel = image_of(
        8.0,
        6.0,
        Some(Lens {
            k1: -0.1,
            k2: 0.0,
            k3: 0.0,
        }),
    )
    .unwrap();
    let pincushion = image_of(
        8.0,
        6.0,
        Some(Lens {
            k1: 0.1,
            k2: 0.0,
            k3: 0.0,
        }),
    )
    .unwrap();
    let r = |p: [f64; 2]| p[0].hypot(p[1]);
    assert!(
        r(barrel) < r(plain) && r(plain) < r(pincushion),
        "{barrel:?} {plain:?} {pincushion:?}"
    );
    // Richtung zur Mitte bleibt (rein radial).
    assert!((barrel[1] / barrel[0] - plain[1] / plain[0]).abs() < 1e-9);
    // Bildmitte bleibt.
    let centre = image_of(
        0.0,
        0.0,
        Some(Lens {
            k1: -0.1,
            k2: 0.0,
            k3: 0.0,
        }),
    )
    .unwrap();
    assert!(centre[0].abs() < 1e-12 && centre[1].abs() < 1e-12);
}

#[test]
fn dragging_with_a_lens_lands_the_point_under_the_finger() {
    let lens = Some(Lens {
        k1: -0.12,
        k2: 0.02,
        k3: 0.0,
    });
    let from = image_of(9.0, 5.0, lens).unwrap();
    let to = [from[0] * 0.6 - 0.1, from[1] * 0.6 + 0.2];
    let mut r = request(
        matrix(0.0, 0.0, 0.0),
        0.0,
        vec![Target {
            name: "z".into(),
            azimuth_deg: 9.0,
            elevation_deg: 5.0,
        }],
    );
    r.view = Some(lens_view(lens));
    r.drag = Some(Drag { from, to });
    let moved = pose(&r).unwrap();
    // Mit der neuen Nachkalibrierung erscheint das Ziel dort, wohin es gezogen wurde.
    r.drag = None;
    r.correction = moved.correction;
    let at = pose(&r).unwrap().targets[0].image.unwrap();
    assert!(
        (at[0] - to[0]).abs() < 1e-6 && (at[1] - to[1]).abs() < 1e-6,
        "{at:?} {to:?}"
    );
}

#[test]
fn unusable_lens_values_are_refused() {
    for bad in [
        Lens {
            k1: 5.0,
            k2: 0.0,
            k3: 0.0,
        },
        Lens {
            k1: f64::NAN,
            k2: 0.0,
            k3: 0.0,
        },
        Lens {
            k1: -0.9,
            k2: 0.0,
            k3: 0.0,
        }, // Kurve kippt vor der Bildecke
    ] {
        let mut r = request(matrix(0.0, 0.0, 0.0), 0.0, vec![]);
        r.view = Some(lens_view(Some(bad)));
        assert_eq!(pose(&r).unwrap_err().code, "E_MOBILE_REQUEST", "{bad:?}");
    }
    let json = r#"{"rotation":[1,0,0,0,0,-1,0,1,0],"declinationDeg":0,"view":{"sensorLongMm":8,"sensorShortMm":6,"focalMm":4,"distortion":{"k1":-0.05}}}"#;
    assert!(camera_pose(json).is_ok());
}

fn wrap180(d: f64) -> f64 {
    let x = d.rem_euclid(360.0);
    if x > 180.0 {
        x - 360.0
    } else {
        x
    }
}

#[test]
fn the_probe_in_the_centre_is_the_optical_axis() {
    let mut r = request(matrix(70.0, 12.0, 0.0), 3.0, vec![]);
    r.view = Some(lens_view(None));
    r.probe = Some([0.0, 0.0]);
    let p = pose(&r).unwrap();
    let probe = p.probe.unwrap();
    assert!(wrap180(probe.raw[0] - p.azimuth_deg).abs() < 1e-9 && (probe.raw[1] - p.elevation_deg).abs() < 1e-9);
    assert_eq!(probe.raw, probe.corrected); // ohne Nachkalibrierung
    r.view = None;
    assert!(pose(&r).unwrap().probe.is_none());
}

#[test]
fn the_probe_at_a_targets_pixel_finds_the_target_even_with_a_lens() {
    for lens in [
        None,
        Some(Lens {
            k1: -0.1,
            k2: 0.01,
            k3: 0.0,
        }),
    ] {
        let (az, el) = (9.0, 5.0);
        let mut r = request(
            matrix(0.0, 0.0, 0.0),
            0.0,
            vec![Target {
                name: "z".into(),
                azimuth_deg: az,
                elevation_deg: el,
            }],
        );
        r.view = Some(lens_view(lens));
        let at = pose(&r).unwrap().targets[0].image.unwrap();
        r.probe = Some(at);
        let probe = pose(&r).unwrap().probe.unwrap();
        assert!(
            wrap180(probe.raw[0] - az).abs() < 1e-6 && (probe.raw[1] - el).abs() < 1e-6,
            "{probe:?} {lens:?}"
        );
    }
}

#[test]
fn the_probe_separates_the_raw_sensor_direction_from_the_corrected_one() {
    let mut r = request(matrix(0.0, 0.0, 0.0), 0.0, vec![]);
    r.view = Some(lens_view(None));
    r.correction = Correction {
        azimuth_deg: 4.0,
        elevation_deg: -1.0,
    };
    r.probe = Some([0.0, 0.0]);
    let probe = pose(&r).unwrap().probe.unwrap();
    assert!(wrap180(probe.corrected[0] - probe.raw[0] - 4.0).abs() < 1e-9);
    assert!((probe.corrected[1] - probe.raw[1] + 1.0).abs() < 1e-9);
    r.probe = Some([f64::NAN, 0.0]);
    assert_eq!(pose(&r).unwrap_err().code, "E_MOBILE_REQUEST");
}
