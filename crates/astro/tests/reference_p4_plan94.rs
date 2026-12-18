//! Referenzfall P4-03 (AST-003): Bahnfehler von SOFA `plan94` gegen JPL Horizons DE441, 1972–2100.
//!
//! Heliozentrische Örter alle 61 d (ICRF). Aus dem grössten Bahnfehler je Planet folgt die Schranke der Richtung am
//! Himmel: Bahnfehler / kleinster Abstand Erde–Planet (+ Fehler der Erde aus `epv00` ≤ 13,4 km, + 0,1″ Kette).
//! [`pp_astro::planets::direction_bound_arcsec`] muss mindestens so gross sein.
#![allow(missing_docs)]

use pp_astro::ephemeris::plan94_heliocentric_au;
use pp_astro::planets::{direction_bound_arcsec, MIN_EARTH_DISTANCE_AU};
use pp_astro::Body;
use std::path::PathBuf;

const AU_KM: f64 = 149_597_870.7;
/// Fehlerschranke der Erde aus `epv00` gegen DE405 (SOFA-Dokumentation, 1900–2100) [km].
const EARTH_BOUND_KM: f64 = 13.4;

#[test]
fn p4_03_plan94_orbit_error_bounds_the_sky_direction() {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/reference/golden/P4-03_planets_heliocentric_horizons.json");
    let g: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(p).expect("Datei")).expect("JSON");
    for body in Body::PLANETS {
        let rows = g["planets"][body.as_str()].as_array().expect("Planet");
        let mut max_km: f64 = 0.0;
        let mut worst = 0.0;
        for r in rows {
            let r: Vec<f64> = r
                .as_array()
                .expect("Zeile")
                .iter()
                .map(|v| v.as_f64().expect("Zahl"))
                .collect();
            let v = plan94_heliocentric_au(body, (r[0], 0.0)).expect("plan94");
            let d = ((v[0] - r[1]).powi(2) + (v[1] - r[2]).powi(2) + (v[2] - r[3]).powi(2)).sqrt() * AU_KM;
            if d > max_km {
                max_km = d;
                worst = r[0];
            }
        }
        let dmin_km = MIN_EARTH_DISTANCE_AU[Body::PLANETS.iter().position(|b| *b == body).expect("i")] * AU_KM;
        let derived = ((max_km + EARTH_BOUND_KM) / dmin_km).atan().to_degrees() * 3600.0 + 0.1;
        println!(
            "{:8} n={} Bahnfehler max {:9.0} km (JD {worst}) → Richtung ≤ {derived:6.1}″, Schranke {}″",
            body.as_str(),
            rows.len(),
            max_km,
            direction_bound_arcsec(body)
        );
        assert!(rows.len() > 760, "{}: Stichproben", body.as_str());
        assert!(
            direction_bound_arcsec(body) >= derived,
            "{}: Schranke {}″ < abgeleitet {derived:.1}″",
            body.as_str(),
            direction_bound_arcsec(body)
        );
    }
}
