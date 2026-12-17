//! Sonnen- und Mondfinsternisse (VIS-004, P3 Etappe 7, ADR-0024), selbst gerechnet aus der Ephemeride.
//!
//! * **Sonnenfinsternis am Standort:** topozentrischer Abstand der Mittelpunkte von Sonne und Mond gegen die
//!   Summe bzw. Differenz der Halbmesser. Kontakte C1–C4, Maximum, Grösse (Anteil des Sonnendurchmessers) und
//!   Bedeckungsgrad (Anteil der Fläche). Mondradius wie bei der NASA: k = 0,2724880 für die äusseren Kontakte,
//!   k = 0,272281 für die inneren (Totalität/Ringförmigkeit).
//! * **Mondfinsternis:** geozentrisch (überall gleich), Erdschatten nach Danjon (Erdradius um 1/85 vergrössert,
//!   Abplattung 0,99834). Kontakte P1, U1, U2, Maximum, U3, U4, P4, Grösse im Kern- und Halbschatten. Am Standort
//!   kommt die Höhe des Mondes zu jedem Kontakt dazu.
//!
//! Zeiten in UTC; gegen veröffentlichte Werte (Espenak, in TD) wird in den Tests mit TT − UTC verglichen.

use crate::ephemeris::{Body, Ephemeris};
use crate::refraction::apparent_elevation;
use crate::topocentric::{EarthOrientation, ObserverFrame, AU_M};
use crate::vector::{dot, norm, sub, unit, V3};
use pp_core::coords::GeodeticPosition;
use pp_core::time::{time_scales, UtcInstant};
use pp_core::units::Angle;
use pp_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

/// Äquatorradius der Erde [m] (WGS84).
const EARTH_RADIUS_M: f64 = 6_378_137.0;
/// Sonnenradius [m] (IAU 2015 B3).
const SUN_RADIUS_M: f64 = 695_700_000.0;
/// Mondradius für äussere Kontakte (k = 0,2724880 Erdradien, NASA/Espenak).
const MOON_K_OUTER: f64 = 0.272_488_0;
/// Mondradius für innere Kontakte (k = 0,272281).
const MOON_K_INNER: f64 = 0.272_281;
/// Danjon: Vergrösserung des Erdradius für die Atmosphäre.
const DANJON_ENLARGEMENT: f64 = 1.0 + 1.0 / 85.0;
/// Abplattung im Erdschatten (mittlerer Radius in Richtung des Mondes).
const SHADOW_FLATTENING: f64 = 0.998_340;
/// Längster Suchzeitraum [Jahre].
pub const MAX_SEARCH_YEARS: f64 = 30.0;
/// Genauigkeit der Kontaktzeiten [s].
const CONTACT_TOLERANCE_S: f64 = 0.2;
/// Halbe Breite des Suchfensters um Neu-/Vollmond [s]: das Maximum am Standort liegt höchstens rund 2,5 h vom
/// geozentrischen Neu-/Vollmond entfernt.
const SEARCH_HALF_S: f64 = 4.0 * 3600.0;
/// Abtastschritt in diesem Fenster [s]; der Abstand ist dort glatt (ein Minimum).
const SEARCH_STEP_S: f64 = 600.0;
/// Geozentrischer Abstand Sonne–Mond bei Neumond, ab dem es nirgends eine Sonnenfinsternis gibt [rad] (≈ 1,6°).
const SOLAR_LIMIT_RAD: f64 = 0.028;
/// Wie [`SOLAR_LIMIT_RAD`] für den Abstand Mond–Schattenachse bei Vollmond (≈ 1,9°).
const LUNAR_LIMIT_RAD: f64 = 0.033;

/// Art einer Sonnenfinsternis am Standort.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SolarEclipseKind {
    /// Partiell.
    Partial,
    /// Ringförmig.
    Annular,
    /// Total.
    Total,
}

/// Art einer Mondfinsternis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LunarEclipseKind {
    /// Nur Halbschatten.
    Penumbral,
    /// Teilweise im Kernschatten.
    Partial,
    /// Ganz im Kernschatten.
    Total,
}

/// Sichtbarkeit am Standort.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EclipseVisibility {
    /// Körper während der ganzen Finsternis über dem Horizont.
    Full,
    /// Nur ein Teil der Finsternis über dem Horizont.
    PartlyVisible,
    /// Körper die ganze Zeit unter dem Horizont.
    NotVisible,
}

/// Ein Kontakt (oder das Maximum) mit der Lage des Körpers am Standort.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EclipseContact {
    /// Zeitpunkt (UTC).
    pub utc: UtcInstant,
    /// Azimut des Körpers (Sonne bzw. Mond) [°].
    pub azimuth_deg: f64,
    /// Höhe ohne Refraktion [°].
    pub elevation_airless_deg: f64,
    /// Beobachtete Höhe mit Standardrefraktion [°].
    pub elevation_observed_deg: f64,
}

/// Sonnenfinsternis am Standort.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SolarEclipse {
    /// Art am Standort.
    pub kind: SolarEclipseKind,
    /// Erster Kontakt.
    pub c1: EclipseContact,
    /// Beginn Totalität/Ringförmigkeit.
    pub c2: Option<EclipseContact>,
    /// Maximum.
    pub max: EclipseContact,
    /// Ende Totalität/Ringförmigkeit.
    pub c3: Option<EclipseContact>,
    /// Letzter Kontakt.
    pub c4: EclipseContact,
    /// Grösse: bedeckter Anteil des Sonnendurchmessers.
    pub magnitude: f64,
    /// Bedeckungsgrad: bedeckter Anteil der Sonnenfläche.
    pub obscuration: f64,
    /// Dauer der Totalität/Ringförmigkeit [s].
    pub central_duration_s: Option<f64>,
    /// Sichtbarkeit (Sonne über dem Horizont, beobachtete Höhe > 0°).
    pub visibility: EclipseVisibility,
}

/// Mondfinsternis (Zeiten geozentrisch, Höhen am Standort).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LunarEclipse {
    /// Art.
    pub kind: LunarEclipseKind,
    /// Eintritt in den Halbschatten.
    pub p1: EclipseContact,
    /// Eintritt in den Kernschatten.
    pub u1: Option<EclipseContact>,
    /// Beginn der Totalität.
    pub u2: Option<EclipseContact>,
    /// Maximum.
    pub max: EclipseContact,
    /// Ende der Totalität.
    pub u3: Option<EclipseContact>,
    /// Austritt aus dem Kernschatten.
    pub u4: Option<EclipseContact>,
    /// Austritt aus dem Halbschatten.
    pub p4: EclipseContact,
    /// Grösse im Kernschatten (Anteil des Monddurchmessers; < 0 = nur Halbschatten).
    pub umbral_magnitude: f64,
    /// Grösse im Halbschatten.
    pub penumbral_magnitude: f64,
    /// Sichtbarkeit (Mond über dem Horizont, beobachtete Höhe > 0°).
    pub visibility: EclipseVisibility,
}

/// Erdschatten am Ort des Mondes, wie ihn der Beobachter sieht (für den Sucher).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LunarShadow {
    /// Azimut der Schattenmitte [°].
    pub azimuth_deg: f64,
    /// Höhe der Schattenmitte ohne Refraktion [°].
    pub elevation_airless_deg: f64,
    /// Radius des Kernschattens [°].
    pub umbra_radius_deg: f64,
    /// Radius des Halbschattens [°].
    pub penumbra_radius_deg: f64,
    /// Grösse im Kernschatten zu diesem Zeitpunkt.
    pub umbral_magnitude: f64,
    /// Grösse im Halbschatten zu diesem Zeitpunkt.
    pub penumbral_magnitude: f64,
}

fn tt_of(t: f64) -> CoreResult<(f64, f64)> {
    let ts = time_scales(UtcInstant::from_unix_seconds(t)?, None)?;
    Ok((2_451_545.0, ts.value.jd_tt - 2_451_545.0))
}

/// Geozentrische Vektoren [au] zur Zeit t: Mond (geometrisch) und Sonne in ihrer scheinbaren Richtung
/// (Lichtlaufzeit und jährliche Aberration), denn im Bezugssystem der Erde kommt das Licht – und damit die
/// Schattenachse – aus dieser Richtung (Verschiebung ≈ 20″ gegenüber der geometrischen Richtung).
fn geocentric_vectors(eph: &impl Ephemeris, t: f64) -> CoreResult<(V3, V3)> {
    let tt = tt_of(t)?;
    let earth = eph.earth(tt)?.barycentric_position_au;
    let moon = sub(eph.barycentric_position_au(Body::Moon, tt)?, earth);
    let frame = ObserverFrame::geocentric(eph, UtcInstant::from_unix_seconds(t)?)?;
    let sun = frame.sight(eph, Body::Sun)?;
    Ok((moon, crate::vector::scale(sun.apparent, sun.distance_au)))
}

fn angle(a: V3, b: V3) -> f64 {
    // Robust auch für kleine Winkel.
    let (a, b) = (unit(a), unit(b));
    let c = dot(a, b);
    let s = norm(crate::vector::cross(a, b));
    s.atan2(c)
}

/// Geometrie des Erdschattens: Abstand Mond–Achse, Radien Kern/Halbschatten, Mondhalbmesser [rad].
struct Shadow {
    d: f64,
    umbra: f64,
    penumbra: f64,
    moon: f64,
    moon_dir: V3,
    axis: V3,
}

fn shadow(eph: &impl Ephemeris, t: f64) -> CoreResult<Shadow> {
    let (moon, sun) = geocentric_vectors(eph, t)?;
    let (dm, ds) = (norm(moon) * AU_M, norm(sun) * AU_M);
    let pi_m = (EARTH_RADIUS_M / dm).asin();
    let pi_s = (EARTH_RADIUS_M / ds).asin();
    let s_s = (SUN_RADIUS_M / ds).asin();
    let s_m = (MOON_K_OUTER * EARTH_RADIUS_M / dm).asin();
    let pi_eff = DANJON_ENLARGEMENT * SHADOW_FLATTENING * pi_m;
    let axis = crate::vector::scale(sun, -1.0);
    Ok(Shadow {
        d: angle(moon, axis),
        umbra: pi_eff + pi_s - s_s,
        penumbra: pi_eff + pi_s + s_s,
        moon: s_m,
        moon_dir: unit(moon),
        axis: unit(axis),
    })
}

/// Lage eines Körpers am Standort (Azimut, Höhe ohne und mit Refraktion).
fn body_at(eph: &impl Ephemeris, observer: &GeodeticPosition, body: Body, t: f64) -> CoreResult<EclipseContact> {
    let utc = UtcInstant::from_unix_seconds(t)?;
    let frame = ObserverFrame::topocentric(eph, observer, utc, EarthOrientation::default(), &mut Vec::new())?;
    let (az, el) = frame.horizontal(frame.sight(eph, body)?.apparent);
    Ok(contact(utc, az.degrees(), el.degrees()))
}

fn contact(utc: UtcInstant, az: f64, el: f64) -> EclipseContact {
    EclipseContact {
        utc,
        azimuth_deg: az,
        elevation_airless_deg: el,
        elevation_observed_deg: apparent_elevation(Angle::from_degrees(el)).degrees(),
    }
}

/// Minimum von `f` in `[a, b]` (Abtasten, dann Goldener Schnitt).
fn minimize(a: f64, b: f64, f: &mut dyn FnMut(f64) -> CoreResult<f64>) -> CoreResult<(f64, f64)> {
    minimize_with(a, b, SEARCH_STEP_S, CONTACT_TOLERANCE_S, f)
}

/// Minimum von `f` in `[a, b]`: Abtasten mit `step`, dann Goldener Schnitt bis `tol` [s].
fn minimize_with(
    a: f64,
    b: f64,
    step: f64,
    tol: f64,
    f: &mut dyn FnMut(f64) -> CoreResult<f64>,
) -> CoreResult<(f64, f64)> {
    let mut best = (a, f(a)?);
    let mut t = a;
    while t < b {
        t = (t + step).min(b);
        let v = f(t)?;
        if v < best.1 {
            best = (t, v);
        }
    }
    let (mut lo, mut hi) = ((best.0 - step).max(a), (best.0 + step).min(b));
    let g = 0.5 * (5f64.sqrt() - 1.0);
    let (mut x1, mut x2) = (hi - g * (hi - lo), lo + g * (hi - lo));
    let (mut f1, mut f2) = (f(x1)?, f(x2)?);
    while hi - lo > tol {
        if f1 < f2 {
            hi = x2;
            x2 = x1;
            f2 = f1;
            x1 = hi - g * (hi - lo);
            f1 = f(x1)?;
        } else {
            lo = x1;
            x1 = x2;
            f1 = f2;
            x2 = lo + g * (hi - lo);
            f2 = f(x2)?;
        }
    }
    let tm = 0.5 * (lo + hi);
    Ok((tm, f(tm)?))
}

/// Nullstelle von `f` zwischen `a` (f < 0 oder > 0) und `b` (anderes Vorzeichen), Bisektion.
fn bisect(mut a: f64, mut b: f64, f: &mut dyn FnMut(f64) -> CoreResult<f64>) -> CoreResult<f64> {
    let fa = f(a)?;
    while (b - a).abs() > CONTACT_TOLERANCE_S {
        let m = 0.5 * (a + b);
        let fm = f(m)?;
        if (fm < 0.0) == (fa < 0.0) {
            a = m;
        } else {
            b = m;
        }
    }
    Ok(0.5 * (a + b))
}

/// Kontakte einer Funktion `g`, die beim Maximum `tm` negativ ist: letzte Nullstelle davor, erste danach.
fn contacts_around(tm: f64, g: &mut dyn FnMut(f64) -> CoreResult<f64>) -> CoreResult<Option<(f64, f64)>> {
    if g(tm)? >= 0.0 {
        return Ok(None);
    }
    let mut find = |dir: f64| -> CoreResult<Option<f64>> {
        let mut t = tm;
        for _ in 0..((SEARCH_HALF_S * 1.5 / SEARCH_STEP_S) as usize) {
            let next = t + dir * SEARCH_STEP_S;
            if g(next)? >= 0.0 {
                return Ok(Some(bisect(t, next, g)?));
            }
            t = next;
        }
        Ok(None)
    };
    Ok(match (find(-1.0)?, find(1.0)?) {
        (Some(a), Some(b)) => Some((a, b)),
        _ => None,
    })
}

fn check_range(from: UtcInstant, to: UtcInstant) -> CoreResult<(f64, f64)> {
    let (a, b) = (from.unix_seconds(), to.unix_seconds());
    if b <= a || b - a > MAX_SEARCH_YEARS * 365.25 * 86_400.0 {
        return Err(CoreError::ValueOutOfRange {
            field: "timeWindow",
            reason: "Ende muss nach dem Anfang liegen, höchstens 30 Jahre",
        });
    }
    Ok((a, b))
}

/// Zeitpunkte des kleinsten geozentrischen Winkels Mond–Sonne (Neumond, `full = false`) bzw. Mond–Gegensonne
/// (Vollmond) im Zeitraum. Startwert ist die mittlere Phase (Meeus, Kap. 49; weicht höchstens rund 15 h ab),
/// dann Abtasten ±24 h und Goldener Schnitt mit den geometrischen Vektoren der Ephemeride. Das Minimum liegt
/// nahe am Maximum einer Finsternis und ist die Mitte des Suchfensters.
fn syzygies(eph: &impl Ephemeris, a: f64, b: f64, full: bool) -> CoreResult<Vec<f64>> {
    const SYNODIC_D: f64 = 29.530_588_861;
    const JD_UNIX: f64 = 2_440_587.5;
    let sign = if full { -1.0 } else { 1.0 };
    let mut f = |t: f64| -> CoreResult<f64> {
        // TT ≈ UTC + 69 s genügt für den Startwert; die Feinsuche nimmt die echte Zeitskala.
        let tt = tt_of(t)?;
        let earth = eph.earth(tt)?.barycentric_position_au;
        let moon = sub(eph.barycentric_position_au(Body::Moon, tt)?, earth);
        let sun = sub(eph.barycentric_position_au(Body::Sun, tt)?, earth);
        Ok(angle(moon, crate::vector::scale(sun, sign)))
    };
    let jd = |t: f64| t / 86_400.0 + JD_UNIX;
    let mut k = ((jd(a) - 2_451_550.097_66) / SYNODIC_D).floor() - 1.0;
    if full {
        k += 0.5;
    }
    let mut out = Vec::new();
    loop {
        let mean = (2_451_550.097_66 + SYNODIC_D * k - JD_UNIX) * 86_400.0 - 69.0;
        k += 1.0;
        if mean > b + 86_400.0 {
            break;
        }
        if mean < a - 86_400.0 {
            continue;
        }
        let (t, _) = minimize_with(mean - 86_400.0, mean + 86_400.0, 3.0 * 3600.0, 60.0, &mut f)?;
        if (a - SEARCH_HALF_S..=b + SEARCH_HALF_S).contains(&t) {
            out.push(t);
        }
    }
    Ok(out)
}

fn visibility(elevations: &[f64]) -> EclipseVisibility {
    let up = elevations.iter().filter(|e| **e > 0.0).count();
    if up == elevations.len() {
        EclipseVisibility::Full
    } else if up > 0 {
        EclipseVisibility::PartlyVisible
    } else {
        EclipseVisibility::NotVisible
    }
}

/// Topozentrische Lage von Sonne und Mond: (Abstand, Sonnenhalbmesser, Mondhalbmesser aussen, innen) [rad].
fn solar_geometry(eph: &impl Ephemeris, observer: &GeodeticPosition, t: f64) -> CoreResult<[f64; 4]> {
    let utc = UtcInstant::from_unix_seconds(t)?;
    let frame = ObserverFrame::topocentric(eph, observer, utc, EarthOrientation::default(), &mut Vec::new())?;
    let sun = frame.sight(eph, Body::Sun)?;
    let moon = frame.sight(eph, Body::Moon)?;
    let (ds, dm) = (sun.distance_au * AU_M, moon.distance_au * AU_M);
    Ok([
        angle(sun.apparent, moon.apparent),
        (SUN_RADIUS_M / ds).asin(),
        (MOON_K_OUTER * EARTH_RADIUS_M / dm).asin(),
        (MOON_K_INNER * EARTH_RADIUS_M / dm).asin(),
    ])
}

/// Bedeckter Anteil der Fläche einer Scheibe (Radius `rs`) durch eine zweite (Radius `rm`) im Abstand `d`.
pub fn obscured_fraction(d: f64, rs: f64, rm: f64) -> f64 {
    if d >= rs + rm {
        return 0.0;
    }
    if d <= (rm - rs).abs() {
        return if rm >= rs { 1.0 } else { (rm / rs).powi(2) };
    }
    let a1 = ((d * d + rs * rs - rm * rm) / (2.0 * d * rs)).clamp(-1.0, 1.0).acos();
    let a2 = ((d * d + rm * rm - rs * rs) / (2.0 * d * rm)).clamp(-1.0, 1.0).acos();
    let k = 0.5
        * ((-d + rs + rm) * (d + rs - rm) * (d - rs + rm) * (d + rs + rm))
            .max(0.0)
            .sqrt();
    (rs * rs * a1 + rm * rm * a2 - k) / (std::f64::consts::PI * rs * rs)
}

/// Sonnenfinsternisse am Standort im Zeitraum (höchstens 30 Jahre), auch unsichtbare (Sonne unter dem Horizont)
/// mit Kennzeichnung.
pub fn solar_eclipses(
    eph: &impl Ephemeris,
    observer: &GeodeticPosition,
    from: UtcInstant,
    to: UtcInstant,
) -> CoreResult<Vec<SolarEclipse>> {
    let (a, b) = check_range(from, to)?;
    let mut out = Vec::new();
    for tn in syzygies(eph, a, b, false)? {
        let (moon, sun) = geocentric_vectors(eph, tn)?;
        if angle(moon, sun) > SOLAR_LIMIT_RAD {
            continue;
        }
        let mut sep = |t: f64| -> CoreResult<f64> {
            let g = solar_geometry(eph, observer, t)?;
            Ok(g[0] - g[1] - g[2])
        };
        let (tm, fm) = minimize(tn - SEARCH_HALF_S, tn + SEARCH_HALF_S, &mut sep)?;
        if fm >= 0.0 || !(a..=b).contains(&tm) {
            continue;
        }
        let Some((t1, t4)) = contacts_around(tm, &mut sep)? else {
            continue;
        };
        let gm = solar_geometry(eph, observer, tm)?;
        let (d, rs, rm_out, rm_in) = (gm[0], gm[1], gm[2], gm[3]);
        let mut inner = |t: f64| -> CoreResult<f64> {
            let g = solar_geometry(eph, observer, t)?;
            Ok(g[0] - (g[3] - g[1]).abs())
        };
        let central = contacts_around(tm, &mut inner)?;
        let kind = match central {
            Some(_) if rm_in > rs => SolarEclipseKind::Total,
            Some(_) => SolarEclipseKind::Annular,
            None => SolarEclipseKind::Partial,
        };
        let at = |t: f64| body_at(eph, observer, Body::Sun, t);
        let (c1, max, c4) = (at(t1)?, at(tm)?, at(t4)?);
        let (c2, c3) = match central {
            Some((t2, t3)) => (Some(at(t2)?), Some(at(t3)?)),
            None => (None, None),
        };
        let mut els = vec![
            c1.elevation_observed_deg,
            max.elevation_observed_deg,
            c4.elevation_observed_deg,
        ];
        let mut t = t1;
        while t < t4 {
            els.push(at(t)?.elevation_observed_deg);
            t += 600.0;
        }
        out.push(SolarEclipse {
            kind,
            magnitude: (rs + rm_out - d) / (2.0 * rs),
            obscuration: obscured_fraction(
                d,
                rs,
                if kind == SolarEclipseKind::Partial {
                    rm_out
                } else {
                    rm_in
                },
            ),
            central_duration_s: central.map(|(t2, t3)| t3 - t2),
            visibility: visibility(&els),
            c1,
            c2,
            max,
            c3,
            c4,
        });
    }
    Ok(out)
}

/// Mondfinsternisse im Zeitraum (höchstens 30 Jahre) mit der Lage des Mondes am Standort zu jedem Kontakt.
pub fn lunar_eclipses(
    eph: &impl Ephemeris,
    observer: &GeodeticPosition,
    from: UtcInstant,
    to: UtcInstant,
) -> CoreResult<Vec<LunarEclipse>> {
    let (a, b) = check_range(from, to)?;
    let mut out = Vec::new();
    for tf in syzygies(eph, a, b, true)? {
        if shadow(eph, tf)?.d > LUNAR_LIMIT_RAD {
            continue;
        }
        let mut dist = |t: f64| -> CoreResult<f64> { Ok(shadow(eph, t)?.d) };
        let (tm, _) = minimize(tf - SEARCH_HALF_S, tf + SEARCH_HALF_S, &mut dist)?;
        if !(a..=b).contains(&tm) {
            continue;
        }
        let s = shadow(eph, tm)?;
        let mut pen = |t: f64| -> CoreResult<f64> {
            let s = shadow(eph, t)?;
            Ok(s.d - (s.penumbra + s.moon))
        };
        let Some((p1, p4)) = contacts_around(tm, &mut pen)? else {
            continue;
        };
        let mut umb = |t: f64| -> CoreResult<f64> {
            let s = shadow(eph, t)?;
            Ok(s.d - (s.umbra + s.moon))
        };
        let partial = contacts_around(tm, &mut umb)?;
        let mut tot = |t: f64| -> CoreResult<f64> {
            let s = shadow(eph, t)?;
            Ok(s.d - (s.umbra - s.moon))
        };
        let total = contacts_around(tm, &mut tot)?;
        let kind = match (partial, total) {
            (_, Some(_)) => LunarEclipseKind::Total,
            (Some(_), None) => LunarEclipseKind::Partial,
            _ => LunarEclipseKind::Penumbral,
        };
        let at = |t: f64| body_at(eph, observer, Body::Moon, t);
        let opt = |t: Option<f64>| t.map(at).transpose();
        let (p1c, maxc, p4c) = (at(p1)?, at(tm)?, at(p4)?);
        let mut els = vec![
            p1c.elevation_observed_deg,
            maxc.elevation_observed_deg,
            p4c.elevation_observed_deg,
        ];
        let mut t = p1;
        while t < p4 {
            els.push(at(t)?.elevation_observed_deg);
            t += 900.0;
        }
        out.push(LunarEclipse {
            kind,
            u1: opt(partial.map(|p| p.0))?,
            u2: opt(total.map(|p| p.0))?,
            u3: opt(total.map(|p| p.1))?,
            u4: opt(partial.map(|p| p.1))?,
            umbral_magnitude: (s.umbra + s.moon - s.d) / (2.0 * s.moon),
            penumbral_magnitude: (s.penumbra + s.moon - s.d) / (2.0 * s.moon),
            visibility: visibility(&els),
            p1: p1c,
            max: maxc,
            p4: p4c,
        });
    }
    Ok(out)
}

/// Erdschatten zum Zeitpunkt, wie der Beobachter ihn am Ort des Mondes sieht; `None`, wenn der Mond nicht im
/// Halbschatten steht.
pub fn lunar_shadow(
    eph: &impl Ephemeris,
    observer: &GeodeticPosition,
    instant: UtcInstant,
) -> CoreResult<Option<LunarShadow>> {
    let t = instant.unix_seconds();
    let s = shadow(eph, t)?;
    if s.d >= s.penumbra + s.moon {
        return Ok(None);
    }
    let frame = ObserverFrame::topocentric(eph, observer, instant, EarthOrientation::default(), &mut Vec::new())?;
    let moon_topo = frame.sight(eph, Body::Moon)?.apparent;
    // Schatten und Mond liegen gleich weit weg: die Parallaxe verschiebt beide gleich. Schattenmitte = Mond
    // (topozentrisch) + geozentrischer Versatz Mond → Achse.
    let shadow_topo = unit(crate::vector::add(moon_topo, sub(s.axis, s.moon_dir)));
    let (az, el) = frame.horizontal(shadow_topo);
    Ok(Some(LunarShadow {
        azimuth_deg: az.degrees(),
        elevation_airless_deg: el.degrees(),
        umbra_radius_deg: s.umbra.to_degrees(),
        penumbra_radius_deg: s.penumbra.to_degrees(),
        umbral_magnitude: (s.umbra + s.moon - s.d) / (2.0 * s.moon),
        penumbral_magnitude: (s.penumbra + s.moon - s.d) / (2.0 * s.moon),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obscured_fraction_limits() {
        assert_eq!(obscured_fraction(1.0, 0.25, 0.26), 0.0);
        assert_eq!(obscured_fraction(0.0, 0.25, 0.26), 1.0);
        assert!((obscured_fraction(0.0, 0.25, 0.2) - 0.64).abs() < 1e-12);
        // Gleich grosse Scheiben, Abstand = Radius: Linse 2r²(π/3 − √3/4) / πr² ≈ 0,391
        let f = obscured_fraction(0.25, 0.25, 0.25);
        let exact = 2.0 * (std::f64::consts::PI / 3.0 - 3f64.sqrt() / 4.0) / std::f64::consts::PI;
        assert!((f - exact).abs() < 1e-12, "{f} {exact}");
    }
}
