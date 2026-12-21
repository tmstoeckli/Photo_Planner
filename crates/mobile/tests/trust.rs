//! Vertrauensindikator (P6 Etappe 5).
#![allow(missing_docs, clippy::unwrap_used)]

use pp_mobile::camera_pose;
use pp_mobile::trust::{assess, Level, Quality};

fn good_sensors() -> Quality {
    Quality {
        rotation_sensor: true,
        heading_accuracy_deg: Some(5.0),
        compass_status: Some(3),
        field_measured_ut: Some(48.0),
        field_expected_ut: Some(47.5),
        location_accuracy_m: Some(8.0),
        calibration_age_s: None,
        calibration_distance_m: None,
    }
}

#[test]
fn good_only_after_calibration() {
    let t = assess(&good_sensors(), false);
    assert_eq!(t.level, Level::Medium);
    assert_eq!(t.reasons, ["Nur Kompass: noch nicht nachkalibriert"]);
    let calibrated = Quality {
        calibration_age_s: Some(60.0),
        calibration_distance_m: Some(3.0),
        ..good_sensors()
    };
    let t = assess(&calibrated, false);
    assert_eq!((t.level, t.reasons.len()), (Level::Good, 0));
    for stale in [
        Quality {
            calibration_age_s: Some(1000.0),
            ..calibrated.clone()
        },
        Quality {
            calibration_distance_m: Some(500.0),
            ..calibrated.clone()
        },
    ] {
        assert_eq!(assess(&stale, false).level, Level::Medium);
    }
}

#[test]
fn problems_are_named_worst_first() {
    let q = Quality {
        location_accuracy_m: Some(500.0),
        compass_status: Some(1),
        ..good_sensors()
    };
    let t = assess(&q, false);
    assert_eq!(t.level, Level::Poor);
    assert!(t.reasons[0].starts_with("Kompass nicht kalibriert"), "{:?}", t.reasons);
    let disturbed = Quality {
        field_measured_ut: Some(80.0),
        ..good_sensors()
    };
    assert_eq!(assess(&disturbed, false).level, Level::Poor);
    assert_eq!(
        assess(
            &Quality {
                calibration_age_s: Some(1.0),
                ..disturbed
            },
            false
        )
        .level,
        Level::Medium
    );
    assert_eq!(assess(&good_sensors(), true).level, Level::Poor);
    assert_eq!(
        assess(
            &Quality {
                location_accuracy_m: None,
                ..good_sensors()
            },
            false
        )
        .level,
        Level::Poor
    );
    // Ohne Lagesensor: erst schlecht, von Hand ausgerichtet mittel.
    let manual = Quality {
        rotation_sensor: false,
        ..good_sensors()
    };
    assert_eq!(assess(&manual, false).level, Level::Poor);
    assert_eq!(
        assess(
            &Quality {
                calibration_age_s: Some(1.0),
                ..manual
            },
            false
        )
        .level,
        Level::Medium
    );
}

#[test]
fn the_pose_answer_carries_the_level() {
    let answer = camera_pose(
        r#"{"rotation":[1,0,0,0,0,-1,0,1,0],"declinationDeg":3.0,"quality":{"rotationSensor":true,"locationAccuracyM":5}}"#,
    )
    .unwrap();
    assert!(answer.contains(r#""level":"medium""#), "{answer}");
}
