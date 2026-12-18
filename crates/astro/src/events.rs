//! Ereignisse von Sonne und Mond (AST-001): Auf-/Untergang gegen einen beliebigen Horizont,
//! obere Kulmination, Mondphasen, Beleuchtung, Perigäum/Apogäum und Bahn über die Zeit.
//!
//! Verfahren: Abtasten einer Ereignisfunktion in festen Schritten, Vorzeichenwechsel per
//! Bisektion auf < 0,1 s verfeinern. Die Ereignisfunktion beruht auf [`crate::apparent_topocentric`]
//! bzw. auf dem geozentrischen Rahmen derselben Ephemeride; Referenz ist T-06 (JPL Horizons).
//!
//! Zeit: UTC (Unix-Sekunden ohne Schaltsekunden). Ereignisse innerhalb einer Schaltsekunde
//! werden auf die Sekunde davor gelegt.

use crate::ephemeris::{Body, Ephemeris};
use crate::refraction;
use crate::topocentric::{apparent_topocentric, EarthOrientation, ObserverFrame, AU_M};
use crate::vector::{dot, norm, scale, sub};
use pp_core::atmosphere::Atmosphere;
use pp_core::coords::GeodeticPosition;
use pp_core::time::UtcInstant;
use pp_core::units::Angle;
use pp_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

/// Refraktion der Almanach-Konvention am Horizont: 34′ (USNO/Astronomical Almanac).
pub const ALMANAC_HORIZON_REFRACTION_DEG: f64 = 34.0 / 60.0;
/// Zeitauflösung der Bisektion [s].
const TIME_TOLERANCE_S: f64 = 0.05;
/// Längste zulässige Suchspanne [s] (400 Tage).
const MAX_SPAN_S: f64 = 400.0 * 86_400.0;

/// Bezugspunkt der Scheibe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Limb {
    /// Oberrand.
    Upper,
    /// Mittelpunkt.
    Center,
    /// Unterrand.
    Lower,
}

impl Limb {
    fn sign(self) -> f64 {
        match self {
            Limb::Upper => 1.0,
            Limb::Center => 0.0,
            Limb::Lower => -1.0,
        }
    }
}

/// Behandlung der astronomischen Refraktion.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RefractionMode {
    /// Keine Refraktion (geometrisch/«airless»), wie T-06.
    None,
    /// Konstante 34′ (Almanach-Konvention für Auf-/Untergang am mathematischen Horizont).
    Almanac,
    /// Standardatmosphäre nach Sæmundsson (wie im Sucher), abhängig von der Höhe.
    Standard,
    /// Gewähltes Modell bzw. Grenzfall des Unsicherheitsbands (TER-005).
    Model(Atmosphere),
}

/// Scheinbare Höhe eines Scheibenpunkts [°] aus der Höhe des Mittelpunkts ohne Refraktion.
pub fn observed_limb_elevation_deg(
    center_airless_deg: f64,
    semi_diameter_deg: f64,
    limb: Limb,
    mode: RefractionMode,
) -> f64 {
    let h = center_airless_deg + limb.sign() * semi_diameter_deg;
    match mode {
        RefractionMode::None => h,
        RefractionMode::Almanac => h + ALMANAC_HORIZON_REFRACTION_DEG,
        RefractionMode::Standard => refraction::apparent_elevation(Angle::from_degrees(h)).degrees(),
        RefractionMode::Model(a) => a.apparent_elevation_deg(h),
    }
}

/// Durchgang eines Scheibenpunkts durch den Horizont.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HorizonCrossing {
    /// Zeitpunkt (UTC).
    pub utc: UtcInstant,
    /// `true` = aufsteigend (Aufgang bzw. Erscheinen), `false` = absteigend.
    pub rising: bool,
    /// Bezugspunkt der Scheibe.
    pub limb: Limb,
    /// Azimut des Mittelpunkts [°].
    pub azimuth_deg: f64,
    /// Höhe des Horizonts in dieser Richtung [°].
    pub horizon_elevation_deg: f64,
}

/// Obere Kulmination (Meridiandurchgang).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transit {
    /// Zeitpunkt (UTC).
    pub utc: UtcInstant,
    /// Azimut [°] (180° oder 0°).
    pub azimuth_deg: f64,
    /// Höhe des Mittelpunkts ohne Refraktion [°].
    pub elevation_airless_deg: f64,
}

/// Mondphase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LunarPhase {
    /// Neumond (Längendifferenz 0°).
    NewMoon,
    /// Erstes Viertel (90°).
    FirstQuarter,
    /// Vollmond (180°).
    FullMoon,
    /// Letztes Viertel (270°).
    LastQuarter,
}

impl LunarPhase {
    fn from_quadrant(q: i64) -> Self {
        match q.rem_euclid(4) {
            0 => LunarPhase::NewMoon,
            1 => LunarPhase::FirstQuarter,
            2 => LunarPhase::FullMoon,
            _ => LunarPhase::LastQuarter,
        }
    }
}

/// Zeitpunkt einer Mondphase.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhaseEvent {
    /// Phase.
    pub phase: LunarPhase,
    /// Zeitpunkt (UTC).
    pub utc: UtcInstant,
}

/// Perigäum oder Apogäum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DistanceExtremeKind {
    /// Erdnächster Punkt.
    Perigee,
    /// Erdfernster Punkt.
    Apogee,
}

/// Extremum der geozentrischen Mondentfernung.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DistanceExtreme {
    /// Perigäum oder Apogäum.
    pub kind: DistanceExtremeKind,
    /// Zeitpunkt (UTC).
    pub utc: UtcInstant,
    /// Geozentrische Entfernung Mittelpunkt–Mittelpunkt [km].
    pub distance_km: f64,
}

/// Beleuchtung des Mondes für einen Beobachter.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Illumination {
    /// Phasenwinkel Sonne–Mond–Beobachter [°] (0° = voll).
    pub phase_angle_deg: f64,
    /// Beleuchteter Anteil der Scheibe (0…1).
    pub illuminated_fraction: f64,
    /// Winkelabstand Mond–Sonne am Himmel [°].
    pub elongation_deg: f64,
    /// `true` = zunehmend (geozentrische Längendifferenz 0°…180°).
    pub waxing: bool,
    /// Topozentrische Entfernung [km].
    pub distance_km: f64,
    /// Scheinbarer Durchmesser [°].
    pub angular_diameter_deg: f64,
}

/// Punkt der Bahn am Himmel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackPoint {
    /// Zeitpunkt (UTC).
    pub utc: UtcInstant,
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Höhe ohne Refraktion [°].
    pub elevation_airless_deg: f64,
    /// Beobachtete Höhe (Standardatmosphäre) [°].
    pub elevation_observed_deg: f64,
    /// Scheinbarer Durchmesser [°].
    pub angular_diameter_deg: f64,
}

pub(crate) fn check_span(from: UtcInstant, to: UtcInstant, step_s: f64) -> CoreResult<(f64, f64)> {
    let (a, b) = (from.unix_seconds(), to.unix_seconds());
    if b <= a || b - a > MAX_SPAN_S {
        return Err(CoreError::ValueOutOfRange {
            field: "timeWindow",
            reason: "Ende muss nach dem Anfang liegen, höchstens 400 Tage",
        });
    }
    if !(step_s.is_finite() && step_s >= 1.0) {
        return Err(CoreError::ValueOutOfRange {
            field: "stepS",
            reason: "Schrittweite mindestens 1 s",
        });
    }
    Ok((a, b))
}

/// Abtasten von `f` in `[a, b]`; für jeden Vorzeichenwechsel `(t_root, steigend)`.
pub(crate) fn roots(
    a: f64,
    b: f64,
    step: f64,
    f: &mut dyn FnMut(f64) -> CoreResult<f64>,
) -> CoreResult<Vec<(f64, bool)>> {
    let mut out = Vec::new();
    let mut t0 = a;
    let mut f0 = f(t0)?;
    while t0 < b {
        let t1 = (t0 + step).min(b);
        let f1 = f(t1)?;
        if (f0 < 0.0) != (f1 < 0.0) {
            let (mut lo, mut hi, mut flo) = (t0, t1, f0);
            while hi - lo > TIME_TOLERANCE_S {
                let mid = 0.5 * (lo + hi);
                let fm = f(mid)?;
                if (fm < 0.0) == (flo < 0.0) {
                    lo = mid;
                    flo = fm;
                } else {
                    hi = mid;
                }
            }
            out.push((0.5 * (lo + hi), f1 > f0));
        }
        t0 = t1;
        f0 = f1;
    }
    Ok(out)
}

pub(crate) fn at(t: f64) -> CoreResult<UtcInstant> {
    UtcInstant::from_unix_seconds(t)
}

/// Abstand der exakt gerechneten Stützpunkte der Bahn [s].
const PATH_STEP_S: f64 = 600.0;

/// Bahn eines Körpers als Stützpunkte (Richtungsvektor Ost/Nord/Oben und Halbmesser) mit
/// kubischer Lagrange-Interpolation. Fehler bei 10 min Stützweite < 0,1″ (Tagesbogen; geprüft in T-06).
pub(crate) struct SkyPath {
    t0: f64,
    samples: Vec<[f64; 4]>,
}

impl SkyPath {
    pub(crate) fn new(
        ephemeris: &impl Ephemeris,
        body: Body,
        observer: &GeodeticPosition,
        a: f64,
        b: f64,
    ) -> CoreResult<Self> {
        let t0 = a - 2.0 * PATH_STEP_S;
        let n = ((b - t0) / PATH_STEP_S).ceil() as usize + 3;
        let mut samples = Vec::with_capacity(n);
        for i in 0..n {
            let (az, el, sd) = sky(
                ephemeris,
                body,
                observer,
                t0 + i as f64 * PATH_STEP_S,
                EarthOrientation::default(),
            )?;
            let (az, el) = (az.to_radians(), el.to_radians());
            samples.push([el.cos() * az.sin(), el.cos() * az.cos(), el.sin(), sd]);
        }
        Ok(SkyPath { t0, samples })
    }

    /// (Azimut °, Höhe ohne Refraktion °, Halbmesser °) zur Zeit `t`.
    pub(crate) fn at(&self, t: f64) -> (f64, f64, f64) {
        let x = (t - self.t0) / PATH_STEP_S;
        let i = (x.floor() as usize).clamp(1, self.samples.len() - 3);
        let u = x - i as f64; // 0..1 zwischen Stützpunkt i und i+1
                              // Lagrange-Gewichte für die Stützpunkte i−1, i, i+1, i+2 (Abszissen −1, 0, 1, 2).
        let w = [
            -u * (u - 1.0) * (u - 2.0) / 6.0,
            (u + 1.0) * (u - 1.0) * (u - 2.0) / 2.0,
            -(u + 1.0) * u * (u - 2.0) / 2.0,
            (u + 1.0) * u * (u - 1.0) / 6.0,
        ];
        let mut v = [0.0; 4];
        for (k, wk) in w.iter().enumerate() {
            for (c, vc) in v.iter_mut().enumerate() {
                *vc += wk * self.samples[i - 1 + k][c];
            }
        }
        let horizontal = v[0].hypot(v[1]);
        (
            v[0].atan2(v[1]).to_degrees().rem_euclid(360.0),
            v[2].atan2(horizontal).to_degrees(),
            v[3],
        )
    }
}

/// Azimut, Höhe ohne Refraktion und Halbmesser [°] des Körpers zur Zeit `t` (Unix-Sekunden).
fn sky(
    ephemeris: &impl Ephemeris,
    body: Body,
    observer: &GeodeticPosition,
    t: f64,
    eop: EarthOrientation,
) -> CoreResult<(f64, f64, f64)> {
    let p = apparent_topocentric(ephemeris, body, observer, at(t)?, eop)?.value;
    Ok((
        p.azimuth.degrees(),
        p.elevation_airless.degrees(),
        p.angular_diameter.degrees() / 2.0,
    ))
}

/// Durchgänge eines Scheibenpunkts durch einen Horizont `horizon(azimut°, Höhe des Scheibenpunkts°) → Horizonthöhe°`.
///
/// Die Höhe des Scheibenpunkts wird mitgegeben, damit ein teurer Geländehorizont nur in
/// Horizontnähe berechnet werden muss (weit darüber/darunter genügt eine Schranke mit gleichem
/// Vorzeichen). Mit `horizon = |_, _| Ok(0.0)` und [`RefractionMode::Almanac`] ergibt `Limb::Upper` den
/// Auf-/Untergang nach Almanach-Konvention; mit einem Geländehorizont die Kontakte der Scheibe
/// am Gelände. `step_s` muss kleiner sein als der kürzeste Abstand zweier Durchgänge
/// (empfohlen: 600 s am glatten Horizont, 60–120 s am Gelände).
#[allow(clippy::too_many_arguments)]
pub fn horizon_crossings(
    ephemeris: &impl Ephemeris,
    body: Body,
    observer: &GeodeticPosition,
    from: UtcInstant,
    to: UtcInstant,
    limb: Limb,
    mode: RefractionMode,
    step_s: f64,
    horizon: &mut dyn FnMut(f64, f64) -> CoreResult<f64>,
) -> CoreResult<Vec<HorizonCrossing>> {
    let (a, b) = check_span(from, to, step_s)?;
    let path = SkyPath::new(ephemeris, body, observer, a, b)?;
    let mut g = |t: f64| -> CoreResult<f64> {
        let (az, el, sd) = path.at(t);
        let h = observed_limb_elevation_deg(el, sd, limb, mode);
        Ok(h - horizon(az, h)?)
    };
    let found = roots(a, b, step_s, &mut g)?;
    let mut out = Vec::with_capacity(found.len());
    for (t, rising) in found {
        let (az, el, sd) = path.at(t);
        let h = observed_limb_elevation_deg(el, sd, limb, mode);
        out.push(HorizonCrossing {
            utc: at(t)?,
            rising,
            limb,
            azimuth_deg: az,
            horizon_elevation_deg: horizon(az, h)?,
        });
    }
    Ok(out)
}

/// Obere Kulminationen im Zeitfenster: Ostkomponente der Richtung wechselt von Ost nach West.
pub fn transits(
    ephemeris: &impl Ephemeris,
    body: Body,
    observer: &GeodeticPosition,
    from: UtcInstant,
    to: UtcInstant,
) -> CoreResult<Vec<Transit>> {
    let (a, b) = check_span(from, to, PATH_STEP_S)?;
    let path = SkyPath::new(ephemeris, body, observer, a, b)?;
    let mut east = |t: f64| -> CoreResult<f64> { Ok(path.at(t).0.to_radians().sin()) };
    let mut out = Vec::new();
    for (t, rising) in roots(a, b, PATH_STEP_S, &mut east)? {
        if rising {
            continue; // untere Kulmination
        }
        let (az, el, _) = path.at(t);
        // Sprung von sin(az) über ±180° ist kein Meridiandurchgang (nur bei az ≈ 0°/180° gültig).
        if az.to_radians().sin().abs() > 1e-3 {
            continue;
        }
        out.push(Transit {
            utc: at(t)?,
            azimuth_deg: az,
            elevation_airless_deg: el,
        });
    }
    Ok(out)
}

/// Geozentrische Lage: (ekliptikale Länge [°], Entfernung [km]).
pub(crate) fn geocentric(ephemeris: &impl Ephemeris, body: Body, t: f64) -> CoreResult<(f64, f64)> {
    let frame = ObserverFrame::geocentric(ephemeris, at(t)?)?;
    let s = frame.sight(ephemeris, body)?;
    let (lon, _) = frame.ecliptic(s.apparent);
    Ok((lon.degrees(), s.distance_au * AU_M / 1000.0))
}

/// Längendifferenz Mond − Sonne (geozentrisch, scheinbar, Ekliptik des Datums) in [0°, 360°).
fn elongation_in_longitude(ephemeris: &impl Ephemeris, t: f64) -> CoreResult<f64> {
    let (lm, _) = geocentric(ephemeris, Body::Moon, t)?;
    let (ls, _) = geocentric(ephemeris, Body::Sun, t)?;
    Ok((lm - ls).rem_euclid(360.0))
}

/// Hauptphasen des Mondes im Zeitfenster (Längendifferenz 0°/90°/180°/270°).
pub fn lunar_phases(ephemeris: &impl Ephemeris, from: UtcInstant, to: UtcInstant) -> CoreResult<Vec<PhaseEvent>> {
    const STEP: f64 = 6.0 * 3600.0;
    let (a, b) = check_span(from, to, STEP)?;
    let mut out = Vec::new();
    let mut t0 = a;
    let mut e0 = elongation_in_longitude(ephemeris, t0)?;
    while t0 < b {
        let t1 = (t0 + STEP).min(b);
        let e1 = elongation_in_longitude(ephemeris, t1)?;
        let (q0, q1) = ((e0 / 90.0).floor() as i64, (e1 / 90.0).floor() as i64);
        if q0 != q1 {
            let target = (q1 * 90) as f64 % 360.0;
            let mut h = |t: f64| -> CoreResult<f64> {
                let e = elongation_in_longitude(ephemeris, t)?;
                Ok((e - target + 540.0).rem_euclid(360.0) - 180.0)
            };
            for (t, _) in roots(t0, t1, STEP, &mut h)? {
                out.push(PhaseEvent {
                    phase: LunarPhase::from_quadrant(q1),
                    utc: at(t)?,
                });
            }
        }
        t0 = t1;
        e0 = e1;
    }
    Ok(out)
}

/// Perigäen und Apogäen im Zeitfenster (Extrema der geozentrischen Entfernung).
pub fn lunar_distance_extremes(
    ephemeris: &impl Ephemeris,
    from: UtcInstant,
    to: UtcInstant,
) -> CoreResult<Vec<DistanceExtreme>> {
    const STEP: f64 = 6.0 * 3600.0;
    const H: f64 = 60.0;
    let (a, b) = check_span(from, to, STEP)?;
    // Änderungsrate der Entfernung (zentraler Differenzenquotient) [km/s].
    let mut rate = |t: f64| -> CoreResult<f64> {
        Ok((geocentric(ephemeris, Body::Moon, t + H)?.1 - geocentric(ephemeris, Body::Moon, t - H)?.1) / (2.0 * H))
    };
    let mut out = Vec::new();
    for (t, rising) in roots(a, b, STEP, &mut rate)? {
        out.push(DistanceExtreme {
            kind: if rising {
                DistanceExtremeKind::Perigee
            } else {
                DistanceExtremeKind::Apogee
            },
            utc: at(t)?,
            distance_km: geocentric(ephemeris, Body::Moon, t)?.1,
        });
    }
    Ok(out)
}

/// Beleuchtung des Mondes für einen Beobachter (topozentrisch).
pub fn moon_illumination(
    ephemeris: &impl Ephemeris,
    observer: &GeodeticPosition,
    instant: UtcInstant,
) -> CoreResult<Illumination> {
    let mut warnings = Vec::new();
    let frame = ObserverFrame::topocentric(ephemeris, observer, instant, EarthOrientation::default(), &mut warnings)?;
    let moon = frame.sight(ephemeris, Body::Moon)?;
    let sun = frame.sight(ephemeris, Body::Sun)?;
    let m = scale(moon.apparent, moon.distance_au);
    let s = scale(sun.apparent, sun.distance_au);
    let to_observer = scale(m, -1.0);
    let to_sun = sub(s, m);
    let cos_i = (dot(to_observer, to_sun) / (norm(to_observer) * norm(to_sun))).clamp(-1.0, 1.0);
    let elongation = dot(moon.apparent, sun.apparent).clamp(-1.0, 1.0).acos().to_degrees();
    let distance_km = moon.distance_au * AU_M / 1000.0;
    let waxing = elongation_in_longitude(ephemeris, instant.unix_seconds())? < 180.0;
    Ok(Illumination {
        phase_angle_deg: cos_i.acos().to_degrees(),
        illuminated_fraction: 0.5 * (1.0 + cos_i),
        elongation_deg: elongation,
        waxing,
        distance_km,
        angular_diameter_deg: (2.0 * (Body::Moon.mean_radius_m() / (distance_km * 1000.0)).asin()).to_degrees(),
    })
}

/// Bahn des Körpers am Himmel in festen Zeitschritten (Mondbahn, Sonnenbahn).
pub fn track(
    ephemeris: &impl Ephemeris,
    body: Body,
    observer: &GeodeticPosition,
    from: UtcInstant,
    to: UtcInstant,
    step_s: f64,
) -> CoreResult<Vec<TrackPoint>> {
    let (a, b) = check_span(from, to, step_s)?;
    let n = ((b - a) / step_s).floor() as usize;
    if n > 10_000 {
        return Err(CoreError::ValueOutOfRange {
            field: "stepS",
            reason: "höchstens 10 000 Bahnpunkte",
        });
    }
    let mut out = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = a + i as f64 * step_s;
        let (az, el, sd) = sky(ephemeris, body, observer, t, EarthOrientation::default())?;
        out.push(TrackPoint {
            utc: at(t)?,
            azimuth_deg: az,
            elevation_airless_deg: el,
            elevation_observed_deg: observed_limb_elevation_deg(el, sd, Limb::Center, RefractionMode::Standard),
            angular_diameter_deg: 2.0 * sd,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SofaEphemeris;
    use pp_core::coords::{Height, VerticalReference};

    fn bern() -> GeodeticPosition {
        GeodeticPosition::from_degrees(
            46.948,
            7.4474,
            Height::new(600.0, VerticalReference::EllipsoidWgs84).expect("h"),
        )
        .expect("p")
    }

    fn utc(s: &str) -> UtcInstant {
        UtcInstant::parse_iso8601(s).expect("utc")
    }

    #[test]
    fn limb_and_refraction_offsets() {
        let sd = 0.25;
        assert_eq!(
            observed_limb_elevation_deg(1.0, sd, Limb::Center, RefractionMode::None),
            1.0
        );
        assert_eq!(
            observed_limb_elevation_deg(1.0, sd, Limb::Upper, RefractionMode::None),
            1.25
        );
        assert_eq!(
            observed_limb_elevation_deg(1.0, sd, Limb::Lower, RefractionMode::None),
            0.75
        );
        assert!(
            (observed_limb_elevation_deg(0.0, 0.0, Limb::Center, RefractionMode::Almanac) - 34.0 / 60.0).abs() < 1e-12
        );
        // Sæmundsson bei 0°: ≈ 29′
        let r = observed_limb_elevation_deg(0.0, 0.0, Limb::Center, RefractionMode::Standard) * 60.0;
        assert!((r - 28.98).abs() < 0.05, "{r}");
    }

    #[test]
    fn upper_limb_rises_before_center_and_sets_after() {
        let from = utc("2027-03-20T00:00:00Z");
        let to = utc("2027-03-21T00:00:00Z");
        let mut flat = |_az: f64, _h: f64| Ok(0.0);
        let upper = horizon_crossings(
            &SofaEphemeris,
            Body::Sun,
            &bern(),
            from,
            to,
            Limb::Upper,
            RefractionMode::None,
            600.0,
            &mut flat,
        )
        .expect("ok");
        let center = horizon_crossings(
            &SofaEphemeris,
            Body::Sun,
            &bern(),
            from,
            to,
            Limb::Center,
            RefractionMode::None,
            600.0,
            &mut flat,
        )
        .expect("ok");
        assert_eq!(upper.len(), 2);
        assert_eq!(center.len(), 2);
        assert!(upper[0].rising && upper[0].utc < center[0].utc);
        assert!(!upper[1].rising && upper[1].utc > center[1].utc);
    }

    #[test]
    fn invalid_window_is_rejected() {
        let t = utc("2027-03-20T00:00:00Z");
        let mut flat = |_az: f64, _h: f64| Ok(0.0);
        assert!(horizon_crossings(
            &SofaEphemeris,
            Body::Sun,
            &bern(),
            t,
            t,
            Limb::Upper,
            RefractionMode::None,
            600.0,
            &mut flat
        )
        .is_err());
        assert!(track(&SofaEphemeris, Body::Moon, &bern(), t, utc("2027-03-21T00:00:00Z"), 0.5).is_err());
    }

    #[test]
    fn horizon_error_is_propagated() {
        let mut none = |_az: f64, _h: f64| {
            Err(CoreError::ElevationDataUnavailable {
                latitude_deg: 0.0,
                longitude_deg: 0.0,
            })
        };
        let r = horizon_crossings(
            &SofaEphemeris,
            Body::Moon,
            &bern(),
            utc("2027-03-20T00:00:00Z"),
            utc("2027-03-21T00:00:00Z"),
            Limb::Upper,
            RefractionMode::Standard,
            600.0,
            &mut none,
        );
        assert!(matches!(r, Err(CoreError::ElevationDataUnavailable { .. })));
    }

    #[test]
    fn geometric_and_apparent_differ_by_aberration() {
        let p = apparent_topocentric(
            &SofaEphemeris,
            Body::Sun,
            &bern(),
            utc("2027-06-21T10:00:00Z"),
            EarthOrientation::default(),
        )
        .expect("ok")
        .value;
        let d_az = (p.azimuth.degrees() - p.azimuth_geometric.degrees()) * p.elevation_airless.radians().cos();
        let d_el = p.elevation_airless.degrees() - p.elevation_geometric.degrees();
        let sep = d_az.hypot(d_el) * 3600.0;
        // Sonne: jährliche Aberration ≈ 20,5″ (Lichtlaufzeit verschiebt die Sonne kaum).
        assert!((15.0..26.0).contains(&sep), "{sep}″");
        let m = apparent_topocentric(
            &SofaEphemeris,
            Body::Moon,
            &bern(),
            utc("2027-06-21T10:00:00Z"),
            EarthOrientation::default(),
        )
        .expect("ok")
        .value;
        let d_az = (m.azimuth.degrees() - m.azimuth_geometric.degrees()) * m.elevation_airless.radians().cos();
        let d_el = m.elevation_airless.degrees() - m.elevation_geometric.degrees();
        // Mond: Aberration und Lichtlaufzeit heben sich weitgehend auf (Rest < 3″).
        assert!(d_az.hypot(d_el) * 3600.0 < 3.0);
    }
}
