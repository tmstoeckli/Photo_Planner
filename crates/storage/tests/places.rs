#![allow(missing_docs, clippy::unwrap_used)]

use pp_storage::places::{PlacePoint, SavedPlace, RECENT_PLACES_KEPT};
use pp_storage::ProjectStore;

const NOW: &str = "2026-12-21T12:00:00Z";

fn point(name: &str, lat: f64) -> PlacePoint {
    PlacePoint {
        name: name.to_owned(),
        latitude_deg: lat,
        longitude_deg: 8.0,
        elevation_m: None,
    }
}

fn place(name: &str) -> SavedPlace {
    SavedPlace {
        id: format!(
            "00000000-0000-4000-8000-{:012}",
            name.chars().map(u32::from).sum::<u32>()
        ),
        point: point(name, 46.5),
        note: "  früh da sein  ".to_owned(),
    }
}

#[test]
fn places_can_be_saved_changed_sorted_and_deleted() {
    let mut store = ProjectStore::open_in_memory().unwrap();
    let mut second = store.save_place(&place("zermatt"), NOW).unwrap();
    store.save_place(&place(" Eiger "), NOW).unwrap();
    let names: Vec<String> = store
        .saved_places()
        .unwrap()
        .into_iter()
        .map(|p| p.point.name)
        .collect();
    assert_eq!(names, ["Eiger", "zermatt"]);
    assert_eq!(second.note, "früh da sein");

    second.point.name = "Riffelsee".to_owned();
    second.note = "Spiegelung".to_owned();
    store.save_place(&second, NOW).unwrap();
    let all = store.saved_places().unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(all[1], second);

    store.delete_place(&second.id).unwrap();
    assert_eq!(store.saved_places().unwrap().len(), 1);
    let mut bad = place("x");
    bad.id = "keine-uuid".to_owned();
    assert!(store.save_place(&bad, NOW).is_err());
}

#[test]
fn invalid_places_are_rejected() {
    let mut store = ProjectStore::open_in_memory().unwrap();
    let mut bad = vec![place("  "), place(&"x".repeat(121)), place("a"), place("b"), place("c")];
    bad[2].point.latitude_deg = 91.0;
    bad[3].point.longitude_deg = f64::NAN;
    bad[4].note = "n".repeat(2001);
    for p in bad {
        assert_eq!(store.save_place(&p, NOW).unwrap_err().code(), "E_PLACE", "{p:?}");
    }
    assert!(store.saved_places().unwrap().is_empty());
}

#[test]
fn the_history_keeps_the_newest_without_duplicates() {
    let mut store = ProjectStore::open_in_memory().unwrap();
    for i in 0..RECENT_PLACES_KEPT + 5 {
        store.remember_place(&point(&format!("Ort {i}"), i as f64)).unwrap();
    }
    store.remember_place(&point("Ort 10", 10.0)).unwrap();
    let recent = store.recent_places().unwrap();
    assert_eq!(recent.len(), RECENT_PLACES_KEPT);
    assert_eq!(recent[0].name, "Ort 10");
    assert_eq!(recent.iter().filter(|p| p.name == "Ort 10").count(), 1);
    assert_eq!(recent.last().unwrap().name, "Ort 5");
    store.clear_recent_places().unwrap();
    assert!(store.recent_places().unwrap().is_empty());
}

#[test]
fn a_backup_adds_missing_places_without_overwriting() {
    let dir = std::env::temp_dir().join(format!("pp-places-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("backup.sqlite");
    let _ = std::fs::remove_file(&file);
    let mut store = ProjectStore::open_in_memory().unwrap();
    let kept = store.save_place(&place("Eiger"), NOW).unwrap();
    let lost = store.save_place(&place("Niesen"), NOW).unwrap();
    store.backup_to(&file).unwrap();
    store.delete_place(&lost.id).unwrap();
    let mut changed = kept.clone();
    changed.note = "neu".to_owned();
    store.save_place(&changed, NOW).unwrap();

    assert_eq!(store.restore_backup(&file).unwrap().library_added, 1);
    let all = store.saved_places().unwrap();
    assert_eq!(all, [changed, lost]);
    std::fs::remove_dir_all(&dir).unwrap();
}
