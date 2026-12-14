//! Projektspeicherung (FR-001, Referenzfall 10 teilweise): Speichern, Schliessen, erneut Öffnen.

use pp_storage::{ProjectStore, DATABASE_VERSION};

fn fixture() -> String {
    std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/contracts/valid/project.v1.json"
    ))
    .expect("Fixture lesbar")
}

const FIXTURE_ID: &str = "0d2b6a0e-5a7c-4f1e-8b3a-9c4d2e1f0a01";

#[test]
fn save_close_reopen_is_lossless() {
    let dir = tempfile::tempdir().expect("Temp-Ordner");
    let path = dir.path().join("projekte.sqlite");
    let original = fixture();
    {
        let mut store = ProjectStore::open(&path).expect("öffnen");
        let summary = store.save_project(&original).expect("speichern");
        assert_eq!(summary.id, FIXTURE_ID);
        assert_eq!(summary.title, "Vollmond hinter Eiger (SYNTHETISCHES BEISPIEL)");
    }
    let store = ProjectStore::open(&path).expect("erneut öffnen");
    let loaded = store.load_project(FIXTURE_ID).expect("laden").expect("vorhanden");
    // Byte-genau identisch, inkl. Leerraum und Feldreihenfolge.
    assert_eq!(loaded, original);
    assert_eq!(store.database_version().expect("Version"), DATABASE_VERSION);
}

#[test]
fn update_list_and_delete() {
    let mut store = ProjectStore::open_in_memory().expect("öffnen");
    store.save_project(&fixture()).expect("speichern");
    let changed = fixture()
        .replace(
            "\"updatedAt\": \"2026-12-14T10:05:00Z\"",
            "\"updatedAt\": \"2026-12-14T11:00:00Z\"",
        )
        .replace("SYNTHETISCHES BEISPIEL)", "SYNTHETISCHES BEISPIEL, geändert)");
    assert_ne!(changed, fixture(), "Fixture-Format hat sich geändert");
    store.save_project(&changed).expect("überschreiben");

    let list = store.list_projects().expect("Liste");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].updated_at, "2026-12-14T11:00:00Z");
    assert!(list[0].title.ends_with("geändert)"));
    assert_eq!(
        store.load_project(FIXTURE_ID).expect("laden").as_deref(),
        Some(changed.as_str())
    );

    // Gross-/Kleinschreibung der UUID spielt beim Laden keine Rolle.
    assert!(store.load_project(&FIXTURE_ID.to_uppercase()).expect("laden").is_some());
    assert!(store.delete_project(FIXTURE_ID).expect("löschen"));
    assert!(!store.delete_project(FIXTURE_ID).expect("löschen"));
    assert!(store.list_projects().expect("Liste").is_empty());
}

#[test]
fn invalid_documents_are_rejected() {
    let mut store = ProjectStore::open_in_memory().expect("öffnen");
    for (doc, code) in [
        ("[]".to_owned(), "E_INVALID_CONTRACT"),
        ("{".to_owned(), "E_INVALID_CONTRACT"),
        (
            fixture().replacen("\"schemaVersion\": 1", "\"schemaVersion\": 2", 1),
            "E_UNSUPPORTED_SCHEMA_VERSION",
        ),
        (fixture().replace(FIXTURE_ID, "keine-uuid"), "E_INVALID_CONTRACT"),
    ] {
        let err = store.save_project(&doc).expect_err("muss abgelehnt werden");
        assert_eq!(err.code(), code, "{doc:.40}");
    }
    assert!(store.list_projects().expect("Liste").is_empty());
}

#[test]
fn newer_database_is_not_opened() {
    let dir = tempfile::tempdir().expect("Temp-Ordner");
    let path = dir.path().join("neu.sqlite");
    {
        let conn = rusqlite_conn(&path);
        conn.pragma_update(None, "user_version", DATABASE_VERSION + 1)
            .expect("Version setzen");
    }
    let err = ProjectStore::open(&path).err().expect("Fehler");
    assert_eq!(err.code(), "E_STORAGE_NEWER_DATABASE");
}

fn rusqlite_conn(path: &std::path::Path) -> rusqlite::Connection {
    rusqlite::Connection::open(path).expect("SQLite öffnen")
}
