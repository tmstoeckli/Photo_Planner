//! Astrowetter und Chancen gegen eine echte Antwort von Open-Meteo (abgerufen 2026-12-18 ~20:10 UTC, mit Höhenwind
//! 250 hPa, `tests/reference/golden/P4-09_astroweather/`). Die erwarteten Werte stammen aus dieser Datei und der
//! Sonnenstandsrechnung der App; sie ändern sich nur mit einer neuen Datei.
#![allow(missing_docs, clippy::unwrap_used)]

use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::time::UtcInstant;
use pp_weather::day::{day_outlook, DayOutlook};
use pp_weather::outlook::{ChanceKind, Level, Rating, Reliability};
use pp_weather::{Forecast, RegimeKind};

fn t(s: &str) -> f64 {
    UtcInstant::parse_iso8601(s).unwrap().unix_seconds()
}

fn iso(t: f64) -> String {
    UtcInstant::from_unix_seconds(t).unwrap().to_iso8601()
}

fn forecast() -> Forecast {
    let dir = format!(
        "{}/../../tests/reference/golden/P4-09_astroweather/",
        env!("CARGO_MANIFEST_DIR")
    );
    Forecast::parse(
        &std::fs::read(format!("{dir}forecast_bern.json")).unwrap(),
        Some(&std::fs::read(format!("{dir}models.json")).unwrap()),
    )
    .unwrap()
}

fn bern() -> GeodeticPosition {
    GeodeticPosition::from_degrees(
        46.948,
        7.4474,
        Height::new(554.5, VerticalReference::EllipsoidWgs84).unwrap(),
    )
    .unwrap()
}

fn outlook(from: &str, to: &str, app: &str, height: f64) -> DayOutlook {
    day_outlook(
        &forecast(),
        &bern(),
        Some(height),
        None,
        t(from),
        t(to),
        t(app),
        t("2026-12-18T20:10:00Z"),
    )
    .unwrap()
}

fn chance(o: &DayOutlook, event: &str, kind: ChanceKind) -> pp_weather::outlook::Chance {
    o.events
        .iter()
        .find(|e| e.event == event)
        .unwrap()
        .chances
        .iter()
        .find(|c| c.kind == kind)
        .unwrap()
        .clone()
}

#[test]
fn the_model_runs_and_the_jet_wind_of_the_reference() {
    let f = forecast();
    let runs: Vec<String> = f.models.iter().map(|m| iso(m.run_init.unwrap())).collect();
    assert_eq!(
        runs,
        [
            "2026-12-18T18:00:00Z",
            "2026-12-18T06:00:00Z",
            "2026-12-18T06:00:00Z",
            "2026-12-18T12:00:00Z"
        ]
    );
    // Höhenwind nur bei ECMWF und GFS
    let jet: Vec<bool> = f
        .models
        .iter()
        .map(|m| m.series.contains_key("wind_speed_250hPa"))
        .collect();
    assert_eq!(jet, [false, false, true, true]);
}

#[test]
fn sun_events_and_chances_of_19_december() {
    let o = outlook(
        "2026-12-18T23:00:00Z",
        "2026-12-19T23:00:00Z",
        "2026-12-19T06:00:00Z",
        554.5,
    );
    let ev = |e: &str| o.events.iter().find(|x| x.event == e).unwrap();
    // Sonnenaufgang 08:11, Sonnenuntergang 16:42 Ortszeit (MEZ), Mittelpunkt bei −0,84° (34′ Refraktion + Radius)
    assert_eq!(&iso(ev("SUNRISE").t)[..19], "2026-12-19T07:11:39");
    assert_eq!(&iso(ev("SUNSET").t)[..19], "2026-12-19T15:42:51");
    assert!(
        (ev("SUNRISE").sun_azimuth_deg - 124.5).abs() < 0.05 && (ev("SUNSET").sun_azimuth_deg - 235.5).abs() < 0.05
    );
    assert!((ev("SUNSET").sun_elevation_deg + 0.84).abs() < 0.01);
    assert_eq!(ev("SUNSET").regime.kind, RegimeKind::Short);

    // Sonnenuntergang: tiefe Niederschläge und Wolken bei drei Modellen, GFS dünner
    let a = chance(&o, "SUNSET", ChanceKind::Alpenglow);
    assert_eq!(
        a.models.iter().map(|m| m.level).collect::<Vec<_>>(),
        [
            Some(Level::Low),
            Some(Level::Low),
            Some(Level::Low),
            Some(Level::Medium)
        ]
    );
    assert_eq!((a.level, a.reliability), (Some(Level::Low), Reliability::Agree));
    assert!(a.models[0].reason.contains("Niederschlag") && a.models[0].reason.contains("1.1 mm/h"));
    let d = chance(&o, "SUNSET", ChanceKind::DramaticClouds);
    assert_eq!(
        d.models.iter().map(|m| m.level).collect::<Vec<_>>(),
        [Some(Level::Low), Some(Level::Low), Some(Level::Low), Some(Level::High)]
    );
    assert_eq!((d.level, d.reliability), (Some(Level::Low), Reliability::Differ));
    // Standort (554 m) liegt im Nebel; ICON liefert keine Druckflächen (keine Angabe)
    let f = chance(&o, "SUNSET", ChanceKind::FogSea);
    assert_eq!(
        f.models.iter().map(|m| m.level).collect::<Vec<_>>(),
        [None, None, Some(Level::Low), Some(Level::Low)]
    );
    assert!(f.models[2]
        .reason
        .contains("liegt im Nebel (Obergrenze mindestens 625 m)"));
    // Zur Zeit der App (06:00 UTC, Sonne −11,6°): kein Alpenglühen, kein Gegenlicht
    let app = o.events.iter().find(|e| e.event == "APP_TIME").unwrap();
    assert!((app.sun_elevation_deg + 11.59).abs() < 0.01);
    assert!(chance(&o, "APP_TIME", ChanceKind::Backlight).models[0]
        .reason
        .contains("Sonne nicht tief genug"));
}

#[test]
fn the_night_hours_with_clouds_wind_jet_wind_and_moon() {
    let o = outlook(
        "2026-12-18T23:00:00Z",
        "2026-12-19T23:00:00Z",
        "2026-12-19T06:00:00Z",
        554.5,
    );
    // 17:00 UTC (Sonne −12,5°) bis 05:00 UTC des Folgetags; erst ab 18:00 UTC astronomisch dunkel
    assert_eq!(o.night.len(), 13);
    assert_eq!(iso(o.night[0].t), "2026-12-19T17:00:00Z");
    assert!(!o.night[0].dark && o.night[1].dark);
    assert_eq!(o.best_hour, Some(3));
    assert_eq!(iso(o.night[3].t), "2026-12-19T20:00:00Z");
    let h = &o.night[3];
    assert_eq!(h.cloud.values, [Some(100.0), Some(100.0), Some(98.0), Some(100.0)]);
    assert_eq!(h.cloud_reliability, Reliability::Agree);
    assert!((h.moon_elevation_deg - 57.2).abs() < 0.1 && (h.moon_illumination - 0.761).abs() < 0.001);
    // Höhenwind 250 hPa 196,8 (ECMWF) und 184,4 km/h (GFS): über 150 km/h → Hinweis «unruhig»
    assert_eq!((h.jet_wind.values[2].unwrap() * 10.0).round() / 10.0, 196.8);
    assert_eq!(h.jet_wind.values[0], None);
    assert_eq!(h.air_unrest_hint, Some(Rating::Poor));
    assert_eq!(h.seeing, None, "Seeing wird nicht geschätzt");
    // Wind am Boden höchstens 13,5 km/h: günstig
    assert_eq!(h.wind_rating, Some(Rating::Good));
    // 05:00 UTC: ICON-CH1 ist ausserhalb des Horizonts (endet 03:00 UTC)
    assert_eq!(o.night[12].cloud.values[0], None);
}

#[test]
fn the_fog_sea_depends_on_the_standing_height_and_the_models_disagree_about_the_top() {
    // 22.12.: Sonnenaufgang, Standort 954 m: ECMWF 652–1331 m (in der Unsicherheit), GFS-Obergrenze bei höchstens 652 m,
    // aber geschlossene mittlere und hohe Wolken darüber senken die Stufe.
    let o = outlook(
        "2026-12-21T23:00:00Z",
        "2026-12-22T23:00:00Z",
        "2026-12-22T04:00:00Z",
        954.5,
    );
    let c = chance(&o, "SUNRISE", ChanceKind::FogSea);
    assert_eq!(
        c.models.iter().map(|m| m.level).collect::<Vec<_>>(),
        [None, None, Some(Level::Medium), Some(Level::Medium)]
    );
    assert!(c.models[2]
        .reason
        .contains("in der Unsicherheit der Obergrenze (652–1331 m)"));
    assert!(c.models[3].reason.contains("Stufe gesenkt"));
    assert_eq!((c.level, c.reliability), (Some(Level::Medium), Reliability::Agree));
    // ICON-CH1 endet am 20.12. 03:00 UTC: am 22.12. keine Angabe
    let a = chance(&o, "SUNRISE", ChanceKind::Alpenglow);
    assert_eq!(a.models[0].level, None);
    assert!(a.models[0].reason.contains("ausserhalb des Prognosehorizonts"));
    assert_eq!(
        o.events.iter().find(|e| e.event == "SUNRISE").unwrap().regime.kind,
        RegimeKind::Medium
    );
}
