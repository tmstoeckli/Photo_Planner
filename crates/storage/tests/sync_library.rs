#![allow(missing_docs, clippy::unwrap_used)]

use pp_geo::shapes::ShapePoint;
use pp_storage::places::{PlacePoint, SavedPlace};
use pp_storage::shapes::{Shape, ShapeKind};
use pp_storage::sync::{Choice, ConflictKind, LIBRARY_DIR};
use pp_storage::ProjectStore;
use std::path::{Path, PathBuf};

const ID: &str = "00000000-0000-4000-8000-000000000001";
const ID2: &str = "00000000-0000-4000-8000-000000000002";
const NOW: &str = "2026-12-21T12:00:00Z";

fn store() -> ProjectStore {
    ProjectStore::open_in_memory().unwrap()
}

fn place(name: &str) -> SavedPlace {
    SavedPlace {
        id: ID.to_owned(),
        point: PlacePoint {
            name: name.to_owned(),
            latitude_deg: 46.71,
            longitude_deg: 7.77,
            elevation_m: Some(1950.0),
        },
        note: "Stativ".to_owned(),
    }
}

fn template(label: &str) -> String {
    serde_json::json!({ "schemaVersion": 1, "id": ID2, "label": label, "items": ["Akku"] }).to_string()
}

fn names(s: &ProjectStore) -> Vec<String> {
    s.saved_places().unwrap().into_iter().map(|p| p.point.name).collect()
}

/// Zwei Geräte mit demselben abgeglichenen Ort.
fn pair() -> (ProjectStore, ProjectStore, tempfile::TempDir) {
    let (mut a, mut b, dir) = (store(), store(), tempfile::tempdir().unwrap());
    a.save_place(&place("Niederhorn"), NOW).unwrap();
    a.sync_with(dir.path()).unwrap();
    b.sync_with(dir.path()).unwrap();
    (a, b, dir)
}

fn file(dir: &Path, name: &str) -> PathBuf {
    dir.join(LIBRARY_DIR).join(name)
}

#[test]
fn all_kinds_of_entries_travel() {
    let (mut a, mut b, dir) = (store(), store(), tempfile::tempdir().unwrap());
    a.save_place(&place("Niederhorn"), NOW).unwrap();
    a.save_checklist_template(&template("Nacht")).unwrap();
    let correction = serde_json::json!({ "schemaVersion": 1, "id": ID, "label": "Uhr", "clockOffsetS": 3.0,
        "compassOffsetDeg": 1.0, "magneticToTrue": true });
    a.save_correction_profile(&correction.to_string()).unwrap();
    let point = |latitude_deg, longitude_deg| ShapePoint {
        latitude_deg,
        longitude_deg,
    };
    a.save_shape(
        &Shape {
            id: ID.to_owned(),
            name: "Zustieg".to_owned(),
            kind: ShapeKind::Line,
            points: vec![point(46.5, 8.0), point(46.6, 8.1)],
            project_id: None,
        },
        NOW,
    )
    .unwrap();
    let mut profile = pp_photo::builtin_profiles().remove(0);
    let mut value = serde_json::to_value(&profile).unwrap();
    value["id"] = ID.into();
    profile = serde_json::from_value(value).unwrap();
    profile.source_mut().kind = pp_photo::SourceKind::User;
    a.save_equipment(profile).unwrap();

    let r = a.sync_with(dir.path()).unwrap();
    assert_eq!((r.pushed.len(), r.problems.len()), (5, 0), "{:?}", r.problems);
    let r = b.sync_with(dir.path()).unwrap();
    assert_eq!(
        (r.pulled.len(), r.problems.len(), r.foreign_files),
        (5, 0, 0),
        "{:?}",
        r.problems
    );
    assert_eq!(b.saved_places().unwrap(), a.saved_places().unwrap());
    assert_eq!(b.shapes().unwrap(), a.shapes().unwrap());
    assert_eq!(b.list_equipment().unwrap(), a.list_equipment().unwrap());
    assert_eq!(
        b.list_checklist_templates().unwrap(),
        a.list_checklist_templates().unwrap()
    );
    assert_eq!(
        b.list_correction_profiles().unwrap(),
        a.list_correction_profiles().unwrap()
    );
    let r = b.sync_with(dir.path()).unwrap();
    assert_eq!((r.pushed.len(), r.pulled.len(), r.unchanged), (0, 0, 5));
}

#[test]
fn changes_and_deletions_travel() {
    let (mut a, mut b, dir) = pair();
    b.save_place(&place("Niederhorn Grat"), NOW).unwrap();
    assert_eq!(b.sync_with(dir.path()).unwrap().pushed.len(), 1);
    assert_eq!(a.sync_with(dir.path()).unwrap().pulled.len(), 1);
    assert_eq!(names(&a), ["Niederhorn Grat"]);
    a.delete_place(ID).unwrap();
    assert_eq!(a.sync_with(dir.path()).unwrap().tombstoned.len(), 1);
    assert!(b.sync_would_delete_entries(dir.path()).unwrap());
    let r = b.sync_with(dir.path()).unwrap();
    assert_eq!(r.removed[0].title, "Ort: Niederhorn Grat");
    assert!(names(&b).is_empty());
}

#[test]
fn a_conflict_changes_nothing_until_decided() {
    for (choice, on_b, in_folder) in [
        (Choice::Local, vec!["von B"], "von B"),
        (Choice::Remote, vec!["von A"], "von A"),
        (Choice::Both, vec!["von A (Konfliktkopie)", "von B"], "von B"),
    ] {
        let (mut a, mut b, dir) = pair();
        a.save_place(&place("von A"), NOW).unwrap();
        a.sync_with(dir.path()).unwrap();
        b.save_place(&place("von B"), NOW).unwrap();
        let r = b.sync_with(dir.path()).unwrap();
        assert_eq!(r.conflicts[0].kind, ConflictKind::BothChanged);
        assert_eq!(r.conflicts[0].local_title.as_deref(), Some("Ort: von B"));
        assert_eq!(r.conflicts[0].remote_title.as_deref(), Some("Ort: von A"));
        assert_eq!(names(&b), ["von B"]);
        b.resolve_conflict(dir.path(), &r.conflicts[0].project_id, choice)
            .unwrap();
        assert_eq!(names(&b), on_b);
        let text = std::fs::read_to_string(file(dir.path(), &format!("place.{ID}.json"))).unwrap();
        assert!(text.contains(in_folder));
        assert!(b.sync_with(dir.path()).unwrap().conflicts.is_empty());
    }
}

#[test]
fn deletion_against_change_is_a_conflict() {
    for (choice, kept) in [(Choice::Local, 1), (Choice::Remote, 0)] {
        let (mut a, mut b, dir) = pair();
        a.delete_place(ID).unwrap();
        a.sync_with(dir.path()).unwrap();
        b.save_place(&place("geändert"), NOW).unwrap();
        let r = b.sync_with(dir.path()).unwrap();
        assert_eq!(r.conflicts[0].kind, ConflictKind::DeletedRemoteChangedLocal);
        b.resolve_conflict(dir.path(), &r.conflicts[0].project_id, choice)
            .unwrap();
        assert_eq!(names(&b).len(), kept);
        assert!(b.sync_with(dir.path()).unwrap().conflicts.is_empty());
    }
}

#[test]
fn unreadable_or_invalid_files_change_nothing() {
    let (mut a, _b, dir) = pair();
    let path = file(dir.path(), &format!("place.{ID}.json"));
    std::fs::write(&path, b"{ kaputt").unwrap();
    let r = a.sync_with(dir.path()).unwrap();
    assert_eq!((r.pushed.len(), r.problems.len()), (0, 1));
    assert_eq!(std::fs::read(&path).unwrap(), b"{ kaputt");
    assert_eq!(names(&a), ["Niederhorn"]);
    // Gültiges JSON mit unzulässigem Wert wird nicht übernommen.
    let bad = serde_json::json!({ "id": ID, "name": "x", "latitudeDeg": 99.0, "longitudeDeg": 0.0, "note": "" });
    std::fs::write(&path, bad.to_string()).unwrap();
    assert_eq!(a.sync_with(dir.path()).unwrap().problems.len(), 1);
    assert_eq!(names(&a), ["Niederhorn"]);
}
