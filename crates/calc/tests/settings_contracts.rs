//! Drift-Schutz: dieselben Fixtures wie Zod (`tests/contracts/*/photo-calc-settings.*`).

use pp_calc::PhotoCalcSettings;
use std::path::PathBuf;

fn dir(kind: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/contracts")
        .join(kind)
}

fn fixtures(kind: &str) -> Vec<(String, String)> {
    std::fs::read_dir(dir(kind))
        .expect("Verzeichnis")
        .map(|e| e.expect("Eintrag").file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("photo-calc-settings."))
        .map(|n| {
            let text = std::fs::read_to_string(dir(kind).join(&n)).expect("lesbar");
            (n, text)
        })
        .collect()
}

#[test]
fn valid_fixtures_are_accepted() {
    let all = fixtures("valid");
    assert!(!all.is_empty());
    for (name, json) in all {
        PhotoCalcSettings::from_json(&json).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

#[test]
fn invalid_fixtures_are_rejected() {
    let all = fixtures("invalid");
    assert!(all.len() >= 4, "zu wenige Negativ-Fixtures");
    for (name, json) in all {
        let e = PhotoCalcSettings::from_json(&json).expect_err(&name);
        println!("{name}: {} ({e})", e.code());
    }
}

#[test]
fn default_matches_contract_and_round_trips() {
    let d = PhotoCalcSettings::default();
    let json = serde_json::to_string(&d).expect("JSON");
    assert_eq!(PhotoCalcSettings::from_json(&json).expect("gültig"), d);
    // Dieselbe Vorgabe prüft die Oberfläche (`photoCalc.test.ts`) gegen dieses Fixture.
    let fixture = std::fs::read_to_string(dir("valid").join("photo-calc-settings.default.json")).expect("lesbar");
    assert_eq!(PhotoCalcSettings::from_json(&fixture).expect("gültig"), d);
}
