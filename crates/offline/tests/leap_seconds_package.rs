//! Schaltsekunden als Paket (OFF-003, P4 Etappe 4): echte IERS-Datei (Bulletin C 72, Referenz
//! `tests/reference/golden/P4-06_iers/Leap_Second.dat`), ältere und neuere Ausgabe, Protokoll, Datenübersicht.
#![allow(missing_docs)]

use pp_core::time::leap_seconds;
use pp_offline::datalog::{self, Action};
use pp_offline::fetch::{RangeSource, RemoteInfo};
use pp_offline::jobs::Net;
use pp_offline::leapseconds::{activate, install_bytes, update, LEAP_ID, LEAP_URL};
use pp_offline::lifecycle::{assess, Rules, State};
use pp_offline::store::PackageStore;
use pp_offline::{OfflineError, OfflineResult, Progress};
use std::path::{Path, PathBuf};

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pp-offline-leap-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("tmp");
    d
}

fn reference() -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/reference/golden/P4-06_iers/Leap_Second.dat"),
    )
    .expect("Referenzdatei")
}

/// Liefert die Referenzdatei unter der IERS-Adresse (kein Netz).
struct LocalNet(String);

impl Net for LocalNet {
    fn head(&self, _url: &str) -> OfflineResult<Option<RemoteInfo>> {
        Ok(None)
    }
    fn download(&self, _: &str, _: &Path, _: &RemoteInfo, _: u64, _: u64, _: Progress) -> OfflineResult<()> {
        Err(OfflineError::new("E_DOWNLOAD", "nicht vorgesehen"))
    }
    fn source(&self, _url: &str) -> Box<dyn RangeSource> {
        unimplemented!("nicht vorgesehen")
    }
    fn get(&self, url: &str) -> OfflineResult<Vec<u8>> {
        assert_eq!(url, LEAP_URL);
        Ok(self.0.clone().into_bytes())
    }
}

#[test]
fn iers_file_updates_check_and_package() {
    let root = temp("pkg");
    let store = PackageStore::open(&root).expect("Speicher");
    let real = reference();

    // 1. Die echte Datei entspricht der eingebauten Tabelle: kein neuerer Stand, nichts übernommen, Protokoll «geprüft».
    let table = leap_seconds::parse_iers(&real).expect("IERS-Datei lesbar");
    assert_eq!(table, leap_seconds::builtin(), "eingebaute Tabelle = Bulletin C 72");
    let r = update(&store, &LocalNet(real.clone())).expect("Aktualisierung");
    assert!(!r.installed);
    assert_eq!(
        (r.version.as_str(), r.valid_until.as_str()),
        ("IERS Bulletin C 72 (2026-07)", "2027-06-28")
    );
    assert!(store.get(LEAP_ID).is_none());
    assert_eq!(datalog::read(&root, 5)[0].action, Action::Checked);

    // 2. Eine ältere Ausgabe wird abgewiesen.
    let older = real
        .replace("Bulletin 72 issued in July 2026", "Bulletin 70 issued in July 2025")
        .replace("28 June 2027", "28 June 2026");
    let e = install_bytes(&store, older.as_bytes(), None).expect_err("älter");
    assert_eq!(e.code, "E_LEAP_TABLE");
    assert!(e.message.contains("älter"), "{}", e.message);

    // 3. Eine widersprüchliche Datei wird abgewiesen (Wert von 2017 verändert).
    let wrong = real.replace("1  1 2017       37", "1  1 2017       38");
    assert_eq!(
        install_bytes(&store, wrong.as_bytes(), None).expect_err("falsch").code,
        "E_LEAP_TABLE"
    );

    // 4. Eine neuere Ausgabe (Bulletin 73, ohne neue Schaltsekunde) wird als Paket übernommen und gilt sofort.
    let newer = real
        .replace("Bulletin 72 issued in July 2026", "Bulletin 73 issued in January 2027")
        .replace("28 June 2027", "28 December 2027");
    let r = install_bytes(&store, newer.as_bytes(), Some(LEAP_URL.into())).expect("neuer");
    assert!(r.installed);
    let p = store.get(LEAP_ID).expect("Paket");
    assert_eq!(p.manifest.expires_at.as_deref(), Some("2027-12-28T00:00:00Z"));
    assert_eq!(p.manifest.data_date, "2027-01-01T00:00:00Z");
    assert_eq!(p.manifest.licence_register_id, "iers-leap-seconds");
    assert_eq!(leap_seconds::table_version(), "IERS Bulletin C 73 (2027-01)");
    assert!(leap_seconds::is_installed());
    assert!(activate(&store).is_ok());
    assert_eq!(datalog::read(&root, 5)[0].action, Action::Install);

    // 5. Datenübersicht: Paket mit Ablaufdatum; am 2027-12-28 abgelaufen.
    let (list, _) = store.list();
    let manifests: Vec<_> = list.into_iter().map(|i| i.manifest).collect();
    let now = assess(&manifests, &[], "2026-12-18T12:00:00Z", &Rules::default());
    assert_eq!(
        (now[0].id.as_str(), now[0].category, now[0].state),
        (LEAP_ID, "PACKAGE", State::Current)
    );
    let later = assess(&manifests, &[], "2027-12-28T00:00:00Z", &Rules::default());
    assert_eq!(later[0].state, State::Expired);
    let _ = std::fs::remove_dir_all(&root);
}
