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
        project_id: None,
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

const PROJECT_A: &str = "0d2b6a0e-5a7c-4f1e-8b3a-9c4d2e1f0a01";
const PROJECT_B: &str = "7a1c3e55-2b9d-4c60-8f21-5d6e7a8b9c02";

fn project_doc(id: &str) -> String {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/contracts/valid/project.v1.json"
    ))
    .unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    v["id"] = id.into();
    v["updatedAt"] = "2026-12-22T10:00:00Z".into();
    serde_json::to_string(&v).unwrap()
}

fn with_id(id: &str, project: Option<&str>) -> Shape {
    Shape {
        id: id.to_owned(),
        project_id: project.map(str::to_owned),
        ..shape(ShapeKind::Line, 2)
    }
}

const S1: &str = "00000000-0000-4000-8000-0000000000a1";
const S2: &str = "00000000-0000-4000-8000-0000000000a2";

#[test]
fn a_shape_belongs_to_one_project_or_to_all_and_the_assignment_can_change() {
    let mut store = ProjectStore::open_in_memory().unwrap();
    store.save_shape(&with_id(S1, Some(PROJECT_A)), NOW).unwrap();
    store.save_shape(&with_id(S2, None), NOW).unwrap();
    let by_id = |store: &ProjectStore, id: &str| store.shapes().unwrap().into_iter().find(|s| s.id == id).unwrap();
    assert_eq!(by_id(&store, S1).project_id.as_deref(), Some(PROJECT_A));
    assert_eq!(by_id(&store, S2).project_id, None);
    // Umhängen in ein anderes Projekt und zurück auf «alle Projekte».
    store.save_shape(&with_id(S1, Some(PROJECT_B)), NOW).unwrap();
    assert_eq!(by_id(&store, S1).project_id.as_deref(), Some(PROJECT_B));
    store.save_shape(&with_id(S1, None), NOW).unwrap();
    assert_eq!(by_id(&store, S1).project_id, None);
    // Ein leeres Feld heisst ebenfalls «alle Projekte»; eine ungültige ID wird abgewiesen.
    store.save_shape(&with_id(S1, Some("  ")), NOW).unwrap();
    assert_eq!(by_id(&store, S1).project_id, None);
    assert!(store.save_shape(&with_id(S1, Some("kein-projekt")), NOW).is_err());
}

#[test]
fn deleting_a_project_turns_its_shapes_into_shapes_for_all_projects() {
    let mut store = ProjectStore::open_in_memory().unwrap();
    store.save_project(&project_doc(PROJECT_A)).unwrap();
    store.save_project(&project_doc(PROJECT_B)).unwrap();
    store.save_shape(&with_id(S1, Some(PROJECT_A)), NOW).unwrap();
    store.save_shape(&with_id(S2, Some(PROJECT_B)), NOW).unwrap();
    assert!(store.delete_project(PROJECT_A).unwrap());
    let shapes = store.shapes().unwrap();
    let get = |id: &str| shapes.iter().find(|s| s.id == id).unwrap();
    assert_eq!(shapes.len(), 2, "keine Form geht verloren");
    assert_eq!(get(S1).project_id, None);
    assert_eq!(
        get(S2).project_id.as_deref(),
        Some(PROJECT_B),
        "Formen anderer Projekte bleiben"
    );
}

#[test]
fn shapes_for_all_projects_serialise_without_the_field_so_that_their_sync_hash_stays_the_same() {
    let global = serde_json::to_string(&with_id(S1, None)).unwrap();
    assert!(!global.contains("projectId"), "{global}");
    let assigned = serde_json::to_string(&with_id(S1, Some(PROJECT_A))).unwrap();
    assert!(
        assigned.contains(&format!("\"projectId\":\"{PROJECT_A}\"")),
        "{assigned}"
    );
    // Altes Dokument ohne Feld bleibt lesbar.
    let old: Shape = serde_json::from_str(&global).unwrap();
    assert_eq!(old.project_id, None);
}

#[test]
fn a_backup_from_before_the_assignment_is_restored_as_shapes_for_all_projects() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("alt.db");
    let mut old = ProjectStore::open_in_memory().unwrap();
    old.save_project(&project_doc(PROJECT_A)).unwrap();
    old.save_shape(&with_id(S1, Some(PROJECT_A)), NOW).unwrap();
    old.backup_to(&file).unwrap();
    // Auf den Stand von Version 8 zurücksetzen: ohne Spalte der Zuordnung.
    {
        let c = rusqlite::Connection::open(&file).unwrap();
        c.execute("ALTER TABLE shapes DROP COLUMN project_id", []).unwrap();
        c.pragma_update(None, "user_version", 8).unwrap();
    }
    let mut fresh = ProjectStore::open_in_memory().unwrap();
    let report = fresh.restore_backup(&file).unwrap();
    assert!(report.library_added >= 1, "{report:?}");
    let shapes = fresh.shapes().unwrap();
    assert_eq!(shapes.len(), 1);
    assert_eq!(shapes[0].project_id, None);

    // Eine Sicherung mit Zuordnung bringt sie mit.
    let file2 = dir.path().join("neu.db");
    old.backup_to(&file2).unwrap();
    let mut fresh2 = ProjectStore::open_in_memory().unwrap();
    fresh2.restore_backup(&file2).unwrap();
    assert_eq!(fresh2.shapes().unwrap()[0].project_id.as_deref(), Some(PROJECT_A));
}

#[test]
fn the_assignment_travels_through_the_sync_folder_and_changes_are_synced_again() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = ProjectStore::open_in_memory().unwrap();
    let mut b = ProjectStore::open_in_memory().unwrap();
    a.save_shape(&with_id(S1, Some(PROJECT_A)), NOW).unwrap();
    a.sync_with(dir.path()).unwrap();
    b.sync_with(dir.path()).unwrap();
    assert_eq!(b.shapes().unwrap()[0].project_id.as_deref(), Some(PROJECT_A));
    // Auf Gerät B für alle Projekte freigeben; A übernimmt die Änderung.
    b.save_shape(&with_id(S1, None), NOW).unwrap();
    b.sync_with(dir.path()).unwrap();
    a.sync_with(dir.path()).unwrap();
    assert_eq!(a.shapes().unwrap()[0].project_id, None);
}
