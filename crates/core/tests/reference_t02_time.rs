//! Referenzfall T-02 / GC-02: Sommerzeitumstellung; Zeitskalen.
#![allow(missing_docs)]

mod common;

use chrono::NaiveDateTime;
use pp_core::time::local::local_to_utc;
use pp_core::time::{resolve_local_time, time_scales, AmbiguityPolicy, LocalTimeResolution, TimeZoneId, UtcInstant};

fn naive(s: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S").expect("lokale Zeit")
}

fn utc(s: &str) -> UtcInstant {
    UtcInstant::parse_iso8601(s).expect("UTC")
}

#[test]
fn t02_dst_golden_cases() {
    let golden = common::read_json("tests/reference/golden/T-02_dst_europe_zurich.json");
    let zone = TimeZoneId::parse(golden["zone"].as_str().expect("zone")).expect("Zeitzone");
    for case in golden["cases"].as_array().expect("cases") {
        let id = case["id"].as_str().expect("id");
        let local = naive(case["local"].as_str().expect("local"));
        let expected: Vec<UtcInstant> = case["utc"]
            .as_array()
            .expect("utc")
            .iter()
            .map(|v| utc(v.as_str().expect("s")))
            .collect();
        let got = resolve_local_time(local, zone);
        match case["expect"].as_str().expect("expect") {
            "unique" => assert_eq!(got, LocalTimeResolution::Unique(expected[0]), "{id}"),
            "ambiguous" => assert_eq!(
                got,
                LocalTimeResolution::Ambiguous {
                    earlier: expected[0],
                    later: expected[1]
                },
                "{id}"
            ),
            "nonExistent" => assert_eq!(
                got,
                LocalTimeResolution::NonExistent {
                    shifted_forward: expected[0]
                },
                "{id}"
            ),
            other => panic!("unbekannter Erwartungstyp {other}"),
        }
    }
}

#[test]
fn t02_policies() {
    let zone = TimeZoneId::parse("Europe/Zurich").expect("Zeitzone");
    let overlap = naive("2026-10-25T02:30:00");
    let gap = naive("2026-03-29T02:30:00");
    assert_eq!(
        local_to_utc(overlap, zone, AmbiguityPolicy::Reject).unwrap_err().code(),
        "E_LOCAL_TIME_AMBIGUOUS"
    );
    assert_eq!(
        local_to_utc(gap, zone, AmbiguityPolicy::Reject).unwrap_err().code(),
        "E_LOCAL_TIME_NONEXISTENT"
    );
    assert_eq!(
        local_to_utc(overlap, zone, AmbiguityPolicy::Earlier).expect("ok"),
        utc("2026-10-25T00:30:00Z")
    );
    assert_eq!(
        local_to_utc(overlap, zone, AmbiguityPolicy::Later).expect("ok"),
        utc("2026-10-25T01:30:00Z")
    );
    assert_eq!(
        local_to_utc(gap, zone, AmbiguityPolicy::Earlier).expect("ok"),
        utc("2026-03-29T01:30:00Z")
    );
}

#[test]
fn utc_to_local_is_unique_across_transition() {
    let zone = TimeZoneId::parse("Europe/Zurich").expect("Zeitzone");
    assert_eq!(zone.utc_offset_seconds(utc("2026-10-25T00:59:59Z")), 7200);
    assert_eq!(zone.utc_offset_seconds(utc("2026-10-25T01:00:00Z")), 3600);
    assert_eq!(zone.to_local(utc("2026-10-25T00:30:00Z")), naive("2026-10-25T02:30:00"));
    assert_eq!(zone.to_local(utc("2026-10-25T01:30:00Z")), naive("2026-10-25T02:30:00"));
}

#[test]
fn time_scale_golden_cases() {
    let golden = common::read_json("tests/reference/golden/time_scales.json");
    for case in golden["cases"].as_array().expect("cases") {
        let r = time_scales(utc(case["utc"].as_str().expect("utc")), None).expect("ok");
        let id = case["id"].as_str().expect("id");
        assert_eq!(r.value.jd_utc, case["jdUtc"].as_f64().expect("jd"), "{id}");
        assert_eq!(
            r.value.tai_minus_utc,
            case["taiMinusUtc"].as_f64().expect("tai"),
            "{id}"
        );
        assert!(
            (r.value.tt_minus_utc - case["ttMinusUtc"].as_f64().expect("tt")).abs() < 1e-12,
            "{id}"
        );
    }
}
