//! Abnahme AST-006/UC-03 (Sichtbarkeitsfenster, Objektbahn, Mondabstand) für Bern; Objektbahn gegen SOFA `atco13`.
#![allow(missing_docs)]

use pp_astro::SofaEphemeris;
use pp_core::atmosphere::RefractionModel;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::time::UtcInstant;
use pp_sky::SkyData;
use pp_skyquality::object::DEFAULT_OBJECT_MIN_ELEVATION_DEG;
use pp_skyquality::{object_window, ObjectWindowInput};

const LAT: f64 = 46.948;
const LON: f64 = 7.4474;
const H: f64 = 550.0;
const J2000_JD: f64 = 2_451_545.0;

fn bern() -> GeodeticPosition {
    GeodeticPosition::from_degrees(LAT, LON, Height::new(H, VerticalReference::EllipsoidWgs84).expect("h"))
        .expect("Ort")
}

fn t(s: &str) -> UtcInstant {
    UtcInstant::parse_iso8601(s).expect("Zeit")
}

fn object(id: &str) -> pp_astro::stars::CatalogStar {
    SkyData::embedded()
        .as_ref()
        .expect("Daten")
        .resolve(None, id)
        .expect("Objekt")
        .star
}

/// Objektbahn ohne Refraktion gegen SOFA `atco13` (gleiche Katalogörter, ohne Luftdruck): < 1″.
#[test]
fn track_matches_sofa_atco13() {
    let obs = bern();
    for id in ["DSO NGC0224", "DSO NGC1976", "DSO NGC6205", "DSO Mel022"] {
        let s = object(id);
        let w = object_window(
            &SofaEphemeris,
            &ObjectWindowInput {
                observer: &obs,
                object: s,
                instant: t("2026-10-15T21:00:00Z"),
                window_from: t("2026-10-15T10:00:00Z"),
                window_to: t("2026-10-16T10:00:00Z"),
                refraction: RefractionModel::Geometric,
                min_elevation_deg: DEFAULT_OBJECT_MIN_ELEVATION_DEG,
            },
        )
        .expect("Fenster");
        assert_eq!(w.track.len(), 289, "24 h in 5-min-Schritten");
        for p in w.track.iter().step_by(12) {
            let jd_utc = pp_core::time::time_scales(p.utc, None).expect("Zeit").value.jd_utc;
            let (aob, zob, ..) = sofars::astro::atco13(
                s.ra_rad,
                s.dec_rad,
                s.pm_ra_cos_dec_rad_per_year / s.dec_rad.cos(),
                s.pm_dec_rad_per_year,
                0.0,
                0.0,
                J2000_JD,
                jd_utc - J2000_JD,
                0.0,
                LON.to_radians(),
                LAT.to_radians(),
                H,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                0.55,
            )
            .expect("atco13");
            let (a1, e1) = (p.azimuth_deg.to_radians(), p.elevation_deg.to_radians());
            let (a2, e2) = (aob, std::f64::consts::FRAC_PI_2 - zob);
            let c = e1.sin() * e2.sin() + e1.cos() * e2.cos() * (a1 - a2).cos();
            let d = c.clamp(-1.0, 1.0).acos().to_degrees() * 3600.0;
            assert!(d < 1.0, "{id} {}: {d:.3}″", p.utc.to_iso8601());
        }
    }
}

/// M 31 im Oktober von Bern: Kulmination nahe 90° − |φ − δ|, Fenster nur bei Nacht und über 30°, Mondabstand.
#[test]
fn andromeda_in_october() {
    let obs = bern();
    let w = object_window(
        &SofaEphemeris,
        &ObjectWindowInput {
            observer: &obs,
            object: object("DSO NGC0224"),
            instant: t("2026-10-15T21:00:00Z"),
            window_from: t("2026-10-15T10:00:00Z"),
            window_to: t("2026-10-16T10:00:00Z"),
            refraction: RefractionModel::Standard,
            min_elevation_deg: 30.0,
        },
    )
    .expect("Fenster");
    // δ des Datums ≈ 41,27° + Präzession (≈ +0,14° seit J2000) → Kulmination ≈ 90 − (46,95 − 41,41) ≈ 84,46°
    assert!((w.culmination.elevation_deg - 84.46).abs() < 0.1, "{:?}", w.culmination);
    assert!(
        (w.culmination.azimuth_deg - 180.0).abs() < 5.0,
        "Kulmination im Süden (nahe Zenit ändert der Azimut in 5 min um Grade): {:?}",
        w.culmination
    );
    assert!(!w.visible.is_empty() && !w.always_above && !w.never_above);
    let ts = |u: UtcInstant| u.unix_seconds();
    for v in &w.visible {
        assert!(w
            .dark
            .iter()
            .any(|d| ts(d.start) <= ts(v.start) && ts(v.end) <= ts(d.end)));
        for p in w
            .track
            .iter()
            .filter(|p| ts(p.utc) >= ts(v.start) && ts(p.utc) <= ts(v.end))
        {
            assert!(p.dark && p.elevation_deg >= 30.0);
        }
    }
    for v in &w.visible_moonless {
        assert!(w
            .visible
            .iter()
            .any(|x| ts(x.start) <= ts(v.start) && ts(v.end) <= ts(x.end)));
    }
    let best = w.best_in_night.as_ref().expect("Nacht");
    assert!(best.elevation_deg <= w.culmination.elevation_deg + 1e-9);
    assert!((0.0..=180.0).contains(&w.moon_separation_deg));
    assert!((0.0..=1.0).contains(&w.moon_illuminated_fraction));
}

/// Omega Centauri (δ ≈ −47,5°) geht in Bern nicht über 30°: Fenster leer, Hinweis.
#[test]
fn southern_object_never_reaches_minimum() {
    let obs = bern();
    let w = object_window(
        &SofaEphemeris,
        &ObjectWindowInput {
            observer: &obs,
            object: object("DSO NGC5139"),
            instant: t("2027-04-20T22:00:00Z"),
            window_from: t("2027-04-20T10:00:00Z"),
            window_to: t("2027-04-21T10:00:00Z"),
            refraction: RefractionModel::Standard,
            min_elevation_deg: 30.0,
        },
    )
    .expect("Fenster");
    assert!(w.never_above && w.visible.is_empty());
    assert!(w.culmination.elevation_deg < -3.0, "{:?}", w.culmination);
    assert!(w.notes.iter().any(|n| n.contains("Mindesthöhe")));
    // Ungültige Mindesthöhe
    let bad = object_window(
        &SofaEphemeris,
        &ObjectWindowInput {
            observer: &obs,
            object: object("DSO NGC5139"),
            instant: t("2027-04-20T22:00:00Z"),
            window_from: t("2027-04-20T10:00:00Z"),
            window_to: t("2027-04-21T10:00:00Z"),
            refraction: RefractionModel::Standard,
            min_elevation_deg: 95.0,
        },
    );
    assert!(bad.is_err());
}
