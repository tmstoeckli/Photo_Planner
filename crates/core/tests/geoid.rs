#![allow(missing_docs, clippy::unwrap_used)]

use pp_core::coords::VerticalReference::{Egm2008, EllipsoidWgs84, Ln02};
use pp_core::geoid::{geoid_offset_m, is_transformed, undulation_m};

#[test]
fn known_places_have_the_expected_undulation() {
    // Plausibilität: in der Schweiz liegt das Geoid rund 45–52 m über dem Ellipsoid, bei Island um 65 m,
    // im östlichen Mittelmeer deutlich tiefer.
    let bern = undulation_m(46.951, 7.439).unwrap();
    assert!((45.0..52.0).contains(&bern), "{bern}");
    let iceland = undulation_m(64.15, -21.94).unwrap();
    assert!((60.0..72.0).contains(&iceland), "{iceland}");
    assert!(undulation_m(34.0, 28.0).unwrap() < 25.0);
}

#[test]
fn grid_points_and_interpolation_agree() {
    let (a, b) = (
        undulation_m(46.0, 8.0).unwrap(),
        undulation_m(46.0, 8.0 + 1.0 / 24.0).unwrap(),
    );
    let mid = undulation_m(46.0, 8.0 + 1.0 / 48.0).unwrap();
    assert!((mid - (a + b) / 2.0).abs() < 1e-9);
    assert!(undulation_m(72.0, 45.0).is_some() && undulation_m(34.0, -25.0).is_some());
    assert!(undulation_m(33.99, 8.0).is_none() && undulation_m(46.0, 45.01).is_none());
}

#[test]
fn only_egm2008_heights_are_converted() {
    let n = undulation_m(46.6, 8.0).unwrap();
    assert_eq!(geoid_offset_m(Egm2008, 46.6, 8.0), n);
    assert_eq!(geoid_offset_m(EllipsoidWgs84, 46.6, 8.0), 0.0);
    assert_eq!(geoid_offset_m(Ln02, 46.6, 8.0), 0.0);
    assert!(is_transformed(Egm2008, 46.6, 8.0) && is_transformed(EllipsoidWgs84, 0.0, 0.0));
    assert!(!is_transformed(Ln02, 46.6, 8.0) && !is_transformed(Egm2008, 0.0, 0.0));
    // Kurz hinter dem Rand gilt der Randwert weiter, weit weg nichts.
    assert!((geoid_offset_m(Egm2008, 33.5, 8.0) - undulation_m(34.0, 8.0).unwrap()).abs() < 1e-9);
    assert_eq!(geoid_offset_m(Egm2008, 0.0, 0.0), 0.0);
}
