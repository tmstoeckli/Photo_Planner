//! Sichtbarkeitsfenster eines Himmelsobjekts in einer Nacht (AST-006, UC-03, ADR-0021).
//!
//! Für einen festen Katalogort (Deep-Sky-Objekt, Stern) in 5-Minuten-Schritten:
//! * Objektbahn (Azimut, beobachtete Höhe) über den ganzen Zeitraum,
//! * astronomische Nacht (Sonne < −18°), Objekt über der Mindesthöhe bei Nacht, dasselbe ohne störenden Mond
//!   (Mond unter dem Horizont oder ≤ 10 % beleuchtet – gleiche Regel wie bei der Himmelsqualität),
//! * Kulmination (höchster Stand im Zeitraum) und bester Zeitpunkt in der Nacht,
//! * Mondabstand zum gewählten Zeitpunkt und kleinster Mondabstand im Fenster.

use crate::quality::{runs, separation_deg, Interval, MOON_DOWN_DEG, MOON_HARMLESS_FRACTION, NIGHT_SUN_DEG, STEP_S};
use pp_astro::stars::{CatalogStar, StarFrame};
use pp_astro::{moon_illumination, track, Body, EarthOrientation, Ephemeris};
use pp_core::atmosphere::RefractionModel;
use pp_core::coords::GeodeticPosition;
use pp_core::time::UtcInstant;
use pp_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

/// Vorgabe der Mindesthöhe für Deep-Sky-Aufnahmen [°] (Entscheid Auftraggeber 2026-12-17).
pub const DEFAULT_OBJECT_MIN_ELEVATION_DEG: f64 = 30.0;

/// Punkt der Objektbahn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectTrackPoint {
    /// Zeitpunkt.
    pub utc: UtcInstant,
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Beobachtete Höhe (gewähltes Refraktionsmodell) [°].
    pub elevation_deg: f64,
    /// Astronomische Nacht.
    pub dark: bool,
    /// Mond stört (über dem Horizont und mehr als 10 % beleuchtet).
    pub moon_disturbs: bool,
}

/// Zeitpunkt mit Richtung.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectPeak {
    /// Zeitpunkt.
    pub utc: UtcInstant,
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Beobachtete Höhe [°].
    pub elevation_deg: f64,
}

/// Sichtbarkeitsfenster einer Nacht.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectWindow {
    /// Beginn des Zeitraums.
    pub from: UtcInstant,
    /// Ende des Zeitraums.
    pub to: UtcInstant,
    /// Schrittweite [s].
    pub step_s: f64,
    /// Mindesthöhe [°].
    pub min_elevation_deg: f64,
    /// Astronomische Nacht.
    pub dark: Vec<Interval>,
    /// Nacht und Objekt über der Mindesthöhe.
    pub visible: Vec<Interval>,
    /// Wie `visible`, zusätzlich ohne störenden Mond.
    pub visible_moonless: Vec<Interval>,
    /// Höchster Stand im ganzen Zeitraum (Kulmination, auf 5 min).
    pub culmination: ObjectPeak,
    /// Höchster Stand während der astronomischen Nacht.
    pub best_in_night: Option<ObjectPeak>,
    /// Zeitpunkt der Einzelwerte.
    pub utc: UtcInstant,
    /// Azimut zum Zeitpunkt [°].
    pub azimuth_deg: f64,
    /// Beobachtete Höhe zum Zeitpunkt [°].
    pub elevation_deg: f64,
    /// Mondabstand zum Zeitpunkt [°].
    pub moon_separation_deg: f64,
    /// Beleuchteter Anteil des Mondes zum Zeitpunkt.
    pub moon_illuminated_fraction: f64,
    /// Kleinster Mondabstand, solange das Objekt bei Nacht über der Mindesthöhe steht und der Mond über dem
    /// Horizont ist [°].
    pub min_moon_separation_in_window_deg: Option<f64>,
    /// Zirkumpolar: im ganzen Zeitraum über der Mindesthöhe.
    pub always_above: bool,
    /// Im ganzen Zeitraum unter der Mindesthöhe.
    pub never_above: bool,
    /// Objektbahn (5-Minuten-Schritte).
    pub track: Vec<ObjectTrackPoint>,
    /// Hinweise.
    pub notes: Vec<String>,
}

/// Eingaben.
pub struct ObjectWindowInput<'a> {
    /// Beobachter.
    pub observer: &'a GeodeticPosition,
    /// Katalogort des Objekts.
    pub object: CatalogStar,
    /// Zeitpunkt der Einzelwerte.
    pub instant: UtcInstant,
    /// Beginn des Zeitraums (z. B. 12 Uhr lokal).
    pub window_from: UtcInstant,
    /// Ende (höchstens 48 h nach dem Beginn).
    pub window_to: UtcInstant,
    /// Refraktionsmodell.
    pub refraction: RefractionModel,
    /// Mindesthöhe [°].
    pub min_elevation_deg: f64,
}

/// Bestimmt Objektbahn und Sichtbarkeitsfenster.
pub fn object_window(ephemeris: &impl Ephemeris, input: &ObjectWindowInput) -> CoreResult<ObjectWindow> {
    let span = input.window_to.unix_seconds() - input.window_from.unix_seconds();
    if !(span > STEP_S && span <= 48.0 * 3600.0) {
        return Err(CoreError::ValueOutOfRange {
            field: "window",
            reason: "Zeitraum muss länger als 5 min und höchstens 48 h sein",
        });
    }
    if !input.min_elevation_deg.is_finite() || !(-5.0..=85.0).contains(&input.min_elevation_deg) {
        return Err(CoreError::ValueOutOfRange {
            field: "minElevationDeg",
            reason: "zulässig: −5° bis 85°",
        });
    }
    let atm = input.refraction.atmosphere();
    // (Azimut, Höhe ohne Refraktion, beobachtete Höhe)
    let at = |t: UtcInstant| -> CoreResult<(f64, f64, f64)> {
        let (frame, _) = StarFrame::topocentric(ephemeris, input.observer, t, EarthOrientation::default())?;
        let (az, el) = frame.horizontal(&input.object);
        Ok((az.degrees(), el.degrees(), atm.apparent_elevation_deg(el.degrees())))
    };

    // Zeitpunkt
    let t0 = input.instant;
    let t1 = UtcInstant::from_unix_seconds(t0.unix_seconds() + 60.0)?;
    let moon_now = track(ephemeris, Body::Moon, input.observer, t0, t1, 60.0)?[0].clone();
    let illum_now = moon_illumination(ephemeris, input.observer, t0)?;
    let (az0, el0_airless, el0) = at(t0)?;

    // Zeitraum
    let suns = track(
        ephemeris,
        Body::Sun,
        input.observer,
        input.window_from,
        input.window_to,
        STEP_S,
    )?;
    let moons = track(
        ephemeris,
        Body::Moon,
        input.observer,
        input.window_from,
        input.window_to,
        STEP_S,
    )?;
    let times: Vec<UtcInstant> = suns.iter().map(|p| p.utc).collect();
    let (mut dark, mut vis, mut vis_moonless) = (Vec::new(), Vec::new(), Vec::new());
    let mut points = Vec::with_capacity(times.len());
    let mut culmination: Option<ObjectPeak> = None;
    let mut best: Option<ObjectPeak> = None;
    let mut min_sep: Option<f64> = None;
    for (i, t) in times.iter().enumerate() {
        let (az, el_airless, el) = at(*t)?;
        let is_dark = suns[i].elevation_airless_deg < NIGHT_SUN_DEG;
        let moon_up = moons[i].elevation_airless_deg >= MOON_DOWN_DEG;
        let moon_disturbs =
            moon_up && moon_illumination(ephemeris, input.observer, *t)?.illuminated_fraction > MOON_HARMLESS_FRACTION;
        let up = is_dark && el >= input.min_elevation_deg;
        dark.push(is_dark);
        vis.push(up);
        vis_moonless.push(up && !moon_disturbs);
        let peak = ObjectPeak {
            utc: *t,
            azimuth_deg: az,
            elevation_deg: el,
        };
        if culmination.as_ref().is_none_or(|p| el > p.elevation_deg) {
            culmination = Some(peak.clone());
        }
        if is_dark && best.as_ref().is_none_or(|p| el > p.elevation_deg) {
            best = Some(peak);
        }
        if up && moon_up {
            let s = separation_deg(moons[i].azimuth_deg, moons[i].elevation_airless_deg, az, el_airless);
            min_sep = Some(min_sep.map_or(s, |m: f64| m.min(s)));
        }
        points.push(ObjectTrackPoint {
            utc: *t,
            azimuth_deg: az,
            elevation_deg: el,
            dark: is_dark,
            moon_disturbs,
        });
    }
    let culmination = culmination.ok_or(CoreError::ValueOutOfRange {
        field: "window",
        reason: "Zeitraum ohne Schritte",
    })?;
    let always_above = points.iter().all(|p| p.elevation_deg >= input.min_elevation_deg);
    let never_above = points.iter().all(|p| p.elevation_deg < input.min_elevation_deg);
    let mut notes = Vec::new();
    if !dark.iter().any(|d| *d) {
        notes.push("In diesem Zeitraum wird es nicht astronomisch dunkel (Sonne bleibt über −18°).".into());
    }
    if never_above {
        notes.push(format!(
            "Das Objekt erreicht in diesem Zeitraum die Mindesthöhe von {:.0}° nicht (höchstens {:.1}°).",
            input.min_elevation_deg, culmination.elevation_deg
        ));
    }
    Ok(ObjectWindow {
        from: input.window_from,
        to: input.window_to,
        step_s: STEP_S,
        min_elevation_deg: input.min_elevation_deg,
        dark: runs(&times, &dark),
        visible: runs(&times, &vis),
        visible_moonless: runs(&times, &vis_moonless),
        culmination,
        best_in_night: best,
        utc: t0,
        azimuth_deg: az0,
        elevation_deg: el0,
        moon_separation_deg: separation_deg(moon_now.azimuth_deg, moon_now.elevation_airless_deg, az0, el0_airless),
        moon_illuminated_fraction: illum_now.illuminated_fraction,
        min_moon_separation_in_window_deg: min_sep,
        always_above,
        never_above,
        track: points,
        notes,
    })
}
