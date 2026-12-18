//! Bahnelemente als Pakete (AST-007, P4 Etappe 5): TLE und Kometenelemente prüfen, mit Ablauf übernehmen und in der
//! Datenübersicht bewerten.
#![allow(missing_docs)]

use pp_offline::lifecycle::{assess, Rules, State, Update};
use pp_offline::orbits::{install_comets, install_tle, load_comets, load_satellites, COMET_ID, TLE_ID};
use pp_offline::store::PackageStore;
use std::path::PathBuf;

fn golden(name: &str) -> Vec<u8> {
    std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/reference/golden/P4-07_sky")
            .join(name),
    )
    .expect("Datei")
}

fn store(name: &str) -> (PathBuf, PackageStore) {
    let dir = std::env::temp_dir().join(format!("pp-orbits-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    (dir.clone(), PackageStore::open(&dir).expect("store"))
}

#[test]
fn tle_package_with_age_rules() {
    let (dir, s) = store("tle");
    let u = install_tle(&s, &golden("stations.tle"), "Test", None).expect("TLE");
    assert_eq!(u.count, 11);
    assert!(u.skipped.is_empty());
    // Jüngste Epoche der Datei; Ablauf 14 Tage danach.
    assert_eq!(&u.data_date[..10], "2026-12-18");
    assert_eq!(&u.expires_at[..10], "2027-01-01");
    let p = s.get(TLE_ID).expect("Paket");
    assert_eq!(load_satellites(&p).expect("load").len(), 11);
    let m = vec![p.manifest.clone()];
    let rules = Rules::default();
    let at = |now: &str| {
        assess(&m, &[], now, &rules)
            .into_iter()
            .find(|d| d.id == TLE_ID)
            .expect("Datensatz")
    };
    assert_eq!(at("2026-12-19T12:00:00Z").state, State::Current);
    let stale = at("2026-12-22T12:00:00Z");
    assert_eq!(stale.state, State::Stale, "{}", stale.reason);
    assert_eq!(stale.update, Some(Update::Satellites));
    assert_eq!(at("2027-01-02T00:00:00Z").state, State::Expired);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn bad_files_are_refused_and_bad_lines_reported() {
    let (dir, s) = store("bad");
    let e = install_tle(&s, b"kein TLE\n", "Test", None).expect_err("leer");
    assert_eq!(e.code, "E_ORBITS");
    // Eine Zeile mit falscher Prüfsumme wird übersprungen und gemeldet; der Rest wird übernommen.
    let mut text = String::from_utf8(golden("stations.tle")).expect("utf8");
    let line = text.lines().nth(1).expect("Zeile").to_owned();
    let last = line.chars().last().expect("Ziffer");
    let wrong = if last == '0' { '1' } else { '0' };
    text = text.replacen(&line, &format!("{}{}", &line[..line.len() - 1], wrong), 1);
    let u = install_tle(&s, text.as_bytes(), "Test", None).expect("Rest");
    assert_eq!(u.count, 10);
    assert_eq!(u.skipped.len(), 1, "{:?}", u.skipped);
    assert!(s.get(COMET_ID).is_none());
    let e = install_comets(&s, b"nichts\n", "Test", None).expect_err("leer");
    assert_eq!(e.code, "E_ORBITS");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn comet_package() {
    let (dir, s) = store("comets");
    let u = install_comets(&s, &golden("CometEls.txt"), "Test", None).expect("Kometen");
    assert_eq!(u.count, 985);
    let p = s.get(COMET_ID).expect("Paket");
    assert!(load_comets(&p)
        .expect("load")
        .iter()
        .any(|c| c.designation == "2P/Encke"));
    let d = assess(
        std::slice::from_ref(&p.manifest),
        &[],
        "2026-12-18T12:00:00Z",
        &Rules::default(),
    )
    .into_iter()
    .find(|d| d.id == COMET_ID)
    .expect("Datensatz");
    assert_eq!(d.update, Some(Update::Comets));
    assert_eq!(d.state, State::Current, "{}", d.reason);
    let _ = std::fs::remove_dir_all(dir);
}
