//! Prüfung der Schnittstelle für die Android-App: dieselben Referenzfälle wie T-03 (JPL Horizons, DE441),
//! aber durch die JSON-Schnittstelle `sky_now` geschickt. Damit ist belegt, dass die App dieselben Zahlen bekommt
//! wie der Desktop und dass beim Umweg über Text nichts verloren geht.
#![allow(missing_docs, clippy::unwrap_used)]

use pp_astro::topocentric::{DIRECTION_BOUND_ARCSEC_MOON, DIRECTION_BOUND_ARCSEC_SUN, UT1_UNKNOWN_BOUND_ARCSEC};
use pp_core::time::UtcInstant;
use pp_mobile::{sky_now, INTERFACE_VERSION};
use std::path::PathBuf;

fn golden() -> serde_json::Value {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/reference/golden/T-03_sun_moon_horizons.json");
    serde_json::from_str(&std::fs::read_to_string(p).expect("Golden-Datei")).expect("JSON")
}

/// Winkelabstand zweier Richtungen (Azimut/Elevation in Grad) in Bogensekunden (Vincenty).
fn separation_arcsec(lon1: f64, lat1: f64, lon2: f64, lat2: f64) -> f64 {
    let (l1, b1, l2, b2) = (
        lon1.to_radians(),
        lat1.to_radians(),
        lon2.to_radians(),
        lat2.to_radians(),
    );
    let dl = l2 - l1;
    let num = ((b2.cos() * dl.sin()).powi(2) + (b1.cos() * b2.sin() - b1.sin() * b2.cos() * dl.cos()).powi(2)).sqrt();
    let den = b1.sin() * b2.sin() + b1.cos() * b2.cos() * dl.cos();
    num.atan2(den).to_degrees() * 3600.0
}

#[test]
fn the_json_interface_reproduces_the_horizons_reference_cases() {
    let g = golden();
    let mut n = 0;
    let mut worst = 0.0f64;
    for c in g["cases"].as_array().unwrap() {
        let id = c["id"].as_str().unwrap();
        let site = &g["sites"][c["site"].as_str().unwrap()];
        let unix = UtcInstant::parse_iso8601(c["utc"].as_str().unwrap())
            .unwrap()
            .unix_seconds();
        let request = serde_json::json!({
            "unixSeconds": unix,
            "latitudeDeg": site["latitudeDeg"],
            "longitudeDeg": site["longitudeDeg"],
            "heightM": site["ellipsoidalHeightM"],
        });
        let answer: serde_json::Value = serde_json::from_str(&sky_now(&request.to_string()).unwrap()).unwrap();
        assert_eq!(answer["interfaceVersion"], INTERFACE_VERSION);
        let (key, bound) = if c["body"] == "moon" {
            ("moon", DIRECTION_BOUND_ARCSEC_MOON)
        } else {
            ("sun", DIRECTION_BOUND_ARCSEC_SUN)
        };
        let d = &answer[key];
        let sep = separation_arcsec(
            d["azimuthDeg"].as_f64().unwrap(),
            d["elevationDeg"].as_f64().unwrap(),
            c["azimuthDeg"].as_f64().unwrap(),
            c["elevationDeg"].as_f64().unwrap(),
        );
        let limit = bound + UT1_UNKNOWN_BOUND_ARCSEC;
        assert!(sep <= limit, "{id}: Abweichung {sep:.2}″ > {limit}″");
        worst = worst.max(sep);
        n += 1;
    }
    assert!(n >= 10, "zu wenige Referenzfälle: {n}");
    println!("Schnittstelle gegen Horizons: {n} Fälle, grösste Abweichung {worst:.2}″");
}

#[test]
fn the_answer_has_both_bodies_and_the_core_warnings() {
    let answer: serde_json::Value = serde_json::from_str(
        &sky_now(r#"{"unixSeconds":1782036000,"latitudeDeg":46.95,"longitudeDeg":7.45}"#).unwrap(),
    )
    .unwrap();
    for body in ["sun", "moon"] {
        for field in ["azimuthDeg", "elevationDeg", "angularDiameterDeg"] {
            assert!(answer[body][field].is_f64(), "{body}.{field} fehlt");
        }
    }
    assert!(
        !answer["warnings"].as_array().unwrap().is_empty(),
        "Hinweise des Kerns fehlen"
    );
}

#[test]
fn invalid_requests_are_refused_with_a_code() {
    let cases = [
        ("kein JSON", "nicht json"),
        ("fehlendes Feld", r#"{"unixSeconds":0,"latitudeDeg":46.9}"#),
        (
            "fremdes Feld",
            r#"{"unixSeconds":0,"latitudeDeg":46.9,"longitudeDeg":7.4,"extra":1}"#,
        ),
        (
            "Breite ausser Bereich",
            r#"{"unixSeconds":0,"latitudeDeg":95.0,"longitudeDeg":7.4}"#,
        ),
        (
            "Länge ausser Bereich",
            r#"{"unixSeconds":0,"latitudeDeg":46.9,"longitudeDeg":190.0}"#,
        ),
    ];
    for (name, json) in cases {
        let e = sky_now(json).unwrap_err();
        assert_eq!(e.code, "E_MOBILE_REQUEST", "{name}: {e}");
    }
}

#[test]
fn planets_and_the_milky_way_come_with_the_sky() {
    // 2026-07-15 22:00 UTC in Bern: Sommernacht, das galaktische Zentrum steht tief im Süden.
    let answer: serde_json::Value = serde_json::from_str(
        &sky_now(r#"{"unixSeconds":1784152800,"latitudeDeg":46.95,"longitudeDeg":7.45}"#).unwrap(),
    )
    .unwrap();
    let planets = answer["planets"].as_array().unwrap();
    assert_eq!(planets.len(), 7);
    assert_eq!(planets[3]["name"], "Jupiter");
    let way = &answer["milkyWay"];
    for key in ["centre", "upper", "lower"] {
        assert_eq!(way[key].as_array().unwrap().len(), 73, "{key}");
    }
    let centre = way["galacticCentre"].as_array().unwrap();
    let (az, el) = (centre[0].as_f64().unwrap(), centre[1].as_f64().unwrap());
    assert!(
        (150.0..230.0).contains(&az) && (0.0..16.0).contains(&el),
        "Sgr A*: {az} {el}"
    );
    // Der erste Punkt der Mittellinie (l = 0°, b = 0°) liegt beim Zentrum.
    let first = way["centre"][0].as_array().unwrap();
    assert!((first[0].as_f64().unwrap() - az).abs() < 1.0 && (first[1].as_f64().unwrap() - el).abs() < 1.0);
}
