//! Wetterprognosen als Pakete (MET-001, MET-004, P4 Etappe 6): echte Antwort von Open-Meteo übernehmen, mit Stand und
//! Ablauf speichern, Orten zuordnen und in der Datenübersicht bewerten.
#![allow(missing_docs)]

use pp_offline::fetch::{RangeSource, RemoteInfo};
use pp_offline::jobs::Net;
use pp_offline::lifecycle::{assess, Rules, State, Update};
use pp_offline::store::PackageStore;
use pp_offline::weather::{install_forecast, list, nearest, package_id, update_forecast};
use pp_offline::{OfflineError, OfflineResult, Progress};
use std::path::PathBuf;
use std::sync::Mutex;

fn golden(name: &str) -> Vec<u8> {
    std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/reference/golden/P4-08_weather")
            .join(name),
    )
    .expect("Datei")
}

fn store(name: &str) -> (PathBuf, PackageStore) {
    let dir = std::env::temp_dir().join(format!("pp-weather-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    (dir.clone(), PackageStore::open(&dir).expect("store"))
}

#[test]
fn package_ids_name_the_rounded_place() {
    assert_eq!(package_id(46.951687, 7.4505615), "open-meteo.forecast.n4695e00745");
    assert_eq!(package_id(-33.8688, -70.6693), "open-meteo.forecast.s3387w07067");
    assert!(pp_offline::store::valid_id(&package_id(46.95, 7.45)));
}

#[test]
fn the_forecast_is_stored_with_stand_expiry_and_age_rules() {
    let (dir, s) = store("pkg");
    let u = install_forecast(
        &s,
        &golden("forecast_bern.json"),
        Some(&golden("models.json")),
        "Datei forecast_bern.json",
        None,
        "2026-12-18T19:45:00Z",
    )
    .expect("Prognose");
    assert_eq!(u.id, "open-meteo.forecast.n4695e00745");
    assert_eq!(u.models, 4);
    // Datenstand = jüngster Modelllauf (ICON-CH1 15:00), Ablauf 48 h danach, Horizont = letzte GFS-Stunde.
    assert_eq!(u.data_date, "2026-12-18T15:00:00Z");
    assert_eq!(u.expires_at, "2026-12-20T15:00:00Z");
    assert_eq!(u.horizon_end, "2027-01-02T23:00:00Z");
    assert!(u.message.contains("4 Modelle") && u.message.contains("Horizont bis 2027-01-02 23:00"));

    let stored = list(&s);
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].id, u.id);
    // Orte in der Nähe (Bern, Thun 25 km) und weit weg.
    assert!(nearest(&s, 46.948, 7.4474).is_some());
    assert!(
        nearest(&s, 46.7580, 7.6280).is_none(),
        "Thun liegt mehr als 15 km entfernt"
    );
    assert!(nearest(&s, 47.3769, 8.5417).is_none());

    let p = s.get(&u.id).expect("Paket");
    let m = vec![p.manifest.clone()];
    let rules = Rules::default();
    let at = |now: &str| {
        assess(&m, &[], now, &rules)
            .into_iter()
            .find(|d| d.id == u.id)
            .expect("Datensatz")
    };
    assert_eq!(at("2026-12-18T19:45:00Z").state, State::Current);
    let stale = at("2026-12-19T03:00:00Z");
    assert_eq!(stale.state, State::Stale, "{}", stale.reason);
    assert_eq!(stale.update, Some(Update::Weather));
    assert_eq!(at("2026-12-20T15:00:00Z").state, State::Expired);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn without_the_model_notes_the_horizon_follows_from_the_values() {
    let (dir, s) = store("nometa");
    let u = install_forecast(
        &s,
        &golden("forecast_bern.json"),
        None,
        "Datei",
        None,
        "2026-12-18T19:45:00Z",
    )
    .expect("Prognose");
    // Ohne Angaben zum Lauf zählt der Zeitpunkt der Übernahme als Datenstand.
    assert_eq!(u.data_date, "2026-12-18T19:45:00Z");
    assert_eq!(u.horizon_end, "2027-01-02T23:00:00Z");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn bad_answers_are_refused_and_nothing_is_stored() {
    let (dir, s) = store("bad");
    let e = install_forecast(&s, b"keine Prognose", None, "Test", None, "2026-12-18T19:45:00Z").expect_err("JSON");
    assert_eq!(e.code, "E_WEATHER");
    let e = install_forecast(
        &s,
        br#"{"error":true,"reason":"Daily API request limit exceeded"}"#,
        None,
        "Test",
        None,
        "2026-12-18T19:45:00Z",
    )
    .expect_err("Fehler des Dienstes");
    assert!(e.message.contains("Daily API request limit exceeded"));
    assert!(list(&s).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

struct Replay(Mutex<Vec<String>>);

impl Net for Replay {
    fn head(&self, _: &str) -> OfflineResult<Option<RemoteInfo>> {
        Ok(None)
    }
    fn download(&self, _: &str, _: &std::path::Path, _: &RemoteInfo, _: u64, _: u64, _: Progress) -> OfflineResult<()> {
        Err(OfflineError::new("E_DOWNLOAD", "nicht vorgesehen"))
    }
    fn source(&self, _: &str) -> Box<dyn RangeSource> {
        unimplemented!("nicht vorgesehen")
    }
    fn get(&self, url: &str) -> OfflineResult<Vec<u8>> {
        self.0.lock().expect("lock").push(url.to_owned());
        if url.contains("/v1/forecast") {
            Ok(golden("forecast_bern.json"))
        } else {
            // meta.json je Modell aus der Sammeldatei
            let all: serde_json::Value = serde_json::from_slice(&golden("models.json")).expect("json");
            let name = url.split('/').nth(4).expect("Modell");
            Ok(serde_json::to_vec(&all[name]).expect("json"))
        }
    }
}

#[test]
fn the_update_asks_for_the_rounded_place_and_the_four_model_notes() {
    let (dir, s) = store("update");
    let net = Replay(Mutex::new(Vec::new()));
    let u = update_forecast(&s, &net, 46.948, 7.4474).expect("Aktualisierung");
    let urls = net.0.lock().expect("lock").clone();
    assert_eq!(urls.len(), 5);
    assert!(urls[0].contains("latitude=46.95&longitude=7.45"), "{}", urls[0]);
    assert!(
        !urls[0].contains("46.948") && !urls[0].contains("7.4474"),
        "Standort muss gerundet sein"
    );
    assert!(urls[1..]
        .iter()
        .all(|u| u.starts_with("https://api.open-meteo.com/data/") && u.ends_with("/static/meta.json")));
    assert!(urls.iter().any(|u| u.contains("ncep_gfs025")));
    assert_eq!(u.models, 4);
    assert_eq!(u.data_date, "2026-12-18T15:00:00Z");
    let _ = std::fs::remove_dir_all(dir);
}
