//! Satelliten aus Bahnelementen (TLE) mit SGP4 (AST-007, P4 Etappe 5, ADR-0033).
//!
//! Rechenweg:
//! 1. Bahnelemente (TLE, CelesTrak oder eigene Datei) → SGP4 (Bibliothek `sgp4`, Vallado et al. 2006) → Ort im
//!    TEME-System [km].
//! 2. TEME → erdfest: Drehung um die z-Achse mit der mittleren Sternzeit GMST 1982 (SOFA `gmst82`, UT1 ≈ UTC);
//!    Polbewegung vernachlässigt (< 15 m).
//! 3. Lichtlaufzeit: Satellitenort zur Zeit t − |ρ|/c.
//! 4. Richtung vom Beobachter (WGS84, ITRS) → lokales Ost/Nord/Oben → Azimut und Höhe ohne Refraktion; beobachtete
//!    Höhe mit der Standardrefraktion.
//! 5. Erdschatten: Kegel von Kern- und Halbschatten (Erdradius 6378,137 km, Sonnenradius 695 700 km); «im
//!    Sonnenlicht», wenn mindestens die Hälfte der Sonnenscheibe sichtbar ist.
//! 6. Helligkeit (nur mit eingetragener Standardhelligkeit, Helligkeit in 1000 km bei Phasenwinkel 90°):
//!    m = m_std + 5·log₁₀(d / 1000 km) − 2,5·log₁₀(sin φ + (π − φ)·cos φ) (diffus streuende Kugel), dazu
//!    −2,5·log₁₀(Anteil der sichtbaren Sonnenscheibe) im Halbschatten.
//! 7. Transite vor Sonne und Mond: engster Abstand der Richtungen am Standort (Sonne/Mond mit der vollen
//!    scheinbaren Kette aus [`crate::topocentric`]), Ein- und Austritt am Scheibenrand, dazu die nächste Lage der
//!    Mittellinie (kleinste Verschiebung des Standorts, bei der der Satellit durch die Scheibenmitte geht).
//!
//! Die Genauigkeit begrenzen die Bahnelemente: Für die ISS wächst der Fehler mit dem Alter der Elemente um grob
//! 1–3 km je Tag, vor allem längs der Bahn (Zeitfehler einige Sekunden nach wenigen Tagen). Deshalb wird das Alter
//! immer ausgewiesen; ab [`STALE_AFTER_DAYS`] gilt ein Datensatz als veraltet, ab [`EXPIRED_AFTER_DAYS`] als
//! abgelaufen.

use crate::ephemeris::{Body, Ephemeris};
use crate::refraction;
use crate::topocentric::{observer_height, EarthOrientation, ObserverFrame, AU_M, C_M_PER_S, EARTH_ROTATION_RAD_PER_S};
use crate::vector::{add, cross, dot, mul, norm, scale, sub, unit, V3};
use pp_core::coords::ecef::geodetic_to_ecef;
use pp_core::coords::ellipsoid::WGS84;
use pp_core::coords::GeodeticPosition;
use pp_core::time::UtcInstant;
use pp_core::units::Angle;
use pp_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

/// Ab diesem Alter der Bahnelemente [d] gilt ein Satellit als veraltet (Warnung).
pub const STALE_AFTER_DAYS: f64 = 3.0;
/// Ab diesem Alter [d] gelten die Bahnelemente als abgelaufen (deutliche Warnung, Fehler mehrere km).
pub const EXPIRED_AFTER_DAYS: f64 = 14.0;
/// Längstes Suchfenster für Überflüge [d].
pub const MAX_PASS_WINDOW_DAYS: f64 = 10.0;
/// Abtastschritt der Höhe bei der Suche nach Überflügen [s]. Ein Überflug mit grösster Höhe über 1° dauert über dem
/// Horizont länger als zwei Schritte; flachere Überflüge werden über das Maximum zwischen den Stützpunkten gefunden.
pub const PASS_STEP_S: f64 = 20.0;
/// Abtastschritt für Sichtbarkeit (Schatten, Dämmerung, Mindesthöhe) innerhalb eines Überflugs [s].
pub const VISIBILITY_STEP_S: f64 = 5.0;
/// Zeitauflösung von Auf-/Untergang und Sichtbarkeitsgrenzen [s].
pub const PASS_TOLERANCE_S: f64 = 0.5;
/// Zeitauflösung des engsten Abstands und der Kontakte bei Transiten [s].
pub const TRANSIT_TOLERANCE_S: f64 = 0.01;
/// Transite und Beinahe-Transite werden bis zu diesem engsten Abstand [°] ausgewiesen.
pub const NEAR_TRANSIT_DEG: f64 = 2.0;
/// Sonnenhöhe [°], unter der der Himmel für sichtbare Überflüge dunkel genug ist (bürgerliche Dämmerung).
pub const DARK_SUN_ELEVATION_DEG: f64 = -6.0;

const EARTH_RADIUS_M: f64 = 6_378_137.0;
const SUN_RADIUS_M: f64 = 695_700_000.0;
const UNIX_JD: f64 = 2_440_587.5;

/// Ein Satellit mit seinen Bahnelementen.
#[derive(Debug, Clone)]
pub struct Satellite {
    /// Name aus der Datei (oder «NORAD …»).
    pub name: String,
    /// Katalognummer (NORAD).
    pub norad_id: u64,
    epoch_unix: f64,
    constants: sgp4::Constants,
}

fn tle_error(reason: String) -> CoreError {
    CoreError::InvalidContract {
        contract: "TLE",
        reason,
    }
}

impl Satellite {
    /// Satellit aus zwei TLE-Zeilen (Prüfsummen werden geprüft).
    pub fn from_tle(name: Option<&str>, line1: &str, line2: &str) -> CoreResult<Satellite> {
        let elements = sgp4::Elements::from_tle(
            name.map(|n| n.trim().to_owned()),
            line1.trim_end().as_bytes(),
            line2.trim_end().as_bytes(),
        )
        .map_err(|e| tle_error(format!("Zeilen nicht lesbar: {e}")))?;
        let constants =
            sgp4::Constants::from_elements(&elements).map_err(|e| tle_error(format!("Bahnelemente ungültig: {e}")))?;
        let epoch_unix = elements.datetime.and_utc().timestamp_micros() as f64 / 1e6;
        let name = elements
            .object_name
            .clone()
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| format!("NORAD {}", elements.norad_id));
        Ok(Satellite {
            name,
            norad_id: elements.norad_id,
            epoch_unix,
            constants,
        })
    }

    /// Epoche der Bahnelemente (UTC).
    pub fn epoch(&self) -> CoreResult<UtcInstant> {
        UtcInstant::from_unix_seconds(self.epoch_unix)
    }

    /// Alter der Bahnelemente zum Zeitpunkt [d] (negativ: Zeitpunkt vor der Epoche).
    pub fn age_days(&self, at: UtcInstant) -> f64 {
        (at.unix_seconds() - self.epoch_unix) / 86_400.0
    }

    /// Ort im TEME-System [m].
    fn teme_m(&self, t: f64) -> CoreResult<V3> {
        let p = self
            .constants
            .propagate(sgp4::MinutesSinceEpoch((t - self.epoch_unix) / 60.0))
            .map_err(|e| tle_error(format!("SGP4 für {} nicht lösbar: {e}", self.name)))?;
        Ok(scale(p.position, 1000.0))
    }

    /// Ort erdfest (ITRS, Polbewegung vernachlässigt) [m].
    pub(crate) fn itrs_m(&self, t: f64) -> CoreResult<V3> {
        let gmst = sofars::erst::gmst82(UNIX_JD, t / 86_400.0);
        Ok(rot_z(gmst, self.teme_m(t)?))
    }
}

/// Drehung des Koordinatensystems um z (SOFA-Konvention R3).
fn rot_z(a: f64, v: V3) -> V3 {
    let (s, c) = a.sin_cos();
    [c * v[0] + s * v[1], -s * v[0] + c * v[1], v[2]]
}

/// Liest TLE-Text (zwei- oder dreizeilig, «0 »-Namenszeilen erlaubt). Liefert die lesbaren Satelliten und je
/// nicht lesbarem Datensatz eine Meldung.
pub fn parse_tle_text(text: &str) -> (Vec<Satellite>, Vec<String>) {
    let lines: Vec<&str> = text
        .lines()
        .map(|l| l.trim_end())
        .filter(|l| !l.trim().is_empty())
        .collect();
    let mut out = Vec::new();
    let mut errors = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        if l.starts_with("1 ") && i + 1 < lines.len() && lines[i + 1].starts_with("2 ") {
            let name = if i > 0 && !lines[i - 1].starts_with("1 ") && !lines[i - 1].starts_with("2 ") {
                Some(lines[i - 1].trim_start_matches("0 ").trim())
            } else {
                None
            };
            match Satellite::from_tle(name, l, lines[i + 1]) {
                Ok(s) => out.push(s),
                Err(e) => errors.push(format!("{}: {e}", name.unwrap_or(&l[..l.len().min(8)]))),
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    (out, errors)
}

/// Standort im erdfesten System.
#[derive(Debug, Clone, Copy)]
struct Site {
    ecef: V3,
    east: V3,
    north: V3,
    up: V3,
}

impl Site {
    fn new(observer: &GeodeticPosition) -> CoreResult<Site> {
        let h = observer_height(observer, &mut Vec::new())?;
        let (lat, lon) = (observer.latitude().radians(), observer.longitude().radians());
        let p = geodetic_to_ecef(lat, lon, h, &WGS84);
        let (sl, cl) = lat.sin_cos();
        let (so, co) = lon.sin_cos();
        Ok(Site {
            ecef: [p.x, p.y, p.z],
            east: [-so, co, 0.0],
            north: [-sl * co, -sl * so, cl],
            up: [cl * co, cl * so, sl],
        })
    }

    /// Standort um `east`/`north` Meter verschoben (gleiche Lotrichtung; für Mittellinien bis einige 10 km).
    fn shifted(&self, east_m: f64, north_m: f64) -> Site {
        Site {
            ecef: add(self.ecef, add(scale(self.east, east_m), scale(self.north, north_m))),
            ..*self
        }
    }

    /// Azimut [°, von Nord über Ost] und Höhe [°] einer erdfesten Richtung.
    fn az_el(&self, d: V3) -> (f64, f64) {
        let u = unit(d);
        let (e, n, z) = (dot(u, self.east), dot(u, self.north), dot(u, self.up));
        (
            e.atan2(n).to_degrees().rem_euclid(360.0),
            z.clamp(-1.0, 1.0).asin().to_degrees(),
        )
    }
}

/// Satellit vom Standort aus (mit Lichtlaufzeit).
#[derive(Debug, Clone, Copy)]
struct Look {
    /// Vektor Standort → Satellit [m], erdfest.
    rel: V3,
    /// Satellit geozentrisch [m], erdfest.
    sat: V3,
}

fn look(sat: &Satellite, site: &Site, t: f64) -> CoreResult<Look> {
    let mut p = sat.itrs_m(t)?;
    let tau = norm(sub(p, site.ecef)) / C_M_PER_S;
    p = sat.itrs_m(t - tau)?;
    Ok(Look {
        rel: sub(p, site.ecef),
        sat: p,
    })
}

/// Sonne für einen Überflug: Richtung erdfest, fortgeschrieben mit der Erddrehung ab `t_ref`.
#[derive(Debug, Clone, Copy)]
struct SunModel {
    t_ref: f64,
    dir: V3,
    distance_m: f64,
}

impl SunModel {
    fn new(ephemeris: &impl Ephemeris, observer: &GeodeticPosition, t: f64) -> CoreResult<SunModel> {
        let frame = ObserverFrame::topocentric(
            ephemeris,
            observer,
            UtcInstant::from_unix_seconds(t)?,
            EarthOrientation::default(),
            &mut Vec::new(),
        )?;
        let s = frame.sight(ephemeris, Body::Sun)?;
        Ok(SunModel {
            t_ref: t,
            dir: mul(&frame.c2t(), s.apparent),
            distance_m: s.distance_au * AU_M,
        })
    }

    fn dir_at(&self, t: f64) -> V3 {
        rot_z(EARTH_ROTATION_RAD_PER_S * (t - self.t_ref), self.dir)
    }
}

/// Sichtbarer Anteil der Sonnenscheibe am Ort des Satelliten (0 Kernschatten … 1 volles Sonnenlicht).
fn sunlit_fraction(sat: V3, sun_dir: V3, sun_distance_m: f64) -> f64 {
    let s = dot(sat, sun_dir);
    if s >= 0.0 {
        return 1.0;
    }
    let p = norm(sub(sat, scale(sun_dir, s)));
    let d = -s;
    let umbra = EARTH_RADIUS_M - d * ((SUN_RADIUS_M - EARTH_RADIUS_M) / sun_distance_m).asin().tan();
    let penumbra = EARTH_RADIUS_M + d * ((SUN_RADIUS_M + EARTH_RADIUS_M) / sun_distance_m).asin().tan();
    if p <= umbra {
        0.0
    } else if p >= penumbra {
        1.0
    } else {
        (p - umbra) / (penumbra - umbra)
    }
}

/// Helligkeit aus Standardhelligkeit, Entfernung, Phasenwinkel und Sonnenanteil.
pub fn magnitude(standard_magnitude: f64, range_km: f64, phase_angle_deg: f64, sunlit: f64) -> Option<f64> {
    if sunlit <= 0.0 {
        return None;
    }
    let phi = phase_angle_deg.to_radians();
    let f = phi.sin() + (std::f64::consts::PI - phi) * phi.cos();
    if f <= 1e-6 {
        return None;
    }
    Some(standard_magnitude + 5.0 * (range_km / 1000.0).log10() - 2.5 * f.log10() - 2.5 * sunlit.log10())
}

/// Satellit zu einem Zeitpunkt am Standort.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PassPoint {
    /// Zeitpunkt.
    pub utc: UtcInstant,
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Höhe ohne Refraktion [°].
    pub elevation_airless_deg: f64,
    /// Beobachtete Höhe (Standardatmosphäre) [°].
    pub elevation_deg: f64,
    /// Entfernung [km].
    pub range_km: f64,
    /// Im Sonnenlicht (mindestens die halbe Sonnenscheibe sichtbar).
    pub sunlit: bool,
    /// Phasenwinkel am Satelliten (Sonne – Satellit – Beobachter) [°].
    pub phase_angle_deg: f64,
    /// Sonnenhöhe am Standort ohne Refraktion [°].
    pub sun_elevation_deg: f64,
    /// Helligkeit [mag] (nur mit Standardhelligkeit und im Sonnenlicht).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magnitude: Option<f64>,
}

fn point(
    sat: &Satellite,
    site: &Site,
    sun: &SunModel,
    t: f64,
    standard_magnitude: Option<f64>,
) -> CoreResult<PassPoint> {
    let l = look(sat, site, t)?;
    let (az, el) = site.az_el(l.rel);
    let sun_dir = sun.dir_at(t);
    let lit = sunlit_fraction(l.sat, sun_dir, sun.distance_m);
    let to_observer = unit(scale(l.rel, -1.0));
    let phase = dot(sun_dir, to_observer).clamp(-1.0, 1.0).acos().to_degrees();
    let range_km = norm(l.rel) / 1000.0;
    let (_, sun_el) = site.az_el(sun_dir);
    Ok(PassPoint {
        utc: UtcInstant::from_unix_seconds(t)?,
        azimuth_deg: az,
        elevation_airless_deg: el,
        elevation_deg: refraction::apparent_elevation(Angle::from_degrees(el)).degrees(),
        range_km,
        sunlit: lit >= 0.5,
        phase_angle_deg: phase,
        sun_elevation_deg: sun_el,
        magnitude: standard_magnitude.and_then(|m| magnitude(m, range_km, phase, lit)),
    })
}

/// Einstellungen der Überflugsuche.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PassOptions {
    /// Mindesthöhe ohne Refraktion für «sichtbar» und für die Liste [°] (0–80).
    pub min_elevation_deg: f64,
    /// Standardhelligkeit [mag] (in 1000 km, Phasenwinkel 90°), wenn bekannt.
    #[serde(default)]
    pub standard_magnitude: Option<f64>,
    /// Transite vor Sonne und Mond suchen.
    pub transits: bool,
}

impl Default for PassOptions {
    fn default() -> Self {
        PassOptions {
            min_elevation_deg: 10.0,
            standard_magnitude: None,
            transits: true,
        }
    }
}

/// Sichtbarer Abschnitt eines Überflugs (Satellit im Sonnenlicht, Himmel dunkel, über der Mindesthöhe).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisibleSegment {
    /// Beginn.
    pub start: PassPoint,
    /// Ende.
    pub end: PassPoint,
    /// Hellste Helligkeit im Abschnitt [mag] (Stützpunkte alle 5 s).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brightest_magnitude: Option<f64>,
}

/// Transit oder Beinahe-Transit vor Sonne oder Mond.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BodyTransit {
    /// Sonne oder Mond.
    pub body: Body,
    /// Zeitpunkt des engsten Abstands.
    pub utc: UtcInstant,
    /// Engster Abstand der Mittelpunkte am Standort [°].
    pub separation_deg: f64,
    /// Scheinbarer Halbmesser der Scheibe [°].
    pub body_radius_deg: f64,
    /// Eintritt in die Scheibe (nur bei Transit am Standort).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ingress: Option<UtcInstant>,
    /// Austritt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub egress: Option<UtcInstant>,
    /// Dauer vor der Scheibe [s].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_s: Option<f64>,
    /// Entfernung des Satelliten [km].
    pub range_km: f64,
    /// Azimut der Scheibe [°].
    pub body_azimuth_deg: f64,
    /// Beobachtete Höhe der Scheibe [°].
    pub body_elevation_deg: f64,
    /// Abstand des Standorts zur Mittellinie [km] (kleinste Verschiebung, bei der der Satellit durch die Mitte
    /// geht).
    pub centerline_offset_km: f64,
    /// Richtung dieser Verschiebung [°, Azimut].
    pub centerline_azimuth_deg: f64,
}

impl BodyTransit {
    /// Am Standort ein Transit (Satellit vor der Scheibe).
    pub fn is_transit(&self) -> bool {
        self.separation_deg <= self.body_radius_deg
    }
}

/// Ein Überflug.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SatellitePass {
    /// Katalognummer.
    pub norad_id: u64,
    /// Name.
    pub name: String,
    /// Aufgang (Höhe 0° ohne Refraktion) bzw. Beginn der Suche.
    pub rise: PassPoint,
    /// Höchster Punkt.
    pub culmination: PassPoint,
    /// Untergang bzw. Ende der Suche.
    pub set: PassPoint,
    /// Lief schon zu Beginn der Suche.
    pub start_open: bool,
    /// Dauert über das Ende der Suche hinaus.
    pub end_open: bool,
    /// Sichtbare Abschnitte.
    pub visible: Vec<VisibleSegment>,
    /// Transite und Beinahe-Transite (engster Abstand ≤ 2°).
    pub transits: Vec<BodyTransit>,
    /// Alter der Bahnelemente beim höchsten Punkt [d].
    pub element_age_days: f64,
}

fn golden_max(a: f64, b: f64, tol: f64, f: &mut dyn FnMut(f64) -> CoreResult<f64>) -> CoreResult<(f64, f64)> {
    let g = (5f64.sqrt() - 1.0) / 2.0;
    let (mut a, mut b) = (a, b);
    let mut c = b - g * (b - a);
    let mut d = a + g * (b - a);
    let (mut fc, mut fd) = (f(c)?, f(d)?);
    while b - a > tol {
        if fc > fd {
            b = d;
            d = c;
            fd = fc;
            c = b - g * (b - a);
            fc = f(c)?;
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + g * (b - a);
            fd = f(d)?;
        }
    }
    let t = 0.5 * (a + b);
    Ok((t, f(t)?))
}

fn bisect(a: f64, b: f64, tol: f64, f: &mut dyn FnMut(f64) -> CoreResult<f64>) -> CoreResult<f64> {
    let (mut lo, mut hi) = (a, b);
    let flo_neg = f(lo)? < 0.0;
    while hi - lo > tol {
        let m = 0.5 * (lo + hi);
        if (f(m)? < 0.0) == flo_neg {
            lo = m;
        } else {
            hi = m;
        }
    }
    Ok(0.5 * (lo + hi))
}

fn check_window(from: UtcInstant, to: UtcInstant) -> CoreResult<(f64, f64)> {
    let (a, b) = (from.unix_seconds(), to.unix_seconds());
    if b <= a || b - a > MAX_PASS_WINDOW_DAYS * 86_400.0 {
        return Err(CoreError::ValueOutOfRange {
            field: "timeWindow",
            reason: "Ende muss nach dem Anfang liegen, höchstens 10 Tage",
        });
    }
    Ok((a, b))
}

/// Überflüge eines Satelliten am Standort im Zeitfenster (höchstens 10 Tage). Ausgegeben werden Überflüge mit
/// grösster Höhe ≥ Mindesthöhe und Überflüge mit (Beinahe-)Transit.
pub fn satellite_passes(
    ephemeris: &impl Ephemeris,
    sat: &Satellite,
    observer: &GeodeticPosition,
    from: UtcInstant,
    to: UtcInstant,
    options: PassOptions,
) -> CoreResult<Vec<SatellitePass>> {
    if !(0.0..=80.0).contains(&options.min_elevation_deg) {
        return Err(CoreError::ValueOutOfRange {
            field: "minElevationDeg",
            reason: "0° bis 80°",
        });
    }
    let (a, b) = check_window(from, to)?;
    let site = Site::new(observer)?;
    let mut el = |t: f64| -> CoreResult<f64> { Ok(site.az_el(look(sat, &site, t)?.rel).1) };

    // Abschnitte mit Höhe > 0 aus der Abtastung, flache Maxima zwischen Stützpunkten eingeschlossen.
    let n = ((b - a) / PASS_STEP_S).ceil() as usize;
    let ts: Vec<f64> = (0..=n).map(|i| (a + i as f64 * PASS_STEP_S).min(b)).collect();
    let mut es = Vec::with_capacity(ts.len());
    for &t in &ts {
        es.push(el(t)?);
    }
    let mut intervals: Vec<(f64, f64, bool, bool)> = Vec::new();
    let mut i = 0;
    while i < ts.len() {
        if es[i] >= 0.0 {
            let start_open = i == 0;
            let rise = if start_open {
                a
            } else {
                bisect(ts[i - 1], ts[i], PASS_TOLERANCE_S, &mut el)?
            };
            let mut j = i;
            while j + 1 < ts.len() && es[j + 1] >= 0.0 {
                j += 1;
            }
            let end_open = j + 1 == ts.len();
            let set = if end_open {
                b
            } else {
                bisect(ts[j], ts[j + 1], PASS_TOLERANCE_S, &mut el)?
            };
            intervals.push((rise, set, start_open, end_open));
            i = j + 1;
        } else {
            if i > 0 && i + 1 < ts.len() && es[i] > es[i - 1] && es[i] >= es[i + 1] && es[i] > -1.5 {
                let (tm, em) = golden_max(ts[i - 1], ts[i + 1], PASS_TOLERANCE_S, &mut el)?;
                if em > 0.0 {
                    let rise = bisect(ts[i - 1], tm, PASS_TOLERANCE_S, &mut el)?;
                    let set = bisect(tm, ts[i + 1], PASS_TOLERANCE_S, &mut el)?;
                    intervals.push((rise, set, false, false));
                }
            }
            i += 1;
        }
    }

    let mut out = Vec::new();
    for (rise, set, start_open, end_open) in intervals {
        let (tc, _) = golden_max(rise, set, PASS_TOLERANCE_S, &mut el)?;
        let sun = SunModel::new(ephemeris, observer, tc)?;
        let sm = options.standard_magnitude;
        let culmination = point(sat, &site, &sun, tc, sm)?;
        let transits = if options.transits {
            transits_in_pass(ephemeris, sat, observer, &site, &sun, rise, set)?
        } else {
            Vec::new()
        };
        if culmination.elevation_airless_deg < options.min_elevation_deg && transits.is_empty() {
            continue;
        }
        let visible = visible_segments(sat, &site, &sun, rise, set, options)?;
        out.push(SatellitePass {
            norad_id: sat.norad_id,
            name: sat.name.clone(),
            rise: point(sat, &site, &sun, rise, sm)?,
            culmination,
            set: point(sat, &site, &sun, set, sm)?,
            start_open,
            end_open,
            visible,
            transits,
            element_age_days: sat.age_days(culmination.utc),
        });
    }
    Ok(out)
}

/// Sichtbarkeitsmass: > 0, wenn Satellit über der Mindesthöhe, im Sonnenlicht und der Himmel dunkel ist.
fn visibility_margin(sat: &Satellite, site: &Site, sun: &SunModel, t: f64, min_el: f64) -> CoreResult<f64> {
    let l = look(sat, site, t)?;
    let (_, el) = site.az_el(l.rel);
    let sun_dir = sun.dir_at(t);
    let (_, sun_el) = site.az_el(sun_dir);
    let lit = sunlit_fraction(l.sat, sun_dir, sun.distance_m) - 0.5;
    Ok((el - min_el).min(DARK_SUN_ELEVATION_DEG - sun_el).min(lit * 10.0))
}

fn visible_segments(
    sat: &Satellite,
    site: &Site,
    sun: &SunModel,
    rise: f64,
    set: f64,
    options: PassOptions,
) -> CoreResult<Vec<VisibleSegment>> {
    let min_el = options.min_elevation_deg;
    let mut f = |t: f64| visibility_margin(sat, site, sun, t, min_el);
    let n = ((set - rise) / VISIBILITY_STEP_S).ceil().max(1.0) as usize;
    let ts: Vec<f64> = (0..=n)
        .map(|i| (rise + i as f64 * VISIBILITY_STEP_S).min(set))
        .collect();
    let mut vs = Vec::with_capacity(ts.len());
    for &t in &ts {
        vs.push(f(t)?);
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < ts.len() {
        if vs[i] > 0.0 {
            let start = if i == 0 {
                ts[0]
            } else {
                bisect(ts[i - 1], ts[i], PASS_TOLERANCE_S, &mut f)?
            };
            let mut j = i;
            while j + 1 < ts.len() && vs[j + 1] > 0.0 {
                j += 1;
            }
            let end = if j + 1 == ts.len() {
                ts[j]
            } else {
                bisect(ts[j], ts[j + 1], PASS_TOLERANCE_S, &mut f)?
            };
            let mut brightest: Option<f64> = None;
            if let Some(sm) = options.standard_magnitude {
                for &t in ts
                    .iter()
                    .filter(|&&t| t >= start && t <= end)
                    .chain([start, end].iter())
                {
                    if let Some(m) = point(sat, site, sun, t, Some(sm))?.magnitude {
                        brightest = Some(brightest.map_or(m, |b: f64| b.min(m)));
                    }
                }
            }
            out.push(VisibleSegment {
                start: point(sat, site, sun, start, options.standard_magnitude)?,
                end: point(sat, site, sun, end, options.standard_magnitude)?,
                brightest_magnitude: brightest,
            });
            i = j + 1;
        } else {
            i += 1;
        }
    }
    Ok(out)
}

/// Sonne oder Mond erdfest relativ zum (unverschobenen) Standort [m] und Halbmesser [rad] – volle scheinbare Kette.
fn body_at(ephemeris: &impl Ephemeris, observer: &GeodeticPosition, body: Body, t: f64) -> CoreResult<(V3, f64)> {
    let frame = ObserverFrame::topocentric(
        ephemeris,
        observer,
        UtcInstant::from_unix_seconds(t)?,
        EarthOrientation::default(),
        &mut Vec::new(),
    )?;
    let s = frame.sight(ephemeris, body)?;
    let d = s.distance_au * AU_M;
    Ok((
        scale(mul(&frame.c2t(), s.apparent), d),
        (body.mean_radius_m() / d).asin(),
    ))
}

/// Stützpunkte der Scheibe (erdfest) mit linearer Interpolation (Fehler < 0,2″ bei 10 s Abstand).
struct BodyPath {
    t0: f64,
    step: f64,
    samples: Vec<(V3, f64)>,
}

impl BodyPath {
    fn new(ephemeris: &impl Ephemeris, observer: &GeodeticPosition, body: Body, a: f64, b: f64) -> CoreResult<Self> {
        let step = 10.0;
        let n = ((b - a) / step).ceil() as usize + 1;
        let mut samples = Vec::with_capacity(n + 1);
        for i in 0..=n {
            samples.push(body_at(ephemeris, observer, body, a + i as f64 * step)?);
        }
        Ok(BodyPath { t0: a, step, samples })
    }

    fn at(&self, t: f64) -> (V3, f64) {
        let x = ((t - self.t0) / self.step).clamp(0.0, (self.samples.len() - 1) as f64);
        let i = (x.floor() as usize).min(self.samples.len() - 2);
        let u = x - i as f64;
        let (p0, r0) = self.samples[i];
        let (p1, r1) = self.samples[i + 1];
        (add(scale(p0, 1.0 - u), scale(p1, u)), r0 + (r1 - r0) * u)
    }
}

fn angle(a: V3, b: V3) -> f64 {
    norm(cross(a, b)).atan2(dot(a, b))
}

/// Abstand [rad] Satellit – Scheibenmitte vom (verschobenen) Standort; `shift` = Verschiebung erdfest [m].
fn separation(sat: &Satellite, site: &Site, shift: V3, path: &BodyPath, t: f64) -> CoreResult<(f64, f64, V3, V3)> {
    let l = look(sat, site, t)?;
    let (body, r) = path.at(t);
    let body_rel = sub(body, shift);
    Ok((angle(l.rel, body_rel), r, l.rel, body_rel))
}

#[allow(clippy::too_many_arguments)]
fn transits_in_pass(
    ephemeris: &impl Ephemeris,
    sat: &Satellite,
    observer: &GeodeticPosition,
    site: &Site,
    sun: &SunModel,
    rise: f64,
    set: f64,
) -> CoreResult<Vec<BodyTransit>> {
    let mut out = Vec::new();
    let tc = 0.5 * (rise + set);
    for body in [Body::Sun, Body::Moon] {
        // Grobprüfung mit der Scheibe zur Mitte des Überflugs, fortgeschrieben mit der Erddrehung.
        let dir = match body {
            Body::Sun => sun.dir,
            _ => unit(body_at(ephemeris, observer, body, tc)?.0),
        };
        let coarse = |t: f64| rot_z(EARTH_ROTATION_RAD_PER_S * (t - tc), dir);
        if site.az_el(dir).1 < -3.0 {
            continue;
        }
        let mut best = (f64::INFINITY, tc);
        let mut t = rise;
        while t <= set {
            let s = angle(look(sat, site, t)?.rel, coarse(t));
            if s < best.0 {
                best = (s, t);
            }
            t += 1.0;
        }
        if best.0.to_degrees() > NEAR_TRANSIT_DEG + 1.0 {
            continue;
        }
        let path = BodyPath::new(ephemeris, observer, body, best.1 - 60.0, best.1 + 60.0)?;
        if let Some(tr) = refine_transit(sat, site, &path, body, best.1)? {
            out.push(tr);
        }
    }
    Ok(out)
}

fn closest(sat: &Satellite, site: &Site, shift: V3, path: &BodyPath, near: f64, span: f64) -> CoreResult<(f64, f64)> {
    let mut f = |t: f64| -> CoreResult<f64> { Ok(-separation(sat, site, shift, path, t)?.0) };
    // Abstand im Schritt 0,5 s, dann Goldener Schnitt.
    let mut best = (f64::NEG_INFINITY, near);
    let mut t = near - span;
    while t <= near + span {
        let v = f(t)?;
        if v > best.0 {
            best = (v, t);
        }
        t += 0.5;
    }
    let (t, v) = golden_max(best.1 - 0.5, best.1 + 0.5, TRANSIT_TOLERANCE_S, &mut f)?;
    Ok((t, -v))
}

/// Ablage Satellit – Scheibenmitte in der Tangentialebene um die Scheibenrichtung [rad].
fn offset(sat: &Satellite, site: &Site, shift: V3, path: &BodyPath, t: f64) -> CoreResult<[f64; 2]> {
    let (_, _, s, b) = separation(sat, site, shift, path, t)?;
    let bu = unit(b);
    let e1 = unit(cross([0.0, 0.0, 1.0], bu));
    let e2 = cross(bu, e1);
    let su = unit(s);
    let k = dot(su, bu);
    Ok([dot(su, e1) / k, dot(su, e2) / k])
}

fn refine_transit(
    sat: &Satellite,
    site: &Site,
    path: &BodyPath,
    body: Body,
    near: f64,
) -> CoreResult<Option<BodyTransit>> {
    let zero = [0.0; 3];
    let (t_min, sep) = closest(sat, site, zero, path, near, 30.0)?;
    if sep.to_degrees() > NEAR_TRANSIT_DEG {
        return Ok(None);
    }
    let (_, radius, sat_rel, body_rel) = separation(sat, site, zero, path, t_min)?;
    let (body_az, body_el) = site.az_el(body_rel);
    if body_el < -1.0 {
        return Ok(None);
    }
    let (mut ingress, mut egress, mut duration) = (None, None, None);
    if sep <= radius {
        let mut g = |t: f64| -> CoreResult<f64> { Ok(separation(sat, site, zero, path, t)?.0 - radius) };
        let i = bisect(t_min - 20.0, t_min, TRANSIT_TOLERANCE_S, &mut g)?;
        let e = bisect(t_min, t_min + 20.0, TRANSIT_TOLERANCE_S, &mut g)?;
        ingress = Some(UtcInstant::from_unix_seconds(i)?);
        egress = Some(UtcInstant::from_unix_seconds(e)?);
        duration = Some(e - i);
    }
    // Mittellinie: kleinste Verschiebung (Ost, Nord), bei der der engste Abstand 0 wird (lineares Modell, iteriert).
    let (mut de, mut dn, mut t_c) = (0.0, 0.0, t_min);
    for _ in 0..4 {
        let shift = add(scale(site.east, de), scale(site.north, dn));
        let s = site.shifted(de, dn);
        t_c = closest(sat, &s, shift, path, t_c, 5.0)?.0;
        let p = offset(sat, &s, shift, path, t_c)?;
        let p1 = offset(sat, &s, shift, path, t_c + 0.2)?;
        let v = [p1[0] - p[0], p1[1] - p[1]];
        let vn = v[0].hypot(v[1]);
        if vn == 0.0 {
            break;
        }
        let n = [-v[1] / vn, v[0] / vn];
        let h = 1000.0;
        let pe = offset(
            sat,
            &site.shifted(de + h, dn),
            add(shift, scale(site.east, h)),
            path,
            t_c,
        )?;
        let pn = offset(
            sat,
            &site.shifted(de, dn + h),
            add(shift, scale(site.north, h)),
            path,
            t_c,
        )?;
        let a = [
            ((pe[0] - p[0]) * n[0] + (pe[1] - p[1]) * n[1]) / h,
            ((pn[0] - p[0]) * n[0] + (pn[1] - p[1]) * n[1]) / h,
        ];
        let aa = a[0] * a[0] + a[1] * a[1];
        if aa == 0.0 {
            break;
        }
        let c = -(n[0] * p[0] + n[1] * p[1]) / aa;
        de += c * a[0];
        dn += c * a[1];
        if (c * aa.sqrt()).abs() < 1e-7 {
            break;
        }
    }
    Ok(Some(BodyTransit {
        body,
        utc: UtcInstant::from_unix_seconds(t_min)?,
        separation_deg: sep.to_degrees(),
        body_radius_deg: radius.to_degrees(),
        ingress,
        egress,
        duration_s: duration,
        range_km: norm(sat_rel) / 1000.0,
        body_azimuth_deg: body_az,
        body_elevation_deg: refraction::apparent_elevation(Angle::from_degrees(body_el)).degrees(),
        centerline_offset_km: de.hypot(dn) / 1000.0,
        centerline_azimuth_deg: de.atan2(dn).to_degrees().rem_euclid(360.0),
    }))
}

/// Engster Abstand [°] am um (Ost, Nord) [m] verschobenen Standort – zur Prüfung der Mittellinie.
pub fn transit_separation_at(
    ephemeris: &impl Ephemeris,
    sat: &Satellite,
    observer: &GeodeticPosition,
    body: Body,
    near: UtcInstant,
    east_m: f64,
    north_m: f64,
) -> CoreResult<(UtcInstant, f64)> {
    let site = Site::new(observer)?;
    let t = near.unix_seconds();
    let path = BodyPath::new(ephemeris, observer, body, t - 60.0, t + 60.0)?;
    let shift = add(scale(site.east, east_m), scale(site.north, north_m));
    let (tm, sep) = closest(sat, &site.shifted(east_m, north_m), shift, &path, t, 30.0)?;
    Ok((UtcInstant::from_unix_seconds(tm)?, sep.to_degrees()))
}

/// Satellit zu einem Zeitpunkt am Standort.
pub fn satellite_point(
    ephemeris: &impl Ephemeris,
    sat: &Satellite,
    observer: &GeodeticPosition,
    utc: UtcInstant,
    standard_magnitude: Option<f64>,
) -> CoreResult<PassPoint> {
    let site = Site::new(observer)?;
    let t = utc.unix_seconds();
    let sun = SunModel::new(ephemeris, observer, t)?;
    point(sat, &site, &sun, t, standard_magnitude)
}

/// Lage zu genau einem Zeitpunkt, auch unter dem Horizont (für «Folgen» im Sucher).
pub fn satellite_position(
    ephemeris: &impl Ephemeris,
    sat: &Satellite,
    observer: &GeodeticPosition,
    at: UtcInstant,
) -> CoreResult<PassPoint> {
    let (a, _) = check_window(at, at.plus_seconds(1.0)?)?;
    let sun = SunModel::new(ephemeris, observer, a)?;
    point(sat, &Site::new(observer)?, &sun, a, None)
}

/// Bahn am Himmel in festen Schritten (für Sucher und Horizont): nur Punkte mit mindestens `min_elevation_deg` (ohne Refraktion);
/// `-90.0` liefert die ganze Bahn, auch unter dem Horizont.
pub fn satellite_track(
    ephemeris: &impl Ephemeris,
    sat: &Satellite,
    observer: &GeodeticPosition,
    from: UtcInstant,
    to: UtcInstant,
    step_s: f64,
    min_elevation_deg: f64,
) -> CoreResult<Vec<PassPoint>> {
    let (a, b) = check_window(from, to)?;
    if !(step_s.is_finite() && step_s >= 1.0) || (b - a) / step_s > 5000.0 {
        return Err(CoreError::ValueOutOfRange {
            field: "stepS",
            reason: "mindestens 1 s, höchstens 5000 Punkte",
        });
    }
    let site = Site::new(observer)?;
    let sun = SunModel::new(ephemeris, observer, 0.5 * (a + b))?;
    let mut out = Vec::new();
    let mut t = a;
    while t <= b + 1e-9 {
        let p = point(sat, &site, &sun, t, None)?;
        if p.elevation_airless_deg >= min_elevation_deg {
            out.push(p);
        }
        t += step_s;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Vallado et al. (2006), «Revisiting Spacetrack Report #3», Testsatz SGP4-VER (über die Bibliothek `sgp4`):
    // Satellit 00005, TEME-Ort zur Epoche und nach 360 min.
    const L1: &str = "1 00005U 58002B   00179.78495062  .00000023  00000-0  28098-4 0  4753";
    const L2: &str = "2 00005  34.2682 348.7242 1859667 331.7664  19.3264 10.82419157413667";

    /// Die Bibliothek im AFSPC-Modus trifft Vallados Referenz auf < 1 mm; die App rechnet im empfohlenen Modus der
    /// Bibliothek (genauere Epoche), der davon um höchstens 50 m abweicht (hier 20 m nach 6 h).
    #[test]
    fn sgp4_matches_vallado_reference() {
        let r0 = [7_022.465_292_66, -1_400.082_967_55, 0.039_951_55];
        let r1 = [-7_154.031_202_02, -3_783.176_825_04, -3_536.194_122_94];
        let e = sgp4::Elements::from_tle(None, L1.as_bytes(), L2.as_bytes()).expect("tle");
        let c = sgp4::Constants::from_elements_afspc_compatibility_mode(&e).expect("c");
        for (m, r) in [(0.0, r0), (360.0, r1)] {
            let p = c
                .propagate_afspc_compatibility_mode(sgp4::MinutesSinceEpoch(m))
                .expect("p")
                .position;
            assert!(norm(sub(p, r)) < 1e-6, "AFSPC {m} min");
        }
        let s = Satellite::from_tle(Some("VANGUARD 1"), L1, L2).expect("tle");
        for (m, r) in [(0.0, r0), (360.0, r1)] {
            let p = s.teme_m(s.epoch_unix + m * 60.0).expect("p");
            let d = norm(sub(scale(p, 1e-3), r));
            assert!(d < 0.05, "Abweichung {d} km nach {m} min");
        }
    }

    #[test]
    fn tle_text_with_names_and_bad_checksum() {
        let text = format!(
            "VANGUARD 1\n{L1}\n{L2}\n0 KAPUTT\n{}\n{L2}\n",
            L1.replace("4753", "4754")
        );
        let (sats, errors) = parse_tle_text(&text);
        assert_eq!(sats.len(), 1);
        assert_eq!(sats[0].name, "VANGUARD 1");
        assert_eq!(sats[0].norad_id, 5);
        assert_eq!(errors.len(), 1);
        assert!(errors[0].starts_with("KAPUTT"), "{errors:?}");
    }

    #[test]
    fn shadow_and_magnitude() {
        let sun = [1.0, 0.0, 0.0];
        let d = AU_M;
        assert_eq!(sunlit_fraction([7.0e6, 0.0, 0.0], sun, d), 1.0);
        assert_eq!(sunlit_fraction([-7.0e6, 0.0, 0.0], sun, d), 0.0);
        assert_eq!(sunlit_fraction([-7.0e6, 7.0e6, 0.0], sun, d), 1.0);
        // Phasenwinkel 90°, 1000 km: Standardhelligkeit.
        let m = magnitude(-1.8, 1000.0, 90.0, 1.0).expect("m");
        assert!((m + 1.8).abs() < 1e-12);
        // Volle Phase: heller um 2,5·log₁₀ π = 1,243 mag.
        let m0 = magnitude(-1.8, 1000.0, 0.0, 1.0).expect("m0");
        assert!((m0 - (-1.8 - 2.5 * std::f64::consts::PI.log10())).abs() < 1e-12);
        assert!(magnitude(-1.8, 1000.0, 90.0, 0.0).is_none());
    }
}
