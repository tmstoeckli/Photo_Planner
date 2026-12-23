//! Verschlüsselter Sync-Ordner (PRJ-003, ADR-0057): Dateien im Ordner sind Umschläge, Abgleich, Konflikte und Löschmarken laufen wie
//! im Klartext, eine falsche oder fehlende Passphrase ändert nichts.
#![allow(missing_docs, clippy::unwrap_used)]

use pp_storage::places::{PlacePoint, SavedPlace};
use pp_storage::sync::{Choice, FolderEncryption, LIBRARY_DIR, MARKER};
use pp_storage::{ProjectStore, StorageError};
use std::path::{Path, PathBuf};

const ID: &str = "0d2b6a0e-5a7c-4f1e-8b3a-9c4d2e1f0a01";
const ID2: &str = "7a1c3e55-2b9d-4c60-8f21-5d6e7a8b9c02";
const PLACE_ID: &str = "00000000-0000-4000-8000-000000000001";
const NOW: &str = "2026-12-21T12:00:00Z";
const PASS: &str = "ein langer Satz als Passphrase";

fn doc(id: &str, title: &str, updated: &str) -> String {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/contracts/valid/project.v1.json"
    ))
    .unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    v["id"] = id.into();
    v["title"] = title.into();
    v["updatedAt"] = updated.into();
    serde_json::to_string_pretty(&v).unwrap()
}

fn store() -> ProjectStore {
    ProjectStore::open_in_memory().unwrap()
}

fn place() -> SavedPlace {
    SavedPlace {
        id: PLACE_ID.to_owned(),
        point: PlacePoint {
            name: "Niederhorn-Gipfel".to_owned(),
            latitude_deg: 46.71,
            longitude_deg: 7.77,
            elevation_m: Some(1950.0),
        },
        note: "Stativ".to_owned(),
    }
}

fn titles(s: &ProjectStore) -> Vec<String> {
    let mut t: Vec<String> = s.list_projects().unwrap().into_iter().map(|p| p.title).collect();
    t.sort();
    t
}

fn project_file(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.json"))
}

/// Alle Dateien des Ordners (auch der Sammlung) als Text.
fn all_text(dir: &Path) -> String {
    let mut out = String::new();
    for d in [dir.to_path_buf(), dir.join(LIBRARY_DIR)] {
        if let Ok(entries) = std::fs::read_dir(d) {
            for e in entries.flatten() {
                if e.path().is_file() {
                    out.push_str(&std::fs::read_to_string(e.path()).unwrap());
                }
            }
        }
    }
    out
}

/// Gerät A hat ein Projekt und einen Ort, im Klartext abgeglichen; danach wird verschlüsselt.
fn encrypted_folder() -> (ProjectStore, tempfile::TempDir) {
    let (mut a, dir) = (store(), tempfile::tempdir().unwrap());
    a.save_project(&doc(ID, "Eiger Nordwand", "2026-12-20T10:00:00Z"))
        .unwrap();
    a.save_place(&place(), NOW).unwrap();
    a.sync_with(dir.path()).unwrap();
    assert!(all_text(dir.path()).contains("Eiger Nordwand"), "vorher Klartext");
    let n = a.enable_sync_encryption(dir.path(), PASS).unwrap();
    assert_eq!(n, 2, "Projekt und Ort");
    (a, dir)
}

#[test]
fn files_are_unreadable_envelopes_after_enabling() {
    let (a, dir) = encrypted_folder();
    let all = all_text(dir.path());
    for secret in ["Eiger Nordwand", "Niederhorn-Gipfel", "Stativ", "46.71"] {
        assert!(!all.contains(secret), "{secret} steht im Klartext im Ordner");
    }
    assert!(dir.path().join(MARKER).is_file());
    assert_eq!(
        a.sync_encryption(dir.path()).unwrap(),
        FolderEncryption {
            encrypted: true,
            unlocked: true,
            changing: false
        }
    );
    // Der nächste Abgleich ändert nichts: die Hashes gelten für den Klartext.
    let mut a = a;
    let r = a.sync_with(dir.path()).unwrap();
    assert!(
        r.pushed.is_empty() && r.pulled.is_empty() && r.conflicts.is_empty() && r.problems.is_empty(),
        "{r:?}"
    );
}

#[test]
fn a_second_device_needs_the_passphrase_and_nothing_changes_without_it() {
    let (_a, dir) = encrypted_folder();
    let mut b = store();
    assert!(matches!(b.sync_with(dir.path()), Err(StorageError::SyncLocked)));
    assert_eq!(
        b.sync_encryption(dir.path()).unwrap(),
        FolderEncryption {
            encrypted: true,
            unlocked: false,
            changing: false
        }
    );
    assert!(b.unlock_sync_folder(dir.path(), "eine andere Passphrase!").is_err());
    assert!(matches!(b.sync_with(dir.path()), Err(StorageError::SyncLocked)));
    assert!(titles(&b).is_empty());
    b.unlock_sync_folder(dir.path(), PASS).unwrap();
    let r = b.sync_with(dir.path()).unwrap();
    assert_eq!(r.pulled.len(), 2, "{r:?}");
    assert_eq!(titles(&b), ["Eiger Nordwand"]);
    assert_eq!(b.saved_places().unwrap()[0].point.name, "Niederhorn-Gipfel");
}

#[test]
fn changes_deletions_and_conflicts_work_like_in_plain_text() {
    let (mut a, dir) = encrypted_folder();
    let mut b = store();
    b.unlock_sync_folder(dir.path(), PASS).unwrap();
    b.sync_with(dir.path()).unwrap();
    // Änderung wandert.
    a.save_project(&doc(ID, "Eiger Nordwand (neu)", "2026-12-21T09:00:00Z"))
        .unwrap();
    assert_eq!(a.sync_with(dir.path()).unwrap().pushed.len(), 1);
    assert_eq!(b.sync_with(dir.path()).unwrap().pulled.len(), 1);
    assert_eq!(titles(&b), ["Eiger Nordwand (neu)"]);
    assert!(!all_text(dir.path()).contains("Eiger"));
    // Beide ändern: Konflikt, nichts wird überschrieben; «meine» schreibt wieder verschlüsselt.
    a.save_project(&doc(ID, "A", "2026-12-21T10:00:00Z")).unwrap();
    b.save_project(&doc(ID, "B", "2026-12-21T11:00:00Z")).unwrap();
    a.sync_with(dir.path()).unwrap();
    let r = b.sync_with(dir.path()).unwrap();
    assert_eq!(r.conflicts.len(), 1);
    b.resolve_conflict(dir.path(), ID, Choice::Local).unwrap();
    assert!(!std::fs::read_to_string(project_file(dir.path(), ID))
        .unwrap()
        .contains("\"B\""));
    a.sync_with(dir.path()).unwrap();
    assert_eq!(titles(&a), ["B"]);
    // Löschen wandert als (verschlüsselte) Löschmarke.
    a.delete_project(ID).unwrap();
    a.sync_with(dir.path()).unwrap();
    let stone = std::fs::read_to_string(dir.path().join(format!("{ID}.deleted.json"))).unwrap();
    assert!(!stone.contains("\"title\""), "Löschmarke im Klartext: {stone}");
    b.sync_with(dir.path()).unwrap();
    assert!(titles(&b).is_empty());
}

#[test]
fn a_swapped_or_plain_file_is_skipped_and_never_overwritten() {
    let (mut a, dir) = encrypted_folder();
    a.save_project(&doc(ID2, "Zweites Projekt", "2026-12-21T08:00:00Z"))
        .unwrap();
    a.sync_with(dir.path()).unwrap();
    // Datei von ID2 unter dem Namen von ID: die Prüfung erkennt die Vertauschung.
    let swapped = std::fs::read_to_string(project_file(dir.path(), ID2)).unwrap();
    std::fs::write(project_file(dir.path(), ID), &swapped).unwrap();
    let r = a.sync_with(dir.path()).unwrap();
    assert!(
        r.problems
            .iter()
            .any(|p| p.contains(ID) && p.contains("nicht entschlüsselbar")),
        "{r:?}"
    );
    assert_eq!(
        std::fs::read_to_string(project_file(dir.path(), ID)).unwrap(),
        swapped,
        "nichts überschrieben"
    );
    // Eine Klartextdatei im verschlüsselten Ordner (z. B. von einem Gerät mit altem Stand) wird ebenfalls nicht angefasst.
    let plain = doc(ID, "Klartext", "2026-12-21T12:00:00Z");
    std::fs::write(project_file(dir.path(), ID), &plain).unwrap();
    let r = a.sync_with(dir.path()).unwrap();
    assert!(r.problems.iter().any(|p| p.contains("nicht verschlüsselt")), "{r:?}");
    assert_eq!(std::fs::read_to_string(project_file(dir.path(), ID)).unwrap(), plain);
    // Erneutes Einschalten stellt die Datei um.
    assert_eq!(a.enable_sync_encryption(dir.path(), PASS).unwrap(), 1);
    assert!(!std::fs::read_to_string(project_file(dir.path(), ID))
        .unwrap()
        .contains("Klartext"));
    assert!(a.enable_sync_encryption(dir.path(), "falsche Passphrase!!").is_err());
}

#[test]
fn disabling_returns_the_folder_to_plain_text() {
    let (mut a, dir) = encrypted_folder();
    assert_eq!(a.disable_sync_encryption(dir.path()).unwrap(), 2);
    assert!(!dir.path().join(MARKER).exists());
    assert!(all_text(dir.path()).contains("Eiger Nordwand"));
    let mut b = store();
    assert_eq!(b.sync_with(dir.path()).unwrap().pulled.len(), 2);
    assert_eq!(
        a.sync_encryption(dir.path()).unwrap(),
        FolderEncryption {
            encrypted: false,
            unlocked: false,
            changing: false
        }
    );
    // Ohne geladenen Schlüssel lässt sich ein verschlüsselter Ordner nicht umstellen.
    let (_a2, dir2) = encrypted_folder();
    let mut c = store();
    assert!(matches!(
        c.disable_sync_encryption(dir2.path()),
        Err(StorageError::SyncLocked)
    ));
    assert!(dir2.path().join(MARKER).is_file());
}

#[test]
fn short_passphrases_are_refused_before_anything_is_written() {
    let (mut a, dir) = (store(), tempfile::tempdir().unwrap());
    a.save_project(&doc(ID, "Eiger", "2026-12-20T10:00:00Z")).unwrap();
    a.sync_with(dir.path()).unwrap();
    assert!(a.enable_sync_encryption(dir.path(), "kurz").is_err());
    assert!(!dir.path().join(MARKER).exists());
    assert!(all_text(dir.path()).contains("Eiger"));
}

const NEW_PASS: &str = "eine ganz andere Passphrase";

#[test]
fn changing_the_passphrase_re_encrypts_every_file_and_locks_out_the_old_one() {
    let (mut a, dir) = encrypted_folder();
    let old_salt = pp_storage::sync::read_marker(dir.path()).unwrap().unwrap().salt;
    assert_eq!(a.change_sync_passphrase(dir.path(), PASS, NEW_PASS).unwrap(), 2);
    let marker = pp_storage::sync::read_marker(dir.path()).unwrap().unwrap();
    assert_ne!(marker.salt, old_salt);
    assert!(marker.next.is_none());
    assert_eq!(
        a.sync_encryption(dir.path()).unwrap(),
        FolderEncryption {
            encrypted: true,
            unlocked: true,
            changing: false
        }
    );
    assert!(!all_text(dir.path()).contains("Eiger Nordwand"));
    // Dieses Gerät gleicht mit dem neuen Schlüssel weiter ab; die alte Passphrase öffnet nichts mehr.
    assert!(a.sync_with(dir.path()).is_ok());
    let mut b = store();
    assert!(b.unlock_sync_folder(dir.path(), PASS).is_err());
    b.unlock_sync_folder(dir.path(), NEW_PASS).unwrap();
    assert_eq!(b.sync_with(dir.path()).unwrap().pulled.len(), 2);
    assert_eq!(titles(&b), titles(&a));
}

#[test]
fn a_wrong_old_passphrase_or_a_short_new_one_changes_nothing() {
    let (mut a, dir) = encrypted_folder();
    let before = std::fs::read_to_string(dir.path().join(MARKER)).unwrap();
    assert!(a
        .change_sync_passphrase(dir.path(), "falsche Passphrase!!", NEW_PASS)
        .is_err());
    assert!(a.change_sync_passphrase(dir.path(), PASS, "kurz").is_err());
    assert!(a.change_sync_passphrase(dir.path(), PASS, PASS).is_err());
    assert_eq!(std::fs::read_to_string(dir.path().join(MARKER)).unwrap(), before);
    assert!(a.sync_with(dir.path()).is_ok());
}

#[test]
fn an_interrupted_change_can_be_repeated_and_nothing_becomes_unreadable() {
    let (mut a, dir) = encrypted_folder();
    // Abbruch simulieren: Eine beschädigte Datei bricht den ersten Versuch ab, nachdem die Markierung beide Schlüssel nennt.
    let broken = project_file(dir.path(), ID);
    let good = std::fs::read_to_string(&broken).unwrap();
    std::fs::write(&broken, good.replace("\"data\":\"", "\"data\":\"00")).unwrap();
    assert!(a.change_sync_passphrase(dir.path(), PASS, NEW_PASS).is_err());
    let marker = pp_storage::sync::read_marker(dir.path()).unwrap().unwrap();
    assert!(marker.next.is_some());
    assert_eq!(
        a.sync_encryption(dir.path()).unwrap(),
        FolderEncryption {
            encrypted: true,
            unlocked: true,
            changing: true
        }
    );
    // Während des Wechsels ruht der Abgleich mit einer deutlichen Meldung.
    let err = a.sync_with(dir.path()).unwrap_err().to_string();
    assert!(err.contains("Schlüsselwechsel"), "{err}");
    // Die zweite neue Passphrase passt nicht zum begonnenen Wechsel.
    assert!(a
        .change_sync_passphrase(dir.path(), PASS, "noch eine andere Passphrase")
        .is_err());
    // Die beschädigte Datei wird wiederhergestellt, dann klappt die Wiederholung mit denselben Angaben.
    std::fs::write(&broken, good).unwrap();
    assert_eq!(a.change_sync_passphrase(dir.path(), PASS, NEW_PASS).unwrap(), 2);
    let mut b = store();
    b.unlock_sync_folder(dir.path(), NEW_PASS).unwrap();
    assert_eq!(b.sync_with(dir.path()).unwrap().pulled.len(), 2);
}
