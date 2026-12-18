//! Besondere Mondkonstellationen (AST-007, P4 Etappe 5, ADR-0033).
//!
//! | Ereignis | Festlegung | Suche |
//! |---|---|---|
//! | Supermond / Super-Neumond | Voll- bzw. Neumond mit geozentrischem Abstand ≤ 360 000 km | Phasen auf 1 s |
//! | Minimond / Mini-Neumond | Voll- bzw. Neumond mit Abstand ≥ 405 000 km | Phasen auf 1 s |
//! | Blue Moon (Kalendermonat) | zweiter Vollmond im selben Kalendermonat der gewählten Zeitzone | – |
//! | Blue Moon (Jahreszeit) | dritter von vier Vollmonden zwischen zwei Tagundnachtgleichen/Sonnenwenden | Sonnenlänge 0/90/180/270° auf 1 s |
//! | junge Sichel | Sonnenuntergänge bis 48 h nach Neumond | Sonnenuntergang (Oberrand, Standardrefraktion) auf 1 s |
//! | alte Sichel | Sonnenaufgänge bis 48 h vor Neumond | ebenso |
//! | Mond bei Plejaden, Regulus, Spica, Antares | engster topozentrischer Abstand ≤ 3° | Abstand im Schritt 2 h, Minimum auf 1 s |
//! | Bedeckung | Abstand < Halbmesser des Mondes am Standort | Ein- und Austritt auf 0,1 s |
//!
//! Sternörter: Hipparcos (ESA 1997) mit Eigenbewegung; Mond: volle scheinbare Kette aus [`crate::topocentric`].

use crate::ephemeris::{Body, Ephemeris};
use crate::events::{check_span, geocentric, lunar_phases, moon_illumination, roots, LunarPhase};
use crate::stars::{CatalogStar, StarFrame, MAS_TO_RAD};
use crate::topocentric::{apparent_topocentric, EarthOrientation};
use pp_core::coords::GeodeticPosition;
use pp_core::time::{TimeZoneId, UtcInstant};
use pp_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

/// Supermond: Abstand höchstens [km].
pub const SUPERMOON_MAX_KM: f64 = 360_000.0;
/// Minimond: Abstand mindestens [km].
pub const MINIMOON_MIN_KM: f64 = 405_000.0;
/// Sichel bis zu diesem Mondalter [h].
pub const CRESCENT_MAX_AGE_H: f64 = 48.0;
/// Mondnähe bis zu diesem Abstand [°].
pub const CLOSE_APPROACH_DEG: f64 = 3.0;

/// Ein Stern für Mondnähe und Bedeckungen.
#[derive(Debug, Clone, Copy)]
pub struct MoonStar {
    /// Stabiler Bezeichner.
    pub id: &'static str,
    /// Anzeigename.
    pub name: &'static str,
    /// Hipparcos-Nummer.
    pub hip: u32,
    star: CatalogStar,
}

const fn hip(id: &'static str, name: &'static str, hip: u32, ra: f64, dec: f64, pm_ra: f64, pm_dec: f64) -> MoonStar {
    MoonStar {
        id,
        name,
        hip,
        star: CatalogStar {
            ra_rad: ra * std::f64::consts::PI / 180.0,
            dec_rad: dec * std::f64::consts::PI / 180.0,
            pm_ra_cos_dec_rad_per_year: pm_ra * MAS_TO_RAD,
            pm_dec_rad_per_year: pm_dec * MAS_TO_RAD,
            epoch_jyear: crate::stars::HIPPARCOS_EPOCH_JYEAR,
        },
    }
}

/// Plejaden (Alkyone), Regulus, Spica, Antares – Hipparcos-Hauptkatalog (Epoche J1991.25, ICRS).
pub const MOON_STARS: [MoonStar; 4] = [
    hip(
        "pleiades",
        "Plejaden (Alkyone)",
        17702,
        56.871_100_65,
        24.105_241_93,
        19.35,
        -43.11,
    ),
    hip(
        "regulus",
        "Regulus",
        49669,
        152.093_580_75,
        11.967_195_13,
        -249.40,
        4.91,
    ),
    hip("spica", "Spica", 65474, 201.298_352_3, -11.161_244_91, -42.50, -31.73),
    hip(
        "antares",
        "Antares",
        80763,
        247.351_948_04,
        -26.431_946_08,
        -10.16,
        -23.21,
    ),
];

/// Art der Konstellation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MoonSpecialKind {
    /// Vollmond mit Abstand ≤ 360 000 km.
    Supermoon,
    /// Vollmond mit Abstand ≥ 405 000 km.
    Minimoon,
    /// Neumond mit Abstand ≤ 360 000 km.
    SuperNewMoon,
    /// Neumond mit Abstand ≥ 405 000 km.
    MiniNewMoon,
    /// Zweiter Vollmond im Kalendermonat.
    BlueMoonMonthly,
    /// Dritter von vier Vollmonden einer Jahreszeit.
    BlueMoonSeasonal,
    /// Junge Sichel am Abend (Sonnenuntergang bis 48 h nach Neumond).
    YoungCrescent,
    /// Alte Sichel am Morgen (Sonnenaufgang bis 48 h vor Neumond).
    OldCrescent,
    /// Mond nahe bei einem Stern (≤ 3°).
    StarApproach,
    /// Bedeckung eines Sterns durch den Mond am Standort.
    StarOccultation,
}

/// Eine besondere Konstellation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoonSpecial {
    /// Art.
    pub kind: MoonSpecialKind,
    /// Zeitpunkt (Phase, Sonnenuntergang/-aufgang, engster Abstand).
    pub utc: UtcInstant,
    /// Geozentrischer Abstand des Mondes [km].
    pub distance_km: f64,
    /// Stern (Mondnähe, Bedeckung).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub star: Option<String>,
    /// Engster Abstand am Standort [°] (Stern).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub separation_deg: Option<f64>,
    /// Bedeckung: Verschwinden am Mondrand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disappearance: Option<UtcInstant>,
    /// Bedeckung: Wiedererscheinen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reappearance: Option<UtcInstant>,
    /// Mondalter seit/bis Neumond [h] (Sichel; negativ = vor Neumond).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_h: Option<f64>,
    /// Mondhöhe am Standort ohne Refraktion [°].
    pub moon_elevation_deg: f64,
    /// Azimut des Mondes [°].
    pub moon_azimuth_deg: f64,
    /// Sonnenhöhe ohne Refraktion [°].
    pub sun_elevation_deg: f64,
    /// Beleuchteter Anteil (0–1).
    pub illuminated_fraction: f64,
    /// Winkelabstand Mond–Sonne [°].
    pub elongation_deg: f64,
    /// Bezugsereignis (Vollmond bzw. Neumond) für Blue Moon und Sichel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<UtcInstant>,
}

fn at(t: f64) -> CoreResult<UtcInstant> {
    UtcInstant::from_unix_seconds(t)
}

fn base(
    ephemeris: &impl Ephemeris,
    observer: &GeodeticPosition,
    kind: MoonSpecialKind,
    t: f64,
) -> CoreResult<MoonSpecial> {
    let utc = at(t)?;
    let eop = EarthOrientation::default();
    let moon = apparent_topocentric(ephemeris, Body::Moon, observer, utc, eop)?.value;
    let sun = apparent_topocentric(ephemeris, Body::Sun, observer, utc, eop)?.value;
    let ill = moon_illumination(ephemeris, observer, utc)?;
    Ok(MoonSpecial {
        kind,
        utc,
        distance_km: geocentric(ephemeris, Body::Moon, t)?.1,
        star: None,
        separation_deg: None,
        disappearance: None,
        reappearance: None,
        age_h: None,
        moon_elevation_deg: moon.elevation_airless.degrees(),
        moon_azimuth_deg: moon.azimuth.degrees(),
        sun_elevation_deg: sun.elevation_airless.degrees(),
        illuminated_fraction: ill.illuminated_fraction,
        elongation_deg: ill.elongation_deg,
        reference: None,
    })
}

/// (Jahr, Monat) einer Ortszeit, aus Unix-Sekunden mit Zeitzonenversatz (Algorithmus «civil_from_days»).
fn local_year_month(t: f64, zone: TimeZoneId) -> CoreResult<(i64, u32)> {
    let local = t + f64::from(zone.utc_offset_seconds(at(t)?));
    let z = (local / 86_400.0).floor() as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    Ok((y, m))
}

/// Welche Gruppen gesucht werden.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MoonSpecialOptions {
    /// Super-/Minimond, Super-/Mini-Neumond.
    pub distance: bool,
    /// Blue Moon (Kalendermonat und Jahreszeit).
    pub blue_moon: bool,
    /// Junge und alte Sichel.
    pub crescent: bool,
    /// Mondnähe und Bedeckungen der Sterne.
    pub stars: bool,
}

impl Default for MoonSpecialOptions {
    fn default() -> Self {
        MoonSpecialOptions {
            distance: true,
            blue_moon: true,
            crescent: true,
            stars: true,
        }
    }
}

/// Besondere Mondkonstellationen im Zeitfenster (höchstens 400 Tage). `zone` bestimmt den Kalendermonat für den
/// Blue Moon.
pub fn moon_specials(
    ephemeris: &impl Ephemeris,
    observer: &GeodeticPosition,
    from: UtcInstant,
    to: UtcInstant,
    zone: TimeZoneId,
    options: MoonSpecialOptions,
) -> CoreResult<Vec<MoonSpecial>> {
    let (a, b) = check_span(from, to, 3600.0)?;
    // Phasen mit Rand: für Blue Moon und Jahreszeiten den ganzen Monat bzw. die ganze Jahreszeit sehen.
    let margin = 100.0 * 86_400.0;
    let mut phases = Vec::new();
    let mut c = a - margin;
    while c < b + margin {
        let d = (c + 300.0 * 86_400.0).min(b + margin);
        for p in lunar_phases(ephemeris, at(c)?, at(d)?)? {
            if phases
                .last()
                .is_none_or(|q: &crate::events::PhaseEvent| p.utc.unix_seconds() - q.utc.unix_seconds() > 3600.0)
            {
                phases.push(p);
            }
        }
        c = d;
    }
    let inside = |t: f64| t >= a && t <= b;
    let mut out = Vec::new();

    if options.distance {
        for p in &phases {
            let t = p.utc.unix_seconds();
            if !inside(t) || !matches!(p.phase, LunarPhase::FullMoon | LunarPhase::NewMoon) {
                continue;
            }
            let d = geocentric(ephemeris, Body::Moon, t)?.1;
            let full = p.phase == LunarPhase::FullMoon;
            let kind = if d <= SUPERMOON_MAX_KM {
                Some(if full {
                    MoonSpecialKind::Supermoon
                } else {
                    MoonSpecialKind::SuperNewMoon
                })
            } else if d >= MINIMOON_MIN_KM {
                Some(if full {
                    MoonSpecialKind::Minimoon
                } else {
                    MoonSpecialKind::MiniNewMoon
                })
            } else {
                None
            };
            if let Some(k) = kind {
                out.push(base(ephemeris, observer, k, t)?);
            }
        }
    }

    let fulls: Vec<f64> = phases
        .iter()
        .filter(|p| p.phase == LunarPhase::FullMoon)
        .map(|p| p.utc.unix_seconds())
        .collect();
    if options.blue_moon {
        for w in fulls.windows(2) {
            if inside(w[1]) && local_year_month(w[0], zone)? == local_year_month(w[1], zone)? {
                let mut e = base(ephemeris, observer, MoonSpecialKind::BlueMoonMonthly, w[1])?;
                e.reference = Some(at(w[0])?);
                out.push(e);
            }
        }
        // Jahreszeiten: Sonnenlänge (scheinbar, Ekliptik des Datums) 0°, 90°, 180°, 270°.
        let mut season = |t: f64| -> CoreResult<f64> {
            let l = geocentric(ephemeris, Body::Sun, t)?.0;
            Ok(((l + 45.0).rem_euclid(90.0)) - 45.0)
        };
        let starts: Vec<f64> = roots(a - margin, b + margin, 86_400.0, &mut season)?
            .into_iter()
            .filter(|(_, rising)| *rising)
            .map(|(t, _)| t)
            .collect();
        for s in starts.windows(2) {
            let inner: Vec<f64> = fulls.iter().copied().filter(|&t| t >= s[0] && t < s[1]).collect();
            if inner.len() == 4 && inside(inner[2]) {
                let mut e = base(ephemeris, observer, MoonSpecialKind::BlueMoonSeasonal, inner[2])?;
                e.reference = Some(at(s[0])?);
                out.push(e);
            }
        }
    }

    if options.crescent {
        let mut sun_limb = |t: f64| -> CoreResult<f64> {
            let s = apparent_topocentric(ephemeris, Body::Sun, observer, at(t)?, EarthOrientation::default())?.value;
            Ok(s.elevation_airless.degrees() + 0.833)
        };
        let window = CRESCENT_MAX_AGE_H * 3600.0;
        for p in phases.iter().filter(|p| p.phase == LunarPhase::NewMoon) {
            let n = p.utc.unix_seconds();
            for (t, rising) in roots(n, n + window, 600.0, &mut sun_limb)? {
                if !rising && inside(t) {
                    let mut e = base(ephemeris, observer, MoonSpecialKind::YoungCrescent, t)?;
                    e.age_h = Some((t - n) / 3600.0);
                    e.reference = Some(p.utc);
                    out.push(e);
                }
            }
            for (t, rising) in roots(n - window, n, 600.0, &mut sun_limb)? {
                if rising && inside(t) {
                    let mut e = base(ephemeris, observer, MoonSpecialKind::OldCrescent, t)?;
                    e.age_h = Some((t - n) / 3600.0);
                    e.reference = Some(p.utc);
                    out.push(e);
                }
            }
        }
    }

    if options.stars {
        out.extend(star_events(ephemeris, observer, a, b)?);
    }
    out.sort_by(|x, y| x.utc.unix_seconds().total_cmp(&y.utc.unix_seconds()));
    Ok(out)
}

/// Abstand [°] Mond – Stern am Standort und Halbmesser des Mondes [°].
fn moon_star(
    ephemeris: &impl Ephemeris,
    observer: &GeodeticPosition,
    star: &MoonStar,
    t: f64,
) -> CoreResult<(f64, f64)> {
    let utc = at(t)?;
    let m = apparent_topocentric(ephemeris, Body::Moon, observer, utc, EarthOrientation::default())?.value;
    let (frame, _) = StarFrame::topocentric(ephemeris, observer, utc, EarthOrientation::default())?;
    let (az, el) = frame.horizontal(&star.star);
    Ok((
        sky_angle(
            m.azimuth.radians(),
            m.elevation_airless.radians(),
            az.radians(),
            el.radians(),
        ),
        m.angular_diameter.degrees() / 2.0,
    ))
}

/// Winkelabstand [°] zweier Richtungen in Azimut/Höhe [rad].
fn sky_angle(a1: f64, e1: f64, a2: f64, e2: f64) -> f64 {
    let c = e1.sin() * e2.sin() + e1.cos() * e2.cos() * (a1 - a2).cos();
    let s = ((e2.cos() * (a1 - a2).sin()).powi(2)
        + (e1.cos() * e2.sin() - e1.sin() * e2.cos() * (a1 - a2).cos()).powi(2))
    .sqrt();
    s.atan2(c).to_degrees()
}

fn star_events(
    ephemeris: &impl Ephemeris,
    observer: &GeodeticPosition,
    a: f64,
    b: f64,
) -> CoreResult<Vec<MoonSpecial>> {
    // Abtastung alle 2 h (Mond und Sternrahmen einmal je Zeitpunkt für alle Sterne); der Abstand ändert sich um
    // höchstens 0,75°/h, ein Minimum ≤ 3° liegt also zwischen zwei Stützpunkten mit Abstand < 4,5°.
    const STEP: f64 = 7200.0;
    let n = ((b - a) / STEP).ceil() as usize;
    let ts: Vec<f64> = (0..=n).map(|i| (a + i as f64 * STEP).min(b)).collect();
    let mut table = vec![Vec::with_capacity(ts.len()); MOON_STARS.len()];
    for &t in &ts {
        let utc = at(t)?;
        let m = apparent_topocentric(ephemeris, Body::Moon, observer, utc, EarthOrientation::default())?.value;
        let (frame, _) = StarFrame::topocentric(ephemeris, observer, utc, EarthOrientation::default())?;
        for (k, star) in MOON_STARS.iter().enumerate() {
            let (az, el) = frame.horizontal(&star.star);
            table[k].push(sky_angle(
                m.azimuth.radians(),
                m.elevation_airless.radians(),
                az.radians(),
                el.radians(),
            ));
        }
    }
    let mut out = Vec::new();
    for (k, star) in MOON_STARS.iter().enumerate() {
        let f = |t: f64| moon_star(ephemeris, observer, star, t).map(|v| v.0);
        let vs = &table[k];
        for i in 1..ts.len().saturating_sub(1) {
            if !(vs[i] <= vs[i - 1] && vs[i] < vs[i + 1] && vs[i] < CLOSE_APPROACH_DEG + 1.5) {
                continue;
            }
            // Goldener Schnitt auf 1 s.
            let g = (5f64.sqrt() - 1.0) / 2.0;
            let (mut lo, mut hi) = (ts[i - 1], ts[i + 1]);
            let mut c = hi - g * (hi - lo);
            let mut d = lo + g * (hi - lo);
            let (mut fc, mut fd) = (f(c)?, f(d)?);
            while hi - lo > 1.0 {
                if fc < fd {
                    hi = d;
                    d = c;
                    fd = fc;
                    c = hi - g * (hi - lo);
                    fc = f(c)?;
                } else {
                    lo = c;
                    c = d;
                    fc = fd;
                    d = lo + g * (hi - lo);
                    fd = f(d)?;
                }
            }
            let tm = 0.5 * (lo + hi);
            let (sep, radius) = moon_star(ephemeris, observer, star, tm)?;
            if sep > CLOSE_APPROACH_DEG || tm < a || tm > b {
                continue;
            }
            let occult = sep < radius;
            let mut e = base(
                ephemeris,
                observer,
                if occult {
                    MoonSpecialKind::StarOccultation
                } else {
                    MoonSpecialKind::StarApproach
                },
                tm,
            )?;
            e.star = Some(star.name.into());
            e.separation_deg = Some(sep);
            if occult {
                let mut edge = |t: f64| moon_star(ephemeris, observer, star, t).map(|(s, r)| s - r);
                let bis = |lo: f64, hi: f64, h: &mut dyn FnMut(f64) -> CoreResult<f64>| -> CoreResult<f64> {
                    let (mut lo, mut hi) = (lo, hi);
                    let neg_lo = h(lo)? < 0.0;
                    while hi - lo > 0.1 {
                        let m = 0.5 * (lo + hi);
                        if (h(m)? < 0.0) == neg_lo {
                            lo = m;
                        } else {
                            hi = m;
                        }
                    }
                    Ok(0.5 * (lo + hi))
                };
                // Eine Bedeckung dauert höchstens rund 1,5 h.
                e.disappearance = Some(at(bis(tm - 2.0 * 3600.0, tm, &mut edge)?)?);
                e.reappearance = Some(at(bis(tm, tm + 2.0 * 3600.0, &mut edge)?)?);
            }
            out.push(e);
        }
    }
    Ok(out)
}

/// Abstand [°] Mond – Stern und Halbmesser des Mondes [°] am Standort (für Prüfungen).
pub fn moon_star_separation(
    ephemeris: &impl Ephemeris,
    observer: &GeodeticPosition,
    star_id: &str,
    utc: UtcInstant,
) -> CoreResult<(f64, f64)> {
    let star = MOON_STARS
        .iter()
        .find(|s| s.id == star_id)
        .ok_or(CoreError::ValueOutOfRange {
            field: "star",
            reason: "unbekannter Stern",
        })?;
    moon_star(ephemeris, observer, star, utc.unix_seconds())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_month_follows_the_zone() {
        let zone = TimeZoneId::parse("Europe/Zurich").expect("zone");
        // 2026-05-31T23:30Z ist in Zürich schon der 1. Juni.
        let t = UtcInstant::parse_iso8601("2026-05-31T23:30:00Z")
            .expect("t")
            .unix_seconds();
        assert_eq!(local_year_month(t, zone).expect("m"), (2026, 6));
        let t = UtcInstant::parse_iso8601("2024-02-29T12:00:00Z")
            .expect("t")
            .unix_seconds();
        assert_eq!(local_year_month(t, zone).expect("m"), (2024, 2));
    }
}
