//! CAM-001: Drift-Schutz – dieselben Fixtures wie Zod (`tests/contracts`) für Profile,
//! Austauschdatei und CameraRig.

use pp_photo::{CameraRigV1, EquipmentLibrary, EquipmentProfile};
use std::path::PathBuf;

fn dir(kind: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/contracts")
        .join(kind)
}

fn read(kind: &str, name: &str) -> String {
    std::fs::read_to_string(dir(kind).join(name)).expect("Fixture lesbar")
}

fn check(json: &str, name: &str) -> Result<(), String> {
    let r = if name.starts_with("equipment-profile.") {
        EquipmentProfile::from_json(json).map(|_| ())
    } else if name.starts_with("equipment-library.") {
        EquipmentLibrary::from_json(json).map(|_| ())
    } else {
        CameraRigV1::from_json(json).map(|_| ())
    };
    r.map_err(|e| format!("{} ({e})", e.code()))
}

fn relevant(name: &str) -> bool {
    name.starts_with("equipment-") || name.starts_with("camera-rig.")
}

#[test]
fn valid_fixtures_are_accepted() {
    let mut n = 0;
    for entry in std::fs::read_dir(dir("valid")).expect("Verzeichnis") {
        let name = entry.expect("Eintrag").file_name().to_string_lossy().into_owned();
        if relevant(&name) {
            check(&read("valid", &name), &name).unwrap_or_else(|e| panic!("{name}: {e}"));
            n += 1;
        }
    }
    assert!(n >= 4, "zu wenige Fixtures: {n}");
}

#[test]
fn invalid_fixtures_are_rejected() {
    let mut n = 0;
    for entry in std::fs::read_dir(dir("invalid")).expect("Verzeichnis") {
        let name = entry.expect("Eintrag").file_name().to_string_lossy().into_owned();
        if relevant(&name) {
            let err = check(&read("invalid", &name), &name).expect_err(&name);
            println!("{name}: {err}");
            n += 1;
        }
    }
    assert!(n >= 8, "zu wenige Negativ-Fixtures: {n}");
}

#[test]
fn library_fixture_round_trips() {
    let lib = EquipmentLibrary::from_json(&read("valid", "equipment-library.v1.json")).expect("gültig");
    assert_eq!(lib.profiles.len(), 3);
    let again = EquipmentLibrary::from_json(&serde_json::to_string(&lib).expect("JSON")).expect("gültig");
    assert_eq!(again, lib);
}

/// Die mitgelieferten Profile liegen zusätzlich als Fixture vor, die Zod prüft (Drift-Schutz).
/// Bei gewollter Änderung: `PP_WRITE_BUILTIN_FIXTURE=1 cargo test -p pp-photo --test equipment_contracts`.
#[test]
fn builtin_profiles_match_fixture() {
    let name = "equipment-library.builtin.v1.json";
    let lib = EquipmentLibrary {
        schema_version: 1,
        format: pp_photo::equipment::EQUIPMENT_FORMAT.into(),
        exported_at: "2026-12-15T00:00:00Z".into(),
        profiles: pp_photo::builtin_profiles(),
    };
    let text = serde_json::to_string_pretty(&lib).expect("JSON") + "\n";
    if std::env::var_os("PP_WRITE_BUILTIN_FIXTURE").is_some() {
        std::fs::write(dir("valid").join(name), &text).expect("schreiben");
    }
    let fixture = EquipmentLibrary::from_json(&read("valid", name)).expect("gültig");
    assert_eq!(fixture, lib, "Fixture veraltet: siehe Kommentar");
}
