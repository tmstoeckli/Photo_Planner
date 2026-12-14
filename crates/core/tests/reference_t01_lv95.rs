//! Referenzfall T-01 / GC-01: WGS84 ↔ LV95.
#![allow(missing_docs)]

mod common;

use pp_core::coords::lv95::{lv95_to_wgs84, wgs84_to_lv95};
use pp_core::coords::{GeodeticPosition, Height, Lv95Coordinate, VerticalReference};
use pp_core::provenance::WarningCode;
use pp_core::units::{Dms, Sign};

fn h(m: f64, r: VerticalReference) -> Height {
    Height::new(m, r).expect("gültige Höhe")
}

fn dms_deg(v: &serde_json::Value) -> f64 {
    let a = v.as_array().expect("DMS-Array");
    Dms {
        sign: Sign::Positive,
        degrees: a[0].as_u64().expect("Grad") as u32,
        minutes: a[1].as_u64().expect("Minuten") as u32,
        seconds: a[2].as_f64().expect("Sekunden"),
    }
    .to_angle()
    .expect("gültig")
    .degrees()
}

/// Unabhängige Referenz: swisstopo-Näherungsformel WGS84 → LV95 (Genauigkeit ~1 m).
fn approx_wgs84_to_lv95(lat_deg: f64, lon_deg: f64) -> (f64, f64) {
    let phi = (lat_deg * 3600.0 - 169_028.66) / 10_000.0;
    let lam = (lon_deg * 3600.0 - 26_782.5) / 10_000.0;
    let e = 2_600_072.37 + 211_455.93 * lam - 10_938.51 * lam * phi - 0.36 * lam * phi * phi - 44.54 * lam.powi(3);
    let n = 1_200_147.07 + 308_807.95 * phi + 3_745.25 * lam * lam + 76.63 * phi * phi - 194.56 * lam * lam * phi
        + 119.79 * phi.powi(3);
    (e, n)
}

#[test]
fn t01_published_forward_example() {
    let golden = common::read_json("tests/reference/golden/T-01_lv95.json");
    let case = &golden["cases"][1];
    let lat = dms_deg(&case["wgs84"]["latitudeDms"]);
    let lon = dms_deg(&case["wgs84"]["longitudeDms"]);
    let hgt = case["wgs84"]["ellipsoidalHeightM"].as_f64().expect("Höhe");
    let tol = case["toleranceM"].as_f64().expect("Toleranz");
    let pos = GeodeticPosition::from_degrees(lat, lon, h(hgt, VerticalReference::EllipsoidWgs84)).expect("gültig");
    let r = wgs84_to_lv95(&pos).expect("Transformation");
    let de = r.value.east - case["lv95"]["east"].as_f64().expect("E");
    let dn = r.value.north - case["lv95"]["north"].as_f64().expect("N");
    println!("T-01 Vorwärtsbeispiel: ΔE = {de:.3} m, ΔN = {dn:.3} m");
    assert!(de.hypot(dn) < tol, "Abweichung {:.3} m > {tol} m", de.hypot(dn));
    assert_eq!(r.value.height.reference, VerticalReference::EllipsoidBessel1841);
    assert!(r.warnings.is_empty());
}

#[test]
fn t01_published_inverse_example() {
    let golden = common::read_json("tests/reference/golden/T-01_lv95.json");
    let case = &golden["cases"][2];
    let c = Lv95Coordinate::new(
        case["lv95"]["east"].as_f64().expect("E"),
        case["lv95"]["north"].as_f64().expect("N"),
        h(500.0, VerticalReference::EllipsoidBessel1841),
    )
    .expect("gültig");
    let r = lv95_to_wgs84(&c).expect("Transformation");
    let d = common::ecef_distance_deg(
        r.value.latitude().degrees(),
        r.value.longitude().degrees(),
        case["wgs84"]["latitudeDeg"].as_f64().expect("lat"),
        case["wgs84"]["longitudeDeg"].as_f64().expect("lon"),
    );
    println!("T-01 Rückwärtsbeispiel Bern: Abweichung {d:.3} m");
    assert!(d < case["toleranceM"].as_f64().expect("Toleranz"));
}

#[test]
fn t01_grid_against_independent_approximation() {
    let mut max = 0.0f64;
    for i in 0..=10 {
        for j in 0..=10 {
            let lat = 45.85 + 1.95 * f64::from(i) / 10.0;
            let lon = 5.95 + 4.55 * f64::from(j) / 10.0;
            let pos =
                GeodeticPosition::from_degrees(lat, lon, h(1000.0, VerticalReference::EllipsoidWgs84)).expect("gültig");
            let r = wgs84_to_lv95(&pos).expect("Transformation");
            let (e, n) = approx_wgs84_to_lv95(lat, lon);
            max = max.max((r.value.east - e).hypot(r.value.north - n));
        }
    }
    println!("T-01 max. Abweichung streng vs. swisstopo-Näherung über Gitter: {max:.3} m");
    assert!(max < 1.5, "max. Abweichung {max:.3} m");
}

#[test]
fn t01_roundtrip_grid_submillimetre() {
    let golden = common::read_json("tests/reference/golden/T-01_lv95.json");
    let rt = &golden["roundtrip"];
    let tol = rt["toleranceM"].as_f64().expect("Toleranz");
    let steps = rt["steps"].as_u64().expect("steps") as u32;
    let (la0, la1) = (
        rt["latitudeRangeDeg"][0].as_f64().expect("x"),
        rt["latitudeRangeDeg"][1].as_f64().expect("x"),
    );
    let (lo0, lo1) = (
        rt["longitudeRangeDeg"][0].as_f64().expect("x"),
        rt["longitudeRangeDeg"][1].as_f64().expect("x"),
    );
    let mut max_pos = 0.0f64;
    let mut max_h = 0.0f64;
    for i in 0..=steps {
        for j in 0..=steps {
            let lat = la0 + (la1 - la0) * f64::from(i) / f64::from(steps);
            let lon = lo0 + (lo1 - lo0) * f64::from(j) / f64::from(steps);
            let hgt = 200.0 + 4000.0 * f64::from(i * j) / f64::from(steps * steps);
            let pos =
                GeodeticPosition::from_degrees(lat, lon, h(hgt, VerticalReference::EllipsoidWgs84)).expect("gültig");
            let fwd = wgs84_to_lv95(&pos).expect("vorwärts").value;
            let back = lv95_to_wgs84(&fwd).expect("rückwärts").value;
            max_pos = max_pos.max(common::ecef_distance_deg(
                lat,
                lon,
                back.latitude().degrees(),
                back.longitude().degrees(),
            ));
            max_h = max_h.max((back.height.meters - hgt).abs());
            assert_eq!(back.height.reference, VerticalReference::EllipsoidWgs84);
        }
    }
    println!("T-01 Roundtrip: max. Lagefehler {max_pos:.2e} m, max. Höhenfehler {max_h:.2e} m");
    assert!(max_pos < tol && max_h < tol);
}

#[test]
fn lv95_height_influence_on_position() {
    // Quantifiziert den Lagefehler, wenn eine orthometrische Höhe (LN02) statt der
    // ellipsoidischen Höhe in den Datumsübergang eingeht. Geoidundulation in der
    // Schweiz ca. 47–55 m → Prüfung mit 60 m Höhenunterschied.
    let (lat, lon) = (46.5775, 8.0053);
    let a = wgs84_to_lv95(
        &GeodeticPosition::from_degrees(lat, lon, h(3967.0, VerticalReference::EllipsoidWgs84)).expect("ok"),
    )
    .expect("ok")
    .value;
    let b = wgs84_to_lv95(
        &GeodeticPosition::from_degrees(lat, lon, h(4027.0, VerticalReference::EllipsoidWgs84)).expect("ok"),
    )
    .expect("ok")
    .value;
    let d = (a.east - b.east).hypot(a.north - b.north);
    println!("Lageeinfluss von 60 m Höhenfehler: {:.4} m", d);
    assert!(d < 0.01, "Lageeinfluss {d} m");
}

#[test]
fn orthometric_height_is_passed_through_with_warning() {
    let pos = GeodeticPosition::from_degrees(46.5775, 8.0053, h(3967.0, VerticalReference::Ln02)).expect("ok");
    let r = wgs84_to_lv95(&pos).expect("ok");
    assert_eq!(r.value.height.reference, VerticalReference::Ln02);
    assert_eq!(r.value.height.meters, 3967.0);
    assert!(r.warnings.iter().any(|w| w.code == WarningCode::HeightNotTransformed));

    let unknown = GeodeticPosition::from_degrees(46.5775, 8.0053, h(3967.0, VerticalReference::Unknown)).expect("ok");
    let r = wgs84_to_lv95(&unknown).expect("ok");
    assert!(r.warnings.iter().any(|w| w.code == WarningCode::UnknownHeightReference));
}

#[test]
fn border_zone_warns() {
    // Freiburg im Breisgau (DE) liegt in der Randzone: berechenbar, aber mit Warnung.
    // Hinweis: Der Kernbereich ist ein Rechteck; grenznahe Orte wie Konstanz liegen
    // darin und erhalten (noch) keine Warnung – siehe bekannte Einschränkungen.
    let pos = GeodeticPosition::from_degrees(47.99, 7.85, h(400.0, VerticalReference::EllipsoidWgs84)).expect("ok");
    let r = wgs84_to_lv95(&pos).expect("ok");
    assert!(r.warnings.iter().any(|w| w.code == WarningCode::OutsidePrimaryDomain));
}

#[test]
fn result_carries_provenance() {
    let pos = GeodeticPosition::from_degrees(46.95, 7.44, h(550.0, VerticalReference::EllipsoidWgs84)).expect("ok");
    let r = wgs84_to_lv95(&pos).expect("ok");
    assert_eq!(r.method.id, "lv95.rigorous.swisstopo.v1");
    assert!(r.sources.iter().any(|s| s.id == "swisstopo-formulas"));
    assert_eq!(r.units.get("east").map(String::as_str), Some("m"));
    let json = serde_json::to_value(&r).expect("serialisierbar");
    assert!(json.get("uncertainty").is_some() && json.get("method").is_some());
}
