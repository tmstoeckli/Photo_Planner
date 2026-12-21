#![allow(missing_docs, clippy::unwrap_used)]

use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::geoid::undulation_m;
use pp_core::provenance::WarningCode;
use pp_geo::geodesic::measure;

fn at(lat: f64, lon: f64, h: f64, reference: VerticalReference) -> GeodeticPosition {
    GeodeticPosition::from_degrees(lat, lon, Height::new(h, reference).unwrap()).unwrap()
}

#[test]
fn egm2008_heights_give_the_same_angle_as_their_ellipsoidal_heights() {
    // Grindelwald → Eiger (Beispiel der Anwendung), Höhen gerundet.
    let (a, b) = ((46.6244, 8.0414, 1036.0), (46.5776, 8.0053, 3950.0));
    let egm = VerticalReference::Egm2008;
    let wgs = VerticalReference::EllipsoidWgs84;
    let with_geoid = measure(&at(a.0, a.1, a.2, egm), &at(b.0, b.1, b.2, egm), 0.13).unwrap();
    let (na, nb) = (undulation_m(a.0, a.1).unwrap(), undulation_m(b.0, b.1).unwrap());
    let reference = measure(&at(a.0, a.1, a.2 + na, wgs), &at(b.0, b.1, b.2 + nb, wgs), 0.13).unwrap();
    let diff = with_geoid.value.elevation_apparent_deg - reference.value.elevation_apparent_deg;
    assert!(diff.abs() < 1e-12, "{diff}");
    // Der angezeigte Höhenunterschied bleibt der Unterschied der Höhen über Meer.
    assert_eq!(with_geoid.value.height_difference_m, b.2 - a.2);
    assert!(!with_geoid
        .warnings
        .iter()
        .any(|w| w.code == WarningCode::HeightNotTransformed));

    let lv = VerticalReference::Ln02;
    let other = measure(&at(a.0, a.1, a.2, lv), &at(b.0, b.1, b.2, lv), 0.13).unwrap();
    assert!(other
        .warnings
        .iter()
        .any(|w| w.code == WarningCode::HeightNotTransformed));
    println!(
        "N {na:.2} {nb:.2} mit {:.4} ohne {:.4}",
        with_geoid.value.elevation_apparent_deg, other.value.elevation_apparent_deg
    );
}
