//! Referenzfall P4-01 (AST-003): Planeten Merkur bis Neptun gegen JPL Horizons (DE441).
//!
//! * RA/Dec des Datums (topozentrisch, scheinbar): Genauigkeit von `plan94` und Kette, je Planet.
//! * Azimut/Höhe: ganze Kette; UT1−UTC unbekannt (wie bei Planungsdaten), Toleranz um den UT1-Anteil grösser.
//! * Helligkeit (APmag) nach Mallama & Hilton (2018), Winkeldurchmesser, Entfernung, Elongation, Phasenwinkel,
//!   beleuchteter Anteil.
#![allow(missing_docs)]

use pp_astro::planets::{direction_bound_arcsec, magnitude_bound_mag, planet_position};
use pp_astro::topocentric::UT1_UNKNOWN_BOUND_ARCSEC;
use pp_astro::{Body, EarthOrientation, SofaEphemeris};
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::time::UtcInstant;
use std::collections::BTreeMap;
use std::path::PathBuf;

fn golden() -> serde_json::Value {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/reference/golden/P4-01_planets_horizons.json");
    serde_json::from_str(&std::fs::read_to_string(p).expect("Golden-Datei")).expect("JSON")
}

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

#[derive(Default, Debug)]
struct Max {
    radec: f64,
    azel: f64,
    mag: f64,
    diam_rel: f64,
    dist_rel: f64,
    elong: f64,
    phase: f64,
    illum: f64,
    n: usize,
    n_mag: usize,
}

#[test]
fn p4_01_planets_against_horizons_de441() {
    let g = golden();
    let mut stats: BTreeMap<&str, Max> = BTreeMap::new();
    for c in g["cases"].as_array().expect("cases") {
        let name = c["body"].as_str().expect("body");
        // UTC (mit Schaltsekunden) beginnt 1972; frühere Fälle prüft dieser Test nicht.
        if c["utc"].as_str().expect("utc") < "1972" {
            continue;
        }
        let body = Body::parse(name).expect("Planet");
        let site = &g["sites"][c["site"].as_str().expect("site")];
        let observer = GeodeticPosition::from_degrees(
            site["latitudeDeg"].as_f64().expect("lat"),
            site["longitudeDeg"].as_f64().expect("lon"),
            Height::new(site["heightM"].as_f64().expect("h"), VerticalReference::EllipsoidWgs84).expect("h"),
        )
        .expect("pos");
        let t = UtcInstant::parse_iso8601(c["utc"].as_str().expect("utc")).expect("utc");
        let p = planet_position(&SofaEphemeris, body, &observer, t, EarthOrientation::default()).expect("Planet");
        let f = |k: &str| c[k].as_f64().expect(k);
        let s = stats.entry(name).or_default();
        s.n += 1;
        s.radec = s.radec.max(separation_arcsec(
            p.ra_of_date_deg,
            p.dec_of_date_deg,
            f("raOfDateDeg"),
            f("decOfDateDeg"),
        ));
        s.azel = s.azel.max(separation_arcsec(
            p.azimuth_deg,
            p.elevation_airless_deg,
            f("azimuthDeg"),
            f("elevationDeg"),
        ));
        if let (Some(m), Some(r)) = (p.magnitude, c["magnitude"].as_f64()) {
            s.mag = s.mag.max((m - r).abs());
            s.n_mag += 1;
        }
        s.diam_rel = s
            .diam_rel
            .max((p.angular_diameter_arcsec / f("angularDiameterArcsec") - 1.0).abs());
        s.dist_rel = s.dist_rel.max((p.distance_au / f("distanceAu") - 1.0).abs());
        s.elong = s.elong.max((p.elongation_deg - f("elongationDeg")).abs());
        s.phase = s.phase.max((p.phase_angle_deg - f("phaseAngleDeg")).abs());
        s.illum = s
            .illum
            .max((p.illuminated_fraction * 100.0 - f("illuminatedPercent")).abs());
    }
    for (name, s) in &stats {
        println!("{name:8} {s:?}");
    }
    for (name, s) in &stats {
        let body = Body::parse(name).expect("Planet");
        let bound = direction_bound_arcsec(body);
        assert_eq!(s.n, 26, "{name}: Fallzahl");
        assert!(s.radec <= bound, "{name}: RA/Dec {:.1}″ > {bound}″", s.radec);
        assert!(
            s.azel <= bound + UT1_UNKNOWN_BOUND_ARCSEC,
            "{name}: Az/Höhe {:.1}″",
            s.azel
        );
        assert!(
            s.mag <= magnitude_bound_mag(body),
            "{name}: Helligkeit {:.3} mag",
            s.mag
        );
        // Entfernung und Durchmesser: Radialfehler von plan94 (Uranus bis 1,4e-4)
        assert!(s.diam_rel < 2e-4, "{name}: Durchmesser rel. {:.2e}", s.diam_rel);
        assert!(s.dist_rel < 2e-4, "{name}: Entfernung rel. {:.2e}", s.dist_rel);
        assert!(s.elong < 0.05 && s.phase < 0.05, "{name}: Elongation/Phase");
        assert!(s.illum < 0.05, "{name}: beleuchteter Anteil {:.3} %", s.illum);
    }
    // Merkur: zwei Fälle nahe der unteren Konjunktion ohne Helligkeit bei Horizons
    assert_eq!(stats["mercury"].n_mag, 24);
}
