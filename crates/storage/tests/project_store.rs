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

fn library_fixture() -> String {
    std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/contracts/valid/equipment-library.v1.json"
    ))
    .expect("Fixture lesbar")
}

/// CAM-001: Eine Datenbank der Version 1 (P1) wird migriert; Projekte bleiben unverändert.
#[test]
fn version_1_database_is_migrated_without_loss() {
    let dir = tempfile::tempdir().expect("Temp-Ordner");
    let path = dir.path().join("p1.sqlite");
    let original = fixture();
    {
        let conn = rusqlite_conn(&path);
        conn.execute_batch(
            "CREATE TABLE projects (id TEXT PRIMARY KEY NOT NULL, schema_version INTEGER NOT NULL,
                 title TEXT NOT NULL, updated_at TEXT NOT NULL, document TEXT NOT NULL) STRICT;
             CREATE INDEX projects_updated_at ON projects(updated_at);
             PRAGMA user_version = 1;",
        )
        .expect("P1-Schema");
        conn.execute(
            "INSERT INTO projects VALUES (?1, 1, 'x', '2026-12-14T10:05:00Z', ?2)",
            [FIXTURE_ID, original.as_str()],
        )
        .expect("einfügen");
    }
    let store = ProjectStore::open(&path).expect("öffnen");
    assert_eq!(store.database_version().expect("Version"), DATABASE_VERSION);
    assert_eq!(
        store.load_project(FIXTURE_ID).expect("laden").as_deref(),
        Some(original.as_str())
    );
    assert!(store.list_equipment().expect("Liste").is_empty());
    assert!(store.list_checklist_templates().expect("Vorlagen").is_empty());
    assert!(store.list_correction_profiles().expect("Korrekturprofile").is_empty());
}

#[test]
fn equipment_import_save_delete() {
    use pp_photo::equipment::{builtin_profiles, SourceKind};
    let dir = tempfile::tempdir().expect("Temp-Ordner");
    let path = dir.path().join("profile.sqlite");
    {
        let mut store = ProjectStore::open(&path).expect("öffnen");
        let report = store.import_equipment(&library_fixture()).expect("Import");
        assert_eq!((report.added, report.replaced), (3, 0));
        let again = store.import_equipment(&library_fixture()).expect("Import");
        assert_eq!((again.added, again.replaced), (0, 3));
    }
    let mut store = ProjectStore::open(&path).expect("erneut öffnen");
    let list = store.list_equipment().expect("Liste");
    assert_eq!(list.len(), 3);
    assert!(list.iter().all(|p| p.source().kind == SourceKind::Imported));

    // Mitgelieferte Profile: nicht speicher-, lösch- oder importierbar.
    let builtin = builtin_profiles().remove(0);
    assert_eq!(
        store.save_equipment(builtin.clone()).expect_err("Fehler").code(),
        "E_STORAGE_BUILTIN_PROFILE"
    );
    let id = builtin.id().to_string();
    assert_eq!(
        store.delete_equipment(&id).expect_err("Fehler").code(),
        "E_STORAGE_BUILTIN_PROFILE"
    );
    let lib = format!(
        r#"{{"schemaVersion":1,"format":"PHOTOPLANNER_EQUIPMENT","exportedAt":"2026-12-15T12:00:00Z","profiles":[{}]}}"#,
        serde_json::to_string(&builtin).expect("JSON")
    );
    let report = store.import_equipment(&lib).expect("Import");
    assert_eq!(report.skipped_builtin.len(), 1);
    assert_eq!(report.added, 0);

    // Ungültige Datei: nichts übernommen.
    assert!(store.import_equipment("{\"schemaVersion\":1}").is_err());
    assert_eq!(store.list_equipment().expect("Liste").len(), 3);

    let mut edited = list[0].clone();
    edited.source_mut().kind = SourceKind::User;
    store.save_equipment(edited.clone()).expect("speichern");
    assert!(store.list_equipment().expect("Liste").contains(&edited));
    assert!(store.delete_equipment(&edited.id().to_string()).expect("löschen"));
    assert!(!store.delete_equipment(&edited.id().to_string()).expect("löschen"));
    assert_eq!(store.list_equipment().expect("Liste").len(), 2);
}

/// PRJ-001: Projektliste mit Ordner, Kategorie, Tags, Favorit und Einsätzen; ältere Projekte ohne diese Felder.
#[test]
fn project_list_shows_organisation() {
    let mut store = ProjectStore::open_in_memory().expect("Speicher");
    let with = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/contracts/valid/project.with-sessions.v1.json"
    ))
    .expect("Fixture");
    let saved = store.save_project(&with).expect("speichern");
    assert_eq!(saved.folder.as_deref(), Some("Landschaft/Berner Oberland"));
    assert_eq!(saved.category.as_deref(), Some("Mond"));
    assert!(saved.favorite);
    assert_eq!(saved.sessions, 1);
    assert_eq!(saved.tags, ["mond", "eiger"]);
    let list = store.list_projects().expect("Liste");
    assert_eq!(list, vec![saved]);
    // Ohne die neuen Felder (P1-Fixture): leer, kein Fehler; der Text bleibt unverändert.
    let old = fixture();
    let mut store = ProjectStore::open_in_memory().expect("Speicher");
    let s = store.save_project(&old).expect("speichern");
    assert_eq!((s.folder, s.category, s.favorite, s.sessions), (None, None, false, 0));
    assert_eq!(
        store.load_project(FIXTURE_ID).expect("laden").as_deref(),
        Some(old.as_str())
    );
}

/// PRJ-001: Checklisten-Vorlagen speichern, ersetzen, auflisten, löschen; ungültige abweisen.
#[test]
fn checklist_templates() {
    let mut store = ProjectStore::open_in_memory().expect("Speicher");
    let doc = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/contracts/valid/checklist-template.v1.json"
    ))
    .expect("Fixture");
    let t = store.save_checklist_template(&doc).expect("speichern");
    assert_eq!(t.label, "Mond mit Teleobjektiv");
    let renamed = doc.replace("Mond mit Teleobjektiv", "Mond und Tele");
    store.save_checklist_template(&renamed).expect("ersetzen");
    let list = store.list_checklist_templates().expect("Liste");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].label, "Mond und Tele");
    assert_eq!(list[0].document, renamed);
    let bad = doc.replace("\"items\"", "\"x\"");
    assert_eq!(
        store.save_checklist_template(&bad).expect_err("ungültig").code(),
        "E_INVALID_CONTRACT"
    );
    assert!(store.delete_checklist_template(&t.id).expect("löschen"));
    assert!(!store.delete_checklist_template(&t.id).expect("löschen"));
}

/// CAM-003 (P3 Etappe 9): Korrekturprofile speichern, ersetzen, auflisten, löschen; ungültige abweisen.
#[test]
fn correction_profiles() {
    let mut store = ProjectStore::open_in_memory().expect("Speicher");
    assert_eq!(DATABASE_VERSION, 10);
    let doc = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/contracts/valid/correction-profile.v1.json"
    ))
    .expect("Fixture");
    let c = store.save_correction_profile(&doc).expect("speichern");
    assert_eq!(c.label, "α7R V: Uhr +2 min, Kompass");
    let changed = doc.replace("\"clockOffsetS\": 120", "\"clockOffsetS\": -30");
    assert_ne!(changed, doc);
    store.save_correction_profile(&changed).expect("ersetzen");
    let list = store.list_correction_profiles().expect("Liste");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].document, changed);
    let bad = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/contracts/invalid/correction-profile.compass-out-of-range.json"
    ))
    .expect("Fixture");
    assert_eq!(
        store.save_correction_profile(&bad).expect_err("ungültig").code(),
        "E_INVALID_CONTRACT"
    );
    assert!(store.delete_correction_profile(&c.id).expect("löschen"));
    assert!(!store.delete_correction_profile(&c.id).expect("löschen"));
}

/// SRCH-004 (P4 Etappe 3): Suchaufträge liegen getrennt vom Projekt; Start, gespeicherte Abschnitte,
/// Anhalten, Unterbrechen und Abbrechen lassen das Projektdokument Byte für Byte unverändert.
#[test]
fn search_jobs_never_touch_the_project_document() {
    use pp_storage::search_jobs::{JobState, NewSearchJob};
    let dir = tempfile::tempdir().expect("Temp-Ordner");
    let path = dir.path().join("p4.sqlite");
    let original = fixture();
    let job = "33333333-3333-4333-8333-333333333333";
    let now = "2026-12-18T10:00:00Z";
    {
        let mut store = ProjectStore::open(&path).expect("öffnen");
        store.save_project(&original).expect("speichern");
        store
            .create_search_job(
                &NewSearchJob {
                    id: job.into(),
                    project_id: Some(FIXTURE_ID.into()),
                    label: "Test".into(),
                    request_json: "{}".into(),
                    chunks_total: 3,
                },
                now,
            )
            .expect("Auftrag");
        store
            .set_search_job_state(job, JobState::Running, None, now)
            .expect("Start");
        store
            .record_search_chunk(job, 0, r#"{"candidates":[]}"#, now)
            .expect("Abschnitt");
        // Programm endet mitten im zweiten Abschnitt (kein weiterer Schreibvorgang).
    }
    let mut store = ProjectStore::open(&path).expect("wieder öffnen");
    assert_eq!(store.interrupt_running_search_jobs(now).expect("unterbrechen"), 1);
    let j = store.load_search_job(job).expect("laden").expect("vorhanden");
    assert_eq!((j.summary.state, j.summary.chunks_done), (JobState::Interrupted, 1));
    store
        .set_search_job_state(job, JobState::Cancelled, None, now)
        .expect("abbrechen");
    assert_eq!(
        store.load_project(FIXTURE_ID).expect("laden").as_deref(),
        Some(original.as_str())
    );
}

/// Brücke zur Oberfläche: Die Erinnerung, wie die App sie an `reminder_save` schickt
/// (`tests/contracts/desktop/exchange-requests.json`), wird gelesen und gespeichert.
#[test]
fn reminder_from_the_desktop_is_accepted() {
    use pp_storage::search_jobs::Reminder;
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/contracts/desktop/exchange-requests.json"
    ))
    .expect("Datei");
    let v: serde_json::Value = serde_json::from_str(&text).expect("JSON");
    let r: Reminder = serde_json::from_value(v["reminder"].clone()).expect("Erinnerung lesbar");
    let mut store = ProjectStore::open_in_memory().expect("Speicher");
    let saved = store.save_reminder(&r, "2026-12-18T10:00:00Z").expect("speichern");
    assert_eq!(saved.remind_utc, "2027-02-19T16:52:10Z");
    assert_eq!(store.due_reminders("2027-02-19T16:52:10Z").expect("fällig").len(), 1);
}
