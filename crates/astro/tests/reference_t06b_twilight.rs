//! Referenzfall T-06b (AST-002): Dämmerungsschwellen, goldene/blaue Stunde, freie Sonnenhöhen und
//! Sonnenhöchststand gegen JPL Horizons (DE441).
//!
//! Referenz: Höhe des Sonnenmittelpunkts ohne Refraktion im 1-Minuten-Raster
//! (`tests/reference/tools/fetch_horizons_t06b.py`), Schwellen −18°, −12°, −6°, −4°, −50′, +6°, +10°.
//!
//! Toleranzen: Positionsfehler Sonne ≤ 0,5″ plus unbekanntes UT1−UTC (≤ 0,9 s) geteilt durch die
//! Höhenänderung pro Sekunde. Die ist bei −18° in Tromsø und Helsinki klein (bis ≈ 1″/s) → 10 s.
//! Höchststand: Höhe 0,001°, Zeit der Kulmination gegen das (flache) Höhenmaximum 60 s.
#![allow(missing_docs)]

use pp_astro::twilight::SUNRISE_CENTER_ELEVATION_DEG;
use pp_astro::{elevation_crossings, sun_bands, transits, Body, RefractionMode, SofaEphemeris, SunBand};
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::time::UtcInstant;
use std::path::PathBuf;

fn golden() -> serde_json::Value {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/reference/golden/T-06b_twilight_horizons.json");
    serde_json::from_str(&std::fs::read_to_string(p).expect("Golden-Datei")).expect("JSON")
}

fn site(g: &serde_json::Value, name: &str) -> GeodeticPosition {
    let s = &g["sites"][name];
    GeodeticPosition::from_degrees(
        s["latitudeDeg"].as_f64().expect("lat"),
        s["longitudeDeg"].as_f64().expect("lon"),
        Height::new(
            s["ellipsoidalHeightM"].as_f64().expect("h"),
            VerticalReference::EllipsoidWgs84,
        )
        .expect("h"),
    )
    .expect("Ort")
}

fn jd_to_unix(jd: f64) -> f64 {
    (jd - 2_440_587.5) * 86_400.0
}

fn window(day: &serde_json::Value) -> (UtcInstant, UtcInstant) {
    let d = day["dayUtc"].as_str().expect("day");
    let from = UtcInstant::parse_iso8601(&format!("{d}T00:00:00Z")).expect("utc");
    (from, from.plus_seconds(86_400.0).expect("Ende"))
}

/// Referenzdurchgänge `(Höhe, Unix-Sekunden, steigend)` eines Tages.
fn reference(day: &serde_json::Value) -> Vec<(f64, f64, bool)> {
    day["events"]
        .as_array()
        .expect("events")
        .iter()
        .map(|e| {
            (
                e["levelDeg"].as_f64().expect("level"),
                jd_to_unix(e["jdUtc"].as_f64().expect("jd")),
                e["rising"].as_bool().expect("rising"),
            )
        })
        .collect()
}

#[test]
fn t06b_elevation_crossings_against_horizons() {
    let g = golden();
    let levels: Vec<f64> = g["levelsDeg"]
        .as_array()
        .expect("levels")
        .iter()
        .map(|v| v.as_f64().expect("level"))
        .collect();
    let (mut n, mut max_dt) = (0, 0.0_f64);
    for day in g["days"].as_array().expect("days") {
        let id = day["id"].as_str().expect("id");
        let obs = site(&g, day["site"].as_str().expect("site"));
        let (from, to) = window(day);
        let ours =
            elevation_crossings(&SofaEphemeris, &obs, from, to, &levels, RefractionMode::None).expect("Durchgänge");
        let refs = reference(day);
        assert_eq!(ours.len(), refs.len(), "{id}: Anzahl Durchgänge");
        for level in &levels {
            let o: Vec<_> = ours.iter().filter(|c| c.level_deg == *level).collect();
            let r: Vec<_> = refs.iter().filter(|c| c.0 == *level).collect();
            assert_eq!(o.len(), r.len(), "{id} {level}°");
            for (a, b) in o.iter().zip(&r) {
                let dt = (a.utc.unix_seconds() - b.1).abs();
                assert_eq!(a.rising, b.2, "{id} {level}°");
                assert!(dt < 10.0, "{id} {level}°: Δt = {dt:.2} s");
                max_dt = max_dt.max(dt);
                n += 1;
            }
        }
    }
    println!("T-06b Schwellen: n = {n}, max Δt = {max_dt:.2} s");
    assert!(n > 200);
}

#[test]
fn t06b_band_limits_match_reference_crossings() {
    let g = golden();
    let mut n = 0;
    for day in g["days"].as_array().expect("days") {
        let id = day["id"].as_str().expect("id");
        let obs = site(&g, day["site"].as_str().expect("site"));
        let (from, to) = window(day);
        let refs = reference(day);
        let bands = sun_bands(&SofaEphemeris, &obs, from, to).expect("Bänder");
        // Jede Bandgrenze im Fenster entspricht einem Referenzdurchgang durch eine der Grenzhöhen.
        for b in &bands {
            for (t, clipped) in [(b.start, b.starts_before_window), (b.end, b.ends_after_window)] {
                if clipped {
                    continue;
                }
                let t = t.unix_seconds();
                let hit = refs
                    .iter()
                    .filter(|r| r.0 == b.lower_deg || r.0 == b.upper_deg)
                    .any(|r| (r.1 - t).abs() < 10.0);
                assert!(hit, "{id} {:?}: Grenze {t} ohne Referenzdurchgang", b.band);
                n += 1;
            }
        }
        // Kein Hauptband fehlt: Die Hauptbänder decken das Fenster lückenlos.
        let main: Vec<_> = bands
            .iter()
            .filter(|b| !matches!(b.band, SunBand::BlueHour | SunBand::GoldenHour))
            .collect();
        assert!(main.first().expect("Band").starts_before_window, "{id}");
        assert!(main.last().expect("Band").ends_after_window, "{id}");
        for w in main.windows(2) {
            assert_eq!(w[0].end, w[1].start, "{id}");
        }
        // Tag nur, wenn die Sonne die Auf-/Untergangshöhe erreicht (Polarnacht Tromsø 21.12.).
        let max = day["maxElevationDeg"].as_f64().expect("max");
        let min = day["minElevationDeg"].as_f64().expect("min");
        assert_eq!(
            bands.iter().any(|b| b.band == SunBand::Day),
            max >= SUNRISE_CENTER_ELEVATION_DEG,
            "{id}"
        );
        assert_eq!(bands.iter().any(|b| b.band == SunBand::Night), min < -18.0, "{id}");
    }
    println!("T-06b Bandgrenzen: n = {n}");
    assert!(n > 150);
}

#[test]
fn t06b_solar_maximum_against_horizons() {
    let g = golden();
    let (mut n, mut max_dt, mut max_dh) = (0, 0.0_f64, 0.0_f64);
    for day in g["days"].as_array().expect("days") {
        let id = day["id"].as_str().expect("id");
        let obs = site(&g, day["site"].as_str().expect("site"));
        let (from, to) = window(day);
        let ours = transits(&SofaEphemeris, Body::Sun, &obs, from, to).expect("Kulmination");
        let refs = day["maxima"].as_array().expect("maxima");
        assert_eq!(ours.len(), refs.len(), "{id}");
        for (a, r) in ours.iter().zip(refs) {
            let dt = (a.utc.unix_seconds() - jd_to_unix(r["jdUtc"].as_f64().expect("jd"))).abs();
            let dh = (a.elevation_airless_deg - r["elevationDeg"].as_f64().expect("el")).abs();
            assert!(dt < 60.0, "{id}: Δt = {dt:.1} s");
            assert!(dh < 0.001, "{id}: Δh = {dh:.6}°");
            max_dt = max_dt.max(dt);
            max_dh = max_dh.max(dh);
            n += 1;
        }
    }
    println!(
        "T-06b Höchststand: n = {n}, max Δt = {max_dt:.1} s, max Δh = {:.2}″",
        max_dh * 3600.0
    );
    assert_eq!(n, 20);
}
