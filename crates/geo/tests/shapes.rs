#![allow(missing_docs, clippy::unwrap_used)]

use pp_geo::geodesic::geodesic_inverse;
use pp_geo::shapes::{measure, ShapePoint};

fn p(latitude_deg: f64, longitude_deg: f64) -> ShapePoint {
    ShapePoint {
        latitude_deg,
        longitude_deg,
    }
}

#[test]
fn a_line_adds_up_its_geodesic_segments() {
    let points = [p(46.5, 8.0), p(46.6, 8.0), p(46.6, 8.1)];
    let m = measure(&points, false).unwrap();
    let a = geodesic_inverse(46.5, 8.0, 46.6, 8.0).unwrap();
    let b = geodesic_inverse(46.6, 8.0, 46.6, 8.1).unwrap();
    assert!((m.length_m - a.distance_m - b.distance_m).abs() < 1e-6);
    assert_eq!(m.segments.len(), 2);
    assert!(m.segments[0].azimuth_deg.abs() < 1e-9);
    assert!(m.area_m2.is_none());
    assert_eq!(measure(&points[..1], false).unwrap().length_m, 0.0);
}

#[test]
fn a_small_area_matches_the_product_of_its_sides() {
    let points = [p(46.50, 8.00), p(46.50, 8.01), p(46.51, 8.01), p(46.51, 8.00)];
    let m = measure(&points, true).unwrap();
    let width = geodesic_inverse(46.505, 8.0, 46.505, 8.01).unwrap().distance_m;
    let height = geodesic_inverse(46.50, 8.0, 46.51, 8.0).unwrap().distance_m;
    let area = m.area_m2.unwrap();
    assert!((area / (width * height) - 1.0).abs() < 1e-4, "{area}");
    assert_eq!(m.segments.len(), 4);
    let mut reversed = points;
    reversed.reverse();
    assert!((measure(&reversed, true).unwrap().area_m2.unwrap() - area).abs() < 1e-6);
}

#[test]
fn a_one_degree_cell_matches_the_ellipsoid_value() {
    // Fläche der Gradzelle 0–1° Breite × 1° Länge auf WGS84: rund 12 308,8 km².
    let m = measure(&[p(0.0, 0.0), p(0.0, 1.0), p(1.0, 1.0), p(1.0, 0.0)], true).unwrap();
    assert!((m.area_m2.unwrap() / 1.230_88e10 - 1.0).abs() < 1e-4, "{:?}", m.area_m2);
}

#[test]
fn crossing_sides_and_bad_input_are_reported() {
    let bow = measure(&[p(46.0, 8.0), p(46.1, 8.1), p(46.0, 8.1), p(46.1, 8.0)], true).unwrap();
    assert!(bow.self_intersecting && bow.area_m2.is_none());
    assert!(measure(&[p(91.0, 8.0)], false).is_err());
    assert!(measure(&[p(46.0, f64::NAN)], false).is_err());
    assert!(measure(&vec![p(46.0, 8.0); 501], false).is_err());
}
