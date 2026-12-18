//! Kometen aus Bahnelementen des Minor Planet Center (AST-007, P4 Etappe 5, ADR-0033).
//!
//! Rechenweg:
//! 1. Bahnelemente aus `CometEls.txt` (MPC-Format für Kometen): Periheldistanz q, Exzentrizität e, Periheldurchgang
//!    T (TT), Argument des Perihels ω, Knoten Ω, Neigung i (Ekliptik und Äquinoktium J2000.0), Epoche der Elemente,
//!    Helligkeitsparameter H und G.
//! 2. Zweikörperbahn um die Sonne (Gausssche Konstante k): Ellipse (Kepler-Gleichung), Hyperbel, Parabel (Barker).
//! 3. Ekliptik J2000 → Äquator J2000 (ε₀ = 84 381,448″); als ICRS genommen (Rahmenversatz 0,02″).
//! 4. Baryzentrisch = heliozentrisch + Sonne baryzentrisch; dann dieselbe scheinbare Kette wie für Planeten
//!    (Lichtlaufzeit, Aberration, Präzession/Nutation, Erdrotation) aus [`crate::topocentric`].
//! 5. Gesamthelligkeit m = H + 5·log₁₀ Δ + 2,5·G·log₁₀ r (Konvention der MPC-Elemente).
//!
//! Nicht enthalten: Störungen durch Planeten und nichtgravitative Kräfte. Die Abweichung wächst mit dem Abstand zur
//! Epoche der Elemente; ab [`EPOCH_WARNING_DAYS`] wird gewarnt. Die Helligkeit von Kometen ist grundsätzlich
//! unsicher (oft ± 1–2 mag, Ausbrüche möglich).

use crate::ephemeris::{Body, Ephemeris};
use crate::refraction;
use crate::topocentric::{EarthOrientation, ObserverFrame};
use crate::vector::{add, dot, norm, V3};
use pp_core::coords::GeodeticPosition;
use pp_core::time::UtcInstant;
use pp_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

/// Gausssche Gravitationskonstante [rad/d].
const GAUSS_K: f64 = 0.017_202_098_95;
/// Schiefe der Ekliptik J2000 (IAU 1976) [rad].
const OBLIQUITY_J2000_RAD: f64 = 84_381.448 / 3600.0 * std::f64::consts::PI / 180.0;
/// Ab diesem Abstand [d] zwischen Zeitpunkt und Epoche der Elemente wird gewarnt (Störungen nicht gerechnet).
pub const EPOCH_WARNING_DAYS: f64 = 365.0;

/// Bahnelemente eines Kometen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CometElements {
    /// Bezeichnung und Name, z. B. «2P/Encke».
    pub designation: String,
    /// Periheldistanz [au].
    pub perihelion_distance_au: f64,
    /// Exzentrizität.
    pub eccentricity: f64,
    /// Periheldurchgang [JD TT].
    pub perihelion_jd_tt: f64,
    /// Argument des Perihels [°] (J2000).
    pub arg_perihelion_deg: f64,
    /// Länge des aufsteigenden Knotens [°] (J2000).
    pub ascending_node_deg: f64,
    /// Neigung [°] (J2000).
    pub inclination_deg: f64,
    /// Epoche der Elemente [JD TT] (fehlt bei manchen Einträgen).
    #[serde(default)]
    pub epoch_jd_tt: Option<f64>,
    /// Absolute Helligkeit H [mag].
    #[serde(default)]
    pub absolute_magnitude: Option<f64>,
    /// Helligkeitsparameter G (Steigung 2,5·G).
    #[serde(default)]
    pub slope: Option<f64>,
}

fn calendar_jd(y: i32, m: u32, d: f64) -> f64 {
    let (y, m) = if m <= 2 { (y - 1, m + 12) } else { (y, m) };
    let a = (f64::from(y) / 100.0).floor();
    let b = 2.0 - a + (a / 4.0).floor();
    (365.25 * (f64::from(y) + 4716.0)).floor() + (30.6001 * f64::from(m + 1)).floor() + d + b - 1524.5
}

fn col(line: &str, a: usize, b: usize) -> &str {
    line.get(a - 1..b.min(line.len())).unwrap_or("").trim()
}

fn parse_err(reason: String) -> CoreError {
    CoreError::InvalidContract {
        contract: "CometEls",
        reason,
    }
}

impl CometElements {
    /// Liest eine Zeile im MPC-Format für Kometen (Spalten nach «Orbit format for comets», MPC).
    pub fn parse_mpc_line(line: &str) -> CoreResult<CometElements> {
        if line.len() < 103 || !line.is_ascii() {
            return Err(parse_err("Zeile zu kurz oder nicht ASCII".into()));
        }
        let f = |a: usize, b: usize, what: &str| -> CoreResult<f64> {
            col(line, a, b)
                .parse::<f64>()
                .map_err(|_| parse_err(format!("{what} nicht lesbar: «{}»", col(line, a, b))))
        };
        let year = f(15, 18, "Perihel-Jahr")? as i32;
        let month = f(20, 21, "Perihel-Monat")? as u32;
        let day = f(23, 29, "Perihel-Tag")?;
        let q = f(31, 39, "q")?;
        let e = f(42, 49, "e")?;
        if !(q > 0.0 && (0.0..10.0).contains(&e)) || !(1..=12).contains(&month) {
            return Err(parse_err("Bahnelemente ausserhalb des Gültigkeitsbereichs".into()));
        }
        let epoch = {
            let s = col(line, 82, 89);
            if s.len() == 8 {
                match (s[0..4].parse::<i32>(), s[4..6].parse::<u32>(), s[6..8].parse::<f64>()) {
                    (Ok(y), Ok(m), Ok(d)) if (1..=12).contains(&m) => Some(calendar_jd(y, m, d)),
                    _ => None,
                }
            } else {
                None
            }
        };
        let opt = |a: usize, b: usize| col(line, a, b).parse::<f64>().ok();
        let name = col(line, 103, 158);
        Ok(CometElements {
            designation: if name.is_empty() {
                col(line, 1, 12).to_owned()
            } else {
                name.to_owned()
            },
            perihelion_distance_au: q,
            eccentricity: e,
            perihelion_jd_tt: calendar_jd(year, month, day),
            arg_perihelion_deg: f(52, 59, "ω")?,
            ascending_node_deg: f(62, 69, "Ω")?,
            inclination_deg: f(72, 79, "i")?,
            epoch_jd_tt: epoch,
            absolute_magnitude: opt(92, 95),
            slope: opt(97, 100),
        })
    }

    /// Heliozentrischer Ort [au], Äquator J2000 (ICRS-Achsen), zur Zeit `jd_tt`.
    pub fn heliocentric_au(&self, jd_tt: f64) -> CoreResult<V3> {
        let (q, e) = (self.perihelion_distance_au, self.eccentricity);
        let dt = jd_tt - self.perihelion_jd_tt;
        let (x, y) = if (e - 1.0).abs() < 1e-9 {
            // Parabel (Barker): s³ + 3s = W.
            let w = 3.0 * GAUSS_K / (2.0 * q.powi(3)).sqrt() * dt;
            let a = (w / 2.0 + (w * w / 4.0 + 1.0).sqrt()).cbrt();
            let s = a - 1.0 / a;
            (q * (1.0 - s * s), 2.0 * q * s)
        } else if e < 1.0 {
            let a = q / (1.0 - e);
            let m = (GAUSS_K / a.powf(1.5) * dt).rem_euclid(std::f64::consts::TAU);
            let m = if m > std::f64::consts::PI {
                m - std::f64::consts::TAU
            } else {
                m
            };
            let mut ea = if e < 0.8 { m } else { std::f64::consts::PI * m.signum() };
            for _ in 0..100 {
                let d = (ea - e * ea.sin() - m) / (1.0 - e * ea.cos());
                ea -= d;
                if d.abs() < 1e-14 {
                    break;
                }
            }
            (a * (ea.cos() - e), a * (1.0 - e * e).sqrt() * ea.sin())
        } else {
            let a = q / (e - 1.0);
            let m = GAUSS_K / a.powf(1.5) * dt;
            let mut h = (m / e).asinh();
            for _ in 0..200 {
                let d = (e * h.sinh() - h - m) / (e * h.cosh() - 1.0);
                h -= d;
                if d.abs() < 1e-14 {
                    break;
                }
            }
            (a * (e - h.cosh()), a * (e * e - 1.0).sqrt() * h.sinh())
        };
        if !(x.is_finite() && y.is_finite()) {
            return Err(CoreError::ConvergenceFailure {
                method: "Kepler-Gleichung",
            });
        }
        let (so, co) = self.arg_perihelion_deg.to_radians().sin_cos();
        let (sn, cn) = self.ascending_node_deg.to_radians().sin_cos();
        let (si, ci) = self.inclination_deg.to_radians().sin_cos();
        // Bahnebene → Ekliptik J2000.
        let xp = x * co - y * so;
        let yp = x * so + y * co;
        let ecl = [xp * cn - yp * ci * sn, xp * sn + yp * ci * cn, yp * si];
        let (se, ce) = OBLIQUITY_J2000_RAD.sin_cos();
        Ok([ecl[0], ecl[1] * ce - ecl[2] * se, ecl[1] * se + ecl[2] * ce])
    }
}

/// Liest `CometEls.txt`; liefert die lesbaren Kometen und je nicht lesbarer Zeile eine Meldung.
pub fn parse_mpc_comets(text: &str) -> (Vec<CometElements>, Vec<String>) {
    let mut out = Vec::new();
    let mut errors = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        match CometElements::parse_mpc_line(line) {
            Ok(c) => out.push(c),
            Err(e) => errors.push(format!("Zeile {}: {e}", i + 1)),
        }
    }
    (out, errors)
}

/// Komet am Standort.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CometPosition {
    /// Bezeichnung.
    pub designation: String,
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Höhe ohne Refraktion [°].
    pub elevation_airless_deg: f64,
    /// Beobachtete Höhe (Standardatmosphäre) [°].
    pub elevation_deg: f64,
    /// Rektaszension des Datums [°].
    pub ra_of_date_deg: f64,
    /// Deklination des Datums [°].
    pub dec_of_date_deg: f64,
    /// Rektaszension ICRS (astrometrisch, für Vergleiche mit Katalogen) [°].
    pub ra_icrs_deg: f64,
    /// Deklination ICRS [°].
    pub dec_icrs_deg: f64,
    /// Entfernung zur Erde Δ [au].
    pub distance_au: f64,
    /// Entfernung zur Sonne r [au].
    pub sun_distance_au: f64,
    /// Winkelabstand zur Sonne [°].
    pub elongation_deg: f64,
    /// Positionswinkel der sonnenabgewandten Richtung (Schweif) [°, von Nord über Ost].
    pub tail_position_angle_deg: f64,
    /// Gesamthelligkeit [mag] (unsicher, oft ± 1–2 mag).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magnitude: Option<f64>,
    /// Abstand zur Epoche der Elemente [d].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub days_from_epoch: Option<f64>,
}

fn comet_in_frame(
    ephemeris: &impl Ephemeris,
    frame: &ObserverFrame,
    comet: &CometElements,
) -> CoreResult<CometPosition> {
    let helio = |tt: (f64, f64)| comet.heliocentric_au(tt.0 + tt.1);
    let sight = frame.sight_of(&|tt| Ok(add(helio(tt)?, ephemeris.barycentric_position_au(Body::Sun, tt)?)))?;
    let sun = frame.sight(ephemeris, Body::Sun)?;
    let (az, el) = frame.horizontal(sight.apparent);
    let (ra, dec) = frame.of_date(sight.apparent);
    let (ra_i, dec_i) = crate::stars::ra_dec(sight.astrometric);
    let tau = sight.distance_au / crate::topocentric::C_AU_PER_DAY;
    let r = norm(helio((frame.tt.0, frame.tt.1 - tau))?);
    let delta = sight.distance_au;
    let magnitude = match (comet.absolute_magnitude, comet.slope) {
        (Some(h), Some(g)) => Some(h + 5.0 * delta.log10() + 2.5 * g * r.log10()),
        _ => None,
    };
    // Positionswinkel der Richtung von der Sonne weg, an der Stelle des Kometen (Äquator des Datums).
    let (ra_s, dec_s) = frame.of_date(sun.apparent);
    let (a, d) = (ra.radians(), dec.radians());
    let (as_, ds) = (ra_s.radians(), dec_s.radians());
    let pa_sun = (ds.cos() * (as_ - a).sin()).atan2(d.cos() * ds.sin() - d.sin() * ds.cos() * (as_ - a).cos());
    let jd = frame.jd_tt;
    Ok(CometPosition {
        designation: comet.designation.clone(),
        azimuth_deg: az.degrees(),
        elevation_airless_deg: el.degrees(),
        elevation_deg: refraction::apparent_elevation(el).degrees(),
        ra_of_date_deg: ra.degrees(),
        dec_of_date_deg: dec.degrees(),
        ra_icrs_deg: ra_i.to_degrees(),
        dec_icrs_deg: dec_i.to_degrees(),
        distance_au: delta,
        sun_distance_au: r,
        elongation_deg: dot(sight.apparent, sun.apparent).clamp(-1.0, 1.0).acos().to_degrees(),
        tail_position_angle_deg: (pa_sun.to_degrees() + 180.0).rem_euclid(360.0),
        magnitude,
        days_from_epoch: comet.epoch_jd_tt.map(|e| jd - e),
    })
}

/// Kometen am Standort zum Zeitpunkt (ein Beobachtungsrahmen für alle).
pub fn comet_positions(
    ephemeris: &impl Ephemeris,
    comets: &[CometElements],
    observer: &GeodeticPosition,
    instant: UtcInstant,
) -> CoreResult<Vec<CometPosition>> {
    let frame = ObserverFrame::topocentric(
        ephemeris,
        observer,
        instant,
        EarthOrientation::default(),
        &mut Vec::new(),
    )?;
    comets.iter().map(|c| comet_in_frame(ephemeris, &frame, c)).collect()
}

/// Ein Komet am Standort.
pub fn comet_position(
    ephemeris: &impl Ephemeris,
    comet: &CometElements,
    observer: &GeodeticPosition,
    instant: UtcInstant,
) -> CoreResult<CometPosition> {
    let frame = ObserverFrame::topocentric(
        ephemeris,
        observer,
        instant,
        EarthOrientation::default(),
        &mut Vec::new(),
    )?;
    comet_in_frame(ephemeris, &frame, comet)
}

/// Heliozentrischer Abstand Komet–Sonne [au] (für Plausibilitätsprüfungen).
pub fn heliocentric_distance_au(comet: &CometElements, jd_tt: f64) -> CoreResult<f64> {
    Ok(norm(comet.heliocentric_au(jd_tt)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::vector::{scale, sub};

    /// Zeile aus `CometEls.txt` des MPC, Stand 2026-12-18 (`tests/reference/golden/P4-07_sky/CometEls.txt`).
    const ENCKE: &str = "0002P         2027 02 10.2273  0.338584  0.847330  187.2886  334.0197   11.3479  20261217  14.7  4.0  2P/Encke                                                 MPC xxxxx";

    #[test]
    fn reads_columns_and_keeps_perihelion_distance() {
        let c = CometElements::parse_mpc_line(ENCKE).expect("Encke");
        assert_eq!(c.designation, "2P/Encke");
        assert!((c.perihelion_jd_tt - calendar_jd(2027, 2, 10.2273)).abs() < 1e-9);
        assert_eq!(c.epoch_jd_tt, Some(calendar_jd(2026, 12, 17.0)));
        assert_eq!(c.slope, Some(4.0));
        // Im Perihel ist der Abstand q; ein halber Umlauf später a(1+e).
        let r0 = heliocentric_distance_au(&c, c.perihelion_jd_tt).expect("r0");
        assert!((r0 - 0.338_584).abs() < 1e-9, "{r0}");
        let a = c.perihelion_distance_au / (1.0 - c.eccentricity);
        let half = std::f64::consts::PI / (GAUSS_K / a.powf(1.5));
        let r1 = heliocentric_distance_au(&c, c.perihelion_jd_tt + half).expect("r1");
        assert!((r1 - a * (1.0 + c.eccentricity)).abs() < 1e-9);
    }

    #[test]
    fn parabola_and_hyperbola_are_continuous_with_the_ellipse() {
        let base = CometElements {
            designation: "Test".into(),
            perihelion_distance_au: 1.0,
            eccentricity: 1.0,
            perihelion_jd_tt: 2_460_000.5,
            arg_perihelion_deg: 30.0,
            ascending_node_deg: 40.0,
            inclination_deg: 50.0,
            epoch_jd_tt: None,
            absolute_magnitude: None,
            slope: None,
        };
        let t = base.perihelion_jd_tt + 40.0;
        let p = base.heliocentric_au(t).expect("p");
        for e in [1.0 - 1e-7, 1.0 + 1e-7] {
            let q = CometElements {
                eccentricity: e,
                ..base.clone()
            }
            .heliocentric_au(t)
            .expect("q");
            assert!(norm(sub(p, q)) < 1e-5, "e = {e}");
        }
        // Parabel: r = q (1 + s²) und Energieerhaltung v² = 2k²/r über Differenzenquotient.
        let h = 1e-3;
        let v = scale(
            sub(
                base.heliocentric_au(t + h).expect("+"),
                base.heliocentric_au(t - h).expect("-"),
            ),
            0.5 / h,
        );
        let r = norm(p);
        assert!((dot(v, v) - 2.0 * GAUSS_K * GAUSS_K / r).abs() < 1e-9);
    }
}
