//! Suchlauf: Vorauswahl, Raumfilter, Präzisierung, Bewertung (siehe Crate-Doku).

use crate::path::{exact, golden_min, SkyTrack};
use crate::{
    AccessField, Candidate, Composition, Criterion, CriterionScore, Rejection, SearchMode, SearchReport, SearchRequest,
    SearchStats, SightSummary, Vertex,
};
use pp_astro::{moon_illumination, Body, Ephemeris};
use pp_core::atmosphere::Atmosphere;
use pp_core::coords::{GeodeticPosition, Height};
use pp_core::provenance::{
    units_map, CalculationResult, DataSourceRef, MethodInfo, Uncertainty, UncertaintyStatus, Warning, WarningCode,
    CALCULATION_RESULT_SCHEMA_VERSION,
};
use pp_core::time::UtcInstant;
use pp_core::{CoreError, CoreResult};
use pp_geo::{
    geodesic_inverse, horizon_profile, line_of_sight, refraction_variants, ElevationModel, LineOfSightSettings,
};
use pp_photo::camera::field_of_view;
use pp_viewfinder::{direction_to, BodyVisibility};
use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

/// Mittlerer Erdradius für die Vorauswahl [m].
const EARTH_RADIUS_M: f64 = 6_371_000.0;
/// Reichweite der Geländekante hinter dem Ziel [m].
const EDGE_DISTANCE_M: f64 = 100_000.0;
/// Höchstzahl genau geprüfter Standort-Kandidaten.
const MAX_EVALUATIONS: usize = 3000;
/// Mindestabstand zweier Standort-Treffer desselben Ereignisses [m].
const MIN_SPACING_M: f64 = 300.0;
/// Höchstens so viele Standort-Treffer je Ereignis.
const MAX_PER_EVENT: usize = 5;

/// Fortschritt (0…1, Phase); Rückgabe `false` bricht ab.
pub type Progress<'a> = &'a (dyn Fn(f64, &str) -> bool + Sync);

fn wrap180(a: f64) -> f64 {
    (a + 540.0).rem_euclid(360.0) - 180.0
}

fn utc(t: f64) -> CoreResult<String> {
    Ok(UtcInstant::from_unix_seconds(t.round())?.to_iso8601())
}

/// Höhenwinkel [°] zu einem Punkt mit Höhendifferenz `dh` in Distanz `d` mit Erdkrümmung und Refraktion k.
fn elevation_angle(d: f64, dh: f64, k: f64) -> f64 {
    (dh.atan2(d) - d * (1.0 - k) / (2.0 * EARTH_RADIUS_M)).to_degrees()
}

/// Lage der Scheibenmitte relativ zum Ziel in Durchmessern (rechts, oben).
fn offsets(az_b: f64, el_b: f64, diameter: f64, az_t: f64, el_t: f64) -> (f64, f64) {
    (
        wrap180(az_b - az_t) * el_t.to_radians().cos() / diameter,
        (el_b - el_t) / diameter,
    )
}

fn composition_error(c: Composition, h: f64, v: f64) -> f64 {
    (h - c.horizontal_diameters).hypot(v - c.vertical_diameters)
}

fn visibility(center: f64, radius: f64, edge: f64) -> BodyVisibility {
    if center - radius >= edge {
        BodyVisibility::Visible
    } else if center + radius <= edge {
        BodyVisibility::Hidden
    } else {
        BodyVisibility::PartlyHidden
    }
}

/// Verarbeitet `items` parallel und behält die Reihenfolge.
fn par_map<T: Sync, R: Send>(items: &[T], f: &(dyn Fn(&T) -> R + Sync)) -> Vec<R> {
    if items.is_empty() {
        return Vec::new();
    }
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 16);
    let chunk = items.len().div_ceil(threads);
    std::thread::scope(|scope| {
        let handles: Vec<_> = items
            .chunks(chunk)
            .map(|part| scope.spawn(move || part.iter().map(f).collect::<Vec<R>>()))
            .collect();
        handles.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    })
}

/// Ebene Näherung um das Ziel (nur für die Vorauswahl; Treffer werden exakt nachgerechnet).
struct Plane {
    lat0: f64,
    lon0: f64,
    m_lat: f64,
    m_lon: f64,
}

impl Plane {
    fn new(lat: f64, lon: f64) -> Self {
        let m_lat = EARTH_RADIUS_M.to_radians();
        Plane {
            lat0: lat,
            lon0: lon,
            m_lat,
            m_lon: m_lat * lat.to_radians().cos(),
        }
    }
    fn xy(&self, v: &Vertex) -> (f64, f64) {
        (
            wrap180(v.longitude_deg - self.lon0) * self.m_lon,
            (v.latitude_deg - self.lat0) * self.m_lat,
        )
    }
    fn latlon(&self, x: f64, y: f64) -> (f64, f64) {
        (self.lat0 + y / self.m_lat, self.lon0 + x / self.m_lon)
    }
}

fn inside(poly: &[(f64, f64)], x: f64, y: f64) -> bool {
    let mut c = false;
    let n = poly.len();
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[(i + n - 1) % n];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            c = !c;
        }
    }
    c
}

/// Abschnitte [d_ein, d_aus] des Strahls vom Ursprung in Richtung `dir` innerhalb des Polygons.
fn ray_intervals(poly: &[(f64, f64)], dir: (f64, f64)) -> Vec<(f64, f64)> {
    let mut ts = Vec::new();
    let n = poly.len();
    for i in 0..n {
        let (ax, ay) = poly[i];
        let (bx, by) = poly[(i + 1) % n];
        let (ex, ey) = (bx - ax, by - ay);
        let den = dir.0 * ey - dir.1 * ex;
        if den.abs() < 1e-12 {
            continue;
        }
        let t = (ax * ey - ay * ex) / den;
        let u = (ax * dir.1 - ay * dir.0) / den;
        if t > 0.0 && (0.0..1.0).contains(&u) {
            ts.push(t);
        }
    }
    ts.sort_by(f64::total_cmp);
    let mut out = Vec::new();
    let mut start = if inside(poly, 0.0, 0.0) { Some(0.0) } else { None };
    for t in ts {
        match start {
            Some(s) => {
                out.push((s, t));
                start = None;
            }
            None => start = Some(t),
        }
    }
    out
}

/// Gemeinsamer Zustand eines Suchlaufs.
struct Ctx<'a, E: Ephemeris + Sync> {
    req: &'a SearchRequest,
    dem: &'a (dyn ElevationModel + Sync),
    eph: &'a E,
    atm: Atmosphere,
    target: GeodeticPosition,
    /// (horizontaler, vertikaler) Bildwinkel [°].
    fov: Option<(f64, f64)>,
    /// Gehzeit-Feld zur Anfrage (`req.access`).
    access: Option<&'a (dyn AccessField + Sync)>,
    cancelled: AtomicBool,
}

enum Outcome {
    Accepted(Box<Candidate>),
    /// Code und Vergleichswert für den «besten verworfenen» Ausweis.
    Rejected(&'static str, f64),
}

/// Bahnquelle für die Präzisierung.
enum Source<'a> {
    /// Interpolierte Bahn (am Ziel oder am Standort berechnet).
    Track(&'a SkyTrack),
    /// Exakte Ephemeride am Standort.
    Exact,
}

impl<E: Ephemeris + Sync> Ctx<'_, E> {
    fn body_at(&self, src: &Source, o: &GeodeticPosition, t: f64) -> (f64, f64, f64) {
        let (az, el, sd) = match src {
            Source::Track(tr) => tr.at(t),
            Source::Exact => exact(self.eph, self.req.body, o, t).unwrap_or((0.0, -90.0, 0.25)),
        };
        (az, self.atm.apparent_elevation_deg(el), sd)
    }

    fn sun_elevation(&self, sun: Option<&SkyTrack>, o: &GeodeticPosition, t: f64) -> CoreResult<f64> {
        match sun {
            Some(tr) => Ok(tr.at(t).1),
            None => Ok(exact(self.eph, Body::Sun, o, t)?.1),
        }
    }

    /// Prüft einen Standort zur ungefähren Zeit `t_seed` vollständig.
    fn evaluate(
        &self,
        lat: f64,
        lon: f64,
        height_above_ground: f64,
        t_seed: f64,
        src: Source,
        sun: Option<&SkyTrack>,
    ) -> CoreResult<Outcome> {
        let req = self.req;
        let c = req.composition;
        let Some(ground) = self.dem.elevation_m(lat, lon)? else {
            return Ok(Outcome::Rejected("NO_ELEVATION_DATA", 0.0));
        };
        let o = GeodeticPosition::from_degrees(
            lat,
            lon,
            Height::new(ground + height_above_ground, self.dem.vertical_reference())?,
        )?;
        let walking_minutes = match (&req.access, self.access) {
            (Some(a), Some(field)) => match field.walking_minutes(lat, lon) {
                Some(m) if m <= a.max_minutes => Some(m),
                Some(m) => return Ok(Outcome::Rejected("ACCESS", m)),
                None => return Ok(Outcome::Rejected("ACCESS_UNREACHABLE", 0.0)),
            },
            _ => None,
        };
        let distance = geodesic_inverse(
            lat,
            lon,
            self.target.latitude().degrees(),
            self.target.longitude().degrees(),
        )?
        .distance_m;
        if let Some([a, b]) = req.constraints.distance_m {
            if distance < a || distance > b {
                return Ok(Outcome::Rejected("DISTANCE", distance));
            }
        }
        let (az_t, el_t, _) = direction_to(&o, &self.target, self.atm.terrain_k);
        let err = |t: f64| {
            let (az, el, sd) = self.body_at(&src, &o, t);
            let (h, v) = offsets(az, el, 2.0 * sd, az_t, el_t);
            composition_error(c, h, v)
        };
        // Beste Zeit: zuerst grob, bei exakter Quelle dann fein.
        let (mut t_best, mut e_best) = golden_min(t_seed - 900.0, t_seed + 900.0, 26, &mut |t| err(t));
        if matches!(src, Source::Exact) {
            let r = golden_min(t_best - 60.0, t_best + 60.0, 14, &mut |t| err(t));
            if r.1 <= e_best {
                (t_best, e_best) = r;
            }
        }
        if e_best > c.tolerance_diameters {
            return Ok(Outcome::Rejected("COMPOSITION", e_best));
        }
        let (az_b, el_b, sd) = self.body_at(&src, &o, t_best);
        let (h, v) = offsets(az_b, el_b, 2.0 * sd, az_t, el_t);

        let illumination = if req.body == Body::Moon {
            let f = moon_illumination(self.eph, &o, UtcInstant::from_unix_seconds(t_best)?)?.illuminated_fraction;
            if req.constraints.min_illumination.is_some_and(|m| f < m) {
                return Ok(Outcome::Rejected("ILLUMINATION", f));
            }
            Some(f)
        } else {
            None
        };
        let sun_el = if req.body == Body::Sun {
            self.sun_elevation(None, &o, t_best).unwrap_or(el_b)
        } else {
            self.sun_elevation(sun, &o, t_best)?
        };
        if let Some([a, b]) = req.constraints.sun_elevation_deg {
            if sun_el < a || sun_el > b {
                return Ok(Outcome::Rejected("SUN_ELEVATION", (a - sun_el).max(sun_el - b)));
            }
        }
        if self.cancelled.load(Ordering::Relaxed) {
            return Err(CoreError::Cancelled);
        }
        let los = line_of_sight(
            &o,
            &self.target,
            self.dem,
            LineOfSightSettings {
                refraction_coefficient: self.atm.terrain_k,
                ..LineOfSightSettings::default()
            },
        )?
        .value;
        if !los.visible {
            return Ok(Outcome::Rejected("SIGHT_BLOCKED", los.min_clearance_m));
        }
        let variants = refraction_variants(&los, req.refraction);
        let clear_in_band = variants.iter().filter(|v| v.id != "geometric").all(|v| v.visible);
        if req.constraints.clear_in_band && !clear_in_band {
            return Ok(Outcome::Rejected("SIGHT_BAND", los.min_clearance_m));
        }
        let edge = horizon_profile(&o, self.dem, az_b, az_b, 1.0, EDGE_DISTANCE_M, self.atm.terrain_k)?
            .value
            .points
            .first()
            .map_or(-90.0, |p| p.elevation_deg);
        let body_visibility = visibility(el_b, sd, edge);
        if body_visibility == BodyVisibility::Hidden {
            return Ok(Outcome::Rejected("BODY_HIDDEN", edge - (el_b + sd)));
        }
        let fits_in_frame = self.fov.map(|(hf, vf)| {
            let d = 2.0 * sd;
            let (x, y) = (h * d, v * d);
            let w = (x + sd).max(0.0) - (x - sd).min(0.0);
            let hh = (y + sd).max(0.0) - (y - sd).min(0.0);
            w <= hf && hh <= vf
        });
        if req.constraints.fit_in_frame && fits_in_frame == Some(false) {
            return Ok(Outcome::Rejected("FRAME", 0.0));
        }
        // Zeitfenster innerhalb der Toleranz (Bisektion links/rechts der besten Zeit, höchstens ±3 h).
        let edge_time = |dir: f64| {
            let (mut inside_t, mut outside_t) = (t_best, t_best + dir * 3.0 * 3600.0);
            if err(outside_t) <= c.tolerance_diameters {
                return outside_t;
            }
            for _ in 0..18 {
                let mid = 0.5 * (inside_t + outside_t);
                if err(mid) <= c.tolerance_diameters {
                    inside_t = mid;
                } else {
                    outside_t = mid;
                }
            }
            inside_t
        };
        let window = [utc(edge_time(-1.0))?, utc(edge_time(1.0))?];
        Ok(Outcome::Accepted(Box::new(Candidate {
            rank: 0,
            score: 0.0,
            utc: utc(t_best)?,
            window_utc: window,
            observer: Vertex {
                latitude_deg: lat,
                longitude_deg: lon,
            },
            ground_m: ground,
            distance_m: distance,
            target_azimuth_deg: az_t,
            target_elevation_deg: el_t,
            body_azimuth_deg: az_b,
            body_elevation_deg: el_b,
            body_diameter_deg: 2.0 * sd,
            offset_diameters: [h, v],
            error_diameters: e_best,
            illumination,
            sun_elevation_deg: sun_el,
            sight: SightSummary {
                visible: true,
                clear_in_band,
                min_clearance_m: los.min_clearance_m,
            },
            body_visibility,
            terrain_edge_deg: edge,
            fits_in_frame,
            walking_minutes,
            scores: Vec::new(),
        })))
    }
}

/// Kriterien mit wirksamen Gewichten.
fn criteria(req: &SearchRequest) -> Vec<Criterion> {
    let w = req.weights;
    let astro_available = req.body == Body::Moon || req.constraints.sun_elevation_deg.is_some();
    let mut list = vec![
        Criterion {
            id: "composition".into(),
            label: "Komposition".into(),
            weight: w.composition,
            effective_weight: 0.0,
            available: true,
            explanation: "1 − Abweichung/Toleranz (Scheibenmitte gegenüber Kompositionsziel, in Durchmessern)".into(),
        },
        Criterion {
            id: "sight".into(),
            label: "Sicht".into(),
            weight: w.sight,
            effective_weight: 0.0,
            available: true,
            explanation: "0,7 wenn im ganzen Refraktionsband frei, sonst 0,35; plus 0,3 · min(1, Freiheit/50 m)".into(),
        },
        Criterion {
            id: "astronomy".into(),
            label: "Astronomie".into(),
            weight: w.astronomy,
            effective_weight: 0.0,
            available: astro_available,
            explanation:
                "Mittel aus Mondbeleuchtung und Lage der Sonnenhöhe im gewünschten Bereich (Mitte = 1, Rand = 0)".into(),
        },
        Criterion {
            id: "accessibility".into(),
            label: "Erreichbarkeit".into(),
            weight: w.accessibility,
            effective_weight: 0.0,
            available: req.access.is_some(),
            explanation: if req.access.is_some() {
                "1 − Gehzeit/Höchstzeit; Gehzeit nach Tobler auf den Wegen der Grundkarte, im freien Gelände 4 km/h"
                    .into()
            } else {
                "ohne Ausgangspunkt – wirkt nicht".into()
            },
        },
        Criterion {
            id: "weather".into(),
            label: "Wetter".into(),
            weight: w.weather,
            effective_weight: 0.0,
            available: false,
            explanation: "keine Daten (Entscheid 2026-12-15: ohne Wetter) – wirkt nicht".into(),
        },
    ];
    let sum: f64 = list.iter().filter(|c| c.available).map(|c| c.weight).sum();
    let n = list.iter().filter(|c| c.available).count() as f64;
    for c in &mut list {
        c.effective_weight = match (c.available, sum > 0.0) {
            (false, _) => 0.0,
            (true, true) => c.weight / sum,
            (true, false) => 1.0 / n,
        };
    }
    list
}

fn f2(v: f64) -> String {
    format!("{v:.2}").replace('.', ",")
}

/// Einzel-Scores und Gesamtscore (deterministisch, SRCH-003).
fn score(req: &SearchRequest, crit: &[Criterion], c: &mut Candidate) {
    let weight = |id: &str| crit.iter().find(|x| x.id == id).map_or(0.0, |x| x.effective_weight);
    let tol = req.composition.tolerance_diameters;
    let comp = (1.0 - c.error_diameters / tol).clamp(0.0, 1.0);
    let base = if c.sight.clear_in_band { 0.7 } else { 0.35 };
    let sight = base + 0.3 * (c.sight.min_clearance_m / 50.0).clamp(0.0, 1.0);
    let mut parts = Vec::new();
    let mut detail = Vec::new();
    if let Some(f) = c.illumination {
        parts.push(f);
        detail.push(format!("Beleuchtung {} %", f2(100.0 * f)));
    }
    if let Some([a, b]) = req.constraints.sun_elevation_deg {
        let half = 0.5 * (b - a);
        let s = if half <= 0.0 {
            1.0
        } else {
            (1.0 - (c.sun_elevation_deg - 0.5 * (a + b)).abs() / half).clamp(0.0, 1.0)
        };
        parts.push(s);
        detail.push(format!("Sonnenhöhe {}° → {}", f2(c.sun_elevation_deg), f2(s)));
    }
    let astro = if parts.is_empty() {
        0.0
    } else {
        parts.iter().sum::<f64>() / parts.len() as f64
    };
    let mut scores = vec![
        CriterionScore {
            id: "composition".into(),
            score: comp,
            contribution: weight("composition") * comp,
            detail: format!("Abweichung {} D bei Toleranz {} D", f2(c.error_diameters), f2(tol)),
        },
        CriterionScore {
            id: "sight".into(),
            score: sight,
            contribution: weight("sight") * sight,
            detail: format!(
                "{}, Freiheit {} m",
                if c.sight.clear_in_band {
                    "im ganzen Band frei"
                } else {
                    "nur im gewählten Modell frei"
                },
                f2(c.sight.min_clearance_m)
            ),
        },
        CriterionScore {
            id: "astronomy".into(),
            score: astro,
            contribution: weight("astronomy") * astro,
            detail: if detail.is_empty() {
                "nicht bewertet".into()
            } else {
                detail.join("; ")
            },
        },
    ];
    let access = match (&req.access, c.walking_minutes) {
        (Some(a), Some(m)) => Some((m, (1.0 - m / a.max_minutes).clamp(0.0, 1.0))),
        _ => None,
    };
    scores.push(CriterionScore {
        id: "accessibility".into(),
        score: access.map_or(0.0, |x| x.1),
        contribution: weight("accessibility") * access.map_or(0.0, |x| x.1),
        detail: match (access, &req.access) {
            (Some((m, _)), Some(a)) => format!("Gehzeit {} min bei Grenze {} min", f2(m), f2(a.max_minutes)),
            _ => "keine Daten".into(),
        },
    });
    scores.push(CriterionScore {
        id: "weather".into(),
        score: 0.0,
        contribution: 0.0,
        detail: "keine Daten".into(),
    });
    c.score = scores.iter().map(|s| s.contribution).sum();
    c.scores = scores;
}

fn rejection_label(code: &str) -> &'static str {
    match code {
        "COMPOSITION" => "Lage zum Ziel ausserhalb der Toleranz",
        "ILLUMINATION" => "Mond zu wenig beleuchtet",
        "SUN_ELEVATION" => "Sonnenhöhe ausserhalb des Bereichs",
        "DISTANCE" => "Distanz zum Ziel ausserhalb des Bereichs",
        "SIGHT_BLOCKED" => "Sichtlinie zum Ziel verdeckt",
        "SIGHT_BAND" => "Sichtlinie nicht im ganzen Refraktionsband frei",
        "BODY_HIDDEN" => "Körper hinter dem Gelände (Kante höher als das Ziel)",
        "FRAME" => "Scheibe und Ziel passen nicht ins Bildfeld",
        "ACCESS" => "Gehzeit vom Ausgangspunkt über der Grenze",
        "ACCESS_UNREACHABLE" => "Standort über das Wegnetz nicht erreichbar",
        "NO_ELEVATION_DATA" => "keine Höhendaten am Standort",
        "TARGET_NOT_VISIBLE" => "Ziel vom Standort aus nicht sichtbar",
        _ => "sonstiger Grund",
    }
}

/// Sammelt Verwerfungen mit dem jeweils «knappsten» Wert.
#[derive(Default)]
struct Rejections(BTreeMap<&'static str, (usize, f64)>);

impl Rejections {
    fn add(&mut self, code: &'static str, value: f64) {
        // Kleiner ist knapper – ausser bei Beleuchtung und Freiheit (grösser ist knapper).
        let better = |old: f64, new: f64| match code {
            "ILLUMINATION" | "SIGHT_BLOCKED" | "SIGHT_BAND" => new > old,
            _ => new < old,
        };
        let e = self.0.entry(code).or_insert((0, value));
        e.0 += 1;
        if better(e.1, value) {
            e.1 = value;
        }
    }

    fn report(&self) -> Vec<Rejection> {
        self.0
            .iter()
            .map(|(code, (count, v))| Rejection {
                code: (*code).into(),
                label: rejection_label(code).into(),
                count: *count,
                detail: match *code {
                    "COMPOSITION" => format!("knappste Abweichung {} D", f2(*v)),
                    "ILLUMINATION" => format!("höchste Beleuchtung {} %", f2(100.0 * v)),
                    "SUN_ELEVATION" => format!("knappste Überschreitung {}°", f2(*v)),
                    "DISTANCE" => format!("z. B. {} km", f2(v / 1000.0)),
                    "ACCESS" => format!("kürzeste {} min", f2(*v)),
                    "SIGHT_BLOCKED" | "SIGHT_BAND" | "TARGET_NOT_VISIBLE" => format!("beste Freiheit {} m", f2(*v)),
                    "BODY_HIDDEN" => format!("Kante knappstens {}° über dem Scheibenrand", f2(*v)),
                    _ => String::new(),
                },
            })
            .collect()
    }
}

/// Führt eine Suche aus (deterministisch bei gleichen Daten und Eingaben); ohne Gehzeit-Feld, `access` ist dann nicht erlaubt.
pub fn run_search<E: Ephemeris + Sync>(
    req: &SearchRequest,
    dem: &(dyn ElevationModel + Sync),
    ephemeris: &E,
    progress: Progress,
) -> CoreResult<CalculationResult<SearchReport>> {
    run_search_with_access(req, dem, ephemeris, None, progress)
}

/// Wie [`run_search`], mit dem Gehzeit-Feld zu `req.access` (Erreichbarkeit zu Fuss).
pub fn run_search_with_access<E: Ephemeris + Sync>(
    req: &SearchRequest,
    dem: &(dyn ElevationModel + Sync),
    ephemeris: &E,
    access: Option<&(dyn AccessField + Sync)>,
    progress: Progress,
) -> CoreResult<CalculationResult<SearchReport>> {
    let started = std::time::Instant::now();
    req.validate()?;
    if req.access.is_some() && access.is_none() {
        return Err(CoreError::InvalidContract {
            contract: "SearchRequest",
            reason: "Erreichbarkeit braucht das Wegnetz der Grundkarte".into(),
        });
    }
    let from = UtcInstant::parse_iso8601(&req.start_utc)?.unix_seconds();
    let to = UtcInstant::parse_iso8601(&req.end_utc)?.unix_seconds();
    if to <= from || (to - from) / 86_400.0 > crate::MAX_SPAN_DAYS {
        return Err(CoreError::ValueOutOfRange {
            field: "endUtc",
            reason: "Zeitraum muss positiv und höchstens 3 Jahre lang sein",
        });
    }
    let reference = dem.vertical_reference();
    let target_h = match req.target.height_m {
        Some(h) => h,
        None => dem
            .elevation_m(req.target.latitude_deg, req.target.longitude_deg)?
            .ok_or(CoreError::ElevationDataUnavailable {
                latitude_deg: req.target.latitude_deg,
                longitude_deg: req.target.longitude_deg,
            })?,
    };
    let target = GeodeticPosition::from_degrees(
        req.target.latitude_deg,
        req.target.longitude_deg,
        Height::new(target_h, reference)?,
    )?;
    let fov = match &req.camera_rig {
        Some(r) => {
            let f = field_of_view(&r.clone().validate()?).value;
            Some((f.horizontal_deg, f.vertical_deg))
        }
        None => None,
    };
    let ctx = Ctx {
        req,
        dem,
        eph: ephemeris,
        atm: req.refraction.atmosphere(),
        target,
        fov,
        access,
        cancelled: AtomicBool::new(false),
    };
    let crit = criteria(req);
    let mut stats = SearchStats::default();
    let mut rejections = Rejections::default();
    let mut explanation = Vec::new();

    // Fortschritt: Bahn 0–50 %, Vorauswahl bis 70 %, Prüfung bis 100 %.
    let need_sun = req.body == Body::Moon;
    let samples = SkyTrack::sample_count(from, to) * if need_sun { 2 } else { 1 };
    let done = AtomicUsize::new(0);
    let tick = || {
        let n = done.fetch_add(1, Ordering::Relaxed) + 1;
        if n.is_multiple_of(64) && !progress(0.5 * n as f64 / samples as f64, "Himmelsbahn") {
            ctx.cancelled.store(true, Ordering::Relaxed);
        }
        !ctx.cancelled.load(Ordering::Relaxed)
    };
    let check = |p: f64, phase: &str| -> CoreResult<()> {
        if ctx.cancelled.load(Ordering::Relaxed) || !progress(p, phase) {
            ctx.cancelled.store(true, Ordering::Relaxed);
            return Err(CoreError::Cancelled);
        }
        Ok(())
    };

    let mut candidates: Vec<Candidate> = match req.mode {
        SearchMode::Dates => {
            let obs = req.observer.ok_or(CoreError::InvalidContract {
                contract: "SearchRequest",
                reason: "Terminsuche braucht observer".into(),
            })?;
            let ground =
                dem.elevation_m(obs.latitude_deg, obs.longitude_deg)?
                    .ok_or(CoreError::ElevationDataUnavailable {
                        latitude_deg: obs.latitude_deg,
                        longitude_deg: obs.longitude_deg,
                    })?;
            let o = GeodeticPosition::from_degrees(
                obs.latitude_deg,
                obs.longitude_deg,
                Height::new(ground + obs.height_above_ground_m, reference)?,
            )?;
            let (az_t, el_t, _) = direction_to(&o, &target, ctx.atm.terrain_k);
            let los = line_of_sight(
                &o,
                &target,
                dem,
                LineOfSightSettings {
                    refraction_coefficient: ctx.atm.terrain_k,
                    ..LineOfSightSettings::default()
                },
            )?
            .value;
            let walk = match (&req.access, access) {
                (Some(a), Some(f)) => Some((a.max_minutes, f.walking_minutes(obs.latitude_deg, obs.longitude_deg))),
                _ => None,
            };
            if let Some((max, minutes)) = walk.filter(|(max, m)| m.is_none_or(|m| m > *max)) {
                match minutes {
                    Some(m) => {
                        rejections.add("ACCESS", m);
                        explanation.push(format!(
                            "Der Standort ist vom Ausgangspunkt zu Fuss nicht in {} min erreichbar (kürzeste Gehzeit {} min). \
                             Kein Termin kann das ändern – Grenze erhöhen oder anderen Ausgangspunkt wählen.",
                            f2(max),
                            f2(m)
                        ));
                    }
                    None => {
                        rejections.add("ACCESS_UNREACHABLE", 0.0);
                        explanation.push(format!(
                            "Der Standort ist vom Ausgangspunkt über das Wegnetz nicht in {} min erreichbar (kein Weg in der Nähe \
                             oder keine Verbindung). Kein Termin kann das ändern.",
                            f2(max)
                        ));
                    }
                }
                Vec::new()
            } else if !los.visible {
                rejections.add("TARGET_NOT_VISIBLE", los.min_clearance_m);
                explanation.push(format!(
                    "Das Ziel ist vom Standort aus verdeckt (Hindernis {} km vom Standort entfernt, Sichtlinie {} m unter \
                     dem Gelände). Kein Termin kann das ändern – anderen Standort wählen oder Standortsuche verwenden.",
                    f2(los.first_obstruction.map_or(0.0, |p| p.distance_m) / 1000.0),
                    f2(-los.min_clearance_m)
                ));
                Vec::new()
            } else {
                let track = SkyTrack::build(ephemeris, req.body, &o, from, to, &tick)?;
                let sun = if need_sun {
                    Some(SkyTrack::build(ephemeris, Body::Sun, &o, from, to, &tick)?)
                } else {
                    None
                };
                stats.ephemeris_samples = done.load(Ordering::Relaxed);
                check(0.5, "Vorauswahl")?;
                let c = req.composition;
                let err = |t: f64| {
                    let (az, el, sd) = ctx.body_at(&Source::Track(&track), &o, t);
                    let (h, v) = offsets(az, el, 2.0 * sd, az_t, el_t);
                    composition_error(c, h, v)
                };
                // Stunden, in denen der Körper in die Nähe der Zielrichtung kommt.
                let near = |t: f64| {
                    let (az, el, _) = ctx.body_at(&Source::Track(&track), &o, t);
                    wrap180(az - az_t).abs() <= 35.0 && (el - el_t).abs() <= 25.0
                };
                let mut seeds = Vec::new();
                let mut closest = (f64::INFINITY, from);
                let mut t = from;
                let step = 120.0;
                let mut prev: Option<(f64, f64)> = None;
                let mut prev2: Option<(f64, f64)> = None;
                while t <= to {
                    let hour_end = (t + 3600.0).min(to);
                    if near(t) || near(hour_end) {
                        let mut s = t;
                        while s <= hour_end {
                            let e = err(s);
                            if let (Some((t1, e1)), Some((_, e0))) = (prev, prev2) {
                                if e1 <= e && e1 <= e0 {
                                    let (tm, em) = golden_min(t1 - step, t1 + step, 22, &mut |x| err(x));
                                    if em < closest.0 {
                                        closest = (em, tm);
                                    }
                                    if em <= c.tolerance_diameters + 0.2 {
                                        seeds.push(tm);
                                    }
                                }
                            }
                            prev2 = prev;
                            prev = Some((s, e));
                            s += step;
                        }
                    } else {
                        prev = None;
                        prev2 = None;
                    }
                    t += 3600.0;
                }
                stats.raw_candidates = seeds.len();
                stats.after_prefilter = seeds.len();
                if seeds.is_empty() {
                    explanation.push(if closest.0.is_finite() {
                        format!(
                            "{} kam dem Kompositionsziel im Zeitraum nie näher als {} Scheibendurchmesser (am {} UTC); \
                             Toleranz {} D.",
                            body_name(req.body),
                            f2(closest.0),
                            utc(closest.1)?,
                            f2(c.tolerance_diameters)
                        )
                    } else {
                        format!(
                            "{} stand im Zeitraum nie in der Nähe der Zielrichtung (Azimut {}°, Höhe {}°).",
                            body_name(req.body),
                            f2(az_t),
                            f2(el_t)
                        )
                    });
                }
                let total = seeds.len().max(1) as f64;
                let mut out = Vec::new();
                for (i, ts) in seeds.iter().enumerate() {
                    check(0.7 + 0.3 * i as f64 / total, "Prüfung")?;
                    stats.evaluated += 1;
                    match ctx.evaluate(
                        obs.latitude_deg,
                        obs.longitude_deg,
                        obs.height_above_ground_m,
                        *ts,
                        Source::Exact,
                        sun.as_ref(),
                    )? {
                        Outcome::Accepted(c) => out.push(*c),
                        Outcome::Rejected(code, v) => rejections.add(code, v),
                    }
                }
                // Dasselbe Ereignis kann über zwei Minima gefunden werden: Duplikate (< 10 min) entfernen.
                out.sort_by(|a, b| a.utc.cmp(&b.utc));
                let mut dedup: Vec<Candidate> = Vec::new();
                for c in out {
                    let t = UtcInstant::parse_iso8601(&c.utc)?.unix_seconds();
                    if let Some(last) = dedup.last() {
                        if (UtcInstant::parse_iso8601(&last.utc)?.unix_seconds() - t).abs() < 600.0 {
                            continue;
                        }
                    }
                    dedup.push(c);
                }
                dedup
            }
        }
        SearchMode::Locations => locations(
            &ctx,
            from,
            to,
            &tick,
            &check,
            &done,
            &mut stats,
            &mut rejections,
            &mut explanation,
        )?,
    };

    for c in &mut candidates {
        score(req, &crit, c);
    }
    candidates.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.utc.cmp(&b.utc))
            .then_with(|| a.observer.latitude_deg.total_cmp(&b.observer.latitude_deg))
            .then_with(|| a.observer.longitude_deg.total_cmp(&b.observer.longitude_deg))
    });
    candidates.truncate(req.max_results);
    for (i, c) in candidates.iter_mut().enumerate() {
        c.rank = i + 1;
    }
    let rejection_list = rejections.report();
    if candidates.is_empty() {
        if rejection_list.is_empty() && explanation.is_empty() {
            explanation.push("Keine Kandidaten gefunden.".into());
        }
        for r in rejection_list.iter().filter(|r| r.code != "TARGET_NOT_VISIBLE") {
            explanation.push(format!(
                "{} Kandidat(en) verworfen: {} ({}).",
                r.count, r.label, r.detail
            ));
        }
    }
    stats.duration_ms = started.elapsed().as_millis() as u64;
    let _ = progress(1.0, "fertig");

    let mut warnings = vec![
        Warning::new(
            WarningCode::ApproximateModel,
            "Vorauswahl mit interpolierter Bahn (Stundenraster, < 30″); jeder Treffer exakt nachgerechnet.",
        ),
        pp_viewfinder::refraction_warning(req.refraction),
    ];
    if !pp_core::geoid::is_transformed(reference, req.target.latitude_deg, req.target.longitude_deg) {
        warnings.push(Warning::new(
            WarningCode::HeightNotTransformed,
            "Höhen des Höhenmodells ohne Geoidmodell als ellipsoidisch gerechnet.",
        ));
    }
    if req.mode == SearchMode::Locations && stats.after_prefilter > MAX_EVALUATIONS {
        warnings.push(Warning::new(
            WarningCode::IncompleteData,
            format!(
                "{} Kandidaten auf {MAX_EVALUATIONS} ausgedünnt (gleichmässig über die Zeit); Suchgebiet, Zeitraum oder Bedingungen \
                 eingrenzen für lückenlose Prüfung.",
                stats.after_prefilter
            ),
        ));
    }
    Ok(CalculationResult {
        schema_version: CALCULATION_RESULT_SCHEMA_VERSION,
        value: SearchReport {
            mode: req.mode,
            body: req.body,
            refraction: req.refraction,
            target_height_m: target_h,
            candidates,
            rejections: rejection_list,
            explanation,
            criteria: crit,
            stats,
        },
        units: units_map(&[
            ("candidates[].distanceM", "m"),
            ("candidates[].*Deg", "deg"),
            ("candidates[].offsetDiameters", "Scheibendurchmesser"),
        ]),
        method: MethodInfo {
            id: "search.reverse.coarse-to-fine".into(),
            description: "Rückwärtssuche grob-zu-fein: interpolierte Bahn, Richtungs-/Höhenfenster, Strahl im Suchgebiet, \
                          exakte Ephemeride, Sichtlinie mit Refraktionsband, Geländekante, gewichtete Scores"
                .into(),
            implementation_version: crate::IMPLEMENTATION_VERSION.into(),
        },
        sources: vec![
            DataSourceRef {
                id: "sofa-ephemerides".into(),
                version: "sofars 0.6.3".into(),
            },
            dem.source(),
        ],
        uncertainty: Uncertainty {
            status: UncertaintyStatus::Estimated,
            magnitude: Some(0.01),
            unit: Some("deg".into()),
            note: "Lage der Scheibe am Ziel wie Sucher (Ephemeride < 1″); dominierend sind Höhenmodell (Oberflächenmodell, \
                   Gipfel bis ≈ 70 m zu tief) und Refraktion (siehe Refraktionsband)."
                .into(),
        },
        warnings,
        calculated_at: None,
    })
}

fn body_name(b: Body) -> &'static str {
    match b {
        Body::Moon => "Der Mond",
        Body::Sun => "Die Sonne",
        // Planeten werden in `validate` abgewiesen.
        other => other.name_de(),
    }
}

#[allow(clippy::too_many_arguments)]
fn locations<E: Ephemeris + Sync>(
    ctx: &Ctx<'_, E>,
    from: f64,
    to: f64,
    tick: &(dyn Fn() -> bool + Sync),
    check: &(dyn Fn(f64, &str) -> CoreResult<()> + Sync),
    done: &AtomicUsize,
    stats: &mut SearchStats,
    rejections: &mut Rejections,
    explanation: &mut Vec<String>,
) -> CoreResult<Vec<Candidate>> {
    let req = ctx.req;
    let dem = ctx.dem;
    let k = ctx.atm.terrain_k;
    let c = req.composition;
    let (lat_t, lon_t) = (req.target.latitude_deg, req.target.longitude_deg);
    let h_t = ctx.target.height.meters;
    let plane = Plane::new(lat_t, lon_t);
    let area: Vec<(f64, f64)> = req
        .search_area
        .as_deref()
        .unwrap_or_default()
        .iter()
        .map(|v| plane.xy(v))
        .collect();
    let excl: Vec<Vec<(f64, f64)>> = req
        .exclusion_areas
        .iter()
        .map(|z| z.iter().map(|v| plane.xy(v)).collect())
        .collect();
    let excluded = |x: f64, y: f64| excl.iter().any(|z| inside(z, x, y));
    let (d_min, d_max) = match req.constraints.distance_m {
        Some([a, b]) => (a.max(100.0), b),
        None => (100.0, 200_000.0),
    };

    // Raumfilter: Richtungs- und Höhenbereich, unter dem das Ziel vom Suchgebiet aus erscheint.
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for (x, y) in &area {
        (x0, x1, y0, y1) = (x0.min(*x), x1.max(*x), y0.min(*y), y1.max(*y));
    }
    let mut azs = Vec::new();
    let (mut el_lo, mut el_hi) = (f64::MAX, f64::MIN);
    let (mut grid_points, mut no_data) = (0usize, 0usize);
    const N: usize = 48;
    for i in 0..=N {
        for j in 0..=N {
            let x = x0 + (x1 - x0) * i as f64 / N as f64;
            let y = y0 + (y1 - y0) * j as f64 / N as f64;
            let d = x.hypot(y);
            if !inside(&area, x, y) || excluded(x, y) || d < d_min || d > d_max {
                continue;
            }
            grid_points += 1;
            let (lat, lon) = plane.latlon(x, y);
            let Some(g) = dem.elevation_m(lat, lon)? else {
                no_data += 1;
                continue;
            };
            azs.push((-x).atan2(-y).to_degrees().rem_euclid(360.0));
            let el = elevation_angle(d, h_t - g - req.camera_height_m, k);
            (el_lo, el_hi) = (el_lo.min(el), el_hi.max(el));
        }
    }
    if azs.is_empty() {
        explanation.push(if grid_points == 0 {
            "Im Suchgebiet liegt kein Punkt, der Distanz- und Ausschlussbedingungen erfüllt.".into()
        } else {
            format!("Für das Suchgebiet fehlen Höhendaten ({no_data} von {grid_points} Rasterpunkten ohne Daten).")
        });
        return Ok(Vec::new());
    }
    // Kleinster Azimutsektor, der alle Richtungen enthält (grösste Lücke weglassen).
    azs.sort_by(f64::total_cmp);
    let mut gap = (360.0 - azs[azs.len() - 1] + azs[0], azs[0]);
    for w in azs.windows(2) {
        if w[1] - w[0] > gap.0 {
            gap = (w[1] - w[0], w[1]);
        }
    }
    let (az_start, az_width) = (gap.1, 360.0 - gap.0);
    let in_sector =
        |a: f64, margin: f64| az_width >= 359.0 || (a - az_start + margin).rem_euclid(360.0) <= az_width + 2.0 * margin;
    if no_data > 0 {
        explanation.push(format!(
            "Hinweis: {no_data} von {grid_points} Rasterpunkten im Suchgebiet ohne Höhendaten – dort wird nicht gesucht."
        ));
    }

    let track = SkyTrack::build(ctx.eph, req.body, &ctx.target, from, to, tick)?;
    let sun = if req.body == Body::Moon {
        Some(SkyTrack::build(ctx.eph, Body::Sun, &ctx.target, from, to, tick)?)
    } else {
        None
    };
    stats.ephemeris_samples = done.load(Ordering::Relaxed);
    check(0.5, "Vorauswahl")?;

    let needed = |t: f64| {
        let (az, el, sd) = ctx.body_at(&Source::Track(&track), &ctx.target, t);
        let d = 2.0 * sd;
        (
            az - c.horizontal_diameters * d / el.to_radians().cos(),
            el - c.vertical_diameters * d,
        )
    };
    // Vorauswahl je Stunde.
    let mut hours = Vec::new();
    let mut t = from;
    while t < to {
        let end = (t + 3600.0).min(to);
        let ok = |s: f64| {
            let (a, e) = needed(s);
            in_sector(a, 35.0) && e >= el_lo - 25.0 && e <= el_hi + 25.0
        };
        if ok(t) || ok(end) {
            hours.push((t, end));
        }
        t += 3600.0;
    }
    let spacing = dem.ground_spacing_m().max(25.0);
    let scanned = AtomicUsize::new(0);
    let total_hours = hours.len().max(1);
    let scan_lock = Mutex::new(());
    let seeds_per_hour: Vec<Vec<(f64, f64, f64)>> = par_map(&hours, &|&(a, b): &(f64, f64)| {
        let mut out = Vec::new();
        let n = scanned.fetch_add(1, Ordering::Relaxed);
        if n.is_multiple_of(8) && !ctx.cancelled.load(Ordering::Relaxed) {
            if let Ok(_g) = scan_lock.try_lock() {
                let _ = check(0.5 + 0.2 * n as f64 / total_hours as f64, "Raumfilter");
            }
        }
        if ctx.cancelled.load(Ordering::Relaxed) {
            return out;
        }
        let mut s = a;
        while s <= b {
            let (a_need, e_need) = needed(s);
            let back = (a_need + 180.0).to_radians();
            let dir = (back.sin(), back.cos());
            for (d_in, d_out) in ray_intervals(&area, dir) {
                let (lo, hi) = (d_in.max(d_min), d_out.min(d_max));
                let mut prev: Option<(f64, f64)> = None;
                let mut d = lo;
                while d <= hi {
                    let (x, y) = (dir.0 * d, dir.1 * d);
                    let f = if excluded(x, y) {
                        None
                    } else {
                        let (lat, lon) = plane.latlon(x, y);
                        dem.elevation_m(lat, lon)
                            .ok()
                            .flatten()
                            .map(|g| elevation_angle(d, h_t - g - req.camera_height_m, k) - e_need)
                    };
                    if let (Some(f), Some((dp, fp))) = (f, prev) {
                        if (f <= 0.0) != (fp <= 0.0) {
                            let dr = dp + (d - dp) * fp / (fp - f);
                            out.push((s, dir.0 * dr, dir.1 * dr));
                        }
                    }
                    prev = f.map(|f| (d, f));
                    d += spacing;
                }
            }
            s += 60.0;
        }
        out
    });
    if ctx.cancelled.load(Ordering::Relaxed) {
        return Err(CoreError::Cancelled);
    }
    let raw: Vec<(f64, f64, f64)> = seeds_per_hour.into_iter().flatten().collect();
    stats.raw_candidates = raw.len();
    check(0.7, "Prüfung")?;
    if raw.is_empty() {
        explanation.push(format!(
            "{} stand im Zeitraum nie so, dass er von einem Punkt im Suchgebiet aus in der gewünschten Lage am Ziel \
             erscheint: nötig wären Azimut {}° bis {}° und Höhe {}° bis {}° (Stunden mit passender Richtung: {}).",
            body_name(req.body),
            f2(az_start),
            f2((az_start + az_width).rem_euclid(360.0)),
            f2(el_lo),
            f2(el_hi),
            hours.len()
        ));
        return Ok(Vec::new());
    }
    // Ereignisse (zusammenhängende Zeit) und Ausdünnung auf ein Raster von 150 m je Ereignis.
    let mut event = 0usize;
    let mut last_t = f64::NEG_INFINITY;
    let mut cells = HashSet::new();
    let mut seeds: Vec<(usize, f64, f64, f64)> = Vec::new();
    let mut sorted = raw;
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.total_cmp(&b.2)));
    for (t, x, y) in sorted {
        if t - last_t > 600.0 {
            event += 1;
        }
        last_t = t;
        if cells.insert((event, (x / 150.0).floor() as i64, (y / 150.0).floor() as i64)) {
            seeds.push((event, t, x, y));
        }
    }
    // Günstige Bedingungen vor dem Ausdünnen prüfen (am Ziel gerechnet, mit Reserve; exakt folgt am Standort).
    // Beleuchtung je halbe Stunde (ändert sich um höchstens ≈ 0,5 %/h).
    let mut illum_by_slot: BTreeMap<i64, f64> = BTreeMap::new();
    let mut kept = Vec::with_capacity(seeds.len());
    for s in seeds {
        let (_, t, _, _) = s;
        if let (Some(min), Body::Moon) = (req.constraints.min_illumination, req.body) {
            let slot = (t / 1800.0).floor() as i64;
            let f = match illum_by_slot.get(&slot) {
                Some(f) => *f,
                None => {
                    let f = moon_illumination(ctx.eph, &ctx.target, UtcInstant::from_unix_seconds(t)?)?
                        .illuminated_fraction;
                    illum_by_slot.insert(slot, f);
                    f
                }
            };
            if f < min - 0.01 {
                rejections.add("ILLUMINATION", f);
                continue;
            }
        }
        if let (Some([a, b]), Some(sun)) = (req.constraints.sun_elevation_deg, sun.as_ref()) {
            let e = sun.at(t).1;
            if e < a - 0.5 || e > b + 0.5 {
                rejections.add("SUN_ELEVATION", (a - e).max(e - b));
                continue;
            }
        }
        kept.push(s);
    }
    let mut seeds = kept;
    stats.after_prefilter = seeds.len();
    if seeds.len() > MAX_EVALUATIONS {
        let stride = seeds.len() as f64 / MAX_EVALUATIONS as f64;
        seeds = (0..MAX_EVALUATIONS)
            .map(|i| seeds[(i as f64 * stride) as usize])
            .collect();
    }
    stats.evaluated = seeds.len();
    let evaluated = AtomicUsize::new(0);
    let total = seeds.len().max(1) as f64;
    let progress_lock = Mutex::new(());
    let outcomes: Vec<CoreResult<(usize, Outcome)>> = par_map(&seeds, &|&(ev, t, x, y)| {
        let n = evaluated.fetch_add(1, Ordering::Relaxed);
        if n.is_multiple_of(16) {
            if let Ok(_g) = progress_lock.try_lock() {
                if check(0.7 + 0.25 * n as f64 / total, "Prüfung").is_err() {
                    return Err(CoreError::Cancelled);
                }
            }
        }
        if ctx.cancelled.load(Ordering::Relaxed) {
            return Err(CoreError::Cancelled);
        }
        let (lat, lon) = plane.latlon(x, y);
        Ok((
            ev,
            ctx.evaluate(lat, lon, req.camera_height_m, t, Source::Track(&track), sun.as_ref())?,
        ))
    });
    let mut accepted: Vec<(usize, Candidate)> = Vec::new();
    for o in outcomes {
        match o? {
            (ev, Outcome::Accepted(c)) => accepted.push((ev, *c)),
            (_, Outcome::Rejected(code, v)) => rejections.add(code, v),
        }
    }
    // Vorläufige Bewertung, dann verschiedene Standorte je Ereignis wählen.
    let crit = criteria(req);
    for (_, c) in &mut accepted {
        score(req, &crit, c);
    }
    accepted.sort_by(|a, b| b.1.score.total_cmp(&a.1.score).then(a.1.utc.cmp(&b.1.utc)));
    let mut chosen: Vec<(usize, Candidate)> = Vec::new();
    for (ev, c) in accepted {
        if chosen.len() >= req.max_results {
            break;
        }
        let same: Vec<&(usize, Candidate)> = chosen.iter().filter(|(e, _)| *e == ev).collect();
        if same.len() >= MAX_PER_EVENT {
            continue;
        }
        let near = same.iter().any(|(_, o)| {
            geodesic_inverse(
                o.observer.latitude_deg,
                o.observer.longitude_deg,
                c.observer.latitude_deg,
                c.observer.longitude_deg,
            )
            .map_or(true, |g| g.distance_m < MIN_SPACING_M)
        });
        if !near {
            chosen.push((ev, c));
        }
    }
    // Validierung: exakte Ephemeride am Standort.
    check(0.95, "Validierung")?;
    let finals: Vec<CoreResult<Outcome>> = par_map(&chosen, &|(_, c)| {
        let t = UtcInstant::parse_iso8601(&c.utc)?.unix_seconds();
        ctx.evaluate(
            c.observer.latitude_deg,
            c.observer.longitude_deg,
            req.camera_height_m,
            t,
            Source::Exact,
            sun.as_ref(),
        )
    });
    let mut out = Vec::new();
    for f in finals {
        match f? {
            Outcome::Accepted(c) => out.push(*c),
            Outcome::Rejected(code, v) => rejections.add(code, v),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ray_clipping_and_polygon() {
        let square = [(-1.0, 1.0), (1.0, 1.0), (1.0, 3.0), (-1.0, 3.0)];
        let iv = ray_intervals(&square, (0.0, 1.0));
        assert_eq!(iv.len(), 1);
        assert!((iv[0].0 - 1.0).abs() < 1e-12 && (iv[0].1 - 3.0).abs() < 1e-12);
        assert!(ray_intervals(&square, (0.0, -1.0)).is_empty());
        let around = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        let iv = ray_intervals(&around, (1.0, 0.0));
        assert_eq!(iv.len(), 1);
        assert!(iv[0].0 == 0.0 && (iv[0].1 - 1.0).abs() < 1e-12);
    }

    #[test]
    fn criteria_weights_are_normalized_and_missing_data_does_not_count() {
        let mut req: SearchRequest = serde_json::from_str(
            r#"{"mode":"DATES","body":"moon","target":{"latitudeDeg":46.5775,"longitudeDeg":8.0053},
                "observer":{"latitudeDeg":46.6122,"longitudeDeg":7.9416,"heightAboveGroundM":1.6},
                "startUtc":"2027-01-01T00:00:00Z","endUtc":"2027-02-01T00:00:00Z",
                "composition":{"horizontalDiameters":0,"verticalDiameters":0.5,"toleranceDiameters":0.5},
                "weights":{"composition":0.5,"sight":0.3,"astronomy":0.2,"accessibility":1,"weather":1}}"#,
        )
        .expect("JSON");
        let c = criteria(&req);
        let sum: f64 = c.iter().map(|x| x.effective_weight).sum();
        assert!((sum - 1.0).abs() < 1e-12);
        assert_eq!(
            c.iter().find(|x| x.id == "weather").map(|x| x.effective_weight),
            Some(0.0)
        );
        req.weights = crate::Weights {
            composition: 0.0,
            sight: 0.0,
            astronomy: 0.0,
            accessibility: 0.0,
            weather: 0.0,
        };
        let c = criteria(&req);
        assert!(
            (c[0].effective_weight - 1.0 / 3.0).abs() < 1e-12,
            "ohne Gewichte: gleich verteilt"
        );
    }

    #[test]
    fn composition_offsets() {
        // Mond 0,5° breit, Mitte 0,25° über dem Ziel: sitzt auf dem Gipfel.
        let (h, v) = offsets(100.0, 10.25, 0.5, 100.0, 10.0);
        assert!(h.abs() < 1e-12 && (v - 0.5).abs() < 1e-12);
        let c = Composition {
            horizontal_diameters: 0.0,
            vertical_diameters: 0.5,
            tolerance_diameters: 0.25,
        };
        assert!(composition_error(c, h, v) < 1e-12);
        let (h, _) = offsets(0.5, 0.0, 0.5, 359.75, 0.0);
        assert!((h - 1.5).abs() < 1e-9, "über Nord");
    }
}
