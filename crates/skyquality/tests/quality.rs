//! Abnahme AST-008 («Schätzungen gekennzeichnet, Einzelkriterien sichtbar») und AST-004 (Fenster des galaktischen
//! Zentrums) für Bern in einer Sommer- und einer Winternacht.
#![allow(missing_docs)]

use pp_astro::{track, Body, SofaEphemeris};
use pp_core::atmosphere::RefractionModel;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::time::UtcInstant;
use pp_skyquality::light::LightPollution;
use pp_skyquality::quality::{DEFAULT_GC_MIN_ELEVATION_DEG, NIGHT_SUN_DEG};
use pp_skyquality::{assess, QualityInput, Rating};

fn bern() -> GeodeticPosition {
    GeodeticPosition::from_degrees(
        46.948,
        7.4474,
        Height::new(550.0, VerticalReference::Egm2008).expect("h"),
    )
    .expect("Ort")
}

fn t(s: &str) -> UtcInstant {
    UtcInstant::parse_iso8601(s).expect("Zeit")
}

fn input<'a>(
    obs: &'a GeodeticPosition,
    at: &str,
    from: &str,
    to: &str,
    light: Option<LightPollution>,
) -> QualityInput<'a> {
    QualityInput {
        observer: obs,
        instant: t(at),
        window_from: t(from),
        window_to: t(to),
        light,
        refraction: RefractionModel::Standard,
        gc_min_elevation_deg: DEFAULT_GC_MIN_ELEVATION_DEG,
    }
}

#[test]
fn summer_night_windows_are_consistent() {
    let obs = bern();
    let r = assess(
        &SofaEphemeris,
        &input(
            &obs,
            "2027-08-10T21:30:00Z",
            "2027-08-10T10:00:00Z",
            "2027-08-11T10:00:00Z",
            None,
        ),
    )
    .expect("Bericht");
    // Einzelkriterien sichtbar, Schätzungen gekennzeichnet
    let ids: Vec<_> = r.criteria.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["DARKNESS", "MOON", "LIGHT_POLLUTION", "GALACTIC_CENTER"]);
    let lp = &r.criteria[2];
    assert!(lp.estimate && lp.rating == Rating::Unknown && lp.summary.contains("nicht verfügbar"));
    assert!(!r.criteria[0].estimate);
    assert!(r.notes.iter().any(|n| n.contains("Ohne Lichtverschmutzung")));
    // Astronomische Nacht: genau ein Intervall, Sonne dort unter −18°
    assert_eq!(r.night.dark.len(), 1, "{:?}", r.night.dark);
    let d = &r.night.dark[0];
    let sun = track(&SofaEphemeris, Body::Sun, &obs, d.start, d.end, 300.0).expect("Sonne");
    assert!(sun.iter().all(|p| p.elevation_airless_deg < NIGHT_SUN_DEG));
    // Dunkelheit Anfang August in Bern: etwa 22:30–02:30 MESZ (20:30–00:30 UTC), mindestens 3 h
    let hours = (d.end.unix_seconds() - d.start.unix_seconds()) / 3600.0;
    assert!((3.0..6.0).contains(&hours), "{hours} h");
    // Fenster des Zentrums liegen in der Nacht, das mondlose im Zentrumsfenster
    for w in &r.night.galactic_center {
        assert!(w.start.unix_seconds() >= d.start.unix_seconds() && w.end.unix_seconds() <= d.end.unix_seconds());
    }
    for w in &r.night.galactic_center_moonless {
        assert!(r
            .night
            .galactic_center
            .iter()
            .any(|g| g.start.unix_seconds() <= w.start.unix_seconds() && w.end.unix_seconds() <= g.end.unix_seconds()));
    }
    // Höchststand in der Nacht: tief im Süden/Südwesten, höchstens 90 − 46,95 − 29,01 + Refraktion ≈ 14,1°
    let p = r.night.galactic_center_peak.as_ref().expect("Höchststand");
    assert!(p.elevation_deg > 5.0 && p.elevation_deg < 14.2, "{p:?}");
    assert!((175.0..240.0).contains(&p.azimuth_deg), "{p:?}");
    assert!(!r.night.galactic_center.is_empty(), "Zentrum im August über 10°");
    // Gesamtbewertung ohne Atlas: schlechtestes von Dunkelheit und Mond
    let worst = r.criteria[0].rating.max(r.criteria[1].rating);
    assert_eq!(r.overall, worst);
}

#[test]
fn winter_night_has_no_galactic_centre_and_light_counts() {
    let obs = bern();
    // Dunkler Ort (Bortle 2) und Stadt (Bortle 8)
    let dark = LightPollution::from_artificial(0.01, "Test".into());
    let city = LightPollution::from_artificial(6.0, "Test".into());
    let r = assess(
        &SofaEphemeris,
        &input(
            &obs,
            "2026-12-20T23:00:00Z",
            "2026-12-20T11:00:00Z",
            "2026-12-21T11:00:00Z",
            Some(dark),
        ),
    )
    .expect("Bericht");
    assert_eq!(r.criteria[0].rating, Rating::Good, "{:?}", r.criteria[0]);
    assert!(
        r.night.galactic_center.is_empty(),
        "Im Dezember steht das Zentrum nachts unter dem Horizont"
    );
    assert!(r.galactic_center_elevation_deg < 0.0);
    assert_eq!(r.criteria[3].rating, Rating::Poor);
    let lp = r.light_pollution.as_ref().expect("Licht");
    assert!(lp.bortle_estimate <= 2 && r.criteria[2].rating == Rating::Good && r.criteria[2].estimate);
    // Lange Winternacht: mehr als 11 h astronomisch dunkel
    let d = &r.night.dark[0];
    assert!((d.end.unix_seconds() - d.start.unix_seconds()) / 3600.0 > 11.0);
    let r2 = assess(
        &SofaEphemeris,
        &input(
            &obs,
            "2026-12-20T23:00:00Z",
            "2026-12-20T11:00:00Z",
            "2026-12-21T11:00:00Z",
            Some(city),
        ),
    )
    .expect("Bericht");
    assert_eq!(r2.criteria[2].rating, Rating::Poor);
    assert_eq!(r2.overall, Rating::Poor, "Stadtlicht bestimmt die Gesamtbewertung");
    // Mittags: Dunkelheit schlecht
    let noon = assess(
        &SofaEphemeris,
        &input(
            &obs,
            "2026-12-20T11:30:00Z",
            "2026-12-20T11:00:00Z",
            "2026-12-21T11:00:00Z",
            None,
        ),
    )
    .expect("Bericht");
    assert_eq!(noon.criteria[0].rating, Rating::Poor);
    assert_eq!(noon.overall, Rating::Poor);
    // Ungültige Eingaben
    let mut bad = input(
        &obs,
        "2026-12-20T23:00:00Z",
        "2026-12-20T11:00:00Z",
        "2026-12-23T11:00:00Z",
        None,
    );
    assert!(assess(&SofaEphemeris, &bad).is_err(), "über 48 h");
    bad.window_to = t("2026-12-21T11:00:00Z");
    bad.gc_min_elevation_deg = 80.0;
    assert!(assess(&SofaEphemeris, &bad).is_err());
}
