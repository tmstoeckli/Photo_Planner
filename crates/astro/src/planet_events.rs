//! Ereignisfindung für Planeten (AST-003, P4 Etappe 1, ADR-0029).
//!
//! Abnahmekriterium: «automatische Ereignisfindung mit dokumentierter numerischer Suchauflösung». Jede Suche
//! besteht aus einer **groben Abtastung** mit fester, dokumentierter Schrittweite und einer **Verfeinerung**:
//!
//! | Ereignis | Bedingung | Abtastung | Verfeinerung |
//! |---|---|---|---|
//! | Opposition, Konjunktion mit der Sonne | geozentrische scheinbare ekliptikale Länge Planet − Sonne = 180° bzw. 0° | 1 d | Bisektion auf 1 s |
//! | grösste Elongation (Merkur, Venus) | Maximum des geozentrischen Winkelabstands zur Sonne | 1 d | Goldener Schnitt auf 60 s |
//! | Konjunktion Planet–Planet | gleiche geozentrische ekliptikale Länge | 1 d | Bisektion auf 1 s |
//! | Konjunktion Mond–Planet | gleiche geozentrische ekliptikale Länge | 6 h | Bisektion auf 1 s |
//! | engster Abstand am Standort | Minimum des topozentrischen scheinbaren Abstands | 30 min in ± 12 h (Mond) / 6 h in ± 5 d | Goldener Schnitt auf 1 s |
//! | Bedeckung durch den Mond, Merkur-/Venustransit | Abstand der Mittelpunkte = R ± r am Standort | Kandidat aus der Konjunktion (Breitendifferenz < 1,35° bzw. Elongation < 0,307°), Minimum im Schritt 5 min (Mond) / 10 min | Bisektion auf 0,1 s |
//! | frei definierter Winkelabstand | topozentrischer Abstand ≤ θ | 1 h (Mond), 6 h (Sonne, Merkur, Venus), 1 d | Bisektion auf 1 s |
//!
//! Die grobe Abtastung rechnet geozentrisch und astrometrisch (eine Erdposition je Zeitpunkt, Lichtlaufzeit,
//! ohne Aberration); verfeinert wird immer mit der vollen scheinbaren Kette ([`crate::topocentric`]).
//! **Garantie:** Bei Nullstellen der Längendifferenz geht ein Ereignis nur verloren, wenn zwei gleichartige
//! Ereignisse näher als ein Abtastschritt beieinander liegen (kürzester Abstand: Planet–Planet Wochen, Mond–Planet
//! ≈ 27 d). Beim Winkelabstand werden die Kandidatenfenster mit einer Schranke der Abstandsänderung
//! ([`MAX_RATE_MOON_DEG_PER_H`], [`MAX_RATE_DEG_PER_H`]) und der grössten Parallaxe erweitert; so fällt kein
//! Abschnitt mit Abstand ≤ θ zwischen zwei Abtastpunkte. Ein Abschnitt, der kürzer als die Verfeinerungsschritte
//! (10 min mit Mond, 1 h sonst) ist und ganz zwischen zwei Stützpunkten liegt, wird über das Minimum gefunden.

use crate::ephemeris::{plan94_heliocentric_au, Body, Ephemeris};
use crate::events::at;
use crate::planets::planet_in_frame;
use crate::refraction;
use crate::topocentric::{EarthOrientation, ObserverFrame, AU_M, C_AU_PER_DAY};
use crate::vector::{dot, norm, sub, unit, V3};
use pp_core::coords::GeodeticPosition;
use pp_core::time::UtcInstant;
use pp_core::units::Angle;
use pp_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

/// Längster Suchzeitraum [Jahre].
pub const MAX_SEARCH_YEARS: f64 = 30.0;
/// Abtastschritt Ereignisse mit der Sonne und Planet–Planet [s].
pub const STEP_PLANET_S: f64 = 86_400.0;
/// Abtastschritt Konjunktion Mond–Planet [s].
pub const STEP_MOON_S: f64 = 6.0 * 3600.0;
/// Zeitauflösung der Nullstellen (Konjunktionen, Opposition, Kreuzungen des Winkelabstands) [s].
pub const ROOT_TOLERANCE_S: f64 = 1.0;
/// Zeitauflösung der Kontakte bei Bedeckungen und Transiten [s].
pub const CONTACT_TOLERANCE_S: f64 = 0.1;
/// Zeitauflösung des engsten Abstands [s] (das Minimum ist flach: 1 s ändert den Abstand um < 0,001″).
pub const MINIMUM_TOLERANCE_S: f64 = 1.0;
/// Zeitauflösung der grössten Elongation [s] (Maximum sehr flach: ± 1 h ändert die Elongation um < 1″).
pub const ELONGATION_TOLERANCE_S: f64 = 60.0;
/// Schranke der Änderung des geozentrischen Winkelabstands Mond–Körper [°/h] (Mond höchstens 0,64°/h, Planet
/// höchstens 0,1°/h).
pub const MAX_RATE_MOON_DEG_PER_H: f64 = 0.75;
/// Schranke der Änderung des Winkelabstands zweier Körper ohne Mond [°/h] (Merkur bis 2,2°/d, Sonne 1,02°/d).
pub const MAX_RATE_DEG_PER_H: f64 = 0.15;
/// Grösste Horizontalparallaxe des Mondes [°] (Perigäum) plus Rand.
const MOON_PARALLAX_MARGIN_DEG: f64 = 1.05;
/// Grösste Parallaxe der übrigen Körper [°] (Venus in unterer Konjunktion 0,01°).
const PARALLAX_MARGIN_DEG: f64 = 0.012;

/// Art des Ereignisses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PlanetEventKind {
    /// Opposition (Mars bis Neptun): Länge Planet − Sonne = 180°.
    Opposition,
    /// Konjunktion mit der Sonne (Mars bis Neptun).
    SolarConjunction,
    /// Untere Konjunktion (Merkur, Venus: zwischen Erde und Sonne).
    InferiorConjunction,
    /// Obere Konjunktion (Merkur, Venus: hinter der Sonne).
    SuperiorConjunction,
    /// Grösste östliche Elongation (Abendhimmel).
    GreatestElongationEast,
    /// Grösste westliche Elongation (Morgenhimmel).
    GreatestElongationWest,
    /// Konjunktion zweier Planeten.
    PlanetConjunction,
    /// Konjunktion Mond–Planet.
    MoonConjunction,
    /// Bedeckung eines Planeten durch den Mond am Standort.
    Occultation,
    /// Merkur- oder Venustransit vor der Sonne am Standort.
    Transit,
    /// Frei definierter Winkelabstand unterschritten.
    Separation,
}

/// Welche Ereignisse gesucht werden.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanetEventOptions {
    /// Opposition, Konjunktion mit der Sonne, grösste Elongation.
    pub sun: bool,
    /// Konjunktionen Planet–Planet.
    pub planets: bool,
    /// Konjunktionen Mond–Planet und Bedeckungen durch den Mond.
    pub moon: bool,
    /// Merkur- und Venustransite.
    pub transits: bool,
}

impl Default for PlanetEventOptions {
    fn default() -> Self {
        PlanetEventOptions {
            sun: true,
            planets: true,
            moon: true,
            transits: true,
        }
    }
}

/// Lage eines Körpers am Standort zu einem Zeitpunkt.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BodySight {
    /// Körper.
    pub body: Body,
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Beobachtete Höhe (Standardatmosphäre) [°].
    pub elevation_deg: f64,
    /// Helligkeit [mag] (nur Planeten).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magnitude: Option<f64>,
}

/// Engster Abstand am Standort.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClosestApproach {
    /// Zeitpunkt.
    pub utc: UtcInstant,
    /// Topozentrischer scheinbarer Abstand der Mittelpunkte [°].
    pub separation_deg: f64,
}

/// Kontakt einer Bedeckung oder eines Transits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskContact {
    /// «I», «II», «Max», «III», «IV».
    pub label: String,
    /// Zeitpunkt.
    pub utc: UtcInstant,
    /// Lage der grossen Scheibe (Mond bzw. Sonne): Azimut [°].
    pub azimuth_deg: f64,
    /// Beobachtete Höhe der grossen Scheibe [°].
    pub elevation_deg: f64,
    /// Beobachtete Höhe der Sonne [°].
    pub sun_elevation_deg: f64,
    /// Unsicherheit der Zeit [s] aus der Richtungsschranke der Ephemeride und der Annäherungsgeschwindigkeit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_uncertainty_s: Option<f64>,
}

/// Abschnitt mit Abstand ≤ θ.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeparationInterval {
    /// Beginn (Abstand fällt unter θ) – bei `startOpen` der Beginn der Suche.
    pub start: UtcInstant,
    /// Ende (Abstand steigt über θ) – bei `endOpen` das Ende der Suche.
    pub end: UtcInstant,
    /// Abschnitt lief schon zu Beginn der Suche.
    pub start_open: bool,
    /// Abschnitt dauert über das Ende der Suche hinaus.
    pub end_open: bool,
    /// Unsicherheit von Beginn und Ende [s] (Richtungsschranke / Änderung des Abstands).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_uncertainty_s: Option<[f64; 2]>,
}

/// Ein gefundenes Ereignis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanetEvent {
    /// Art.
    pub kind: PlanetEventKind,
    /// Beteiligte Körper (Planet; bei Paaren beide, der Mond bzw. die Sonne zuerst).
    pub bodies: Vec<Body>,
    /// Zeitpunkt des Ereignisses nach Definition (Konjunktion: gleiche Länge; Bedeckung/Transit/Abstand: engster
    /// Abstand).
    pub utc: UtcInstant,
    /// Kennwert [°]: Konjunktion = Breitenunterschied erster minus zweiter Körper (> 0: erster nördlich);
    /// Elongation = Winkelabstand zur Sonne; Opposition = Abstand zur Gegenrichtung der Sonne.
    pub value_deg: f64,
    /// Engster Abstand am Standort (Konjunktionen, Bedeckungen, Transite, Winkelabstand).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closest: Option<ClosestApproach>,
    /// Kontakte (Bedeckung, Transit): I, II, Max, III, IV; II/III fehlen bei streifendem Verlauf.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contacts: Vec<DiskContact>,
    /// Abschnitt (frei definierter Winkelabstand).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interval: Option<SeparationInterval>,
    /// Lage der Körper am Standort zum Zeitpunkt (bzw. beim engsten Abstand).
    pub sights: Vec<BodySight>,
    /// Beobachtete Höhe der Sonne am Standort zum Zeitpunkt [°].
    pub sun_elevation_deg: f64,
    /// Unsicherheit der Zeit [s] (Nullstellen: Richtungsschranke beider Körper / Änderung der Längendifferenz);
    /// `None` bei flachen Extremen (Elongation, engster Abstand).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_uncertainty_s: Option<f64>,
    /// Unsicherheit von Winkeln und Abständen [″]: Summe der Richtungsschranken der beteiligten Körper.
    pub angle_uncertainty_arcsec: f64,
}

/// Summe der Richtungsschranken zweier Körper [″].
fn pair_bound_arcsec(x: Body, y: Body) -> f64 {
    crate::planets::direction_bound_arcsec(x) + crate::planets::direction_bound_arcsec(y)
}

/// Zeitunsicherheit [s] aus Schranke [″] und Änderung [°/s].
fn time_uncertainty(bound_arcsec: f64, rate_deg_per_s: f64) -> Option<f64> {
    let r = rate_deg_per_s.abs();
    (r > 0.0).then(|| bound_arcsec / 3600.0 / r)
}

/// Änderung der Längendifferenz [°/s] (zentrale Differenz ± 10 min).
fn lon_rate(eph: &impl Ephemeris, x: Body, y: Body, target: f64, t: f64) -> CoreResult<f64> {
    Ok(wrap180(lon_diff(eph, x, y, target, t + 600.0)? - lon_diff(eph, x, y, target, t - 600.0)?) / 1200.0)
}

// ---------------------------------------------------------------------------------------------------------
// Grobe Abtastung: geozentrisch, astrometrisch, eine Erdposition je Zeitpunkt.

/// Geozentrische astrometrische Richtungen aller Körper (Index wie [`Body::ALL`]).
struct CoarseSky {
    dirs: [V3; 9],
}

fn coarse_sky(ephemeris: &impl Ephemeris, t: f64) -> CoreResult<CoarseSky> {
    let instant = at(t)?;
    let ts = pp_core::time::time_scales(instant, None)?;
    let tt = (2_451_545.0, ts.value.jd_tt - 2_451_545.0);
    let earth = ephemeris.earth(tt)?;
    let e_helio = earth.heliocentric_position_au;
    let mut dirs = [[0.0; 3]; 9];
    for (i, body) in Body::ALL.into_iter().enumerate() {
        dirs[i] = match body {
            Body::Sun => unit([-e_helio[0], -e_helio[1], -e_helio[2]]),
            Body::Moon => unit(sofars::eph::moon98(tt.0, tt.1)[0]),
            planet => {
                let first = sub(plan94_heliocentric_au(planet, tt)?, e_helio);
                let tau = norm(first) / C_AU_PER_DAY;
                unit(sub(plan94_heliocentric_au(planet, (tt.0, tt.1 - tau))?, e_helio))
            }
        };
    }
    Ok(CoarseSky { dirs })
}

fn index(body: Body) -> usize {
    Body::ALL.iter().position(|b| *b == body).unwrap_or(0)
}

impl CoarseSky {
    fn dir(&self, body: Body) -> V3 {
        self.dirs[index(body)]
    }

    /// Ekliptikale Länge J2000 [°] (für die Abtastung genügt die feste Ekliptik).
    fn longitude(&self, body: Body) -> f64 {
        let d = self.dir(body);
        let (s, c) = (0.397_777_155_931_913_7_f64, 0.917_482_062_069_181_8_f64);
        let y = c * d[1] + s * d[2];
        y.atan2(d[0]).to_degrees().rem_euclid(360.0)
    }

    fn separation(&self, a: Body, b: Body) -> f64 {
        dot(self.dir(a), self.dir(b)).clamp(-1.0, 1.0).acos().to_degrees()
    }
}

// ---------------------------------------------------------------------------------------------------------
// Schnelle topozentrische Abtastung: wie die grobe Abtastung, dazu der Beobachter im GCRS über den
// Erdrotationswinkel (UT1 = UTC) und eine für die ganze Suche feste Matrix GCRS → CIRS (`c2i06a`; die
// Präzession dreht den Beobachtervektor in einem Jahr um 50″, d. h. um < 2 km – ohne Einfluss).
// Aberration 1. Ordnung mit der baryzentrischen Erdgeschwindigkeit (Mond: Lichtlaufzeit, die sich mit der
// Aberration aufhebt). Abweichung zur vollen Kette < 1″; verwendet wird die schnelle Rechnung nur zum Abtasten und
// für die Lage flacher Minima, alle Werte und Kreuzungen rechnet die volle Kette.

struct FastTopo {
    rc2i: crate::vector::M3,
    r_itrs_au: V3,
}

impl FastTopo {
    fn new(observer: Option<&GeodeticPosition>, t: f64) -> CoreResult<Self> {
        let ts = pp_core::time::time_scales(at(t)?, None)?;
        let rc2i = sofars::pnp::c2i06a(2_451_545.0, ts.value.jd_tt - 2_451_545.0);
        let r_itrs_au = match observer {
            Some(o) => {
                let e = pp_core::coords::ecef::geodetic_to_ecef(
                    o.latitude().radians(),
                    o.longitude().radians(),
                    o.height.meters,
                    &pp_core::coords::ellipsoid::WGS84,
                );
                [e.x / AU_M, e.y / AU_M, e.z / AU_M]
            }
            None => [0.0; 3],
        };
        Ok(FastTopo { rc2i, r_itrs_au })
    }

    /// Topozentrische astrometrische Vektoren [au] von `x` und `y`.
    fn vectors(&self, ephemeris: &impl Ephemeris, x: Body, y: Body, t: f64) -> CoreResult<(V3, V3)> {
        let ts = pp_core::time::time_scales(at(t)?, None)?;
        let tt = (2_451_545.0, ts.value.jd_tt - 2_451_545.0);
        let era = sofars::erst::era00(2_451_545.0, ts.value.jd_utc - 2_451_545.0);
        let (s, c) = era.sin_cos();
        let r = self.r_itrs_au;
        // CIRS = R3(−ERA) · ITRS (ohne Polbewegung), GCRS = RC2Iᵀ · CIRS
        let cirs = [c * r[0] - s * r[1], s * r[0] + c * r[1], r[2]];
        let obs = crate::vector::mul_t(&self.rc2i, cirs);
        let earth = ephemeris.earth(tt)?;
        let e_helio = earth.heliocentric_position_au;
        let v_c = crate::vector::scale(earth.barycentric_velocity_au_per_day, 1.0 / C_AU_PER_DAY);
        let topo = |body: Body| -> CoreResult<V3> {
            Ok(match body {
                // Mond: geozentrisch zur Zeit t − τ (τ ≈ 1,3 s). Lichtlaufzeit und Aberration aus der Bahn der Erde
                // heben sich beim Mond auf (beide ≈ 20″, entgegengesetzt); es bleibt die Eigenbewegung während τ.
                Body::Moon => {
                    let tau = norm(sofars::eph::moon98(tt.0, tt.1)[0]) / C_AU_PER_DAY;
                    sub(sofars::eph::moon98(tt.0, tt.1 - tau)[0], obs)
                }
                other => {
                    let geo = match other {
                        Body::Sun => [-e_helio[0], -e_helio[1], -e_helio[2]],
                        planet => {
                            let first = sub(plan94_heliocentric_au(planet, tt)?, e_helio);
                            let tau = norm(first) / C_AU_PER_DAY;
                            sub(plan94_heliocentric_au(planet, (tt.0, tt.1 - tau))?, e_helio)
                        }
                    };
                    // Jährliche Aberration 1. Ordnung (≤ 20″; Rest < 0,01″).
                    let d = sub(geo, obs);
                    crate::vector::add(d, crate::vector::scale(v_c, norm(d)))
                }
            })
        };
        Ok((topo(x)?, topo(y)?))
    }

    /// Abstand der Mittelpunkte [°].
    fn separation(&self, ephemeris: &impl Ephemeris, x: Body, y: Body, t: f64) -> CoreResult<f64> {
        let (u, v) = self.vectors(ephemeris, x, y, t)?;
        Ok(dot(unit(u), unit(v)).clamp(-1.0, 1.0).acos().to_degrees())
    }
}

// ---------------------------------------------------------------------------------------------------------
// Volle Kette.

/// Geozentrische scheinbare Lage: (ekliptikale Länge des Datums, Breite) [°] und Richtung.
fn apparent_geocentric(ephemeris: &impl Ephemeris, body: Body, t: f64) -> CoreResult<(f64, f64, V3)> {
    let frame = ObserverFrame::geocentric(ephemeris, at(t)?)?;
    let s = frame.sight(ephemeris, body)?;
    let (lon, lat) = frame.ecliptic(s.apparent);
    Ok((lon.degrees(), lat.degrees(), s.apparent))
}

fn wrap180(x: f64) -> f64 {
    (x + 180.0).rem_euclid(360.0) - 180.0
}

/// Nullstelle in `[lo, hi]` mit Vorzeichenwechsel bis `tol` (Regula falsi, Illinois-Variante; konvergiert bei den
/// hier glatten Funktionen in wenigen Schritten, sonst wie Bisektion).
fn bisect(mut lo: f64, mut hi: f64, tol: f64, f: &mut dyn FnMut(f64) -> CoreResult<f64>) -> CoreResult<f64> {
    let (mut flo, mut fhi) = (f(lo)?, f(hi)?);
    if flo == 0.0 {
        return Ok(lo);
    }
    if fhi == 0.0 {
        return Ok(hi);
    }
    let mut side = 0;
    for _ in 0..200 {
        if hi - lo <= tol {
            break;
        }
        let mut t = (lo * fhi - hi * flo) / (fhi - flo);
        if !t.is_finite() || t <= lo || t >= hi {
            t = 0.5 * (lo + hi);
        }
        let ft = f(t)?;
        if ft == 0.0 {
            return Ok(t);
        }
        if (ft < 0.0) == (flo < 0.0) {
            lo = t;
            flo = ft;
            if side == -1 {
                fhi *= 0.5;
            }
            side = -1;
        } else {
            hi = t;
            fhi = ft;
            if side == 1 {
                flo *= 0.5;
            }
            side = 1;
        }
        // Die Nullstelle liegt meist dicht beim neuen Punkt: Gegenprobe im Abstand tol schliesst sie ein.
        if hi - lo > tol {
            let probe = if side == -1 {
                (lo + tol).min(hi)
            } else {
                (hi - tol).max(lo)
            };
            let fp = f(probe)?;
            if (fp < 0.0) != (flo < 0.0) {
                hi = probe;
                fhi = fp;
            } else {
                lo = probe;
                flo = fp;
            }
        }
    }
    Ok(0.5 * (lo + hi))
}

/// Nullstelle der vollen Rechnung nahe dem groben Intervall `[lo, hi]`. Die grobe Abtastung (feste Ekliptik J2000,
/// ohne Aberration) kann die Nullstelle knapp ausserhalb einschliessen; dann wird das Intervall schrittweise um seine
/// Länge erweitert (höchstens dreimal je Seite).
fn bracketed_root(lo: f64, hi: f64, f: &mut dyn FnMut(f64) -> CoreResult<f64>) -> CoreResult<f64> {
    let w = hi - lo;
    let (mut a, mut b) = (lo, hi);
    for _ in 0..4 {
        let (fa, fb) = (f(a)?, f(b)?);
        if (fa < 0.0) != (fb < 0.0) && fa.abs() < 90.0 && fb.abs() < 90.0 {
            return bisect(a, b, ROOT_TOLERANCE_S, f);
        }
        a -= w;
        b += w;
    }
    bisect(lo, hi, ROOT_TOLERANCE_S, f)
}

/// Minimum mit dem Goldenen Schnitt in `[a, b]` bis `tol`; (Zeit, Wert).
fn golden_min(mut a: f64, mut b: f64, tol: f64, f: &mut dyn FnMut(f64) -> CoreResult<f64>) -> CoreResult<(f64, f64)> {
    let r = 0.5 * (5.0_f64.sqrt() - 1.0);
    let mut c = b - r * (b - a);
    let mut d = a + r * (b - a);
    let (mut fc, mut fd) = (f(c)?, f(d)?);
    while b - a > tol {
        if fc < fd {
            b = d;
            d = c;
            fd = fc;
            c = b - r * (b - a);
            fc = f(c)?;
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + r * (b - a);
            fd = f(d)?;
        }
    }
    let t = 0.5 * (a + b);
    Ok((t, f(t)?))
}

/// Topozentrische Rechnung zu einem Zeitpunkt.
struct Topo<'a, E: Ephemeris> {
    eph: &'a E,
    /// Standort; `None` = Erdmittelpunkt (geozentrische Kontakte wie in Katalogen).
    observer: Option<&'a GeodeticPosition>,
    fast: FastTopo,
}

impl<E: Ephemeris> Topo<'_, E> {
    fn frame(&self, t: f64) -> CoreResult<ObserverFrame> {
        match self.observer {
            Some(o) => {
                let mut w = Vec::new();
                ObserverFrame::topocentric(self.eph, o, at(t)?, EarthOrientation::default(), &mut w)
            }
            None => ObserverFrame::geocentric(self.eph, at(t)?),
        }
    }

    /// Scheinbarer Abstand der Mittelpunkte [°] und Halbmesser beider Körper [°].
    fn separation(&self, a: Body, b: Body, t: f64) -> CoreResult<(f64, f64, f64)> {
        let frame = self.frame(t)?;
        let sa = frame.sight(self.eph, a)?;
        let sb = frame.sight(self.eph, b)?;
        let sep = dot(sa.apparent, sb.apparent).clamp(-1.0, 1.0).acos().to_degrees();
        let r = |body: Body, d_au: f64| (body.mean_radius_m() / (d_au * AU_M)).asin().to_degrees();
        Ok((sep, r(a, sa.distance_au), r(b, sb.distance_au)))
    }

    fn sight(&self, frame: &ObserverFrame, body: Body, t: f64) -> CoreResult<BodySight> {
        let s = frame.sight(self.eph, body)?;
        let (az, el) = frame.horizontal(s.apparent);
        let magnitude = if body.is_planet() {
            planet_in_frame(
                self.eph,
                frame,
                body,
                2000.0 + (t - 946_728_000.0) / (365.25 * 86_400.0),
            )?
            .magnitude
        } else {
            None
        };
        Ok(BodySight {
            body,
            azimuth_deg: az.degrees(),
            elevation_deg: refraction::apparent_elevation(Angle::from_degrees(el.degrees())).degrees(),
            magnitude,
        })
    }

    /// Lage der Körper und Sonnenhöhe zur Zeit `t`.
    fn sights(&self, bodies: &[Body], t: f64) -> CoreResult<(Vec<BodySight>, f64)> {
        let frame = self.frame(t)?;
        let sights = bodies
            .iter()
            .map(|b| self.sight(&frame, *b, t))
            .collect::<CoreResult<Vec<_>>>()?;
        let sun = self.sight(&frame, Body::Sun, t)?.elevation_deg;
        Ok((sights, sun))
    }

    /// Schneller Abstand (nur zum Abtasten).
    fn fast(&self, x: Body, y: Body, t: f64) -> CoreResult<f64> {
        self.fast.separation(self.eph, x, y, t)
    }

    /// Engster topozentrischer Abstand in `[a, b]`, abgetastet mit `step`: Lage des Minimums aus der schnellen
    /// Rechnung (Goldener Schnitt auf 1 s), Wert aus der vollen Kette.
    fn closest(&self, x: Body, y: Body, a: f64, b: f64, step: f64) -> CoreResult<(f64, f64)> {
        let n = ((b - a) / step).ceil().max(2.0) as usize;
        let mut best = (a, f64::INFINITY);
        for i in 0..=n {
            let t = a + (b - a) * i as f64 / n as f64;
            let s = self.fast(x, y, t)?;
            if s < best.1 {
                best = (t, s);
            }
        }
        let lo = (best.0 - step).max(a);
        let hi = (best.0 + step).min(b);
        let (t, _) = golden_min(lo, hi, MINIMUM_TOLERANCE_S, &mut |t| self.fast(x, y, t))?;
        Ok((t, self.separation(x, y, t)?.0))
    }
}

/// Prüft den Suchzeitraum.
fn check_window(from: UtcInstant, to: UtcInstant) -> CoreResult<(f64, f64)> {
    let (a, b) = (from.unix_seconds(), to.unix_seconds());
    if b <= a || b - a > MAX_SEARCH_YEARS * 365.25 * 86_400.0 + 86_400.0 {
        return Err(CoreError::ValueOutOfRange {
            field: "timeWindow",
            reason: "Ende muss nach dem Anfang liegen, höchstens 30 Jahre",
        });
    }
    Ok((a, b))
}

/// Grobe Nullstellen einer Winkelfunktion `f` (Werte in (−180°, 180°]) bei Abtastschritt `step`; nur echte
/// Vorzeichenwechsel (kein Sprung über ±180°).
fn coarse_roots(samples: &[(f64, CoarseSky)], f: &dyn Fn(&CoarseSky) -> f64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for w in samples.windows(2) {
        let (f0, f1) = (f(&w[0].1), f(&w[1].1));
        if (f0 < 0.0) != (f1 < 0.0) && f0.abs() < 90.0 && f1.abs() < 90.0 {
            out.push((w[0].0, w[1].0));
        }
    }
    out
}

fn sample(ephemeris: &impl Ephemeris, a: f64, b: f64, step: f64) -> CoreResult<Vec<(f64, CoarseSky)>> {
    // Rand von einem Schritt, damit Ereignisse an den Grenzen sauber eingeschlossen sind.
    let n = ((b - a) / step).ceil() as usize;
    (0..=n + 2)
        .map(|i| {
            let t = a - step + i as f64 * step;
            Ok((t, coarse_sky(ephemeris, t)?))
        })
        .collect()
}

/// Sucht Planetenereignisse am Standort im Zeitraum (höchstens 30 Jahre).
pub fn planet_events(
    ephemeris: &impl Ephemeris,
    observer: &GeodeticPosition,
    from: UtcInstant,
    to: UtcInstant,
    options: PlanetEventOptions,
    cancel: &dyn Fn() -> bool,
) -> CoreResult<Vec<PlanetEvent>> {
    planet_events_with_steps(
        ephemeris,
        observer,
        from,
        to,
        options,
        (STEP_PLANET_S, STEP_MOON_S),
        cancel,
    )
}

/// Wie [`planet_events`] mit eigenen Abtastschritten (Planeten, Mond) [s] – für den Nachweis der Suchauflösung.
pub(crate) fn planet_events_with_steps(
    ephemeris: &impl Ephemeris,
    observer: &GeodeticPosition,
    from: UtcInstant,
    to: UtcInstant,
    options: PlanetEventOptions,
    (step_planet, step_moon): (f64, f64),
    cancel: &dyn Fn() -> bool,
) -> CoreResult<Vec<PlanetEvent>> {
    let (a, b) = check_window(from, to)?;
    let topo = Topo {
        eph: ephemeris,
        observer: Some(observer),
        fast: FastTopo::new(Some(observer), 0.5 * (a + b))?,
    };
    let mut out = Vec::new();
    let inside = |t: f64| t >= a && t <= b;

    if options.sun || options.planets || options.transits {
        let daily = sample(ephemeris, a, b, step_planet)?;
        if cancel() {
            return Err(cancelled());
        }
        if options.sun || options.transits {
            sun_events(ephemeris, &topo, &daily, options, &inside, &mut out, cancel)?;
        }
        if options.planets {
            planet_pairs(ephemeris, &topo, &daily, &inside, &mut out, cancel)?;
        }
    }
    if options.moon {
        let six_hourly = sample(ephemeris, a, b, step_moon)?;
        moon_events(ephemeris, &topo, &six_hourly, &inside, &mut out, cancel)?;
    }
    out.sort_by(|x, y| x.utc.unix_seconds().total_cmp(&y.utc.unix_seconds()));
    Ok(out)
}

fn cancelled() -> CoreError {
    CoreError::Cancelled
}

fn lon_diff(eph: &impl Ephemeris, x: Body, y: Body, target: f64, t: f64) -> CoreResult<f64> {
    let (lx, _, _) = apparent_geocentric(eph, x, t)?;
    let (ly, _, _) = apparent_geocentric(eph, y, t)?;
    Ok(wrap180(lx - ly - target))
}

#[allow(clippy::too_many_arguments)]
fn sun_events<E: Ephemeris>(
    eph: &E,
    topo: &Topo<'_, E>,
    daily: &[(f64, CoarseSky)],
    options: PlanetEventOptions,
    inside: &dyn Fn(f64) -> bool,
    out: &mut Vec<PlanetEvent>,
    cancel: &dyn Fn() -> bool,
) -> CoreResult<()> {
    for planet in Body::PLANETS {
        if cancel() {
            return Err(cancelled());
        }
        let inner = matches!(planet, Body::Mercury | Body::Venus);
        let targets: &[f64] = if inner { &[0.0] } else { &[0.0, 180.0] };
        for &target in targets {
            let f = |s: &CoarseSky| wrap180(s.longitude(planet) - s.longitude(Body::Sun) - target);
            for (lo, hi) in coarse_roots(daily, &f) {
                let t = bracketed_root(lo, hi, &mut |t| lon_diff(eph, planet, Body::Sun, target, t))?;
                if !inside(t) {
                    continue;
                }
                let (_, beta_p, dp) = apparent_geocentric(eph, planet, t)?;
                let (_, beta_s, ds) = apparent_geocentric(eph, Body::Sun, t)?;
                let elong = dot(dp, ds).clamp(-1.0, 1.0).acos().to_degrees();
                let kind = if target == 180.0 {
                    PlanetEventKind::Opposition
                } else if !inner {
                    PlanetEventKind::SolarConjunction
                } else {
                    // Untere Konjunktion: Planet näher als die Sonne.
                    let frame = ObserverFrame::geocentric(eph, at(t)?)?;
                    if frame.sight(eph, planet)?.distance_au < frame.sight(eph, Body::Sun)?.distance_au {
                        PlanetEventKind::InferiorConjunction
                    } else {
                        PlanetEventKind::SuperiorConjunction
                    }
                };
                let transit_candidate = kind == PlanetEventKind::InferiorConjunction && elong < 0.267 + 0.02 + 0.02; // Sonnenhalbmesser max. + Planet + Parallaxe/Rand
                if options.transits && transit_candidate {
                    if let Some(ev) = disk_event(topo, Body::Sun, planet, t, PlanetEventKind::Transit, 12.0 * 3600.0)? {
                        out.push(ev);
                    }
                }
                if !options.sun {
                    continue;
                }
                let (sights, sun_el) = topo.sights(&[planet], t)?;
                out.push(PlanetEvent {
                    kind,
                    bodies: vec![planet],
                    utc: at(t)?,
                    value_deg: if target == 180.0 {
                        180.0 - elong
                    } else {
                        beta_p - beta_s
                    },
                    closest: None,
                    contacts: Vec::new(),
                    interval: None,
                    sights,
                    sun_elevation_deg: sun_el,
                    time_uncertainty_s: time_uncertainty(
                        pair_bound_arcsec(planet, Body::Sun),
                        lon_rate(eph, planet, Body::Sun, target, t)?,
                    ),
                    angle_uncertainty_arcsec: pair_bound_arcsec(planet, Body::Sun),
                });
            }
        }
        if inner && options.sun {
            // Grösste Elongation: Maximum des Winkelabstands (grob täglich).
            for w in daily.windows(3) {
                let e = |s: &CoarseSky| s.separation(planet, Body::Sun);
                let (e0, e1, e2) = (e(&w[0].1), e(&w[1].1), e(&w[2].1));
                if !(e1 > e0 && e1 >= e2) {
                    continue;
                }
                let (t, neg) = golden_min(w[0].0, w[2].0, ELONGATION_TOLERANCE_S, &mut |t| {
                    let (_, _, dp) = apparent_geocentric(eph, planet, t)?;
                    let (_, _, ds) = apparent_geocentric(eph, Body::Sun, t)?;
                    Ok(-dot(dp, ds).clamp(-1.0, 1.0).acos().to_degrees())
                })?;
                if !inside(t) {
                    continue;
                }
                let east = lon_diff(eph, planet, Body::Sun, 0.0, t)? > 0.0;
                let (sights, sun_el) = topo.sights(&[planet], t)?;
                out.push(PlanetEvent {
                    kind: if east {
                        PlanetEventKind::GreatestElongationEast
                    } else {
                        PlanetEventKind::GreatestElongationWest
                    },
                    bodies: vec![planet],
                    utc: at(t)?,
                    value_deg: -neg,
                    closest: None,
                    contacts: Vec::new(),
                    interval: None,
                    sights,
                    sun_elevation_deg: sun_el,
                    time_uncertainty_s: None,
                    angle_uncertainty_arcsec: pair_bound_arcsec(planet, Body::Sun),
                });
            }
        }
    }
    Ok(())
}

fn planet_pairs<E: Ephemeris>(
    eph: &E,
    topo: &Topo<'_, E>,
    daily: &[(f64, CoarseSky)],
    inside: &dyn Fn(f64) -> bool,
    out: &mut Vec<PlanetEvent>,
    cancel: &dyn Fn() -> bool,
) -> CoreResult<()> {
    for (i, &x) in Body::PLANETS.iter().enumerate() {
        for &y in &Body::PLANETS[i + 1..] {
            if cancel() {
                return Err(cancelled());
            }
            let f = |s: &CoarseSky| wrap180(s.longitude(x) - s.longitude(y));
            for (lo, hi) in coarse_roots(daily, &f) {
                let t = bracketed_root(lo, hi, &mut |t| lon_diff(eph, x, y, 0.0, t))?;
                if !inside(t) {
                    continue;
                }
                let (_, bx, _) = apparent_geocentric(eph, x, t)?;
                let (_, by, _) = apparent_geocentric(eph, y, t)?;
                // Engster Abstand am Standort: ± 5 d um die Konjunktion, Stützpunkte alle 6 h.
                let (tc, sc) = topo.closest(x, y, t - 5.0 * 86_400.0, t + 5.0 * 86_400.0, 6.0 * 3600.0)?;
                let (sights, sun_el) = topo.sights(&[x, y], t)?;
                out.push(PlanetEvent {
                    kind: PlanetEventKind::PlanetConjunction,
                    bodies: vec![x, y],
                    utc: at(t)?,
                    value_deg: bx - by,
                    closest: Some(ClosestApproach {
                        utc: at(tc)?,
                        separation_deg: sc,
                    }),
                    contacts: Vec::new(),
                    interval: None,
                    sights,
                    sun_elevation_deg: sun_el,
                    time_uncertainty_s: time_uncertainty(pair_bound_arcsec(x, y), lon_rate(eph, x, y, 0.0, t)?),
                    angle_uncertainty_arcsec: pair_bound_arcsec(x, y),
                });
            }
        }
    }
    Ok(())
}

fn moon_events<E: Ephemeris>(
    eph: &E,
    topo: &Topo<'_, E>,
    samples: &[(f64, CoarseSky)],
    inside: &dyn Fn(f64) -> bool,
    out: &mut Vec<PlanetEvent>,
    cancel: &dyn Fn() -> bool,
) -> CoreResult<()> {
    for planet in Body::PLANETS {
        if cancel() {
            return Err(cancelled());
        }
        let f = |s: &CoarseSky| wrap180(s.longitude(Body::Moon) - s.longitude(planet));
        for (lo, hi) in coarse_roots(samples, &f) {
            let t = bracketed_root(lo, hi, &mut |t| lon_diff(eph, Body::Moon, planet, 0.0, t))?;
            if !inside(t) {
                continue;
            }
            let (_, bm, _) = apparent_geocentric(eph, Body::Moon, t)?;
            let (_, bp, _) = apparent_geocentric(eph, planet, t)?;
            // Bedeckung möglich, wenn der geozentrische Breitenunterschied kleiner als Parallaxe + Halbmesser ist.
            if (bm - bp).abs() < MOON_PARALLAX_MARGIN_DEG + 0.30 {
                if let Some(ev) = disk_event(topo, Body::Moon, planet, t, PlanetEventKind::Occultation, 8.0 * 3600.0)? {
                    out.push(ev);
                }
            }
            let (tc, sc) = topo.closest(Body::Moon, planet, t - 12.0 * 3600.0, t + 12.0 * 3600.0, 1800.0)?;
            let (sights, sun_el) = topo.sights(&[Body::Moon, planet], t)?;
            out.push(PlanetEvent {
                kind: PlanetEventKind::MoonConjunction,
                bodies: vec![Body::Moon, planet],
                utc: at(t)?,
                value_deg: bm - bp,
                closest: Some(ClosestApproach {
                    utc: at(tc)?,
                    separation_deg: sc,
                }),
                contacts: Vec::new(),
                interval: None,
                sights,
                sun_elevation_deg: sun_el,
                time_uncertainty_s: time_uncertainty(
                    pair_bound_arcsec(Body::Moon, planet),
                    lon_rate(eph, Body::Moon, planet, 0.0, t)?,
                ),
                angle_uncertainty_arcsec: pair_bound_arcsec(Body::Moon, planet),
            });
        }
    }
    Ok(())
}

/// Kontakte einer Bedeckung (grosse Scheibe = Mond) oder eines Transits (grosse Scheibe = Sonne) um `t0` (± `half`):
/// Zeit und Wert des engsten Abstands und die Kontakte I, II, «Max», III, IV (II/III fehlen bei streifendem Verlauf)
/// mit ihrer Zeitunsicherheit.
/// `None`, wenn sich die Scheiben nicht berühren.
#[allow(clippy::type_complexity)]
fn disk_contacts<E: Ephemeris>(
    topo: &Topo<'_, E>,
    big: Body,
    small: Body,
    t0: f64,
    half: f64,
) -> CoreResult<Option<(f64, f64, Vec<(&'static str, f64, Option<f64>)>)>> {
    let step = if big == Body::Moon { 300.0 } else { 600.0 };
    let (tm, sm) = topo.closest(big, small, t0 - half, t0 + half, step)?;
    let (_, rb, rs) = topo.separation(big, small, tm)?;
    if sm >= rb + rs {
        return Ok(None);
    }
    // Kontakte: Abstand = R + r (aussen) bzw. R − r (innen), beidseits des Minimums (dort monoton).
    let span = if big == Body::Moon { 3.0 * 3600.0 } else { 10.0 * 3600.0 };
    let contact = |target_sign: f64, before: bool| -> CoreResult<Option<f64>> {
        let g = |t: f64| -> CoreResult<f64> {
            let (s, r1, r2) = topo.separation(big, small, t)?;
            Ok(s - (r1 + target_sign * r2))
        };
        if g(tm)? >= 0.0 {
            return Ok(None);
        }
        let (lo, hi) = if before { (tm - span, tm) } else { (tm, tm + span) };
        if (g(lo)? < 0.0) == (g(hi)? < 0.0) {
            return Ok(None);
        }
        Ok(Some(bisect(lo, hi, CONTACT_TOLERANCE_S, &mut |t| g(t))?))
    };
    let bound = pair_bound_arcsec(big, small);
    let mut out = Vec::new();
    for (label, sign, c) in [
        ("I", 1.0, contact(1.0, true)?),
        ("II", -1.0, contact(-1.0, true)?),
        ("Max", 0.0, Some(tm)),
        ("III", -1.0, contact(-1.0, false)?),
        ("IV", 1.0, contact(1.0, false)?),
    ] {
        if let Some(t) = c {
            let unc = if sign == 0.0 {
                // Minimum: s(t) ≈ √(s_m² + v²(t − t_m)²) → Bahngeschwindigkeit v; Unsicherheit = Schranke / v.
                let s1 = topo.separation(big, small, t + 600.0)?.0;
                time_uncertainty(bound, (s1 * s1 - sm * sm).max(0.0).sqrt() / 600.0)
            } else {
                let g = |t: f64| -> CoreResult<f64> {
                    let (s, r1, r2) = topo.separation(big, small, t)?;
                    Ok(s - (r1 + sign * r2))
                };
                time_uncertainty(bound, (g(t + 5.0)? - g(t - 5.0)?) / 10.0)
            };
            out.push((label, t, unc));
        }
    }
    Ok(Some((tm, sm, out)))
}

/// Bedeckung oder Transit am Standort als Ereignis mit Lage der grossen Scheibe und Sonnenhöhe je Kontakt.
fn disk_event<E: Ephemeris>(
    topo: &Topo<'_, E>,
    big: Body,
    small: Body,
    t0: f64,
    kind: PlanetEventKind,
    half: f64,
) -> CoreResult<Option<PlanetEvent>> {
    let Some((tm, sm, found)) = disk_contacts(topo, big, small, t0, half)? else {
        return Ok(None);
    };
    let mut contacts = Vec::new();
    for (label, t, unc) in found {
        let frame = topo.frame(t)?;
        let s = topo.sight(&frame, big, t)?;
        contacts.push(DiskContact {
            label: label.to_owned(),
            utc: at(t)?,
            azimuth_deg: s.azimuth_deg,
            elevation_deg: s.elevation_deg,
            sun_elevation_deg: topo.sight(&frame, Body::Sun, t)?.elevation_deg,
            time_uncertainty_s: unc,
        });
    }
    let (sights, sun_el) = topo.sights(&[big, small], tm)?;
    Ok(Some(PlanetEvent {
        kind,
        bodies: vec![big, small],
        utc: at(tm)?,
        value_deg: sm,
        closest: Some(ClosestApproach {
            utc: at(tm)?,
            separation_deg: sm,
        }),
        contacts,
        interval: None,
        sights,
        sun_elevation_deg: sun_el,
        time_uncertainty_s: None,
        angle_uncertainty_arcsec: pair_bound_arcsec(big, small),
    }))
}

/// Geozentrische Kontakte eines Merkur- oder Venustransits (wie in Katalogen, z. B. NASA/Espenak): sucht ± 2 d um
/// `near`. Liefert (Kontakt, Zeit, Zeitunsicherheit [s]) für I, II, «Max» (grösste Annäherung an die Sonnenmitte),
/// III, IV oder eine leere Liste, wenn kein Transit stattfindet.
#[allow(clippy::type_complexity)]
pub fn geocentric_transit_contacts(
    ephemeris: &impl Ephemeris,
    planet: Body,
    near: UtcInstant,
) -> CoreResult<Vec<(String, UtcInstant, Option<f64>)>> {
    if !matches!(planet, Body::Mercury | Body::Venus) {
        return Err(CoreError::ValueOutOfRange {
            field: "body",
            reason: "Transite nur für Merkur und Venus",
        });
    }
    let t = near.unix_seconds();
    let topo = Topo {
        eph: ephemeris,
        observer: None,
        fast: FastTopo::new(None, t)?,
    };
    Ok(match disk_contacts(&topo, Body::Sun, planet, t, 2.0 * 86_400.0)? {
        Some((_, _, c)) => c
            .into_iter()
            .map(|(l, t, u)| Ok((l.to_owned(), at(t)?, u)))
            .collect::<CoreResult<_>>()?,
        None => Vec::new(),
    })
}

/// Kreuzung von θ zwischen `t0` und `t1` mit der vollen Kette. Die schnelle Abtastung weicht um wenige ″ ab; ist
/// das Vorzeichen an den Rändern gleich, wird das Intervall schrittweise erweitert (höchstens um je 1 d).
fn crossing(t0: f64, t1: f64, full: &dyn Fn(f64) -> CoreResult<f64>) -> CoreResult<f64> {
    let (mut lo, mut hi) = (t0, t1);
    let mut widen = (t1 - t0).max(60.0);
    for _ in 0..12 {
        if (full(lo)? <= 0.0) != (full(hi)? <= 0.0) {
            return bisect(lo, hi, ROOT_TOLERANCE_S, &mut |t| full(t));
        }
        lo -= widen;
        hi += widen;
        widen = (widen * 2.0).min(86_400.0);
    }
    Ok(0.5 * (t0 + t1))
}

/// Abschnitte, in denen der topozentrische scheinbare Abstand zwischen `x` und `y` höchstens `angle_deg` beträgt
/// (frei definierter Winkelabstand, AST-003). Körper: Sonne, Mond, Planeten.
#[allow(clippy::too_many_arguments)]
pub fn separation_events(
    ephemeris: &impl Ephemeris,
    observer: &GeodeticPosition,
    x: Body,
    y: Body,
    angle_deg: f64,
    from: UtcInstant,
    to: UtcInstant,
    cancel: &dyn Fn() -> bool,
) -> CoreResult<Vec<PlanetEvent>> {
    separation_events_scaled(ephemeris, observer, x, y, angle_deg, from, to, 1.0, cancel)
}

/// Wie [`separation_events`] mit um `scale` verkleinerten Abtastschritten – für den Nachweis der Suchauflösung.
#[allow(clippy::too_many_arguments)]
pub(crate) fn separation_events_scaled(
    ephemeris: &impl Ephemeris,
    observer: &GeodeticPosition,
    x: Body,
    y: Body,
    angle_deg: f64,
    from: UtcInstant,
    to: UtcInstant,
    scale: f64,
    cancel: &dyn Fn() -> bool,
) -> CoreResult<Vec<PlanetEvent>> {
    let (a, b) = check_window(from, to)?;
    if x == y {
        return Err(CoreError::ValueOutOfRange {
            field: "bodies",
            reason: "zwei verschiedene Körper wählen",
        });
    }
    if !(angle_deg.is_finite() && (0.01..=90.0).contains(&angle_deg)) {
        return Err(CoreError::ValueOutOfRange {
            field: "angleDeg",
            reason: "Winkelabstand 0,01° bis 90°",
        });
    }
    let moon = x == Body::Moon || y == Body::Moon;
    let fast =
        matches!(x, Body::Sun | Body::Mercury | Body::Venus) || matches!(y, Body::Sun | Body::Mercury | Body::Venus);
    let (step, rate, parallax, fine) = if moon {
        (3600.0, MAX_RATE_MOON_DEG_PER_H, MOON_PARALLAX_MARGIN_DEG, 600.0)
    } else if fast {
        (6.0 * 3600.0, MAX_RATE_DEG_PER_H, PARALLAX_MARGIN_DEG, 3600.0)
    } else {
        (86_400.0, MAX_RATE_DEG_PER_H, PARALLAX_MARGIN_DEG, 3600.0)
    };
    let (step, fine) = (step / scale, fine / scale);
    let topo = Topo {
        eph: ephemeris,
        observer: Some(observer),
        fast: FastTopo::new(Some(observer), 0.5 * (a + b))?,
    };
    // 1. Grob: Kandidatenfenster, in denen der Abstand ≤ θ sein kann.
    let margin = rate * step / 3600.0 / 2.0 + parallax;
    let n = ((b - a) / step).ceil() as usize;
    let mut windows: Vec<(f64, f64)> = Vec::new();
    let mut prev = (a, coarse_sky(ephemeris, a)?.separation(x, y));
    for i in 1..=n {
        if i % 512 == 0 && cancel() {
            return Err(cancelled());
        }
        let t = (a + i as f64 * step).min(b);
        let s = coarse_sky(ephemeris, t)?.separation(x, y);
        if prev.1.min(s) - margin <= angle_deg {
            match windows.last_mut() {
                Some(w) if (w.1 - prev.0).abs() < 1.0 => w.1 = t,
                _ => windows.push((prev.0, t)),
            }
        }
        prev = (t, s);
    }
    // 2. Fein: topozentrisch abgetastet (schnell), Kreuzungen von θ mit der vollen Kette.
    let full = |t: f64| -> CoreResult<f64> { Ok(topo.separation(x, y, t)?.0 - angle_deg) };
    let bound = pair_bound_arcsec(x, y);
    let mut out = Vec::new();
    for (wa, wb) in windows {
        if cancel() {
            return Err(cancelled());
        }
        let m = ((wb - wa) / fine).ceil().max(2.0) as usize;
        let pts: Vec<(f64, f64)> = (0..=m)
            .map(|k| {
                let t = wa + (wb - wa) * k as f64 / m as f64;
                Ok((t, topo.fast(x, y, t)? - angle_deg))
            })
            .collect::<CoreResult<_>>()?;
        let mut below: Vec<(f64, f64)> = Vec::new(); // Abschnitte mit Abstand ≤ θ
        let mut start: Option<f64> = (pts[0].1 <= 0.0).then_some(wa);
        for k in 1..pts.len() {
            let (t0, g0) = pts[k - 1];
            let (t1, g1) = pts[k];
            if g0 > 0.0 && g1 <= 0.0 {
                start = Some(crossing(t0, t1, &full)?);
            } else if g0 <= 0.0 && g1 > 0.0 {
                let tc = crossing(t0, t1, &full)?;
                below.push((start.take().unwrap_or(wa), tc));
            } else if g0 > 0.0 && g1 > 0.0 && k + 1 < pts.len() && g1 < g0 && g1 < pts[k + 1].1 {
                // Minimum zwischen den Stützpunkten: fällt es unter θ, obwohl kein Stützpunkt darunter liegt?
                let t2 = pts[k + 1].0;
                let (tm, _) = golden_min(t0, t2, MINIMUM_TOLERANCE_S, &mut |t| topo.fast(x, y, t))?;
                if full(tm)? <= 0.0 {
                    below.push((crossing(t0, tm, &full)?, crossing(tm, t2, &full)?));
                }
            }
        }
        if let Some(s) = start {
            below.push((s, wb));
        }
        for (s, e) in below {
            let (s, e) = (s.max(a), e.min(b));
            if e <= s {
                continue;
            }
            let (tm, _) = golden_min(s, e, MINIMUM_TOLERANCE_S, &mut |t| topo.fast(x, y, t))?;
            let sm = topo.separation(x, y, tm)?.0;
            let (sights, sun_el) = topo.sights(&[x, y], tm)?;
            out.push(PlanetEvent {
                kind: PlanetEventKind::Separation,
                bodies: vec![x, y],
                utc: at(tm)?,
                value_deg: sm,
                closest: Some(ClosestApproach {
                    utc: at(tm)?,
                    separation_deg: sm,
                }),
                contacts: Vec::new(),
                interval: Some(SeparationInterval {
                    start: at(s)?,
                    end: at(e)?,
                    start_open: s <= a + ROOT_TOLERANCE_S,
                    end_open: e >= b - ROOT_TOLERANCE_S,
                    time_uncertainty_s: time_uncertainty(bound, (full(s + 60.0)? - full(s - 60.0)?) / 120.0)
                        .zip(time_uncertainty(bound, (full(e + 60.0)? - full(e - 60.0)?) / 120.0))
                        .map(|(p, q)| [p, q]),
                }),
                sights,
                sun_elevation_deg: sun_el,
                time_uncertainty_s: None,
                angle_uncertainty_arcsec: bound,
            });
        }
    }
    out.sort_by(|p, q| p.utc.unix_seconds().total_cmp(&q.utc.unix_seconds()));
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
        .expect("Bern")
    }

    fn t(iso: &str) -> UtcInstant {
        UtcInstant::parse_iso8601(iso).expect("Zeit")
    }

    #[test]
    fn root_and_minimum_solvers() {
        let r = bisect(0.0, 10.0, 1e-6, &mut |x| Ok(x * x - 2.0)).expect("Nullstelle");
        assert!((r - 2.0_f64.sqrt()).abs() < 1e-6);
        let r = bisect(0.0, 10.0, 1e-3, &mut |x| Ok((x - 9.9995).powi(3))).expect("flach am Rand");
        assert!((r - 9.9995).abs() < 1e-3);
        let (m, v) = golden_min(-3.0, 5.0, 1e-6, &mut |x| Ok((x - 1.25).powi(2) + 0.5)).expect("Minimum");
        assert!((m - 1.25).abs() < 1e-5 && (v - 0.5).abs() < 1e-9);
    }

    /// Nachweis der Suchauflösung: Mit vierfach feineren Abtastschritten (6 h statt 1 d, 1,5 h statt 6 h) findet die
    /// Suche über drei Jahre genau dieselben Ereignisse zu denselben Zeiten.
    #[test]
    fn default_steps_find_the_same_events_as_four_times_finer_steps() {
        let (from, to) = (t("2026-01-01T00:00:00Z"), t("2029-01-01T00:00:00Z"));
        let opts = PlanetEventOptions::default();
        let coarse = planet_events(&SofaEphemeris, &bern(), from, to, opts, &|| false).expect("Suche");
        let fine = planet_events_with_steps(
            &SofaEphemeris,
            &bern(),
            from,
            to,
            opts,
            (STEP_PLANET_S / 4.0, STEP_MOON_S / 4.0),
            &|| false,
        )
        .expect("feine Suche");
        assert!(coarse.len() > 300, "{} Ereignisse", coarse.len());
        assert_eq!(coarse.len(), fine.len());
        for (a, b) in coarse.iter().zip(&fine) {
            assert_eq!((a.kind, &a.bodies), (b.kind, &b.bodies));
            let tol = if matches!(
                a.kind,
                PlanetEventKind::GreatestElongationEast | PlanetEventKind::GreatestElongationWest
            ) {
                2.0 * ELONGATION_TOLERANCE_S
            } else {
                2.0 * ROOT_TOLERANCE_S
            };
            assert!(
                (a.utc.unix_seconds() - b.utc.unix_seconds()).abs() <= tol,
                "{:?} {:?}: {} / {}",
                a.kind,
                a.bodies,
                a.utc.to_iso8601(),
                b.utc.to_iso8601()
            );
        }
    }

    /// Winkelabstand: gleiche Abschnitte mit vierfach feinerer Abtastung (Mond–Jupiter 4°, Venus–Mars 2°).
    #[test]
    fn separation_windows_are_complete() {
        for (x, y, angle, from, to) in [
            (
                Body::Moon,
                Body::Jupiter,
                4.0,
                "2027-01-01T00:00:00Z",
                "2027-07-01T00:00:00Z",
            ),
            (
                Body::Venus,
                Body::Mars,
                2.0,
                "2027-06-01T00:00:00Z",
                "2028-06-01T00:00:00Z",
            ),
        ] {
            let run = |scale: f64| {
                separation_events_scaled(&SofaEphemeris, &bern(), x, y, angle, t(from), t(to), scale, &|| false)
                    .expect("Suche")
            };
            let (a, b) = (run(1.0), run(4.0));
            assert!(!a.is_empty());
            assert_eq!(a.len(), b.len(), "{x:?}–{y:?}");
            for (p, q) in a.iter().zip(&b) {
                let (i, j) = (p.interval.expect("i"), q.interval.expect("j"));
                assert!((i.start.unix_seconds() - j.start.unix_seconds()).abs() <= 2.0);
                assert!((i.end.unix_seconds() - j.end.unix_seconds()).abs() <= 2.0);
                assert!((p.value_deg - q.value_deg).abs() * 3600.0 < 0.1);
            }
        }
    }

    #[test]
    fn rejects_invalid_requests() {
        let o = bern();
        let (a, b) = (t("2027-01-01T00:00:00Z"), t("2027-02-01T00:00:00Z"));
        let e = separation_events(&SofaEphemeris, &o, Body::Venus, Body::Venus, 2.0, a, b, &|| false);
        assert_eq!(e.unwrap_err().code(), "E_OUT_OF_RANGE");
        let e = separation_events(&SofaEphemeris, &o, Body::Moon, Body::Venus, 0.0, a, b, &|| false);
        assert_eq!(e.unwrap_err().code(), "E_OUT_OF_RANGE");
        let e = planet_events(&SofaEphemeris, &o, b, a, PlanetEventOptions::default(), &|| false);
        assert_eq!(e.unwrap_err().code(), "E_OUT_OF_RANGE");
        let e = planet_events(&SofaEphemeris, &o, a, b, PlanetEventOptions::default(), &|| true);
        assert_eq!(e.unwrap_err().code(), "E_CANCELLED");
        assert!(geocentric_transit_contacts(&SofaEphemeris, Body::Mars, a).is_err());
        assert!(geocentric_transit_contacts(&SofaEphemeris, Body::Mercury, a)
            .expect("leer")
            .is_empty());
    }
}
