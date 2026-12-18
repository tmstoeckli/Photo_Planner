//! Abnahme AST-003 (P4 Etappe 1): automatische Ereignisfindung gegen unabhängige Referenzen.
//!
//! * P4-02: Ereigniszeiten aus JPL Horizons DE441, unabhängig in Python gerechnet
//!   (`tests/reference/tools/make_planet_events_p4.py`). Jede Zeit muss innerhalb der vom Kern ausgewiesenen
//!   Unsicherheit liegen (plus Suchauflösung) – so wird auch die Angabe der Unsicherheit geprüft.
//! * P4-04: geozentrische Kontaktzeiten der Merkur- und Venustransite aus dem NASA-Katalog (auf die Minute).
#![allow(missing_docs)]

use pp_astro::planet_events::{
    geocentric_transit_contacts, planet_events, separation_events, PlanetEvent, PlanetEventKind, PlanetEventOptions,
};
use pp_astro::{Body, SofaEphemeris};
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::time::UtcInstant;
use std::path::PathBuf;

fn golden(name: &str) -> serde_json::Value {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/reference/golden")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(p).expect("Golden-Datei")).expect("JSON")
}

fn t(iso: &str) -> UtcInstant {
    UtcInstant::parse_iso8601(iso).expect("Zeit")
}

fn bern() -> GeodeticPosition {
    GeodeticPosition::from_degrees(
        46.948,
        7.4474,
        Height::new(600.0, VerticalReference::EllipsoidWgs84).expect("h"),
    )
    .expect("Bern")
}

fn find<'a>(events: &'a [PlanetEvent], kind: PlanetEventKind, bodies: &[Body]) -> &'a PlanetEvent {
    events
        .iter()
        .find(|e| e.kind == kind && e.bodies == bodies)
        .unwrap_or_else(|| panic!("{kind:?} {bodies:?} nicht gefunden"))
}

/// Das Ereignis dieser Art, das der Referenzzeit am nächsten liegt (höchstens 3 Tage daneben).
fn find_near<'a>(
    events: &'a [PlanetEvent],
    kind: PlanetEventKind,
    bodies: &[Body],
    reference: &str,
) -> &'a PlanetEvent {
    let r = t(reference).unix_seconds();
    let e = events
        .iter()
        .filter(|e| e.kind == kind && e.bodies == bodies)
        .min_by(|a, b| {
            (a.utc.unix_seconds() - r)
                .abs()
                .total_cmp(&(b.utc.unix_seconds() - r).abs())
        })
        .unwrap_or_else(|| panic!("{kind:?} {bodies:?} nicht gefunden"));
    assert!(
        (e.utc.unix_seconds() - r).abs() < 3.0 * 86_400.0,
        "{kind:?} {bodies:?} fehlt bei {reference}"
    );
    e
}

fn check_time(label: &str, got: UtcInstant, reference: &str, tolerance_s: f64) {
    let d = got.unix_seconds() - t(reference).unix_seconds();
    println!("{label:42} Δt = {d:8.1} s (zulässig ± {tolerance_s:.1} s)");
    assert!(d.abs() <= tolerance_s, "{label}: {d:.1} s > {tolerance_s:.1} s");
}

#[test]
fn p4_02_events_2027_against_horizons() {
    let g = golden("P4-02_planet_events_horizons.json");
    let r = &g["events"];
    let ev = planet_events(
        &SofaEphemeris,
        &bern(),
        t("2027-01-01T00:00:00Z"),
        t("2028-01-01T00:00:00Z"),
        PlanetEventOptions::default(),
        &|| false,
    )
    .expect("Suche");
    // Nullstellen der Längendifferenz: Toleranz = ausgewiesene Unsicherheit + 2 s (Auflösung beider Rechnungen).
    for (key, kind, bodies) in [
        ("oppositionMars", PlanetEventKind::Opposition, vec![Body::Mars]),
        ("oppositionJupiter", PlanetEventKind::Opposition, vec![Body::Jupiter]),
        ("oppositionSaturn", PlanetEventKind::Opposition, vec![Body::Saturn]),
        (
            "inferiorConjunctionMercury",
            PlanetEventKind::InferiorConjunction,
            vec![Body::Mercury],
        ),
        (
            "superiorConjunctionVenus",
            PlanetEventKind::SuperiorConjunction,
            vec![Body::Venus],
        ),
        (
            "conjunctionVenusJupiter",
            PlanetEventKind::PlanetConjunction,
            vec![Body::Venus, Body::Jupiter],
        ),
        (
            "conjunctionVenusSaturn",
            PlanetEventKind::PlanetConjunction,
            vec![Body::Venus, Body::Saturn],
        ),
        (
            "conjunctionMoonMars",
            PlanetEventKind::MoonConjunction,
            vec![Body::Moon, Body::Mars],
        ),
    ] {
        let e = find_near(&ev, kind, &bodies, r[key]["utc"].as_str().expect("utc"));
        let unc = e.time_uncertainty_s.expect("Unsicherheit");
        check_time(key, e.utc, r[key]["utc"].as_str().expect("utc"), unc + 2.0);
        // Breitenunterschied bei der Konjunktion
        if kind != PlanetEventKind::Opposition {
            let d = (e.value_deg - r[key]["latitudeDifferenceDeg"].as_f64().expect("Breite")).abs() * 3600.0;
            assert!(d <= e.angle_uncertainty_arcsec, "{key}: Breite {d:.1}″");
        }
    }
    // Grösste Elongation: Wert innerhalb der Richtungsschranke, Zeit (flaches Maximum) innerhalb ± 3 h.
    let e = find(&ev, PlanetEventKind::GreatestElongationWest, &[Body::Venus]);
    let rv = &r["greatestElongationVenus"];
    assert!((e.value_deg - rv["elongationDeg"].as_f64().expect("e")).abs() * 3600.0 <= e.angle_uncertainty_arcsec);
    check_time(
        "greatestElongationVenus",
        e.utc,
        rv["utc"].as_str().expect("utc"),
        3.0 * 3600.0,
    );
    // Engster Abstand am Standort: Abstand innerhalb der Schranke; Zeit (flaches Minimum) ± 30 min bzw. ± 3 min.
    for (key, bodies, tol) in [
        ("closestVenusJupiterBern", vec![Body::Venus, Body::Jupiter], 1800.0),
        ("closestMoonMarsBern", vec![Body::Moon, Body::Mars], 180.0),
    ] {
        let kind = if bodies[0] == Body::Moon {
            PlanetEventKind::MoonConjunction
        } else {
            PlanetEventKind::PlanetConjunction
        };
        let e = find_near(&ev, kind, &bodies, r[key]["utc"].as_str().expect("utc"));
        let c = e.closest.expect("engster Abstand");
        let d = (c.separation_deg - r[key]["separationDeg"].as_f64().expect("s")).abs() * 3600.0;
        let bound = e.angle_uncertainty_arcsec;
        println!("{key:42} Δs = {d:8.1}″ (zulässig ± {bound}″)");
        assert!(d <= bound, "{key}: Abstand {d:.1}″");
        check_time(key, c.utc, r[key]["utc"].as_str().expect("utc"), tol);
    }
    // Bedeckung Merkur durch den Mond am 28.12.2027 (Bern, fast streifend): Kontakte I und IV.
    let occ = find(&ev, PlanetEventKind::Occultation, &[Body::Moon, Body::Mercury]);
    let ro = &r["occultationMoonMercuryBern"];
    for c in &occ.contacts {
        if let (Some(refc), Some(unc)) = (ro[c.label.as_str()].as_str(), c.time_uncertainty_s) {
            check_time(&format!("occultationMoonMercury {}", c.label), c.utc, refc, unc + 1.0);
        }
    }
    let d = (occ.value_deg - ro["minSeparationDeg"].as_f64().expect("s")).abs() * 3600.0;
    assert!(d <= occ.angle_uncertainty_arcsec, "Bedeckung: Abstand {d:.1}″");
}

#[test]
fn p4_02_mercury_transit_2019_at_bern_against_horizons() {
    let g = golden("P4-02_planet_events_horizons.json");
    let r = &g["events"]["transitMercury2019Bern"];
    let opts = PlanetEventOptions {
        sun: false,
        planets: false,
        moon: false,
        transits: true,
    };
    let ev = planet_events(
        &SofaEphemeris,
        &bern(),
        t("2019-11-01T00:00:00Z"),
        t("2019-12-01T00:00:00Z"),
        opts,
        &|| false,
    )
    .expect("Suche");
    assert_eq!(ev.len(), 1, "genau ein Transit");
    let e = &ev[0];
    assert_eq!(e.kind, PlanetEventKind::Transit);
    let labels: Vec<_> = e.contacts.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(labels, ["I", "II", "Max", "III", "IV"]);
    for c in &e.contacts {
        let unc = c.time_uncertainty_s.expect("Unsicherheit");
        check_time(
            &format!("transit 2019 Bern {}", c.label),
            c.utc,
            r[c.label.as_str()].as_str().expect("utc"),
            unc + 1.0,
        );
    }
    // In Bern geht die Sonne vor dem Ende unter (IV unter dem Horizont).
    assert!(e.contacts[0].elevation_deg > 20.0 && e.contacts[4].elevation_deg < 0.0);
}

#[test]
fn p4_02_free_separation_moon_venus_against_horizons() {
    let g = golden("P4-02_planet_events_horizons.json");
    let r = &g["events"]["separationMoonVenus5Bern"];
    let ev = separation_events(
        &SofaEphemeris,
        &bern(),
        Body::Moon,
        Body::Venus,
        5.0,
        t("2027-03-01T00:00:00Z"),
        t("2027-03-10T00:00:00Z"),
        &|| false,
    )
    .expect("Suche");
    assert_eq!(ev.len(), 1);
    let i = ev[0].interval.expect("Abschnitt");
    let unc = i.time_uncertainty_s.expect("Unsicherheit");
    check_time(
        "Mond–Venus 5° unterschritten",
        i.start,
        r["crossings"][0].as_str().expect("utc"),
        unc[0] + 1.0,
    );
    assert!(!i.start_open && !i.end_open);
    assert!(ev[0].value_deg < 5.0 && i.end.unix_seconds() > ev[0].utc.unix_seconds());
}

#[test]
fn p4_02_geocentric_transit_contacts_against_horizons() {
    let g = golden("P4-02_planet_events_horizons.json");
    for (key, planet, near) in [
        ("transitVenus2012Geo", Body::Venus, "2012-06-06T01:00:00Z"),
        ("transitMercury2019Geo", Body::Mercury, "2019-11-11T15:00:00Z"),
    ] {
        let r = &g["events"][key];
        let c = geocentric_transit_contacts(&SofaEphemeris, planet, t(near)).expect("Kontakte");
        assert_eq!(c.len(), 5);
        for (label, utc, unc) in c {
            check_time(
                &format!("{key} {label}"),
                utc,
                r[label.as_str()].as_str().expect("utc"),
                unc.expect("u") + 1.0,
            );
        }
    }
}

#[test]
fn p4_04_transit_catalog_nasa() {
    let g = golden("P4-04_transits_nasa.json");
    for tr in g["transits"].as_array().expect("Liste") {
        let planet = Body::parse(tr["planet"].as_str().expect("p")).expect("Planet");
        let date = tr["date"].as_str().expect("Datum");
        let c = geocentric_transit_contacts(&SofaEphemeris, planet, t(&format!("{date}T12:00:00Z"))).expect("Kontakte");
        assert_eq!(c.len(), 5, "{date}: Kontakte");
        for (label, utc, unc) in c {
            let v = tr[label.as_str()].as_str().expect("Zeit");
            let iso = if v.len() > 5 {
                format!("{}T{}:30Z", &v[..10], &v[11..])
            } else {
                format!("{date}T{v}:30Z")
            };
            // Katalog auf die Minute (Mitte der Minute ± 30 s); dazu Ephemeridenunterschied und 60 s für ältere
            // Sonnenradien und Ephemeriden des Katalogs.
            check_time(&format!("NASA {date} {label}"), utc, &iso, unc.expect("u") + 90.0);
        }
    }
}

#[test]
fn search_finds_known_events_over_ten_years() {
    // Vollständigkeit über 10 Jahre (2020–2029): bekannte Ereignisse aus Jahrbüchern als Stichprobe; dazu die
    // Zählung der Mond–Planet-Konjunktionen (eine je synodischem Umlauf relativ zum Planeten).
    let opts = PlanetEventOptions {
        sun: true,
        planets: true,
        moon: false,
        transits: true,
    };
    let ev = planet_events(
        &SofaEphemeris,
        &bern(),
        t("2020-01-01T00:00:00Z"),
        t("2030-01-01T00:00:00Z"),
        opts,
        &|| false,
    )
    .expect("Suche");
    let count = |k: PlanetEventKind, b: Body| ev.iter().filter(|e| e.kind == k && e.bodies[0] == b).count();
    // Mars-Oppositionen 2020-10-13, 2022-12-08, 2025-01-16, 2027-02-19, 2029-03-25
    assert_eq!(count(PlanetEventKind::Opposition, Body::Mars), 5);
    // Jupiter: 10 Oppositionen in 10 Jahren (synodisch 399 d) – 2020-07-14 … 2029-…
    assert!((9..=10).contains(&count(PlanetEventKind::Opposition, Body::Jupiter)));
    // Venus: untere Konjunktionen 2020-06-03, 2022-01-09, 2023-08-13, 2025-03-23, 2026-10-24, 2028-06-01
    assert_eq!(count(PlanetEventKind::InferiorConjunction, Body::Venus), 6);
    // Merkur: ein Transit im Zeitraum? Nein (2019 und 2032) – keiner.
    assert_eq!(count(PlanetEventKind::Transit, Body::Sun), 0);
    // Grosse Konjunktion Jupiter–Saturn 2020-12-21
    let js = find(&ev, PlanetEventKind::PlanetConjunction, &[Body::Jupiter, Body::Saturn]);
    assert_eq!(&js.utc.to_iso8601()[..10], "2020-12-21");
    let c = js.closest.expect("engster Abstand");
    assert!(
        (c.separation_deg * 60.0 - 6.1).abs() < 0.1,
        "6,1′: {}",
        c.separation_deg * 60.0
    );
}
