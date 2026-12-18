//! Astrowetter und Chancen eines Tages (MET-002, MET-003, P4 Etappe 7, ADR-0035): verbindet die Regeln aus
//! [`crate::outlook`] mit dem Stand von Sonne und Mond am Standort.
//!
//! Ausgewertet werden (Entscheid des Auftraggebers): **Sonnenaufgang und Sonnenuntergang des Tages** und die
//! **Zeit der App** (Chancen), dazu die **Nachtstunden** vom Sonnenuntergang dieses Tages bis zum Sonnenaufgang des
//! Folgetags mit Sonne unter −12° (Astrowetter). Auf- und Untergang gelten am glatten Horizont (Almanach-Konvention,
//! Oberrand, 34′ Refraktion); Berge am Horizont bleiben unberücksichtigt.

use crate::outlook::{astro_hour, best_hour, chances, AstroHour, Chance, ChanceInput, NIGHT_SUN};
use crate::{Forecast, Regime};
use pp_astro::{
    apparent_topocentric, horizon_crossings, moon_illumination, Body, EarthOrientation, Limb, RefractionMode,
    SofaEphemeris,
};
use pp_core::coords::GeodeticPosition;
use pp_core::time::UtcInstant;
use pp_core::CoreResult;
use serde::Serialize;

/// Auswertung der Chancen zu einem Zeitpunkt.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EventChances {
    /// `SUNRISE`, `SUNSET` oder `APP_TIME`.
    pub event: &'static str,
    /// Anzeigename.
    pub label: &'static str,
    /// Zeitpunkt (UNIX-Sekunden, UTC).
    pub t: f64,
    /// Sonnenhöhe [°] (Mittelpunkt, ohne Refraktion).
    pub sun_elevation_deg: f64,
    /// Sonnenazimut [°].
    pub sun_azimuth_deg: f64,
    /// Einordnung des Zeitpunkts (Horizont).
    pub regime: Regime,
    /// Die fünf Chancen.
    pub chances: Vec<Chance>,
}

/// Astrowetter und Chancen eines Tages.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayOutlook {
    /// Chancen zu Sonnenaufgang, Sonnenuntergang und zur Zeit der App.
    pub events: Vec<EventChances>,
    /// Nachtstunden mit Sonne unter −12°.
    pub night: Vec<AstroHour>,
    /// Index der besten dunklen Stunde in [`DayOutlook::night`].
    pub best_hour: Option<usize>,
    /// Hinweise (z. B. keine Auf-/Untergänge im Zeitraum).
    pub notes: Vec<String>,
}

struct Sun {
    elevation: f64,
    azimuth: f64,
}

fn sun_at(observer: &GeodeticPosition, t: f64) -> CoreResult<Sun> {
    let u = UtcInstant::from_unix_seconds(t)?;
    let p = apparent_topocentric(&SofaEphemeris, Body::Sun, observer, u, EarthOrientation::default())?.value;
    Ok(Sun {
        elevation: p.elevation_airless.degrees(),
        azimuth: p.azimuth.degrees(),
    })
}

/// Rechnet Astrowetter und Chancen. `from`/`to` begrenzen den Tag (lokale Mitternacht bis Mitternacht, UTC);
/// `app_t` ist die Zeit der App, `now` jetzt (beide UNIX-Sekunden, UTC).
#[allow(clippy::too_many_arguments)]
pub fn day_outlook(
    forecast: &Forecast,
    observer: &GeodeticPosition,
    observer_height_m: Option<f64>,
    view_azimuth_deg: Option<f64>,
    from: f64,
    to: f64,
    app_t: f64,
    now: f64,
) -> CoreResult<DayOutlook> {
    let eph = SofaEphemeris;
    let mut notes = Vec::new();
    let mut flat = |_az: f64, _h: f64| Ok(0.0);
    // Ein Tag Vorlauf hinten: Sonnenaufgang des Folgetags für das Ende der Nacht.
    let crossings = horizon_crossings(
        &eph,
        Body::Sun,
        observer,
        UtcInstant::from_unix_seconds(from)?,
        UtcInstant::from_unix_seconds(to + 86_400.0)?,
        Limb::Upper,
        RefractionMode::Almanac,
        600.0,
        &mut flat,
    )?;
    let sunrise = crossings
        .iter()
        .find(|c| c.rising && c.utc.unix_seconds() < to)
        .map(|c| c.utc.unix_seconds());
    let sunset = crossings
        .iter()
        .find(|c| !c.rising && c.utc.unix_seconds() < to)
        .map(|c| c.utc.unix_seconds());
    let next_sunrise = sunset
        .and_then(|s| crossings.iter().find(|c| c.rising && c.utc.unix_seconds() > s))
        .map(|c| c.utc.unix_seconds());

    let mut points: Vec<(&'static str, &'static str, f64)> = Vec::new();
    match sunrise {
        Some(t) => points.push(("SUNRISE", "Sonnenaufgang", t)),
        None => notes.push("Kein Sonnenaufgang an diesem Tag (Polartag oder Polarnacht).".into()),
    }
    match sunset {
        Some(t) => points.push(("SUNSET", "Sonnenuntergang", t)),
        None => notes.push("Kein Sonnenuntergang an diesem Tag (Polartag oder Polarnacht).".into()),
    }
    points.push(("APP_TIME", "Zeit der App", app_t));
    let mut events = Vec::new();
    for (event, label, t) in points {
        let sun = sun_at(observer, t)?;
        let input = ChanceInput {
            sun_elevation_deg: sun.elevation,
            sun_azimuth_deg: sun.azimuth,
            observer_height_m,
            view_azimuth_deg,
        };
        events.push(EventChances {
            event,
            label,
            t,
            sun_elevation_deg: sun.elevation,
            sun_azimuth_deg: sun.azimuth,
            regime: forecast.regime(t, now),
            chances: chances(forecast, t, &input),
        });
    }

    let mut night = Vec::new();
    if let (Some(start), Some(end)) = (sunset, next_sunrise) {
        // Volle Stunden (UTC) von nach dem Sonnenuntergang bis zum Sonnenaufgang.
        let mut t = (start / 3600.0).ceil() * 3600.0;
        while t < end {
            let sun = sun_at(observer, t)?;
            if sun.elevation <= NIGHT_SUN {
                let u = UtcInstant::from_unix_seconds(t)?;
                let moon = apparent_topocentric(&eph, Body::Moon, observer, u, EarthOrientation::default())?.value;
                let ill = moon_illumination(&eph, observer, u)?;
                night.push(astro_hour(
                    forecast,
                    t,
                    sun.elevation,
                    moon.elevation_airless.degrees(),
                    ill.illuminated_fraction,
                ));
            }
            t += 3600.0;
        }
    } else if sunset.is_some() {
        notes.push("Sonnenaufgang des Folgetags nicht gefunden: keine Nachtstunden.".into());
    }
    let best = best_hour(&night);
    Ok(DayOutlook {
        events,
        night,
        best_hour: best,
        notes,
    })
}
