//! Versionen und Papierkorb für Einträge der Sammlung (PRJ-003, ADR-0058).
#![allow(missing_docs, clippy::unwrap_used)]

use pp_geo::shapes::ShapePoint;
use pp_storage::places::{PlacePoint, SavedPlace};
use pp_storage::shapes::{Shape, ShapeKind};
use pp_storage::{ProjectStore, VERSIONS_KEEP};

const ID: &str = "00000000-0000-4000-8000-000000000001";
const ID2: &str = "00000000-0000-4000-8000-000000000002";
const NOW: &str = "2026-12-21T12:00:00Z";

fn store() -> ProjectStore {
    ProjectStore::open_in_memory().unwrap()
}

fn place(name: &str, note: &str) -> SavedPlace {
    SavedPlace {
        id: ID.to_owned(),
        point: PlacePoint {
            name: name.to_owned(),
            latitude_deg: 46.71,
            longitude_deg: 7.77,
            elevation_m: Some(1950.0),
        },
        note: note.to_owned(),
    }
}

fn template(label: &str, items: &[&str]) -> String {
    serde_json::json!({ "schemaVersion": 1, "id": ID2, "label": label, "items": items }).to_string()
}

fn shape(name: &str) -> Shape {
    let point = |latitude_deg, longitude_deg| ShapePoint {
        latitude_deg,
        longitude_deg,
    };
    Shape {
        id: ID.to_owned(),
        name: name.to_owned(),
        kind: ShapeKind::Line,
        points: vec![point(46.5, 8.0), point(46.6, 8.1)],
        project_id: None,
    }
}

#[test]
fn a_change_keeps_the_old_text_and_names_the_changed_fields() {
    let mut s = store();
    s.save_place(&place("Niederhorn", "Stativ"), NOW).unwrap();
    assert!(
        s.list_library_versions(50).unwrap().is_empty(),
        "neu angelegt: keine Version"
    );
    s.save_place(&place("Niederhorn", "Stativ"), NOW).unwrap();
    assert!(
        s.list_library_versions(50).unwrap().is_empty(),
        "unverändert: keine Version"
    );
    s.save_place(&place("Niederhorn", "Stativ und Kopflampe"), NOW).unwrap();
    let v = s.list_library_versions(50).unwrap();
    assert_eq!(v.len(), 1);
    assert_eq!(
        (v[0].kind.as_str(), v[0].version_no, v[0].reason.as_str()),
        ("place", 1, "Geändert")
    );
    assert_eq!((v[0].title.as_str(), v[0].kind_label.as_str()), ("Niederhorn", "Ort"));
    assert_eq!(v[0].changed, vec!["note".to_owned()]);
    assert!(v[0].exists);
    let old = s.load_library_version("place", ID, 1).unwrap().unwrap();
    assert!(old.contains("\"Stativ\"") && !old.contains("Kopflampe"));
}

#[test]
fn only_the_latest_versions_are_kept_per_entry() {
    let mut s = store();
    for i in 0..=VERSIONS_KEEP + 3 {
        s.save_checklist_template(&template("Nacht", &[&format!("Punkt {i}")]))
            .unwrap();
    }
    let v = s.list_library_versions(100).unwrap();
    assert_eq!(v.len() as u32, VERSIONS_KEEP);
    let newest = v.iter().map(|x| x.version_no).max().unwrap();
    let oldest = v.iter().map(|x| x.version_no).min().unwrap();
    assert_eq!(newest - oldest + 1, VERSIONS_KEEP, "lückenlos die letzten");
    assert!(s.load_library_version("checklist", ID2, 1).unwrap().is_none());
}

#[test]
fn restoring_a_version_keeps_the_replaced_text_as_a_version() {
    let mut s = store();
    s.save_shape(&shape("Zustieg"), NOW).unwrap();
    s.save_shape(&shape("Zustieg Nord"), NOW).unwrap();
    s.restore_library_version("shape", ID, 1).unwrap();
    assert_eq!(s.shapes().unwrap()[0].name, "Zustieg");
    let v = s.list_library_versions(50).unwrap();
    assert_eq!(v.len(), 2);
    assert_eq!(v[0].reason, "Vor Wiederherstellung einer Version");
    assert_eq!(v[0].title, "Zustieg Nord");
    assert!(s.restore_library_version("shape", ID, 99).is_err());
    assert!(s.restore_library_version("unbekannt", ID, 1).is_err());
}

#[test]
fn a_deleted_entry_waits_in_the_trash_and_comes_back() {
    let mut s = store();
    s.save_place(&place("Niederhorn", "Stativ"), NOW).unwrap();
    s.save_place(&place("Niederhorn", "Stativ 2"), NOW).unwrap();
    s.delete_place(ID).unwrap();
    assert!(s.saved_places().unwrap().is_empty());
    let t = s.list_library_trash().unwrap();
    assert_eq!(t.len(), 1);
    assert_eq!(
        (t[0].title.as_str(), t[0].reason.as_str(), t[0].kind.as_str()),
        ("Niederhorn", "Gelöscht", "place")
    );
    assert!(!s.list_library_versions(50).unwrap()[0].exists);
    s.restore_library_trash("place", ID).unwrap();
    assert_eq!(s.saved_places().unwrap()[0].note, "Stativ 2");
    assert!(s.list_library_trash().unwrap().is_empty());
    assert!(s.restore_library_trash("place", ID).is_err());
    // Löschen eines nicht vorhandenen Eintrags legt nichts in den Papierkorb.
    s.delete_place(ID2).unwrap();
    assert!(s.list_library_trash().unwrap().is_empty());
}

#[test]
fn every_kind_of_entry_is_covered() {
    let mut s = store();
    s.save_checklist_template(&template("Nacht", &["Akku"])).unwrap();
    s.save_checklist_template(&template("Nacht", &["Akku", "Lampe"]))
        .unwrap();
    s.delete_checklist_template(ID2).unwrap();
    let correction = |offset: f64| {
        serde_json::json!({ "schemaVersion": 1, "id": ID, "label": "Uhr", "clockOffsetS": offset,
            "compassOffsetDeg": 1.0, "magneticToTrue": true })
        .to_string()
    };
    s.save_correction_profile(&correction(3.0)).unwrap();
    s.save_correction_profile(&correction(4.0)).unwrap();
    s.delete_correction_profile(ID).unwrap();
    let mut profile = pp_photo::builtin_profiles().remove(0);
    let mut value = serde_json::to_value(&profile).unwrap();
    value["id"] = ID.into();
    profile = serde_json::from_value(value).unwrap();
    profile.source_mut().kind = pp_photo::SourceKind::User;
    s.save_equipment(profile.clone()).unwrap();
    let mut value = serde_json::to_value(&profile).unwrap();
    value["label"] = "Umbenannt".into();
    s.save_equipment(serde_json::from_value(value).unwrap()).unwrap();
    s.delete_equipment(ID).unwrap();
    s.save_shape(&shape("A"), NOW).unwrap();
    s.save_shape(&shape("B"), NOW).unwrap();
    s.delete_shape(ID).unwrap();
    let kinds: Vec<String> = s.list_library_trash().unwrap().into_iter().map(|t| t.kind).collect();
    for k in ["checklist", "correction", "equipment", "shape"] {
        assert!(kinds.contains(&k.to_owned()), "{k} fehlt im Papierkorb: {kinds:?}");
    }
    let versions = s.list_library_versions(50).unwrap();
    for k in ["checklist", "correction", "equipment", "shape"] {
        assert!(versions.iter().any(|v| v.kind == k), "{k} ohne Version");
    }
    // Aus dem Papierkorb zurückgeholte Einträge sind wieder da.
    for k in ["checklist", "correction", "equipment", "shape"] {
        let id = if k == "checklist" { ID2 } else { ID };
        s.restore_library_trash(k, id).unwrap();
    }
    assert_eq!(s.list_library_trash().unwrap().len(), 0);
    assert_eq!(s.shapes().unwrap()[0].name, "B");
    assert_eq!(s.list_equipment().unwrap().len(), 1);
}

#[test]
fn the_sync_leaves_versions_and_trash_entries_too() {
    let (mut a, mut b, dir) = (store(), store(), tempfile::tempdir().unwrap());
    a.save_place(&place("Niederhorn", "Stativ"), NOW).unwrap();
    a.sync_with(dir.path()).unwrap();
    b.sync_with(dir.path()).unwrap();
    // A ändert und gleicht ab; B übernimmt: seine alte Fassung bleibt als Version erhalten.
    a.save_place(&place("Niederhorn", "Neu"), NOW).unwrap();
    a.sync_with(dir.path()).unwrap();
    b.sync_with(dir.path()).unwrap();
    assert_eq!(b.saved_places().unwrap()[0].note, "Neu");
    let v = b.list_library_versions(50).unwrap();
    assert_eq!(v.len(), 1);
    assert_eq!(
        (v[0].reason.as_str(), v[0].changed.clone()),
        ("Beim Abgleich ersetzt", vec!["note".to_owned()])
    );
    // A löscht und gleicht ab; bei B landet der Eintrag im Papierkorb der Sammlung.
    a.delete_place(ID).unwrap();
    a.sync_with(dir.path()).unwrap();
    b.sync_with(dir.path()).unwrap();
    assert!(b.saved_places().unwrap().is_empty());
    let t = b.list_library_trash().unwrap();
    assert_eq!((t.len(), t[0].reason.as_str()), (1, "Im Sync-Ordner gelöscht"));
    b.restore_library_trash("place", ID).unwrap();
    assert_eq!(b.saved_places().unwrap()[0].note, "Neu");
}

#[test]
fn purging_removes_old_trash_entries_and_their_orphaned_versions() {
    let mut s = store();
    s.save_place(&place("Alt", "a"), NOW).unwrap();
    s.save_place(&place("Alt", "b"), NOW).unwrap();
    s.delete_place(ID).unwrap();
    // Ein lebender Eintrag behält seine Versionen.
    let mut live = place("Lebt", "x");
    live.id = ID2.to_owned();
    s.save_place(&live, NOW).unwrap();
    live.note = "y".into();
    s.save_place(&live, NOW).unwrap();
    // Noch nicht alt genug: nichts wird entfernt.
    assert_eq!(s.purge_library_trash("2000-01-01T00:00:00Z").unwrap(), 0);
    assert_eq!(s.list_library_versions(50).unwrap().len(), 2);
    assert_eq!(s.purge_library_trash("2999-01-01T00:00:00Z").unwrap(), 1);
    assert!(s.list_library_trash().unwrap().is_empty());
    let v = s.list_library_versions(50).unwrap();
    assert_eq!((v.len(), v[0].entry_id.as_str()), (1, ID2));
}
