//! Referenzfall T-06 (AST-001): Ereignisse von Sonne und Mond gegen JPL Horizons (DE441).
//!
//! Die Referenzzeiten sind aus Horizons-Zeitreihen abgeleitet (`tests/reference/tools/fetch_horizons_t06.py`):
//! Auf-/Untergang von Oberrand und Mitte am geometrischen Horizont 0° ohne Refraktion, obere
//! Kulmination (Azimut 180°), Beleuchtung, Mondphasen und Perigäum/Apogäum 2027.
//!
//! Toleranzen (aus den Positionsschranken von T-03 abgeleitet):
//! * Auf-/Untergang: Positionsfehler ≤ 5″ (Mond) bzw. 0,5″ (Sonne) plus unbekanntes UT1−UTC (≤ 0,9 s
//!   Erddrehung) geteilt durch die Höhenänderung pro Sekunde (≥ 4″/s an den Testorten) → 5 s.
//! * Kulmination: Azimutänderung am Meridian ist rasch → 5 s; Höhe 0,01°.
//! * Mondphasen: Längenfehler ≤ 5″ bei ≈ 0,5″/s relativer Bewegung → 60 s.
//! * Perigäum/Apogäum: flaches Extremum → Zeit 30 min, Entfernung 10 km (gemessen, s. Ausgabe).
#![allow(missing_docs)]

use pp_astro::{
    horizon_crossings, lunar_distance_extremes, lunar_phases, moon_illumination, transits, Body, DistanceExtremeKind,
    Limb, LunarPhase, RefractionMode, SofaEphemeris,
};
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::time::UtcInstant;
use std::path::PathBuf;

fn golden() -> serde_json::Value {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/reference/golden/T-06_events_horizons.json");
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

fn utc(s: &str) -> UtcInstant {
    UtcInstant::parse_iso8601(s).expect("utc")
}

/// Unix-Sekunden aus dem Julianischen Datum (UTC) der Referenz.
fn jd_to_unix(jd: f64) -> f64 {
    (jd - 2_440_587.5) * 86_400.0
}

fn body(name: &str) -> Body {
    match name {
        "sun" => Body::Sun,
        _ => Body::Moon,
    }
}

#[test]
fn t06_rise_set_and_transit_against_horizons() {
    let g = golden();
    let (mut n, mut max_dt, mut max_tr, mut max_el) = (0, 0.0_f64, 0.0_f64, 0.0_f64);
    for day in g["days"].as_array().expect("days") {
        let b = body(day["body"].as_str().expect("body"));
        let obs = site(&g, day["site"].as_str().expect("site"));
        let d = day["dayUtc"].as_str().expect("day");
        let from = utc(&format!("{d}T00:00:00Z"));
        let to = from.plus_seconds(86_400.0).expect("Ende");
        let id = day["id"].as_str().expect("id");
        let refs = day["events"].as_array().expect("events");

        for (limb, key) in [(Limb::Upper, "upperLimb"), (Limb::Center, "center")] {
            let mut flat = |_az: f64, _h: f64| Ok(0.0);
            let ours = horizon_crossings(
                &SofaEphemeris,
                b,
                &obs,
                from,
                to,
                limb,
                RefractionMode::None,
                600.0,
                &mut flat,
            )
            .expect("Rechnung");
            let expected: Vec<_> = refs
                .iter()
                .filter(|e| e["limb"] == key && e["event"] != "transit")
                .collect();
            assert_eq!(ours.len(), expected.len(), "{id} {key}: Anzahl Ereignisse");
            for (o, e) in ours.iter().zip(&expected) {
                assert_eq!(o.rising, e["event"] == "rise", "{id} {key}: Richtung");
                let dt = o.utc.unix_seconds() - jd_to_unix(e["jdUtc"].as_f64().expect("jd"));
                assert!(dt.abs() < 5.0, "{id} {key} {}: Δt = {dt:.2} s", e["utc"]);
                max_dt = max_dt.max(dt.abs());
                n += 1;
            }
        }

        let ours = transits(&SofaEphemeris, b, &obs, from, to).expect("Kulmination");
        let expected: Vec<_> = refs.iter().filter(|e| e["event"] == "transit").collect();
        assert_eq!(ours.len(), expected.len(), "{id}: Anzahl Kulminationen");
        for (o, e) in ours.iter().zip(&expected) {
            let dt = o.utc.unix_seconds() - jd_to_unix(e["jdUtc"].as_f64().expect("jd"));
            let del = o.elevation_airless_deg - e["elevationDeg"].as_f64().expect("el");
            assert!(dt.abs() < 5.0, "{id} Kulmination: Δt = {dt:.2} s");
            assert!(del.abs() < 0.01, "{id} Kulmination: Δh = {del:.4}°");
            max_tr = max_tr.max(dt.abs());
            max_el = max_el.max(del.abs());
            n += 1;
        }
    }
    println!("T-06 Auf-/Untergang/Kulmination: {n} Ereignisse, max |Δt| {max_dt:.2} s (Horizont), {max_tr:.2} s (Kulmination), max |Δh| {:.1}″", max_el * 3600.0);
    assert!(n >= 150);
}

#[test]
fn t06_polar_day_and_night_have_no_sunrise() {
    let g = golden();
    let tromso = site(&g, "tromso");
    for d in ["2027-06-21", "2027-12-21"] {
        let from = utc(&format!("{d}T00:00:00Z"));
        let mut flat = |_az: f64, _h: f64| Ok(0.0);
        let r = horizon_crossings(
            &SofaEphemeris,
            Body::Sun,
            &tromso,
            from,
            from.plus_seconds(86_400.0).expect("Ende"),
            Limb::Upper,
            RefractionMode::None,
            600.0,
            &mut flat,
        )
        .expect("ok");
        assert!(r.is_empty(), "Tromsø {d}: kein Auf-/Untergang erwartet");
    }
}

#[test]
fn t06_illumination_against_horizons() {
    let g = golden();
    let bern = site(&g, "bern");
    let (mut max_f, mut max_i) = (0.0_f64, 0.0_f64);
    for c in g["illumination"].as_array().expect("illumination") {
        let r = moon_illumination(&SofaEphemeris, &bern, utc(c["utc"].as_str().expect("utc"))).expect("ok");
        let df = r.illuminated_fraction - c["illuminatedFraction"].as_f64().expect("f");
        let di = r.phase_angle_deg - c["phaseAngleDeg"].as_f64().expect("i");
        assert!(df.abs() < 1e-4, "{}: Δk = {df:.6}", c["utc"]);
        assert!(di.abs() < 0.01, "{}: Δi = {di:.4}°", c["utc"]);
        max_f = max_f.max(df.abs());
        max_i = max_i.max(di.abs());
    }
    println!("T-06 Beleuchtung: max |Δk| {max_f:.2e}, max |Δi| {max_i:.4}°");
}

#[test]
fn t06_lunar_phases_2027_against_horizons() {
    let g = golden();
    let refs = g["lunarPhases"].as_array().expect("phases");
    let ours = lunar_phases(&SofaEphemeris, utc("2027-01-01T00:00:00Z"), utc("2028-01-02T00:00:00Z")).expect("ok");
    assert_eq!(ours.len(), refs.len(), "Anzahl Phasen");
    let mut max_dt = 0.0_f64;
    for (o, e) in ours.iter().zip(refs) {
        let name = match o.phase {
            LunarPhase::NewMoon => "newMoon",
            LunarPhase::FirstQuarter => "firstQuarter",
            LunarPhase::FullMoon => "fullMoon",
            LunarPhase::LastQuarter => "lastQuarter",
        };
        assert_eq!(name, e["event"].as_str().expect("event"), "{}", e["utc"]);
        let dt = o.utc.unix_seconds() - jd_to_unix(e["jdUtc"].as_f64().expect("jd"));
        assert!(dt.abs() < 60.0, "{name} {}: Δt = {dt:.1} s", e["utc"]);
        max_dt = max_dt.max(dt.abs());
    }
    println!("T-06 Mondphasen 2027: {} Phasen, max |Δt| {max_dt:.1} s", ours.len());
}

#[test]
fn t06_perigee_apogee_2027_against_horizons() {
    let g = golden();
    let refs = g["lunarDistanceExtremes"].as_array().expect("extremes");
    let ours =
        lunar_distance_extremes(&SofaEphemeris, utc("2027-01-01T00:00:00Z"), utc("2028-01-02T00:00:00Z")).expect("ok");
    assert_eq!(ours.len(), refs.len(), "Anzahl Extrema");
    let (mut max_dt, mut max_dd) = (0.0_f64, 0.0_f64);
    for (o, e) in ours.iter().zip(refs) {
        let kind = match o.kind {
            DistanceExtremeKind::Perigee => "perigee",
            DistanceExtremeKind::Apogee => "apogee",
        };
        assert_eq!(kind, e["event"].as_str().expect("event"));
        let dt = o.utc.unix_seconds() - jd_to_unix(e["jdUtc"].as_f64().expect("jd"));
        let dd = o.distance_km - e["distanceKm"].as_f64().expect("km");
        assert!(dt.abs() < 1800.0, "{kind} {}: Δt = {:.1} min", e["utc"], dt / 60.0);
        assert!(dd.abs() < 10.0, "{kind} {}: Δr = {dd:.2} km", e["utc"]);
        max_dt = max_dt.max(dt.abs());
        max_dd = max_dd.max(dd.abs());
    }
    println!(
        "T-06 Perigäum/Apogäum 2027: {} Extrema, max |Δt| {:.1} min, max |Δr| {max_dd:.2} km",
        ours.len(),
        max_dt / 60.0
    );
}
