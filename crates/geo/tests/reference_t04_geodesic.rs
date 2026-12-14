//! T-04: Geodätische Messungen gegen GeographicLib (GEO-003).
//!
//! Referenzwerte: `tests/reference/golden/T-04_geodesic.json`, erzeugt mit
//! `tests/reference/tools/make_geodesic_t04.py` (GeographicLib, Verfahren nach Karney).
//! Toleranzen: Distanz 1 mm, Azimut 1e-6° (≈ 0,004″), Schrägdistanz 1 mm, Höhenwinkel 1e-8°.
#![allow(clippy::unwrap_used, missing_docs)]

use std::path::PathBuf;

use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_geo::geodesic::measure;

fn golden() -> serde_json::Value {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/reference/golden/T-04_geodesic.json");
    serde_json::from_str(&std::fs::read_to_string(p).expect("Golden-Datei")).expect("JSON")
}

fn pos(v: &serde_json::Value) -> GeodeticPosition {
    GeodeticPosition::from_degrees(
        v["latitudeDeg"].as_f64().unwrap(),
        v["longitudeDeg"].as_f64().unwrap(),
        Height::new(v["heightM"].as_f64().unwrap(), VerticalReference::EllipsoidWgs84).unwrap(),
    )
    .unwrap()
}

fn angle_diff(a: f64, b: f64) -> f64 {
    ((a - b + 540.0).rem_euclid(360.0) - 180.0).abs()
}

#[test]
fn t04_measurements_match_geographiclib() {
    let g = golden();
    let cases = g["cases"].as_array().unwrap();
    assert!(cases.len() >= 10, "zu wenige Referenzfälle");
    let mut worst = (0.0_f64, 0.0_f64);
    for c in cases {
        let name = c["name"].as_str().unwrap();
        let e = &c["expected"];
        let m = measure(&pos(&c["from"]), &pos(&c["to"]), 0.0).unwrap().value;
        let ds = (m.geodesic_distance_m - e["geodesicDistanceM"].as_f64().unwrap()).abs();
        assert!(ds < 1e-3, "{name}: Distanz weicht {ds} m ab");
        worst.0 = worst.0.max(ds);
        if m.geodesic_distance_m > 0.0 {
            let da = angle_diff(m.azimuth_deg, e["azimuthDeg"].as_f64().unwrap());
            let dr = angle_diff(m.reverse_azimuth_deg, e["reverseAzimuthDeg"].as_f64().unwrap());
            assert!(da < 1e-6 && dr < 1e-6, "{name}: Azimut weicht {da}° / {dr}° ab");
            worst.1 = worst.1.max(da.max(dr));
        }
        let dh = (m.height_difference_m - e["heightDifferenceM"].as_f64().unwrap()).abs();
        assert!(dh < 1e-9, "{name}: Höhenunterschied");
        let dsl = (m.slant_distance_m - e["slantDistanceM"].as_f64().unwrap()).abs();
        assert!(dsl < 1e-3, "{name}: Schrägdistanz weicht {dsl} m ab");
        let del = (m.elevation_geometric_deg - e["elevationGeometricDeg"].as_f64().unwrap()).abs();
        assert!(del < 1e-8, "{name}: Höhenwinkel weicht {del}° ab");
    }
    println!(
        "T-04: {} Fälle, max. Distanzabweichung {:.2e} m, max. Azimutabweichung {:.2e}°",
        cases.len(),
        worst.0,
        worst.1
    );
}

#[test]
fn t04b_missing_geoid_shift_has_negligible_effect() {
    // Ohne Geoidmodell werden EGM2008-Höhen als ellipsoidisch gerechnet. In der Schweiz liegt das
    // Geoid ≈ 47–54 m über dem Ellipsoid; über wenige km ändert es sich um < 1 m. Ein gemeinsamer
    // Versatz aller Höhen um 50 m darf Azimut und Höhenwinkel praktisch nicht verändern.
    let from = |h| {
        GeodeticPosition::from_degrees(
            46.6122,
            7.9416,
            Height::new(h, VerticalReference::EllipsoidWgs84).unwrap(),
        )
        .unwrap()
    };
    let to = |h| {
        GeodeticPosition::from_degrees(
            46.5776,
            8.0053,
            Height::new(h, VerticalReference::EllipsoidWgs84).unwrap(),
        )
        .unwrap()
    };
    let a = measure(&from(2230.0), &to(3967.0), 0.13).unwrap().value;
    let b = measure(&from(2280.0), &to(4017.0), 0.13).unwrap().value;
    let d_el = (a.elevation_apparent_deg - b.elevation_apparent_deg).abs();
    // Analytisch: der Versatz vergrössert den Abstand zum Erdmittelpunkt relativ um 50/6,37e6 ≈ 7,8e-6;
    // der Höhenwinkel ändert sich um sin(el)·cos(el)·7,8e-6 rad ≈ 1,2e-4° (≈ 0,4″) – vernachlässigbar
    // gegenüber dem Monddurchmesser (0,5°).
    let expected = (a.elevation_geometric_deg.to_radians().sin() * a.elevation_geometric_deg.to_radians().cos() * 50.0
        / 6.371e6)
        .to_degrees();
    assert!(
        (d_el - expected).abs() < 0.3 * expected,
        "Höhenwinkel ändert sich um {d_el}°, erwartet ≈ {expected}°"
    );
    assert!(d_el < 2e-4, "Höhenwinkel ändert sich um {d_el}°");
    assert_eq!(a.azimuth_deg, b.azimuth_deg);
    // Geoidneigung: 1 m Unterschied der Undulation über 6,2 km verschiebt den Höhenwinkel um ≈ 0,009°.
    let c = measure(&from(2280.0), &to(4018.0), 0.13).unwrap().value;
    let tilt = (c.elevation_apparent_deg - b.elevation_apparent_deg).abs();
    assert!((0.005..0.012).contains(&tilt), "Neigungswirkung {tilt}°");
    println!("T-04b: gemeinsamer Versatz 50 m → {d_el:.1e}°, 1 m Geoidneigung über 6,2 km → {tilt:.4}°");
}
