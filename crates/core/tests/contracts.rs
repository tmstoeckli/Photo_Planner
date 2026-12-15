//! Vertragstests gegen die gemeinsamen Fixtures in `tests/contracts` (Drift-Schutz Rust ↔ TypeScript).
#![allow(missing_docs)]

mod common;

use pp_core::contracts::ObserverV1;
use pp_core::provenance::CalculationResult;

#[test]
fn valid_observer_fixture_is_accepted() {
    let obs = ObserverV1::from_json(&common::read("tests/contracts/valid/observer.v1.json")).expect("gültig");
    assert!((obs.ground.latitude().degrees() - 46.585).abs() < 1e-12);
    assert_eq!(obs.camera_height_above_ground_m, 1.6);
}

#[test]
fn invalid_observer_fixtures_are_rejected() {
    let dir = common::repo_root().join("tests/contracts/invalid");
    let mut checked = 0;
    for entry in std::fs::read_dir(dir).expect("Verzeichnis") {
        let path = entry.expect("Eintrag").path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_owned();
        if !name.starts_with("observer.") {
            continue;
        }
        let json = std::fs::read_to_string(&path).expect("lesbar");
        let err = ObserverV1::from_json(&json).expect_err(&name);
        println!("{name}: {} ({err})", err.code());
        checked += 1;
    }
    assert!(checked >= 4, "zu wenige Negativ-Fixtures: {checked}");
}

#[test]
fn calculation_result_fixtures() {
    let ok: Result<CalculationResult<serde_json::Value>, _> =
        serde_json::from_str(&common::read("tests/contracts/valid/calculation-result.v1.json"));
    assert!(ok.is_ok(), "{ok:?}");
    let bad: Result<CalculationResult<serde_json::Value>, _> = serde_json::from_str(&common::read(
        "tests/contracts/invalid/calculation-result.missing-uncertainty.json",
    ));
    assert!(bad.is_err());
}

/// TER-005: `Scenario.refraction` (Zod) und `RefractionModel` (Rust) lesen dieselben Fixtures gleich.
#[test]
fn refraction_model_fixtures() {
    use pp_core::atmosphere::RefractionModel;
    let read = |p: &str| -> serde_json::Value { serde_json::from_str(&common::read(p)).expect("JSON") };
    let ok = read("tests/contracts/valid/scenario.with-refraction.v1.json");
    let m: RefractionModel = serde_json::from_value(ok["refraction"].clone()).expect("gültig");
    assert_eq!(
        m.validate().expect("im Bereich"),
        RefractionModel::Manual {
            pressure_hpa: 780.0,
            temperature_c: -12.5,
            terrain_k: 0.2
        }
    );
    let bad = read("tests/contracts/invalid/scenario.refraction-pressure-out-of-range.json");
    let m: RefractionModel = serde_json::from_value(bad["refraction"].clone()).expect("lesbar");
    assert_eq!(m.validate().expect_err("ausserhalb").code(), "E_OUT_OF_RANGE");
}
