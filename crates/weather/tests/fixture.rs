//! Gegen eine echte Antwort von Open-Meteo (abgerufen 2026-12-18, `tests/reference/tools/fetch_openmeteo_p4_weather.py`).
//! Die erwarteten Werte stammen aus dieser Datei und sind hier festgehalten; sie ändern sich nur mit einer neuen Datei.

#![allow(missing_docs, clippy::unwrap_used)]
use pp_core::time::UtcInstant;
use pp_weather::fog::{fog_top, FogStatus};
use pp_weather::{request_url, Agreement, Forecast, RegimeKind, MODELS, PARAMETERS};

fn dir() -> String {
    format!(
        "{}/../../tests/reference/golden/P4-08_weather/",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn load() -> Forecast {
    let body = std::fs::read(format!("{}forecast_bern.json", dir())).unwrap();
    let meta = std::fs::read(format!("{}models.json", dir())).unwrap();
    Forecast::parse(&body, Some(&meta)).unwrap()
}

fn t(iso: &str) -> f64 {
    UtcInstant::parse_iso8601(iso).unwrap().unix_seconds()
}

fn iso(t: f64) -> String {
    UtcInstant::from_unix_seconds(t).unwrap().to_iso8601()
}

#[test]
fn the_request_of_the_reference_is_the_request_of_the_app() {
    // Etappe 7: die Referenz P4-09 enthält zusätzlich den Höhenwind 250 hPa (Etappe 6: P4-08 ohne).
    let recorded = std::fs::read_to_string(format!(
        "{}request.txt",
        dir().replace("P4-08_weather", "P4-09_astroweather")
    ))
    .unwrap();
    assert_eq!(recorded.trim(), request_url(46.948, 7.4474));
}

#[test]
fn runs_and_horizons_of_the_four_models() {
    let f = load();
    assert_eq!((f.latitude_deg, f.elevation_m, f.times.len()), (46.951687, 511.0, 384));
    assert_eq!(f.models.len(), 4);
    let expect = [
        (
            "meteoswiss_icon_ch1",
            "2026-12-18T15:00:00Z",
            3600,
            "2026-12-20T00:00:00Z",
        ),
        (
            "meteoswiss_icon_ch2",
            "2026-12-18T06:00:00Z",
            3600,
            "2026-12-23T06:00:00Z",
        ),
        ("ecmwf_ifs025", "2026-12-18T06:00:00Z", 10800, "2027-01-02T00:00:00Z"),
        ("gfs_global", "2026-12-18T12:00:00Z", 3600, "2027-01-02T23:00:00Z"),
    ];
    for (m, (id, run, res, end)) in f.models.iter().zip(expect) {
        assert_eq!(MODELS[m.model].id, id);
        assert_eq!(m.run_init.map(iso).as_deref(), Some(run), "{id}");
        assert_eq!(m.resolution_s, Some(res), "{id}");
        assert_eq!(m.horizon_end.map(iso).as_deref(), Some(end), "{id}");
    }
    assert_eq!(iso(f.horizon_end()), "2027-01-02T23:00:00Z");
}

#[test]
fn models_differ_in_the_morning_fog_of_18_december() {
    let f = load();
    let at = t("2026-12-18T06:00:00Z");
    let temp = f.compare(&PARAMETERS[0], at);
    let v: Vec<f64> = temp.values.iter().map(|x| x.unwrap()).collect();
    for (a, b) in v.iter().zip([3.5, 3.5, 0.5, 5.2]) {
        assert!((a - b).abs() < 0.05, "{a} {b}");
    }
    assert!((temp.spread.unwrap() - 4.7).abs() < 0.05);
    assert_eq!(temp.agreement, Agreement::Differ);
    let low = f.compare(&PARAMETERS[3], at);
    assert_eq!(low.values, vec![Some(100.0), Some(100.0), Some(86.0), Some(0.0)]);
    assert_eq!(low.agreement, Agreement::Differ);
    let vis = f.compare(&PARAMETERS[9], at);
    assert_eq!(vis.agreement, Agreement::Single);
}

#[test]
fn the_fog_top_is_an_estimate_from_pressure_levels_where_the_model_has_them() {
    let f = load();
    let at = t("2026-12-18T06:00:00Z");
    let e: Vec<_> = f.models.iter().map(|m| fog_top(&f, m, at)).collect();
    assert_eq!(e[0].status, FogStatus::NoData); // ICON-CH1 ohne Druckflächen
    assert_eq!(e[1].status, FogStatus::NoData);
    assert_eq!(e[2].status, FogStatus::Fog); // ECMWF
    assert_eq!((e[2].lower_m, e[2].upper_m), (Some(689.0), Some(1381.0)));
    assert_eq!(e[2].profile.len(), 3);
    assert_eq!(e[3].status, FogStatus::NoFog); // GFS: keine tiefen Wolken
    let later = fog_top(&f, &f.models[2], t("2026-12-22T04:00:00Z"));
    assert_eq!((later.lower_m, later.upper_m), (Some(652.0), Some(1330.0)));
    let near = fog_top(&f, &f.models[2], t("2026-12-31T18:00:00Z"));
    assert_eq!((near.lower_m, near.upper_m), (Some(511.0), Some(667.0)));
}

#[test]
fn every_model_ends_at_its_own_horizon() {
    let f = load();
    let at = t("2026-12-22T04:00:00Z");
    assert!(!f.covers(&f.models[0], at));
    assert!(f.covers(&f.models[1], at));
    let at = t("2026-12-26T08:00:00Z");
    assert!(!f.covers(&f.models[1], at));
    assert!(f.covers(&f.models[2], at) && f.covers(&f.models[3], at));
}

#[test]
fn beyond_the_last_model_there_is_no_concrete_forecast() {
    let f = load();
    let now = t("2026-12-18T19:45:00Z");
    assert_eq!(f.regime(t("2026-12-19T06:00:00Z"), now).kind, RegimeKind::Short);
    assert_eq!(f.regime(t("2026-12-25T06:00:00Z"), now).kind, RegimeKind::Medium);
    let r = f.regime(t("2027-01-03T12:00:00Z"), now);
    assert_eq!(r.kind, RegimeKind::Beyond);
    assert!(r.text.contains("bis 2027-01-02 23:00 UTC") && r.text.contains("keine konkrete Wettervorhersage"));
    assert_eq!(f.regime(t("2026-12-17T12:00:00Z"), now).kind, RegimeKind::Before);
}
