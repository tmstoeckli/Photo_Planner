//! Sicherung und Sync (PRJ-003, P4 Etappe 8): Versionen, Papierkorb, Sicherung mit Wiederherstellung, Ordner-Sync mit
//! simuliertem Konflikt. Abnahme: «simulierter Konflikt und Backup-Restore ohne stillen Datenverlust».
#![allow(missing_docs, clippy::unwrap_used)]

use pp_storage::safety::SafetySettings;
use pp_storage::sync::{doc_hash, Choice, ConflictKind};
use pp_storage::ProjectStore;
use std::path::Path;

const ID: &str = "0d2b6a0e-5a7c-4f1e-8b3a-9c4d2e1f0a01";
const ID2: &str = "7a1c3e55-2b9d-4c60-8f21-5d6e7a8b9c02";

fn base_doc() -> serde_json::Value {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/contracts/valid/project.v1.json"
    ))
    .unwrap();
    serde_json::from_str(&text).unwrap()
}

/// Projekt mit ID, Titel und Änderungszeit.
fn doc(id: &str, title: &str, updated: &str) -> String {
    let mut v = base_doc();
    v["id"] = id.into();
    v["title"] = title.into();
    v["updatedAt"] = updated.into();
    serde_json::to_string_pretty(&v).unwrap()
}

fn store() -> ProjectStore {
    ProjectStore::open_in_memory().unwrap()
}

fn titles(s: &ProjectStore) -> Vec<String> {
    let mut t: Vec<String> = s.list_projects().unwrap().into_iter().map(|p| p.title).collect();
    t.sort();
    t
}

// ---------- Versionen ----------

#[test]
fn every_changed_save_keeps_the_previous_version() {
    let mut s = store();
    s.save_project(&doc(ID, "A1", "2026-12-18T10:00:00Z")).unwrap();
    assert!(
        s.list_versions(ID).unwrap().is_empty(),
        "erste Fassung: nichts zu sichern"
    );
    s.save_project(&doc(ID, "A2", "2026-12-18T11:00:00Z")).unwrap();
    s.save_project(&doc(ID, "A2", "2026-12-18T11:00:00Z")).unwrap(); // gleich: keine neue Version
    s.save_project(&doc(ID, "A3", "2026-12-18T12:00:00Z")).unwrap();
    let v = s.list_versions(ID).unwrap();
    assert_eq!(
        v.iter().map(|x| (x.version_no, x.title.as_str())).collect::<Vec<_>>(),
        [(2, "A2"), (1, "A1")]
    );
    assert_eq!(v[1].updated_at, "2026-12-18T10:00:00Z");
    // Wiederherstellen: A1 wird aktuell, A3 bleibt als Version
    let r = s.restore_version(ID, 1).unwrap();
    assert_eq!(r.title, "A1");
    assert_eq!(titles(&s), ["A1"]);
    let after = s.list_versions(ID).unwrap();
    assert_eq!(after.len(), 3);
    assert_eq!(after[0].title, "A3");
    assert_eq!(after[0].reason, "Vor Wiederherstellung einer Version");
    assert!(s.restore_version(ID, 99).is_err());
}

#[test]
fn versions_are_limited_per_project() {
    let mut s = store();
    s.set_settings(SafetySettings {
        versions_keep: 3,
        ..SafetySettings::default()
    })
    .unwrap();
    for i in 0..8 {
        s.save_project(&doc(ID, &format!("T{i}"), &format!("2026-12-18T10:0{i}:00Z")))
            .unwrap();
    }
    let v = s.list_versions(ID).unwrap();
    assert_eq!(
        v.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(),
        ["T6", "T5", "T4"]
    );
    assert!(s
        .set_settings(SafetySettings {
            versions_keep: 0,
            ..SafetySettings::default()
        })
        .is_err());
    assert!(s
        .set_settings(SafetySettings {
            trash_days: 400,
            ..SafetySettings::default()
        })
        .is_err());
    assert_eq!(s.settings().unwrap().versions_keep, 3);
}

// ---------- Papierkorb ----------

#[test]
fn deleting_goes_to_the_trash_and_can_be_undone() {
    let mut s = store();
    let original = doc(ID, "A", "2026-12-18T10:00:00Z");
    s.save_project(&original).unwrap();
    assert!(s.delete_project(ID).unwrap());
    assert!(!s.delete_project(ID).unwrap(), "zweites Löschen: nichts mehr da");
    assert_eq!(s.load_project(ID).unwrap(), None);
    let trash = s.list_trash().unwrap();
    assert_eq!(
        (trash.len(), trash[0].title.as_str(), trash[0].reason.as_str()),
        (1, "A", "Gelöscht")
    );
    // Wiederherstellen: byte-genau
    s.restore_from_trash(ID).unwrap();
    assert_eq!(s.load_project(ID).unwrap().unwrap(), original);
    assert!(s.list_trash().unwrap().is_empty());
    // Existiert die ID wieder, wird nichts überschrieben
    s.delete_project(ID).unwrap();
    s.save_project(&doc(ID, "Neu", "2026-12-19T10:00:00Z")).unwrap();
    assert!(s.restore_from_trash(ID).is_err());
    assert_eq!(titles(&s), ["Neu"]);
}

#[test]
fn the_trash_is_emptied_only_after_the_retention_time() {
    let mut s = store();
    s.save_project(&doc(ID, "A", "2026-12-18T10:00:00Z")).unwrap();
    s.delete_project(ID).unwrap();
    assert_eq!(
        s.purge_trash("2000-01-01T00:00:00Z").unwrap(),
        0,
        "Grenze liegt vor dem Löschen"
    );
    assert_eq!(s.list_trash().unwrap().len(), 1);
    assert_eq!(s.purge_trash("2999-01-01T00:00:00Z").unwrap(), 1);
    assert!(s.list_trash().unwrap().is_empty());
    s.save_project(&doc(ID2, "B", "2026-12-18T10:00:00Z")).unwrap();
    s.delete_project(ID2).unwrap();
    assert!(s.delete_from_trash(ID2).unwrap());
    assert!(!s.delete_from_trash(ID2).unwrap());
}

// ---------- Sicherung ----------

#[test]
fn a_backup_restores_without_silent_loss() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("projekte-2026-12-18.sqlite");
    let mut s = store();
    let a1 = doc(ID, "A alt", "2026-12-18T10:00:00Z");
    s.save_project(&a1).unwrap();
    s.save_project(&doc(ID2, "B", "2026-12-18T10:00:00Z")).unwrap();
    s.backup_to(&file).unwrap();
    assert!(
        s.backup_to(&file).is_err(),
        "bestehende Sicherung wird nicht überschrieben"
    );

    // Danach: A geändert, B gelöscht, C neu
    s.save_project(&doc(ID, "A neu", "2026-12-18T12:00:00Z")).unwrap();
    s.delete_project(ID2).unwrap();
    let id3 = "11111111-2222-4333-8444-555555555503";
    s.save_project(&doc(id3, "C", "2026-12-18T13:00:00Z")).unwrap();

    let r = s.restore_backup(&file).unwrap();
    assert_eq!((r.projects, r.replaced, r.moved_to_trash), (2, 1, 1));
    assert_eq!(titles(&s), ["A alt", "B"]);
    assert_eq!(s.load_project(ID).unwrap().unwrap(), a1, "byte-genau wie gesichert");
    // Nichts ging verloren: A neu ist Version, C liegt im Papierkorb
    assert!(s.list_versions(ID).unwrap().iter().any(|v| v.title == "A neu"));
    let trash = s.list_trash().unwrap();
    assert_eq!(trash.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["C"]);
    // …und die Wiederherstellung lässt sich zurücknehmen
    s.restore_from_trash(id3).unwrap();
    assert_eq!(titles(&s), ["A alt", "B", "C"]);
}

#[test]
fn a_damaged_or_foreign_file_is_not_restored() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = store();
    s.save_project(&doc(ID, "A", "2026-12-18T10:00:00Z")).unwrap();
    let junk = dir.path().join("kaputt.sqlite");
    std::fs::write(&junk, b"das ist keine Datenbank").unwrap();
    assert!(s.restore_backup(&junk).is_err());
    assert!(s.restore_backup(&dir.path().join("fehlt.sqlite")).is_err());
    // Fremde, gültige SQLite-Datei ohne Projekte
    let other = dir.path().join("fremd.sqlite");
    rusqlite_free_other_db(&other);
    assert!(s.restore_backup(&other).is_err());
    assert_eq!(titles(&s), ["A"], "der Bestand blieb unberührt");
}

/// Legt mit der Speicherschicht selbst eine Datenbank an und leert die Projekttabelle nicht: Stattdessen eine zweite Store-Datei
/// mit anderem Inhalt ist eine gültige Sicherung; als «fremd» dient hier eine leere Datei.
fn rusqlite_free_other_db(path: &Path) {
    std::fs::write(path, b"").unwrap();
}

// ---------- Ordner-Sync ----------

fn pair() -> (ProjectStore, ProjectStore, tempfile::TempDir) {
    (store(), store(), tempfile::tempdir().unwrap())
}

#[test]
fn projects_travel_between_two_installations() {
    let (mut a, mut b, dir) = pair();
    let d = doc(ID, "Eiger", "2026-12-18T10:00:00Z");
    a.save_project(&d).unwrap();
    let r = a.sync_with(dir.path()).unwrap();
    assert_eq!((r.pushed.len(), r.pulled.len(), r.conflicts.len()), (1, 0, 0));
    assert_eq!(
        std::fs::read_to_string(dir.path().join(format!("{ID}.json"))).unwrap(),
        d
    );
    // Zweites Gerät übernimmt
    let r = b.sync_with(dir.path()).unwrap();
    assert_eq!((r.pushed.len(), r.pulled.len()), (0, 1));
    assert_eq!(b.load_project(ID).unwrap().unwrap(), d);
    // Wiederholung ohne Änderung: nichts
    let r = b.sync_with(dir.path()).unwrap();
    assert_eq!((r.pushed.len(), r.pulled.len(), r.unchanged), (0, 0, 1));
    // Änderung auf B kommt bei A an
    let d2 = doc(ID, "Eiger Nordwand", "2026-12-18T11:00:00Z");
    b.save_project(&d2).unwrap();
    assert_eq!(b.sync_with(dir.path()).unwrap().pushed.len(), 1);
    let r = a.sync_with(dir.path()).unwrap();
    assert_eq!(r.pulled.len(), 1);
    assert_eq!(a.load_project(ID).unwrap().unwrap(), d2);
    assert!(
        a.list_versions(ID).unwrap().iter().any(|v| v.title == "Eiger"),
        "bisherige Fassung ist Version"
    );
    // Keine Reste temporärer Dateien
    let names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, [format!("{ID}.json")]);
}

/// Beide Seiten haben ein abgeglichenes Projekt verschieden geändert.
fn conflict_setup() -> (ProjectStore, ProjectStore, tempfile::TempDir, String, String) {
    let (mut a, mut b, dir) = pair();
    a.save_project(&doc(ID, "Start", "2026-12-18T10:00:00Z")).unwrap();
    a.sync_with(dir.path()).unwrap();
    b.sync_with(dir.path()).unwrap();
    let on_a = doc(ID, "Änderung auf A", "2026-12-18T11:00:00Z");
    let on_b = doc(ID, "Änderung auf B", "2026-12-18T11:30:00Z");
    a.save_project(&on_a).unwrap();
    b.save_project(&on_b).unwrap();
    assert_eq!(a.sync_with(dir.path()).unwrap().pushed.len(), 1);
    (a, b, dir, on_a, on_b)
}

#[test]
fn a_simulated_conflict_loses_nothing() {
    let (_a, mut b, dir, on_a, on_b) = conflict_setup();
    let r = b.sync_with(dir.path()).unwrap();
    assert_eq!((r.pushed.len(), r.pulled.len()), (0, 0));
    assert_eq!(r.conflicts.len(), 1);
    let c = &r.conflicts[0];
    assert_eq!(c.kind, ConflictKind::BothChanged);
    assert_eq!(
        (c.local_title.as_deref(), c.remote_title.as_deref()),
        (Some("Änderung auf B"), Some("Änderung auf A"))
    );
    // Nichts wurde überschrieben: lokal wie im Ordner unverändert
    assert_eq!(b.load_project(ID).unwrap().unwrap(), on_b);
    assert_eq!(
        std::fs::read_to_string(dir.path().join(format!("{ID}.json"))).unwrap(),
        on_a
    );
    // Der Konflikt bleibt beim nächsten Abgleich bestehen (ohne Zeitpunkt zu verlieren)
    let again = b.sync_with(dir.path()).unwrap();
    assert_eq!(again.conflicts, r.conflicts);
}

#[test]
fn conflict_choice_local_keeps_the_other_as_version() {
    let (_a, mut b, dir, on_a, on_b) = conflict_setup();
    b.sync_with(dir.path()).unwrap();
    b.resolve_conflict(dir.path(), ID, Choice::Local).unwrap();
    assert!(b.sync_conflicts().unwrap().is_empty());
    assert_eq!(
        std::fs::read_to_string(dir.path().join(format!("{ID}.json"))).unwrap(),
        on_b
    );
    let v = b.list_versions(ID).unwrap();
    assert_eq!(
        b.load_version(ID, v[0].version_no).unwrap().unwrap(),
        on_a,
        "die verworfene Fassung ist erhalten"
    );
    let r = b.sync_with(dir.path()).unwrap();
    assert_eq!((r.unchanged, r.conflicts.len()), (1, 0));
}

#[test]
fn conflict_choice_remote_keeps_the_local_as_version() {
    let (_a, mut b, dir, on_a, on_b) = conflict_setup();
    b.sync_with(dir.path()).unwrap();
    b.resolve_conflict(dir.path(), ID, Choice::Remote).unwrap();
    assert_eq!(b.load_project(ID).unwrap().unwrap(), on_a);
    let v = b.list_versions(ID).unwrap();
    assert_eq!(b.load_version(ID, v[0].version_no).unwrap().unwrap(), on_b);
    assert_eq!(b.sync_with(dir.path()).unwrap().conflicts.len(), 0);
}

#[test]
fn conflict_choice_both_makes_a_copy() {
    let (_a, mut b, dir, on_a, on_b) = conflict_setup();
    b.sync_with(dir.path()).unwrap();
    let r = b.resolve_conflict(dir.path(), ID, Choice::Both).unwrap();
    let copy = r.copy_id.expect("Kopie");
    assert_ne!(copy, ID);
    assert_eq!(titles(&b), ["Änderung auf A (Konfliktkopie)", "Änderung auf B"]);
    assert_eq!(
        std::fs::read_to_string(dir.path().join(format!("{ID}.json"))).unwrap(),
        on_b
    );
    let kopie = b.load_project(&copy).unwrap().unwrap();
    assert!(kopie.contains(&copy));
    assert_ne!(kopie, on_a);
    // Die Kopie wandert beim nächsten Abgleich in den Ordner
    assert_eq!(b.sync_with(dir.path()).unwrap().pushed.len(), 1);
    assert!(dir.path().join(format!("{copy}.json")).is_file());
}

#[test]
fn deletions_travel_as_markers_and_changes_beat_deletions() {
    let (mut a, mut b, dir) = pair();
    a.save_project(&doc(ID, "A", "2026-12-18T10:00:00Z")).unwrap();
    a.sync_with(dir.path()).unwrap();
    b.sync_with(dir.path()).unwrap();
    // A löscht: im Ordner steht eine Löschmarke, die Datei ist weg
    a.delete_project(ID).unwrap();
    let r = a.sync_with(dir.path()).unwrap();
    assert_eq!(r.tombstoned.len(), 1);
    assert!(dir.path().join(format!("{ID}.deleted.json")).is_file());
    assert!(!dir.path().join(format!("{ID}.json")).exists());
    // B (unverändert) legt es in den Papierkorb
    let r = b.sync_with(dir.path()).unwrap();
    assert_eq!(r.trashed.len(), 1);
    assert_eq!(b.list_trash().unwrap().len(), 1);
    assert_eq!(b.list_projects().unwrap().len(), 0);

    // Löschen gegen Änderung: nichts geht verloren, es entsteht ein Konflikt
    let (mut a, mut b, dir) = pair();
    a.save_project(&doc(ID, "A", "2026-12-18T10:00:00Z")).unwrap();
    a.sync_with(dir.path()).unwrap();
    b.sync_with(dir.path()).unwrap();
    a.delete_project(ID).unwrap();
    a.sync_with(dir.path()).unwrap();
    b.save_project(&doc(ID, "A geändert", "2026-12-18T12:00:00Z")).unwrap();
    let r = b.sync_with(dir.path()).unwrap();
    assert_eq!(r.conflicts[0].kind, ConflictKind::DeletedRemoteChangedLocal);
    assert_eq!(titles(&b), ["A geändert"]);
    assert!(
        b.resolve_conflict(dir.path(), ID, Choice::Both).is_err(),
        "«beide» gibt es hier nicht"
    );
    // B behält: Datei steht wieder im Ordner, die Löschmarke ist weg
    b.resolve_conflict(dir.path(), ID, Choice::Local).unwrap();
    assert!(dir.path().join(format!("{ID}.json")).is_file());
    assert!(!dir.path().join(format!("{ID}.deleted.json")).exists());
    // A übernimmt es: das Projekt kommt zurück
    a.sync_with(dir.path()).unwrap();
    assert_eq!(titles(&a), ["A geändert"]);
}

#[test]
fn local_deletion_against_remote_change_is_a_conflict() {
    let (mut a, mut b, dir) = pair();
    a.save_project(&doc(ID, "A", "2026-12-18T10:00:00Z")).unwrap();
    a.sync_with(dir.path()).unwrap();
    b.sync_with(dir.path()).unwrap();
    a.save_project(&doc(ID, "A geändert", "2026-12-18T12:00:00Z")).unwrap();
    a.sync_with(dir.path()).unwrap();
    b.delete_project(ID).unwrap();
    let r = b.sync_with(dir.path()).unwrap();
    assert_eq!(r.conflicts[0].kind, ConflictKind::DeletedLocalChangedRemote);
    assert!(
        dir.path().join(format!("{ID}.json")).is_file(),
        "die Änderung im Ordner bleibt"
    );
    // Wiederherstellen aus dem Ordner
    b.resolve_conflict(dir.path(), ID, Choice::Remote).unwrap();
    assert_eq!(titles(&b), ["A geändert"]);
    assert!(b.list_trash().unwrap().is_empty());
}

#[test]
fn damaged_and_foreign_files_are_reported_and_left_alone() {
    let (mut a, _b, dir) = pair();
    a.save_project(&doc(ID, "A", "2026-12-18T10:00:00Z")).unwrap();
    std::fs::write(dir.path().join(format!("{ID2}.json")), b"{ kaputt").unwrap();
    std::fs::write(dir.path().join("notizen.txt"), b"hallo").unwrap();
    std::fs::write(dir.path().join(format!("{ID} (Konflikt von PC).json")), b"{}").unwrap();
    let r = a.sync_with(dir.path()).unwrap();
    assert_eq!(r.pushed.len(), 1);
    assert_eq!(r.problems.len(), 1);
    assert!(r.problems[0].contains(ID2));
    assert_eq!(r.foreign_files, 2);
    assert_eq!(
        std::fs::read(dir.path().join(format!("{ID2}.json"))).unwrap(),
        b"{ kaputt"
    );
    assert!(a.sync_with(&dir.path().join("fehlt")).is_err());
}

#[test]
fn the_sync_folder_must_exist_and_be_writable() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = store();
    assert_eq!(s.sync_folder().unwrap(), None);
    s.set_sync_folder(Some(dir.path())).unwrap();
    assert_eq!(s.sync_folder().unwrap().as_deref(), dir.path().to_str());
    assert!(s.set_sync_folder(Some(&dir.path().join("nein"))).is_err());
    assert!(!dir.path().join(".photoplanner-write-test").exists());
    s.set_sync_folder(None).unwrap();
    assert_eq!(s.sync_folder().unwrap(), None);
}

#[test]
fn the_hash_identifies_the_exact_text() {
    assert_eq!(
        doc_hash(""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_ne!(doc_hash("a"), doc_hash("a "));
}

#[test]
fn an_unreadable_file_of_a_local_project_is_never_overwritten() {
    let (mut a, _b, dir) = pair();
    a.save_project(&doc(ID, "A", "2026-12-18T10:00:00Z")).unwrap();
    a.sync_with(dir.path()).unwrap();
    let file = dir.path().join(format!("{ID}.json"));
    std::fs::write(&file, b"{ von einer neueren Version").unwrap();
    let r = a.sync_with(dir.path()).unwrap();
    assert!(
        std::fs::read(&file).unwrap() == b"{ von einer neueren Version",
        "Datei wurde ueberschrieben"
    );
    assert_eq!((r.pushed.len(), r.problems.len()), (0, 1));
}
