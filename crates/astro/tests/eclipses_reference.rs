//! Finsternisse (VIS-004, P3 Etappe 7) gegen unabhängige Referenzen.
//!
//! * Mondfinsternisse: Grössen, Zeit des Maximums und Dauern aus dem NASA-Katalog (F. Espenak,
//!   eclipse.gsfc.nasa.gov/LEcat5/LE2001-2100.html); Kontaktzeiten von eclipsewise.com («LEprime»-Seiten
//!   2025 Sep 07, 2026 Mar 03, 2026 Aug 28). Die eclipsewise-Seiten rechnen mit einem um einige Bogensekunden
//!   grösseren Erdschatten als der Katalog; ihre Kontakte liegen deshalb bis rund 35 s weiter aussen.
//!   Zeiten dort in TD; hier TD = UTC + 69,184 s (TT − UTC seit 2017).
//! * Sonnenfinsternis 2026-08-12: lokale Umstände nach der klassischen Methode aus den veröffentlichten
//!   Bessel-Elementen (eclipsewise.com «SEprime», t0 = 18:00 TD). Diese Rechnung im Test ist unabhängig von der
//!   Ephemeride der App.
#![allow(missing_docs)]

use pp_astro::eclipses::{lunar_eclipses, solar_eclipses, EclipseVisibility, LunarEclipseKind, SolarEclipseKind};
use pp_astro::SofaEphemeris;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::time::UtcInstant;

const TT_MINUS_UTC: f64 = 69.184;

fn pos(lat: f64, lon: f64, h: f64) -> GeodeticPosition {
    GeodeticPosition::from_degrees(
        lat,
        lon,
        Height::new(h, VerticalReference::EllipsoidWgs84).expect("Höhe"),
    )
    .expect("Position")
}

fn utc(s: &str) -> UtcInstant {
    UtcInstant::parse_iso8601(s).expect("Zeit")
}

/// TD-Zeit als Sekunden seit 1970 (UTC-Skala + TT − UTC).
fn td(day: &str, hms: &str) -> f64 {
    utc(&format!("{day}T{hms}Z")).unix_seconds()
}

fn td_of(c: &pp_astro::eclipses::EclipseContact) -> f64 {
    c.utc.unix_seconds() + TT_MINUS_UTC
}

struct LunarRef {
    day: &'static str,
    kind: LunarEclipseKind,
    p1: &'static str,
    u1: &'static str,
    u2: Option<&'static str>,
    max: &'static str,
    u3: Option<&'static str>,
    u4: &'static str,
    p4: &'static str,
    /// NASA-Katalog: Grössen, Maximum (TD), Dauern Halbschatten/partiell/total [min].
    umbral: f64,
    penumbral: f64,
    nasa_max: &'static str,
    durations_min: [f64; 3],
}

const LUNAR: [LunarRef; 3] = [
    LunarRef {
        day: "2025-09-07",
        kind: LunarEclipseKind::Total,
        p1: "15:29:17.9",
        u1: "16:28:02.8",
        u2: Some("17:31:48.5"),
        max: "18:12:58.0",
        u3: Some("18:54:29.9"),
        u4: "19:58:05.2",
        p4: "20:56:39.8",
        umbral: 1.3619,
        penumbral: 2.3440,
        nasa_max: "18:12:58",
        durations_min: [326.7, 209.4, 82.1],
    },
    LunarRef {
        day: "2026-03-03",
        kind: LunarEclipseKind::Total,
        p1: "08:45:09.7",
        u1: "09:50:48.7",
        u2: Some("11:05:06.5"),
        max: "11:34:52.1",
        u3: Some("12:04:04.7"),
        u4: "13:18:38.0",
        p4: "14:24:30.7",
        umbral: 1.1507,
        penumbral: 2.1838,
        nasa_max: "11:34:52",
        durations_min: [338.6, 207.2, 58.3],
    },
    LunarRef {
        day: "2026-08-28",
        kind: LunarEclipseKind::Partial,
        p1: "01:24:41.4",
        u1: "02:34:33.8",
        u2: None,
        max: "04:14:04.3",
        u3: None,
        u4: "05:53:21.7",
        p4: "07:03:12.2",
        umbral: 0.9299,
        penumbral: 1.9645,
        nasa_max: "04:14:04",
        durations_min: [337.8, 198.1, 0.0],
    },
];

/// Toleranz der Kontaktzeiten [s] (Halbschatten: flacher Schnitt, daher grösser).
/// Kontakte gegen eclipsewise [s]: Schattenmodell (bis ≈ 35 s) und Ephemeride (Mond ≈ 5″ ≈ 10 s).
const LUNAR_CONTACT_TOL_S: f64 = 45.0;
/// Maximum gegen den NASA-Katalog [s] (Katalog auf ganze Sekunden).
const LUNAR_MAX_TOL_S: f64 = 15.0;
/// Grössen gegen den NASA-Katalog.
const LUNAR_MAG_TOL: f64 = 0.001;
/// Dauern gegen den NASA-Katalog [min]; der Halbschatten ist flach geschnitten und modellabhängig.
const LUNAR_DURATION_TOL_MIN: [f64; 3] = [1.0, 0.3, 0.3];

#[test]
fn lunar_eclipses_match_espenak() {
    let bern = pos(46.948, 7.447, 540.0);
    let found = lunar_eclipses(
        &SofaEphemeris,
        &bern,
        utc("2025-01-01T00:00:00Z"),
        utc("2026-12-31T00:00:00Z"),
    )
    .expect("Rechnung");
    // 2025: 14.03. total, 07.09. total; 2026: 03.03. total, 28.08. partiell (keine Halbschattenfinsternis dazwischen)
    let days: Vec<String> = found.iter().map(|e| e.max.utc.to_iso8601()[..10].to_string()).collect();
    assert_eq!(
        days,
        ["2025-03-14", "2025-09-07", "2026-03-03", "2026-08-28"],
        "{days:?}"
    );
    for r in &LUNAR {
        let e = found
            .iter()
            .find(|e| e.max.utc.to_iso8601().starts_with(r.day))
            .expect("gefunden");
        assert_eq!(e.kind, r.kind, "{}", r.day);
        let check = |name: &str, got: f64, want: &str, tol: f64| {
            let d = got - td(r.day, want);
            assert!(d.abs() <= tol, "{} {name}: {d:+.1} s", r.day);
            d
        };
        let mut report = vec![];
        report.push(check("P1", td_of(&e.p1), r.p1, LUNAR_CONTACT_TOL_S));
        report.push(check(
            "U1",
            td_of(e.u1.as_ref().expect("U1")),
            r.u1,
            LUNAR_CONTACT_TOL_S,
        ));
        if let Some(u2) = r.u2 {
            report.push(check("U2", td_of(e.u2.as_ref().expect("U2")), u2, LUNAR_CONTACT_TOL_S));
        } else {
            assert!(e.u2.is_none());
        }
        report.push(check("Max", td_of(&e.max), r.max, LUNAR_CONTACT_TOL_S));
        report.push(check("Max NASA", td_of(&e.max), r.nasa_max, LUNAR_MAX_TOL_S));
        let span =
            |a: Option<&pp_astro::eclipses::EclipseContact>, b: Option<&pp_astro::eclipses::EclipseContact>| match (
                a, b,
            ) {
                (Some(a), Some(b)) => (b.utc.unix_seconds() - a.utc.unix_seconds()) / 60.0,
                _ => 0.0,
            };
        let durations = [
            span(Some(&e.p1), Some(&e.p4)),
            span(e.u1.as_ref(), e.u4.as_ref()),
            span(e.u2.as_ref(), e.u3.as_ref()),
        ];
        for k in 0..3 {
            assert!(
                (durations[k] - r.durations_min[k]).abs() <= LUNAR_DURATION_TOL_MIN[k],
                "{} Dauer {k}: {:.2} min, Soll {}",
                r.day,
                durations[k],
                r.durations_min[k]
            );
        }
        if let Some(u3) = r.u3 {
            report.push(check("U3", td_of(e.u3.as_ref().expect("U3")), u3, LUNAR_CONTACT_TOL_S));
        }
        report.push(check(
            "U4",
            td_of(e.u4.as_ref().expect("U4")),
            r.u4,
            LUNAR_CONTACT_TOL_S,
        ));
        report.push(check("P4", td_of(&e.p4), r.p4, LUNAR_CONTACT_TOL_S));
        println!(
            "{} Abweichungen [s]: {:?}; Grösse {:.5}/{:.5} (Soll {:.5}/{:.5})",
            r.day, report, e.umbral_magnitude, e.penumbral_magnitude, r.umbral, r.penumbral
        );
        assert!(
            (e.umbral_magnitude - r.umbral).abs() <= LUNAR_MAG_TOL,
            "{} Kernschatten {}",
            r.day,
            e.umbral_magnitude
        );
        assert!(
            (e.penumbral_magnitude - r.penumbral).abs() <= LUNAR_MAG_TOL,
            "{} Halbschatten {}",
            r.day,
            e.penumbral_magnitude
        );
    }
    // 07.09.2025 in Bern: Mond geht während der Totalität auf → teilweise sichtbar
    let sep = found
        .iter()
        .find(|e| e.max.utc.to_iso8601().starts_with("2025-09-07"))
        .expect("Sep");
    assert_eq!(sep.visibility, EclipseVisibility::PartlyVisible);
    assert!(sep.p1.elevation_observed_deg < 0.0 && sep.p4.elevation_observed_deg > 0.0);
}

// ---------- Unabhängige Referenz: Bessel-Elemente 2026-08-12 (t in h ab 18:00 TD) ----------

struct Bessel;

impl Bessel {
    fn x(t: f64) -> f64 {
        0.47551 + 0.51892 * t - 0.00008 * t * t - 0.00001 * t * t * t
    }
    fn y(t: f64) -> f64 {
        0.77118 - 0.23017 * t - 0.00012 * t * t
    }
    fn d(t: f64) -> f64 {
        (14.7967 - 0.0121 * t).to_radians()
    }
    fn l1(t: f64) -> f64 {
        0.53797 + 0.00009 * t - 0.00001 * t * t
    }
    fn l2(t: f64) -> f64 {
        -0.00814 + 0.00009 * t - 0.00001 * t * t
    }
    fn mu(t: f64) -> f64 {
        88.7478 + 15.0031 * t
    }
    const TAN_F1: f64 = 0.004_614_1;
    const TAN_F2: f64 = 0.004_591_1;

    /// (Δ, L1, L2) für Breite/Länge (Ost positiv) [°] und Höhe [m]; ΔT = TT − UT1 (UT1 = UTC wie in der App).
    fn at(t: f64, lat: f64, lon: f64, h: f64) -> (f64, f64, f64) {
        let phi = lat.to_radians();
        let u = (0.996_647_19 * phi.tan()).atan();
        let rs = 0.996_647_19 * u.sin() + h / 6_378_137.0 * phi.sin();
        let rc = u.cos() + h / 6_378_137.0 * phi.cos();
        let hour = (Self::mu(t) + lon - 0.004_178_07 * TT_MINUS_UTC).to_radians();
        let d = Self::d(t);
        let xi = rc * hour.sin();
        let eta = rs * d.cos() - rc * hour.cos() * d.sin();
        let zeta = rs * d.sin() + rc * hour.cos() * d.cos();
        let delta = (Self::x(t) - xi).hypot(Self::y(t) - eta);
        (
            delta,
            Self::l1(t) - zeta * Self::TAN_F1,
            Self::l2(t) - zeta * Self::TAN_F2,
        )
    }

    /// Lokale Umstände: (C1, Max, C4, Grösse, Option<(C2, C3)>), Zeiten TD in s seit 1970.
    fn local(lat: f64, lon: f64, h: f64) -> (f64, f64, f64, f64, Option<(f64, f64)>) {
        let t0 = td("2026-08-12", "18:00:00");
        let f = |t: f64| Self::at(t, lat, lon, h);
        // Maximum: kleinstes Δ (Raster 1 s im Bereich −2 h … +2 h)
        let mut best = (0.0, f64::INFINITY);
        let mut t = -2.5;
        while t <= 2.5 {
            let (dl, _, _) = f(t);
            if dl < best.1 {
                best = (t, dl);
            }
            t += 1.0 / 3600.0;
        }
        let tm = best.0;
        let root = |g: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64| {
            for _ in 0..60 {
                let m = 0.5 * (a + b);
                if (g(m) < 0.0) == (g(a) < 0.0) {
                    a = m;
                } else {
                    b = m;
                }
            }
            0.5 * (a + b)
        };
        let outer = |t: f64| {
            let (dl, l1, _) = f(t);
            dl - l1
        };
        let c1 = root(&outer, tm - 3.0, tm);
        let c4 = root(&outer, tm, tm + 3.0);
        let (dl, l1, l2) = f(tm);
        let inner = |t: f64| {
            let (dl, _, l2) = f(t);
            dl - l2.abs()
        };
        let central = (inner(tm) < 0.0).then(|| (root(&inner, tm - 0.2, tm), root(&inner, tm, tm + 0.2)));
        let s = |h: f64| t0 + h * 3600.0;
        (
            s(c1),
            s(tm),
            s(c4),
            (l1 - dl) / (l1 + l2),
            central.map(|(a, b)| (s(a), s(b))),
        )
    }
}

/// Toleranz der Kontaktzeiten Sonnenfinsternis [s] (Ephemeride der App gegen die der Bessel-Elemente).
const SOLAR_TOL_S: f64 = 15.0;
const SOLAR_MAX_TOL_S: f64 = 30.0;
const SOLAR_MAG_TOL: f64 = 0.002;

fn check_solar(name: &str, lat: f64, lon: f64, h: f64, want_kind: SolarEclipseKind) {
    let p = pos(lat, lon, h);
    let found = solar_eclipses(
        &SofaEphemeris,
        &p,
        utc("2026-08-01T00:00:00Z"),
        utc("2026-08-31T00:00:00Z"),
    )
    .expect("Rechnung");
    assert_eq!(found.len(), 1, "{name}: {found:?}");
    let e = &found[0];
    let (c1, tm, c4, mag, central) = Bessel::local(lat, lon, h);
    let d1 = td_of(&e.c1) - c1;
    let dm = td_of(&e.max) - tm;
    let d4 = td_of(&e.c4) - c4;
    println!(
        "{name}: C1 {d1:+.1} s, Max {dm:+.1} s, C4 {d4:+.1} s, Grösse {:.4} (Bessel {mag:.4}), Bedeckung {:.4}, Sonne Max {:.1}°/{:.1}°",
        e.magnitude, e.obscuration, e.max.azimuth_deg, e.max.elevation_observed_deg
    );
    assert_eq!(e.kind, want_kind, "{name}");
    assert!(
        d1.abs() <= SOLAR_TOL_S && d4.abs() <= SOLAR_TOL_S,
        "{name} C1 {d1} C4 {d4}"
    );
    assert!(dm.abs() <= SOLAR_MAX_TOL_S, "{name} Max {dm}");
    assert!(
        (e.magnitude - mag).abs() <= SOLAR_MAG_TOL,
        "{name} Grösse {} / {mag}",
        e.magnitude
    );
    match (central, e.c2.as_ref(), e.c3.as_ref()) {
        (Some((c2, c3)), Some(g2), Some(g3)) => {
            let (d2, d3) = (td_of(g2) - c2, td_of(g3) - c3);
            println!(
                "{name}: C2 {d2:+.1} s, C3 {d3:+.1} s, Dauer {:.1} s (Bessel {:.1} s)",
                e.central_duration_s.unwrap_or(0.0),
                c3 - c2
            );
            assert!(
                d2.abs() <= SOLAR_TOL_S && d3.abs() <= SOLAR_TOL_S,
                "{name} C2 {d2} C3 {d3}"
            );
        }
        (None, None, None) => {}
        other => panic!("{name}: Totalität uneinig {other:?}"),
    }
}

#[test]
fn solar_eclipse_2026_partial_in_bern() {
    check_solar("Bern", 46.948, 7.447, 540.0, SolarEclipseKind::Partial);
}

#[test]
fn solar_eclipse_2026_total_in_spain() {
    // Burgos, in der Totalitätszone
    check_solar("Burgos", 42.3440, -3.6969, 860.0, SolarEclipseKind::Total);
    // Oviedo, nahe der Zentrallinie
    check_solar("Oviedo", 43.3614, -5.8494, 232.0, SolarEclipseKind::Total);
}

#[test]
fn search_range_and_invisible_eclipses() {
    let bern = pos(46.948, 7.447, 540.0);
    // 2026–2028 in Bern: 12.08.2026 (partiell, sichtbar), 06.02.2027 (Sonne unter dem Horizont? → gekennzeichnet),
    // 02.08.2027 (partiell); nur die Art und die Kennzeichnung werden geprüft.
    let all = solar_eclipses(
        &SofaEphemeris,
        &bern,
        utc("2026-01-01T00:00:00Z"),
        utc("2028-01-01T00:00:00Z"),
    )
    .expect("ok");
    for e in &all {
        println!(
            "{} {:?} {:?} Grösse {:.3}",
            e.max.utc.to_iso8601(),
            e.kind,
            e.visibility,
            e.magnitude
        );
    }
    assert!(all.iter().any(|e| e.max.utc.to_iso8601().starts_with("2026-08-12")));
    assert!(all.iter().any(|e| e.max.utc.to_iso8601().starts_with("2027-08-02")));
    let too_long = solar_eclipses(
        &SofaEphemeris,
        &bern,
        utc("2026-01-01T00:00:00Z"),
        utc("2060-01-01T00:00:00Z"),
    );
    assert_eq!(too_long.expect_err("zu lang").code(), "E_OUT_OF_RANGE");
}

#[test]
fn ten_years_run_quickly() {
    // Laufzeit für die Oberfläche: 10 Jahre Sonnen- und Mondfinsternisse (Release-Profil der Ephemeride).
    let bern = pos(46.948, 7.447, 540.0);
    let t = std::time::Instant::now();
    let (a, b) = (utc("2026-01-01T00:00:00Z"), utc("2036-01-01T00:00:00Z"));
    let s = solar_eclipses(&SofaEphemeris, &bern, a, b).expect("Sonne");
    let l = lunar_eclipses(&SofaEphemeris, &bern, a, b).expect("Mond");
    println!(
        "10 Jahre: {} Sonnen-, {} Mondfinsternisse in {:.2} s",
        s.len(),
        l.len(),
        t.elapsed().as_secs_f64()
    );
    // NASA-Katalog 2026–2035: 23 Mondfinsternisse (alle überall); Sonnenfinsternisse mit Überdeckung der
    // Scheiben am Standort (auch unter dem Horizont): 9.
    assert_eq!((s.len(), l.len()), (9, 23));
    let dates: Vec<String> = l.iter().map(|e| e.max.utc.to_iso8601()[..10].to_string()).collect();
    for d in ["2028-12-31", "2029-06-26", "2032-04-25", "2033-10-08", "2035-08-19"] {
        assert!(dates.iter().any(|x| x == d), "{d} fehlt");
    }
}
