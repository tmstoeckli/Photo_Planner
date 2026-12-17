//! Abnahme UC-02 «Milchstrassenbogen über Berglandschaft» und AST-004 «konsistente galaktische Ausrichtung»
//! (P3 Etappe 10, ADR-0027).
//!
//! Sollwerte unabhängig gerechnet mit `tests/reference/tools/make_milkyway_uc02.py` (nur Standardbibliothek: eigene
//! Sternzeit, Präzession IAU 1976, galaktisches System nach Hipparcos, Sonne nach Meeus). Das Skript vernachlässigt
//! Nutation und Aberration (< 0,01°); daher Toleranz 0,02° für Richtungen, 0,05° für galaktische Längen.
#![allow(missing_docs)]

use pp_astro::SofaEphemeris;
use pp_core::atmosphere::RefractionModel;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::time::UtcInstant;
use pp_skyquality::arch::{arch_timeline, milky_way_arch, ArchInput, TerrainEdge, MAX_SIDE_MARGIN_DEG};
use pp_skyquality::{assess, QualityInput};

const TOL_DEG: f64 = 0.02;
const TOL_L_DEG: f64 = 0.05;

fn place(lat: f64, lon: f64, h: f64) -> GeodeticPosition {
    GeodeticPosition::from_degrees(
        lat,
        lon,
        Height::new(h, VerticalReference::EllipsoidWgs84).expect("Höhe"),
    )
    .expect("Ort")
}

fn t(s: &str) -> UtcInstant {
    UtcInstant::parse_iso8601(s).expect("Zeit")
}

fn daz(a: f64, b: f64) -> f64 {
    ((a - b + 180.0).rem_euclid(360.0) - 180.0).abs()
}

struct Ref {
    lat: f64,
    lon: f64,
    utc: &'static str,
    pole: (f64, f64),
    apex: (f64, f64, f64),
    /// Fusspunkte (Azimut, l), Seite des Zentrums zuerst.
    feet: [(f64, f64); 2],
    center: (f64, f64),
}

/// Kleine Scheidegg (Abnahmefall), Kapstadt, Reykjavík.
const REFS: [Ref; 3] = [
    Ref {
        lat: 46.585,
        lon: 7.9614,
        utc: "2027-04-07T02:30:00Z",
        pole: (259.1118, 48.0725),
        apex: (79.1118, 41.9275, 73.664),
        feet: [(169.1118, 343.664), (349.1118, 163.664)],
        center: (156.8224, 10.7613),
    },
    Ref {
        lat: -33.9,
        lon: 18.4,
        utc: "2027-07-15T20:00:00Z",
        pole: (309.8463, 7.5738),
        apex: (129.8463, 82.4262, 348.542),
        feet: [(39.8463, 78.542), (219.8463, 258.542)],
        center: (73.1752, 76.3138),
    },
    Ref {
        lat: 64.1,
        lon: -21.9,
        utc: "2027-09-01T23:00:00Z",
        pole: (300.0806, 15.6621),
        apex: (120.0806, 74.3379, 97.797),
        feet: [(210.0806, 7.797), (30.0806, 187.797)],
        center: (212.1683, -7.5725),
    },
];

/// AST-004: Pol, Scheitel, Neigung, Fusspunkte und Zentrum an drei Orten gegen die unabhängige Rechnung.
#[test]
fn galactic_orientation_matches_the_independent_reference() {
    for r in &REFS {
        let obs = place(r.lat, r.lon, 100.0);
        let a = milky_way_arch(
            &SofaEphemeris,
            &ArchInput {
                observer: &obs,
                instant: t(r.utc),
                refraction: RefractionModel::Geometric,
                terrain: None,
            },
        )
        .expect("Bogen");
        let g = &a.geometry;
        let ctx = format!("{} {}", r.lat, r.utc);
        assert!(
            daz(g.pole_azimuth_deg, r.pole.0) < TOL_DEG,
            "{ctx} Pol-Az {}",
            g.pole_azimuth_deg
        );
        assert!(
            (g.pole_elevation_deg - r.pole.1).abs() < TOL_DEG,
            "{ctx} Pol-Höhe {}",
            g.pole_elevation_deg
        );
        assert!(
            daz(g.apex_azimuth_deg, r.apex.0) < TOL_DEG,
            "{ctx} Scheitel-Az {}",
            g.apex_azimuth_deg
        );
        assert!(
            (g.apex_elevation_deg - r.apex.1).abs() < TOL_DEG,
            "{ctx} Scheitel {}",
            g.apex_elevation_deg
        );
        assert!(
            daz(g.apex_l_deg, r.apex.2) < TOL_L_DEG,
            "{ctx} Scheitel-l {}",
            g.apex_l_deg
        );
        assert!((g.tilt_deg - r.apex.1).abs() < TOL_DEG, "{ctx} Neigung {}", g.tilt_deg);
        assert!(
            (g.pole_tilt_deg - g.tilt_deg).abs() < 0.01,
            "{ctx} Aberration (≤ 20″): {} / {}",
            g.pole_tilt_deg,
            g.tilt_deg
        );
        for (f, (az, l)) in g.feet_horizon.iter().zip(r.feet) {
            assert!(
                daz(f.azimuth_deg, az) < TOL_DEG,
                "{ctx} Fuss-Az {} / {az}",
                f.azimuth_deg
            );
            assert!(daz(f.l_deg, l) < TOL_L_DEG, "{ctx} Fuss-l {} / {l}", f.l_deg);
            assert!(f.elevation_deg.abs() < 1e-9, "{ctx} Fusspunkt geometrisch auf 0°");
        }
        assert!(
            daz(a.center.azimuth_deg, r.center.0) < TOL_DEG,
            "{ctx} Zentrum-Az {}",
            a.center.azimuth_deg
        );
        assert!(
            (a.center.elevation_airless_deg - r.center.1).abs() < TOL_DEG,
            "{ctx} Zentrum {}",
            a.center.elevation_airless_deg
        );
        // innere Konsistenz: kein Äquatorpunkt höher als der Scheitel, Fusspunkte 180° auseinander
        let max = a.equator.iter().map(|p| p.elevation_deg).fold(f64::MIN, f64::max);
        assert!(
            max <= g.apex_elevation_deg + 1e-9 && max > g.apex_elevation_deg - 0.05,
            "{ctx} {max} {}",
            g.apex_elevation_deg
        );
        assert!(
            (daz(g.feet_horizon[0].azimuth_deg, g.feet_horizon[1].azimuth_deg) - 180.0).abs() < TOL_DEG,
            "Fusspunkte gegenüber (bis auf die Aberration)"
        );
    }
}

/// Fusspunkte an einer Geländekante: dort ist die beobachtete Höhe des Äquators gleich der Kante, und der Punkt
/// liegt zwischen Scheitel und geometrischem Fusspunkt.
#[test]
fn terrain_feet_lie_on_the_edge() {
    let obs = place(46.585, 7.9614, 2110.0);
    let terrain = TerrainEdge {
        step_deg: 1.0,
        elevation_deg: (0..360)
            .map(|i| 4.0 + 3.0 * (f64::from(i) * 3.0).to_radians().sin())
            .collect(),
    };
    let input = ArchInput {
        observer: &obs,
        instant: t("2027-04-07T02:30:00Z"),
        refraction: RefractionModel::Standard,
        terrain: Some(&terrain),
    };
    let a = milky_way_arch(&SofaEphemeris, &input).expect("Bogen");
    let g = &a.geometry;
    for (k, f) in g.feet_terrain.iter().enumerate() {
        let f = f.expect("Schnitt");
        let edge = terrain.at(f.azimuth_deg).expect("Kante");
        assert!((f.elevation_deg - edge).abs() < 1e-9);
        // gleiche Stelle auf dem Äquator neu gerechnet (über die Kante zwischen den Maskenpunkten)
        let p = a
            .equator
            .iter()
            .min_by(|x, y| daz(x.l_deg, f.l_deg).total_cmp(&daz(y.l_deg, f.l_deg)))
            .expect("Punkt");
        assert!(daz(p.l_deg, f.l_deg) <= 0.5 + 1e-9);
        let geo = g.feet_horizon[k];
        let along = |l: f64| ((l - g.apex_l_deg + 180.0).rem_euclid(360.0) - 180.0).abs();
        assert!(
            along(f.l_deg) < along(geo.l_deg),
            "Fuss {k}: {} vs {}",
            f.l_deg,
            geo.l_deg
        );
    }
    // Zentrum (Az 156,8°, Höhe ≈ 10,8°) gegen die Kante bei diesem Azimut
    let edge = terrain.at(a.center.azimuth_deg).expect("Kante");
    assert_eq!(a.center.visible, a.center.elevation_deg >= edge);
    // Vorschlag: Scheitel ± (90° + 10°/sin Neigung), unten 2° unter der tiefsten Kante, oben Bandrand + 2°
    let m = (10.0 / g.tilt_deg.to_radians().sin()).min(MAX_SIDE_MARGIN_DEG);
    let p = a.proposal;
    assert!(daz(p.azimuth_from_deg, g.apex_azimuth_deg - 90.0 - m) < 1e-9);
    assert!(daz(p.azimuth_to_deg, g.apex_azimuth_deg + 90.0 + m) < 1e-9);
    assert!((p.elevation_to_deg - (g.apex_elevation_observed_deg + 12.0)).abs() < 1e-9);
    assert!(p.elevation_from_deg >= 1.0 - 2.0 - 1e-9 && p.elevation_from_deg <= 7.0 - 2.0);
}

/// UC-02 an festem Standort: Dunkelheitsfenster (Sonne −18°) gegen Meeus, ohne Mond (Neumond 7.4.2027), Verlauf
/// des Bogens gleich dem Einzelzeitpunkt.
#[test]
fn uc02_kleine_scheidegg_night_of_6_april_2027() {
    let obs = place(46.585, 7.9614, 2110.0);
    let q = assess(
        &SofaEphemeris,
        &QualityInput {
            observer: &obs,
            instant: t("2027-04-07T02:30:00Z"),
            window_from: t("2027-04-06T10:00:00Z"),
            window_to: t("2027-04-07T10:00:00Z"),
            light: None,
            refraction: RefractionModel::Standard,
            gc_min_elevation_deg: 10.0,
        },
    )
    .expect("Himmel");
    assert_eq!(q.night.dark.len(), 1);
    let dark = &q.night.dark[0];
    // Referenz 19:50:55 und 03:09:28 UTC; Fenster in 5-min-Schritten (erster/letzter erfüllter Schritt)
    let start = dark.start.unix_seconds() - t("2027-04-06T19:50:55Z").unix_seconds();
    let end = dark.end.unix_seconds() - t("2027-04-07T03:09:28Z").unix_seconds();
    assert!((0.0..=300.0).contains(&start), "Beginn {start} s");
    assert!((-300.0..=0.0).contains(&end), "Ende {end} s");
    assert!(
        q.moon_illuminated_fraction < 0.01,
        "Neumond {}",
        q.moon_illuminated_fraction
    );
    // Zentrum über 10°: nur kurz vor der Dämmerung (beobachtet 10,8° um 02:30 UTC)
    assert!(!q.night.galactic_center.is_empty());
    assert_eq!(q.night.galactic_center, q.night.galactic_center_moonless);

    let input = ArchInput {
        observer: &obs,
        instant: t("2027-04-07T02:30:00Z"),
        refraction: RefractionModel::Standard,
        terrain: None,
    };
    let steps = arch_timeline(&SofaEphemeris, &input, dark.start, dark.end, 900.0).expect("Verlauf");
    assert!(steps.len() > 20);
    for s in steps.iter().step_by(7) {
        let a = milky_way_arch(
            &SofaEphemeris,
            &ArchInput {
                instant: s.utc,
                ..input.clone()
            },
        )
        .expect("Bogen");
        assert!(daz(s.apex_azimuth_deg, a.geometry.apex_azimuth_deg) < 1e-9);
        assert!((s.apex_elevation_deg - a.geometry.apex_elevation_observed_deg).abs() < 1e-9);
        assert!((s.center_elevation_deg - a.center.elevation_deg).abs() < 1e-12);
    }
    // der Bogen richtet sich im Lauf der Nacht auf (Neigung nimmt gegen Morgen zu)
    assert!(steps.last().expect("Schritt").tilt_deg > steps[0].tilt_deg);
}
