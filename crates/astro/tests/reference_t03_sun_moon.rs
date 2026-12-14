//! Referenzfall T-03 / GC-03: Sonne und Mond gegen JPL Horizons (DE441).
//!
//! Zwei getrennte Prüfungen:
//! * RA/Dec des Datums (topozentrisch, scheinbar) – praktisch unabhängig von UT1;
//!   misst die Genauigkeit von Ephemeride, Aberration und Präzession/Nutation.
//! * Azimut/Elevation – gesamte Kette inkl. Erdrotation. UT1−UTC ist hier nicht
//!   bekannt (wie bei künftigen Planungsdaten), daher grössere Toleranz.
#![allow(missing_docs)]

use pp_astro::topocentric::{DIRECTION_BOUND_ARCSEC_MOON, DIRECTION_BOUND_ARCSEC_SUN, UT1_UNKNOWN_BOUND_ARCSEC};
use pp_astro::{apparent_topocentric, Body, EarthOrientation, SofaEphemeris};
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::time::UtcInstant;
use std::path::PathBuf;

fn golden() -> serde_json::Value {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/reference/golden/T-03_sun_moon_horizons.json");
    serde_json::from_str(&std::fs::read_to_string(p).expect("Golden-Datei")).expect("JSON")
}

/// Winkelabstand zweier Richtungen (Länge/Breite in Grad) in Bogensekunden.
fn separation_arcsec(lon1: f64, lat1: f64, lon2: f64, lat2: f64) -> f64 {
    let (l1, b1, l2, b2) = (
        lon1.to_radians(),
        lat1.to_radians(),
        lon2.to_radians(),
        lat2.to_radians(),
    );
    // Vincenty-Formel, numerisch stabil auch für kleine Winkel
    let dl = l2 - l1;
    let num = ((b2.cos() * dl.sin()).powi(2) + (b1.cos() * b2.sin() - b1.sin() * b2.cos() * dl.cos()).powi(2)).sqrt();
    let den = b1.sin() * b2.sin() + b1.cos() * b2.cos() * dl.cos();
    num.atan2(den).to_degrees() * 3600.0
}

#[derive(Default)]
struct Stats {
    n: usize,
    max: f64,
    sum_sq: f64,
    worst: String,
}

impl Stats {
    fn add(&mut self, v: f64, id: &str) {
        self.n += 1;
        self.sum_sq += v * v;
        if v > self.max {
            self.max = v;
            self.worst = id.to_owned();
        }
    }
    fn rms(&self) -> f64 {
        (self.sum_sq / self.n as f64).sqrt()
    }
}

#[test]
fn t03_sun_and_moon_against_horizons_de441() {
    let g = golden();
    let mut radec = [Stats::default(), Stats::default()];
    let mut azel = [Stats::default(), Stats::default()];
    let mut horizon = Stats::default();
    let mut dist = [Stats::default(), Stats::default()];
    let mut diam = [Stats::default(), Stats::default()];

    for c in g["cases"].as_array().expect("cases") {
        let id = c["id"].as_str().expect("id");
        let body = if c["body"] == "moon" { Body::Moon } else { Body::Sun };
        let k = usize::from(body == Body::Sun);
        let site = &g["sites"][c["site"].as_str().expect("site")];
        let observer = GeodeticPosition::from_degrees(
            site["latitudeDeg"].as_f64().expect("lat"),
            site["longitudeDeg"].as_f64().expect("lon"),
            Height::new(
                site["ellipsoidalHeightM"].as_f64().expect("h"),
                VerticalReference::EllipsoidWgs84,
            )
            .expect("h"),
        )
        .expect("Beobachter");
        let t = UtcInstant::parse_iso8601(c["utc"].as_str().expect("utc")).expect("utc");
        let r =
            apparent_topocentric(&SofaEphemeris, body, &observer, t, EarthOrientation::default()).expect("Berechnung");
        let v = r.value;
        let f = |key: &str| c[key].as_f64().expect(key);

        let d_radec = separation_arcsec(
            v.right_ascension_of_date.degrees(),
            v.declination_of_date.degrees(),
            f("raOfDateDeg"),
            f("decOfDateDeg"),
        );
        let d_azel = separation_arcsec(
            v.azimuth.degrees(),
            v.elevation_airless.degrees(),
            f("azimuthDeg"),
            f("elevationDeg"),
        );
        radec[k].add(d_radec, id);
        azel[k].add(d_azel, id);
        if id.contains("horizon") {
            horizon.add(d_azel, id);
        }
        dist[k].add((v.distance_m / 1000.0 - f("distanceAu") * 149_597_870.7).abs(), id);
        diam[k].add(
            (v.angular_diameter.degrees() * 3600.0 - f("angularDiameterArcsec")).abs(),
            id,
        );

        let bound = if body == Body::Moon {
            DIRECTION_BOUND_ARCSEC_MOON
        } else {
            DIRECTION_BOUND_ARCSEC_SUN
        };
        assert!(d_radec <= bound, "{id}: RA/Dec-Abweichung {d_radec:.2}″ > {bound}″");
        assert!(
            d_azel <= bound + UT1_UNKNOWN_BOUND_ARCSEC,
            "{id}: Az/El-Abweichung {d_azel:.2}″ > {}″",
            bound + UT1_UNKNOWN_BOUND_ARCSEC
        );
    }

    for (k, name) in ["Mond", "Sonne"].iter().enumerate() {
        println!(
            "T-03 {name}: n={} | RA/Dec max {:.2}″ rms {:.2}″ ({}) | Az/El max {:.2}″ rms {:.2}″ ({}) | Distanz max {:.2} km | Durchmesser max {:.3}″",
            radec[k].n, radec[k].max, radec[k].rms(), radec[k].worst, azel[k].max, azel[k].rms(), azel[k].worst,
            dist[k].max, diam[k].max
        );
    }
    println!(
        "T-03 Mond horizontnah: n={} Az/El max {:.2}″ ({})",
        horizon.n, horizon.max, horizon.worst
    );
    assert!(
        radec[0].n >= 20 && radec[1].n >= 20,
        "Gate B verlangt ≥ 20 Fälle je Körper"
    );
    assert!(horizon.n >= 4, "zu wenige horizontnahe Fälle");
}
