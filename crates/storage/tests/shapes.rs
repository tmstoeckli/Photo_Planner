#![allow(missing_docs, clippy::unwrap_used)]

use pp_geo::shapes::ShapePoint;
use pp_storage::shapes::{Shape, ShapeKind};
use pp_storage::ProjectStore;

const NOW: &str = "2026-12-21T12:00:00Z";

fn shape(kind: ShapeKind, n: usize) -> Shape {
    Shape {
        id: "00000000-0000-4000-8000-000000000001".to_owned(),
        name: " Zustieg ".to_owned(),
        kind,
        points: (0..n)
            .map(|i| ShapePoint {
                latitude_deg: 46.5 + i as f64 * 0.001,
                longitude_deg: 8.0 + (i % 2) as f64 * 0.001,
            })
            .collect(),
    }
}

#[test]
fn shapes_are_stored_replaced_and_deleted() {
    let mut store = ProjectStore::open_in_memory().unwrap();
    let line = store.save_shape(&shape(ShapeKind::Line, 2), NOW).unwrap();
    assert_eq!(line.name, "Zustieg");
    assert_eq!(store.shapes().unwrap(), std::slice::from_ref(&line));
    let area = store.save_shape(&shape(ShapeKind::Area, 3), NOW).unwrap();
    assert_eq!(store.shapes().unwrap(), std::slice::from_ref(&area));
    store.delete_shape(&area.id).unwrap();
    assert!(store.shapes().unwrap().is_empty());
}

#[test]
fn too_few_points_names_and_coordinates_are_rejected() {
    let mut store = ProjectStore::open_in_memory().unwrap();
    assert!(store.save_shape(&shape(ShapeKind::Line, 1), NOW).is_err());
    assert!(store.save_shape(&shape(ShapeKind::Area, 2), NOW).is_err());
    assert!(store.save_shape(&shape(ShapeKind::Line, 501), NOW).is_err());
    let mut unnamed = shape(ShapeKind::Line, 2);
    unnamed.name = " ".to_owned();
    assert!(store.save_shape(&unnamed, NOW).is_err());
    let mut outside = shape(ShapeKind::Line, 2);
    outside.points[1].latitude_deg = 100.0;
    assert!(store.save_shape(&outside, NOW).is_err());
    assert!(store.shapes().unwrap().is_empty());
}
