//! Abnahme AST-007 (P4 Etappe 5): Satelliten, Kometen, Meteorströme und Mondkonstellationen gegen unabhängige
//! Referenzen.
//!
//! * P4-07 (`tests/reference/golden/P4-07_sky_horizons.json`, `tests/reference/tools/fetch_horizons_p4_sky.py`):
//!   JPL Horizons für ISS (Richtung und Entfernung in Bern), Kometen (astrometrische Örter) und Mond (Richtung,
//!   Durchmesser, Entfernung).
//! * Bahnelemente: CelesTrak `stations` und MPC `CometEls.txt`, Stand 2026-12-18 (im selben Ordner).
#![allow(missing_docs)]

use pp_astro::comets::{comet_position, parse_mpc_comets};
use pp_astro::moon_specials::{moon_specials, moon_star_separation, MoonSpecialKind, MoonSpecialOptions};
use pp_astro::satellites::{parse_tle_text, satellite_passes, satellite_point, transit_separation_at, PassOptions};
use pp_astro::{apparent_topocentric, Body, EarthOrientation, SofaEphemeris};
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::time::{TimeZoneId, UtcInstant};
use std::path::PathBuf;

fn dir(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/reference/golden")
        .join(name)
}

fn golden() -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(dir("P4-07_sky_horizons.json")).expect("Golden")).expect("JSON")
}

fn t(iso: &str) -> UtcInstant {
    UtcInstant::parse_iso8601(iso).expect("Zeit")
}

fn site(lat: f64, lon: f64, h: f64) -> GeodeticPosition {
    GeodeticPosition::from_degrees(lat, lon, Height::new(h, VerticalReference::EllipsoidWgs84).expect("h"))
        .expect("Ort")
}

fn bern() -> GeodeticPosition {
    site(46.948, 7.4474, 600.0)
}

/// Winkelabstand [°] zweier Richtungen in Azimut/Höhe [°].
fn sep(a1: f64, e1: f64, a2: f64, e2: f64) -> f64 {
    let (a1, e1, a2, e2) = (a1.to_radians(), e1.to_radians(), a2.to_radians(), e2.to_radians());
    let c = e1.sin() * e2.sin() + e1.cos() * e2.cos() * (a1 - a2).cos();
    c.clamp(-1.0, 1.0).acos().to_degrees()
}

fn f(v: &serde_json::Value, k: &str) -> f64 {
    v[k].as_f64().expect(k)
}

#[test]
fn p4_07_iss_against_horizons() {
    let (sats, errors) = parse_tle_text(&std::fs::read_to_string(dir("P4-07_sky/stations.tle")).expect("TLE"));
    assert!(errors.is_empty(), "{errors:?}");
    let iss = sats.iter().find(|s| s.norad_id == 25544).expect("ISS");
    for c in golden()["iss"].as_array().expect("iss") {
        let utc = t(c["utc"].as_str().expect("utc"));
        let p = satellite_point(&SofaEphemeris, iss, &bern(), utc, None).expect("ISS");
        let d = sep(
            p.azimuth_deg,
            p.elevation_airless_deg,
            f(c, "azimuthDeg"),
            f(c, "elevationDeg"),
        );
        let dr = p.range_km - f(c, "rangeKm");
        let age = iss.age_days(utc);
        println!("{utc:?} Alter {age:.2} d: Richtung {:.3}°, Entfernung {dr:+.2} km", d);
        // Gemessen 2026-12-18: 0,002° (Alter 0 d) bis 0,034° (9 d), Entfernung ≤ 0,05 km. Die ISS-Ephemeride von
        // Horizons (Quelle «iss») beruht selbst auf veröffentlichten Bahndaten; der Vergleich prüft die Rechenkette
        // und das Altern, nicht die wahre Bahn. Schranke 0,02° + 0,005°/d.
        assert!(d < 0.02 + 0.005 * age.abs(), "{utc:?}: {d}°");
        assert!(dr.abs() < 0.5, "{utc:?}: {dr} km");
    }
}

#[test]
fn p4_07_comets_against_horizons() {
    let (comets, errors) = parse_mpc_comets(&std::fs::read_to_string(dir("P4-07_sky/CometEls.txt")).expect("MPC"));
    assert!(errors.is_empty(), "{errors:?}");
    for c in golden()["comets"].as_array().expect("comets") {
        let name = c["designation"].as_str().expect("name");
        let el = comets.iter().find(|x| x.designation == name).expect(name);
        let utc = t(c["utc"].as_str().expect("utc"));
        let p = comet_position(&SofaEphemeris, el, &bern(), utc).expect("Komet");
        // Astrometrischer Ort (ICRF) in Bern gegen Horizons (mit Störungen); gemessen ≤ 3,5″ bis 120 d nach der
        // Epoche der Elemente, 13,3″ nach einem Jahr (C/2025 B2).
        let d = sep(p.ra_icrs_deg, p.dec_icrs_deg, f(c, "raIcrsDeg"), f(c, "decIcrsDeg")) * 3600.0;
        let days = p.days_from_epoch.expect("Epoche");
        println!(
            "{name} {utc:?} ({days:.0} d ab Epoche): {d:.1}″, Δ {:+.5} au",
            p.distance_au - f(c, "distanceAu")
        );
        let bound = if days.abs() <= 120.0 { 10.0 } else { 30.0 };
        assert!(d < bound, "{name} {utc:?}: {d}″");
        assert!((p.distance_au - f(c, "distanceAu")).abs() < 1e-3 * f(c, "distanceAu").max(1.0));
    }
}

#[test]
fn p4_07_moon_against_horizons() {
    let e = SofaEphemeris;
    for c in golden()["moonTopocentric"].as_array().expect("moon") {
        let utc = t(c["utc"].as_str().expect("utc"));
        let m = apparent_topocentric(&e, Body::Moon, &bern(), utc, EarthOrientation::default())
            .expect("Mond")
            .value;
        let d = sep(
            m.azimuth.degrees(),
            m.elevation_airless.degrees(),
            f(c, "azimuthDeg"),
            f(c, "elevationDeg"),
        ) * 3600.0;
        let dd = m.angular_diameter.degrees() * 3600.0 - f(c, "angularDiameterArcsec");
        println!("Mond {utc:?}: Richtung {d:.2}″, Durchmesser {dd:+.2}″");
        assert!(d < 5.0 + 13.6, "{utc:?}: {d}″");
        assert!(dd.abs() < 3.0, "{utc:?}: {dd}″");
    }
    let ms = moon_specials(
        &e,
        &bern(),
        t("2027-01-01T00:00:00Z"),
        t("2027-12-31T23:00:00Z"),
        TimeZoneId::parse("Europe/Zurich").expect("tz"),
        MoonSpecialOptions {
            stars: false,
            crescent: false,
            ..Default::default()
        },
    )
    .expect("specials");
    for c in golden()["moonGeocentric"].as_array().expect("geo") {
        let utc = t(c["utc"].as_str().expect("utc"));
        let m = ms
            .iter()
            .find(|m| (m.utc.unix_seconds() - utc.unix_seconds()).abs() < 2.0)
            .expect("Ereignis");
        let dk = m.distance_km - f(c, "distanceKm");
        println!("{:?} {utc:?}: {dk:+.2} km", m.kind);
        // Mondtheorie SOFA moon98 (Meeus/ELP) gegen DE441: radial gemessen ≤ 5,9 km.
        assert!(dk.abs() < 10.0, "{dk}");
    }
}

/// Kontakte der Sternbedeckungen: Am gerechneten Verschwinden/Wiedererscheinen ist der Abstand Stern–Mondmitte
/// gleich dem Mondhalbmesser; der Mond selbst ist gegen Horizons geprüft (oben), der Stern gegen SOFA (AST-005).
#[test]
fn p4_07_occultation_contacts_are_on_the_limb() {
    let e = SofaEphemeris;
    let ms = moon_specials(
        &e,
        &bern(),
        t("2027-01-01T00:00:00Z"),
        t("2027-12-31T23:00:00Z"),
        TimeZoneId::parse("Europe/Zurich").expect("tz"),
        MoonSpecialOptions {
            distance: false,
            blue_moon: false,
            crescent: false,
            stars: true,
        },
    )
    .expect("specials");
    let occ: Vec<_> = ms
        .iter()
        .filter(|m| m.kind == MoonSpecialKind::StarOccultation)
        .collect();
    assert!(occ.len() >= 8, "{}", occ.len());
    for m in occ {
        let id = match m.star.as_deref() {
            Some("Plejaden (Alkyone)") => "pleiades",
            Some("Antares") => "antares",
            Some("Regulus") => "regulus",
            _ => "spica",
        };
        for c in [m.disappearance, m.reappearance] {
            let (s, r) = moon_star_separation(&e, &bern(), id, c.expect("Kontakt")).expect("sep");
            assert!(((s - r) * 3600.0).abs() < 0.1, "{:?}: {}″", m.utc, (s - r) * 3600.0);
        }
    }
}

#[test]
fn blue_moon_may_2026() {
    let ms = moon_specials(
        &SofaEphemeris,
        &bern(),
        t("2026-05-01T00:00:00Z"),
        t("2026-06-30T00:00:00Z"),
        TimeZoneId::parse("Europe/Zurich").expect("tz"),
        MoonSpecialOptions {
            stars: false,
            crescent: false,
            distance: false,
            blue_moon: true,
        },
    )
    .expect("specials");
    let b: Vec<_> = ms
        .iter()
        .filter(|m| m.kind == MoonSpecialKind::BlueMoonMonthly)
        .collect();
    assert_eq!(b.len(), 1);
    assert!(b[0].utc.to_iso8601().starts_with("2026-05-31"), "{:?}", b[0].utc);
}

/// Transit der ISS vor der Sonne (48,5° N, 8° O, 20.12.2026): Wird der Standort um die ausgewiesene Strecke zur
/// Mittellinie verschoben, geht die ISS durch die Scheibenmitte (Abstand < 0,002°); dazu Dauer und Kontakte.
#[test]
fn iss_solar_transit_and_centerline() {
    let e = SofaEphemeris;
    let (sats, _) = parse_tle_text(&std::fs::read_to_string(dir("P4-07_sky/stations.tle")).expect("TLE"));
    let iss = sats.iter().find(|s| s.norad_id == 25544).expect("ISS");
    let o = site(48.5, 8.0, 500.0);
    let passes = satellite_passes(
        &e,
        iss,
        &o,
        t("2026-12-20T08:00:00Z"),
        t("2026-12-20T10:00:00Z"),
        PassOptions {
            min_elevation_deg: 10.0,
            standard_magnitude: None,
            transits: true,
        },
    )
    .expect("passes");
    let tr = passes
        .iter()
        .flat_map(|p| p.transits.iter())
        .find(|x| x.body == Body::Sun)
        .expect("Transit");
    assert!(tr.is_transit(), "{tr:?}");
    let d = tr.duration_s.expect("Dauer");
    assert!(d > 0.5 && d < 3.0, "{d}");
    let (east, north) = (
        tr.centerline_azimuth_deg.to_radians().sin(),
        tr.centerline_azimuth_deg.to_radians().cos(),
    );
    let km = tr.centerline_offset_km * 1000.0;
    let (_, s) = transit_separation_at(&e, iss, &o, Body::Sun, tr.utc, east * km, north * km).expect("sep");
    assert!(s < 0.002, "{s}");
    // Verschiebung quer zur Mittellinie in die Gegenrichtung vergrössert den Abstand.
    let (_, s2) = transit_separation_at(&e, iss, &o, Body::Sun, tr.utc, -east * km, -north * km).expect("sep");
    assert!(s2 > tr.separation_deg, "{s2}");
}
