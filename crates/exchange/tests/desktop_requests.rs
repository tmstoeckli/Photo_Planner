//! Brücke zur Oberfläche: Die Anfragen, die die Desktop-App an die Exportbefehle schickt
//! (`tests/contracts/desktop/exchange-requests.json`, geschrieben von `apps/desktop/src/exchange.test.ts`),
//! müssen sich mit den Rust-Typen lesen und verarbeiten lassen. Ein Feldname mit falscher Schreibweise
//! (z. B. `jpegBase64` gegen `jpeg_base64`) fällt hier auf statt erst in der App.

use pp_exchange::{csv, geo, gpx, ics, kml, pdf};
use serde::de::DeserializeOwned;
use serde_json::Value;

fn requests() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/contracts/desktop/exchange-requests.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("Datei lesbar")).expect("JSON")
}

fn take<T: DeserializeOwned>(v: &Value, key: &str) -> T {
    serde_json::from_value(v[key].clone()).unwrap_or_else(|e| panic!("{key}: {e}"))
}

#[test]
fn desktop_requests_are_read_and_processed_by_the_core() {
    let v = requests();

    let report: pdf::Report = take(&v, "report");
    assert!(
        report.blocks.iter().any(|b| matches!(b, pdf::Block::Image { .. })),
        "Bericht mit Bild"
    );
    // Das Platzhalterbild ist kein JPEG: Der Kern muss das sauber melden, nicht abstürzen.
    assert!(pdf::render(&report).is_err());
    let without_image = pdf::Report {
        blocks: report
            .blocks
            .iter()
            .filter(|b| !matches!(b, pdf::Block::Image { .. }))
            .cloned()
            .collect(),
        ..report.clone()
    };
    assert!(pdf::render(&without_image).expect("PDF").starts_with(b"%PDF-1.4"));

    let g: geo::GeoExport = take(&v, "geo");
    assert!(!g.fans.is_empty());
    gpx::write(&g).expect("GPX");
    kml::write(&g).expect("KML");

    let options: csv::CsvOptions = take(&v, "csvOptions");
    let table: csv::Table = take(&v, "planetTable");
    csv::write(&table, &options).expect("CSV");

    let reminders: ics::Calendar = take(&v, "remindersCalendar");
    assert_eq!(
        reminders.events[0].alarms_minutes_before,
        vec![1440],
        "Alarm aus der Erinnerung"
    );
    assert!(ics::write(&reminders).expect("ICS").contains("TRIGGER:-PT1440M"));

    for key in ["planetCalendar", "sessionsCalendar"] {
        let c: ics::Calendar = take(&v, key);
        ics::write(&c).unwrap_or_else(|e| panic!("{key}: {e}"));
    }
}
