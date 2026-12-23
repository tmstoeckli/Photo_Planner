//! Ebene «Oberfläche» (swissSURFACE3D, Mosaik aus mehreren Kacheln) gegen eine einfache Rechnung.
//!
//! SYNTHETISCH: ebenes Gelände auf 500 m, eine 10 m dicke «Mauer» von 30 m Höhe über Grund, 300 m nördlich, in zwei
//! Kacheln zerschnitten (West/Ost). Sollwert: Die Kante ist über die Naht hinweg stetig (gleicher Höhenwinkel links und
//! rechts von Nord), und ohne Kacheln gibt es keine Daten.

use pp_core::atmosphere::RefractionModel;
use pp_core::coords::ellipsoid::WGS84;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::provenance::DataSourceRef;
use pp_core::CoreResult;
use pp_geo::obstacles::{
    obstacle_horizon, obstacle_horizon_with_surface, obstacles_on_line, obstacles_on_line_with_surface, CanopyGrid,
    Coverage, ObstacleKind,
};
use pp_geo::ElevationModel;

const LAT0: f64 = 46.5;
const LON0: f64 = 8.0;
const GROUND: f64 = 500.0;
const EYE: f64 = 1.6;

struct Flat;

impl ElevationModel for Flat {
    fn elevation_m(&self, _lat: f64, _lon: f64) -> CoreResult<Option<f64>> {
        Ok(Some(GROUND))
    }
    fn vertical_reference(&self) -> VerticalReference {
        VerticalReference::EllipsoidWgs84
    }
    fn ground_spacing_m(&self) -> f64 {
        30.0
    }
    fn source(&self) -> DataSourceRef {
        DataSourceRef {
            id: "synthetic-test-data".into(),
            version: "surface".into(),
        }
    }
}

fn radii() -> (f64, f64) {
    let e2 = WGS84.e2();
    let s = LAT0.to_radians().sin();
    let w2 = 1.0 - e2 * s * s;
    let n = WGS84.a / w2.sqrt();
    let m = WGS84.a * (1.0 - e2) / (w2 * w2.sqrt());
    (m, n)
}

/// Meter östlich/nördlich der Kamera → (Breite, Länge).
fn at(east: f64, north: f64) -> (f64, f64) {
    let (m, n) = radii();
    (
        LAT0 + (north / m).to_degrees(),
        LON0 + (east / (n * LAT0.to_radians().cos())).to_degrees(),
    )
}

fn camera() -> GeodeticPosition {
    GeodeticPosition::from_degrees(
        LAT0,
        LON0,
        Height::new(GROUND + EYE, VerticalReference::EllipsoidWgs84).expect("Höhe"),
    )
    .expect("Position")
}

/// Kachel mit Zellen von 2 m: Ost-West von `x0` bis `x1` m, Nord-Süd von 280 bis 330 m; Höhe 30 m bei 300…310 m Nord.
fn tile(x0: f64, x1: f64) -> CanopyGrid {
    let (m, n) = radii();
    let (m_lat, m_lon) = (m.to_radians(), (n * LAT0.to_radians().cos()).to_radians());
    let (step_lat, step_lon) = (2.0 / m_lat, 2.0 / m_lon);
    let (south, west) = at(x0, 280.0);
    let rows = 26usize;
    let cols = ((x1 - x0) / 2.0) as usize;
    let mut heights = vec![0u8; rows * cols];
    for r in 0..rows {
        let north = 280.0 + 2.0 * r as f64;
        if (300.0..310.0).contains(&north) {
            for c in 0..cols {
                heights[r * cols + c] = 30;
            }
        }
    }
    CanopyGrid {
        south_deg: south,
        west_deg: west,
        step_lat_deg: step_lat,
        step_lon_deg: step_lon,
        rows,
        cols,
        heights,
        source: DataSourceRef {
            id: "swisstopo-geodata".into(),
            version: "test".into(),
        },
    }
}

#[test]
fn surface_edge_is_continuous_across_the_seam_of_two_tiles() {
    let (west, east) = (tile(-300.0, 0.0), tile(0.0, 300.0));
    let r = obstacle_horizon_with_surface(
        &camera(),
        &Flat,
        None,
        None,
        &[&west, &east],
        0.25,
        RefractionModel::Geometric,
    )
    .expect("Horizont");
    let s = &r.value.surface;
    assert_eq!(s.kind, ObstacleKind::Surface);
    assert_ne!(s.coverage, Coverage::None);
    assert!(s.objects > 100, "{}", s.objects);
    let at_az = |az: f64| s.points[(az / r.value.step_deg).round() as usize % s.points.len()];
    let (left, right) = (at_az(350.0), at_az(10.0));
    let (el_n, el_l, el_r) = (at_az(0.0).elevation_deg, left.elevation_deg, right.elevation_deg);
    // 28,4 m über Augenhöhe in rund 300 m: ≈ 5,4°; links und rechts der Naht gleich
    assert!((el_n - 5.4).abs() < 0.4, "{el_n}");
    assert!((el_l - el_r).abs() < 0.1, "{el_l} gegen {el_r}");
    assert!(el_l > 4.5 && el_r > 4.5);
    // In Richtung Süden nichts
    assert_eq!(at_az(180.0).elevation_deg, -90.0);
    // Die Kante des Oberflächenmodells gewinnt, wenn sonst nichts da ist
    let (kind, p) = r.value.edge_at(0.0).expect("Kante");
    assert_eq!(kind, ObstacleKind::Surface);
    assert!((p.height_m - 30.0).abs() < 1e-9);
    assert!(r.value.statement.contains("Oberfläche"), "{}", r.value.statement);
    // Eine Kachel allein deckt weniger ab als zwei
    let one = obstacle_horizon_with_surface(&camera(), &Flat, None, None, &[&west], 0.25, RefractionModel::Geometric)
        .expect("Horizont");
    assert!(one.value.surface.objects < s.objects);
    assert_eq!(
        one.value.surface.points[(10.0_f64 / 0.25).round() as usize].elevation_deg,
        -90.0
    );
}

#[test]
fn without_surface_tiles_the_layer_has_no_data_and_the_old_call_is_unchanged() {
    let r = obstacle_horizon(&camera(), &Flat, None, None, 0.25, RefractionModel::Geometric).expect("Horizont");
    assert_eq!(r.value.surface.coverage, Coverage::None);
    assert!(r.value.surface.points.is_empty());
    assert!(r.value.surface.note.contains("Oberfläche"));
    assert!(!r.value.statement.contains("Oberfläche"));
    assert!(r.value.edge_at(0.0).is_none());
}

fn target(north: f64, height_above_ground: f64) -> GeodeticPosition {
    let (m, _) = radii();
    let lat = LAT0 + (north / m).to_degrees();
    GeodeticPosition::from_degrees(
        lat,
        LON0,
        Height::new(GROUND + height_above_ground, VerticalReference::EllipsoidWgs84).expect("Höhe"),
    )
    .expect("Ziel")
}

#[test]
fn line_of_sight_is_blocked_by_the_surface_wall_and_clear_above_it() {
    let (west, east) = (tile(-300.0, 0.0), tile(0.0, 300.0));
    let model = RefractionModel::Geometric;
    // Ziel 600 m nördlich, 5 m über Grund: die 30 m hohe Mauer bei 300 m verdeckt
    let low = obstacles_on_line_with_surface(
        &camera(),
        &target(600.0, 5.0),
        &Flat,
        None,
        None,
        &[&west, &east],
        model,
    )
    .expect("Prüfung");
    let hit = low.surface.blocked.expect("verdeckt");
    assert!((hit.distance_m - 300.0).abs() < 4.0, "{}", hit.distance_m);
    assert!((hit.height_m - 30.0).abs() < 1e-9);
    assert!(low.blocked);
    assert!(low.statement.contains("Oberfläche"), "{}", low.statement);
    assert_ne!(low.surface.coverage, Coverage::None);
    // Ziel 100 m über Grund: frei, aber knapp, mit kleinstem Abstand über der Mauer
    let high = obstacles_on_line_with_surface(
        &camera(),
        &target(600.0, 100.0),
        &Flat,
        None,
        None,
        &[&west, &east],
        model,
    )
    .expect("Prüfung");
    assert!(high.surface.blocked.is_none());
    assert!(high.surface.min_clearance_m.expect("Abstand") > 10.0);
    assert!(!high.blocked);
    // ohne Kacheln: keine Daten und der alte Aufruf bleibt gleich
    let none = obstacles_on_line(&camera(), &target(600.0, 5.0), &Flat, None, None, model).expect("Prüfung");
    assert_eq!(none.surface.coverage, Coverage::None);
    assert!(none.surface.blocked.is_none());
    assert!(!none.blocked);
    assert!(!none.statement.contains("Oberfläche"));
}
