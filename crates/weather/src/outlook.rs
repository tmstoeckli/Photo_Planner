//! Astrowetter und fotografische Chancen (MET-002, MET-003, P4 Etappe 7, ADR-0035).
//!
//! Alles hier ist **regelbasiert und offengelegt**: Die Schwellen stehen als Konstanten in diesem Modul und in der ADR.
//! Es sind keine statistischen Wahrscheinlichkeiten; ausgewiesen werden Stufen («gering», «mittel», «hoch») als
//! *Chance* mit Begründung aus den Wetterwerten der Modelle. Die Übereinstimmung der Modelle gibt die Zuverlässigkeit an.
//!
//! * **Astrowetter** (`astro_hour`): Wolken, Bodenwind, Höhenwind, Transparenz- und Luftunruhe-Hinweis getrennt, je Stunde.
//!   **Seeing wird nie geschätzt**: Es gibt keine Datenquelle dafür, die Oberfläche zeigt «keine Angabe». Der Höhenwind
//!   (250 hPa, Jetstream) ist ein Hinweis auf Luftunruhe, kein Seeing-Wert.
//! * **Chancen** (`chances`): Nebelmeer, Alpenglühen, Wolkenlücken, Gegenlicht, dramatische Wolken.
//!
//! Der Kern kennt weder Uhr noch Himmel: Sonne und Mond kommen als Zahlen herein.

use crate::fog::{fog_top, FogStatus};
use crate::{Forecast, ModelSeries, MODELS};
use serde::Serialize;

/// Wolken [%] unter dem eine Fläche als «frei» gilt.
pub const CLEAR_BELOW: f64 = 10.0;
/// Niederschlag [mm/h], ab dem eine Chance «gering» ist.
pub const WET_PRECIPITATION: f64 = 0.2;
/// Sonnenhöhe [°] des Alpenglühens (Mittelpunkt, ohne Refraktion): von … bis ….
pub const ALPENGLOW_SUN: (f64, f64) = (-6.0, 3.0);
/// Sonnenhöhe [°] der Gegenlicht-Chance.
pub const BACKLIGHT_SUN: (f64, f64) = (-1.0, 25.0);
/// Grösster Winkel [°] zwischen Sonne und Blickrichtung für Gegenlicht.
pub const BACKLIGHT_MAX_ANGLE: f64 = 60.0;
/// Ab so viel Höhe [m] über der Nebelobergrenze steht man sicher darüber.
pub const FOG_MARGIN_M: f64 = 50.0;
/// Sonne [°] höchstens, damit die Stunde als «dunkel» gilt (astronomische Nacht).
pub const DARK_SUN: f64 = -18.0;
/// Sonne [°] höchstens für die Nachtstunden der Tabelle (nautische Dämmerung und dunkler).
pub const NIGHT_SUN: f64 = -12.0;
/// Höhenwind 250 hPa [km/h]: bis hier «ruhig», darüber bis [`JET_ROUGH_KMH`] «mässig», darüber «unruhig» (Faustregel).
pub const JET_CALM_KMH: f64 = 90.0;
/// Siehe [`JET_CALM_KMH`].
pub const JET_ROUGH_KMH: f64 = 150.0;
/// Bodenwind [km/h]: bis hier «ruhig», darüber bis [`WIND_STRONG_KMH`] «mässig», darüber «stark».
pub const WIND_CALM_KMH: f64 = 15.0;
/// Siehe [`WIND_CALM_KMH`].
pub const WIND_STRONG_KMH: f64 = 30.0;

/// Stufe einer Chance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Level {
    /// Gering.
    Low = 1,
    /// Mittel.
    Medium = 2,
    /// Hoch.
    High = 3,
}

impl Level {
    fn from_score(v: f64) -> Level {
        // Halbe Werte runden zur tieferen Stufe (vorsichtig).
        if v > 2.5 {
            Level::High
        } else if v > 1.5 {
            Level::Medium
        } else {
            Level::Low
        }
    }
}

/// Übereinstimmung der Modelle bei einer Chance oder einem Hinweis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Reliability {
    /// Alle Modelle innerhalb einer Stufe.
    Agree,
    /// Modelle weichen um zwei Stufen ab.
    Differ,
    /// Nur ein Modell hat Werte.
    Single,
    /// Kein Modell hat Werte.
    None,
}

fn reliability(levels: &[Option<u8>]) -> Reliability {
    let v: Vec<u8> = levels.iter().flatten().copied().collect();
    match v.len() {
        0 => Reliability::None,
        1 => Reliability::Single,
        _ => {
            let (lo, hi) = (
                v.iter().min().copied().unwrap_or(0),
                v.iter().max().copied().unwrap_or(0),
            );
            if hi - lo >= 2 {
                Reliability::Differ
            } else {
                Reliability::Agree
            }
        }
    }
}

fn aggregate(levels: &[Option<Level>]) -> Option<Level> {
    let v: Vec<f64> = levels.iter().flatten().map(|l| f64::from(*l as u8)).collect();
    if v.is_empty() {
        None
    } else {
        Some(Level::from_score(v.iter().sum::<f64>() / v.len() as f64))
    }
}

/// Art der fotografischen Chance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ChanceKind {
    /// Nebelmeer: Standort über der Nebel- oder Hochnebeldecke.
    FogSea,
    /// Alpenglühen: farbiges Licht an Wolken und Bergen bei tiefer Sonne.
    Alpenglow,
    /// Wolkenlücken: Licht durch Lücken in einer Wolkendecke.
    CloudBreaks,
    /// Gegenlicht: tiefe Sonne in Blickrichtung ohne Wolken davor.
    Backlight,
    /// Dramatische Wolken: gegliederter Himmel mit mittleren und hohen Wolken.
    DramaticClouds,
}

impl ChanceKind {
    /// Anzeigename.
    pub fn label(self) -> &'static str {
        match self {
            ChanceKind::FogSea => "Nebelmeer",
            ChanceKind::Alpenglow => "Alpenglühen",
            ChanceKind::CloudBreaks => "Wolkenlücken",
            ChanceKind::Backlight => "Gegenlicht",
            ChanceKind::DramaticClouds => "Dramatische Wolken",
        }
    }
}

/// Eingaben aus Astronomie und Standort.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChanceInput {
    /// Sonnenhöhe [°] (Mittelpunkt, ohne Refraktion).
    pub sun_elevation_deg: f64,
    /// Sonnenazimut [°] (von Nord über Ost).
    pub sun_azimuth_deg: f64,
    /// Höhe des Standorts über Meer [m] (Gelände und Kamerahöhe), wenn bekannt.
    pub observer_height_m: Option<f64>,
    /// Blickrichtung [°], wenn bekannt (für Gegenlicht).
    pub view_azimuth_deg: Option<f64>,
}

/// Bewertung durch ein Modell.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelChance {
    /// Modell.
    pub model_id: &'static str,
    /// Anzeigename.
    pub label: &'static str,
    /// Stufe; `None` = keine Angabe (Modell liefert nicht, was die Regel braucht).
    pub level: Option<Level>,
    /// Begründung mit den Werten.
    pub reason: String,
}

/// Eine Chance über alle Modelle.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chance {
    /// Art.
    pub kind: ChanceKind,
    /// Anzeigename.
    pub label: &'static str,
    /// Gesamtstufe (gerundeter Mittelwert der Modellstufen); `None` = keine Angabe.
    pub level: Option<Level>,
    /// Übereinstimmung der Modelle.
    pub reliability: Reliability,
    /// Bewertung je Modell mit Begründung.
    pub models: Vec<ModelChance>,
    /// Eine Zeile: was gilt und warum.
    pub summary: String,
}

/// Wolken und Niederschlag eines Modells zur Stunde.
#[derive(Debug, Clone, Copy)]
struct Sky {
    low: f64,
    mid: f64,
    high: f64,
    total: f64,
    precipitation: f64,
}

fn sky(f: &Forecast, m: &ModelSeries, t: f64) -> Option<Sky> {
    let v = |n: &str| f.value(m, n, t);
    Some(Sky {
        total: v("cloud_cover")?,
        low: v("cloud_cover_low")?,
        mid: v("cloud_cover_mid")?,
        high: v("cloud_cover_high")?,
        precipitation: v("precipitation").unwrap_or(0.0),
    })
}

fn sky_text(s: &Sky) -> String {
    format!(
        "Wolken gesamt {:.0} %, tief {:.0} %, mittel {:.0} %, hoch {:.0} %, Niederschlag {:.1} mm/h",
        s.total, s.low, s.mid, s.high, s.precipitation
    )
}

fn angle_diff(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(360.0);
    if d > 180.0 {
        360.0 - d
    } else {
        d
    }
}

fn lower(l: Level) -> Level {
    match l {
        Level::High => Level::Medium,
        _ => Level::Low,
    }
}

fn fog_sea(f: &Forecast, m: &ModelSeries, t: f64, input: &ChanceInput) -> (Option<Level>, String) {
    let est = fog_top(f, m, t);
    match est.status {
        FogStatus::NoData => return (None, est.note),
        FogStatus::NoFog => return (Some(Level::Low), format!("{} Ohne Nebel kein Nebelmeer.", est.note)),
        FogStatus::Fog => {}
    }
    let Some(h) = input.observer_height_m else {
        return (None, format!("{} Höhe des Standorts unbekannt.", est.note));
    };
    let lower_m = est.lower_m.unwrap_or(f.elevation_m);
    let (mut level, mut why) = match est.upper_m {
        Some(u) if h >= u + FOG_MARGIN_M => (
            Level::High,
            format!("Standort ({h:.0} m) liegt über der Nebelobergrenze (höchstens {u:.0} m, Schätzung)."),
        ),
        Some(u) if h > lower_m => (
            Level::Medium,
            format!("Standort ({h:.0} m) liegt in der Unsicherheit der Obergrenze ({lower_m:.0}–{u:.0} m)."),
        ),
        None if h > lower_m => (
            Level::Medium,
            format!("Obergrenze nach oben offen (mindestens {lower_m:.0} m); Standort ({h:.0} m) darüber ungewiss."),
        ),
        _ => (
            Level::Low,
            format!("Standort ({h:.0} m) liegt im Nebel (Obergrenze mindestens {lower_m:.0} m)."),
        ),
    };
    if let Some(s) = sky(f, m, t) {
        if s.mid > 80.0 && s.high > 80.0 && level != Level::Low {
            level = lower(level);
            why.push_str(&format!(
                " Darüber geschlossene mittlere und hohe Wolken (mittel {:.0} %, hoch {:.0} %): Stufe gesenkt.",
                s.mid, s.high
            ));
        }
    }
    (Some(level), why)
}

fn alpenglow(s: &Sky, input: &ChanceInput) -> (Level, String) {
    let e = input.sun_elevation_deg;
    if !(ALPENGLOW_SUN.0..=ALPENGLOW_SUN.1).contains(&e) {
        return (
            Level::Low,
            format!(
                "Sonne nicht am Horizont (Höhe {e:.1}°, Alpenglühen bei {:.0}° bis {:.0}°).",
                ALPENGLOW_SUN.0, ALPENGLOW_SUN.1
            ),
        );
    }
    let hm = s.mid.max(s.high);
    let (level, why) = if s.precipitation > WET_PRECIPITATION {
        (Level::Low, "Niederschlag".to_owned())
    } else if s.low > 60.0 {
        (Level::Low, "Horizont verhangen (tiefe Wolken über 60 %)".to_owned())
    } else if (30.0..=80.0).contains(&hm) && s.low <= 30.0 {
        (
            Level::High,
            "mittlere/hohe Wolken fangen das Licht, Horizont frei".to_owned(),
        )
    } else if hm < CLEAR_BELOW && s.low <= 30.0 {
        (Level::Medium, "klarer Himmel: Alpenglühen ohne Wolkenfarben".to_owned())
    } else if (CLEAR_BELOW..=90.0).contains(&hm) && s.low <= 60.0 {
        (
            Level::Medium,
            "Wolken vorhanden, aber dünn, dicht oder der Horizont teilweise verhangen".to_owned(),
        )
    } else {
        (Level::Low, "Himmel geschlossen oder Horizont verhangen".to_owned())
    };
    (level, format!("{why}; {}.", sky_text(s)))
}

fn cloud_breaks(s: &Sky) -> (Level, String) {
    let (level, why) = if s.precipitation > WET_PRECIPITATION {
        (Level::Low, "Niederschlag")
    } else if (50.0..=80.0).contains(&s.total) {
        (Level::High, "aufgelockerte Bewölkung")
    } else if (35.0..50.0).contains(&s.total) || (s.total > 80.0 && s.total <= 92.0) {
        (Level::Medium, "Lücken möglich")
    } else if s.total < 35.0 {
        (Level::Low, "meist klar, kaum Wolken, die Lücken lassen")
    } else {
        (Level::Low, "geschlossene Decke")
    };
    (level, format!("{why}; {}.", sky_text(s)))
}

fn backlight(s: &Sky, input: &ChanceInput) -> (Level, String) {
    let e = input.sun_elevation_deg;
    if !(BACKLIGHT_SUN.0..=BACKLIGHT_SUN.1).contains(&e) {
        return (
            Level::Low,
            format!("Sonne nicht tief genug oder unter dem Horizont (Höhe {e:.1}°)."),
        );
    }
    let mut note = String::new();
    if let Some(v) = input.view_azimuth_deg {
        let d = angle_diff(input.sun_azimuth_deg, v);
        if d > BACKLIGHT_MAX_ANGLE {
            return (
                Level::Low,
                format!("Sonne {d:.0}° neben der Blickrichtung (Gegenlicht bis {BACKLIGHT_MAX_ANGLE:.0}°)."),
            );
        }
        note = format!("Sonne {d:.0}° neben der Blickrichtung; ");
    } else {
        note.push_str("Blickrichtung nicht bekannt (nur Wolken bewertet); ");
    }
    let (level, why) = if s.precipitation > WET_PRECIPITATION {
        (Level::Low, "Niederschlag")
    } else if s.total <= 30.0 {
        (Level::High, "Sonne weitgehend frei")
    } else if s.total <= 60.0 {
        (Level::Medium, "Sonne teilweise von Wolken verdeckt")
    } else {
        (Level::Low, "Sonne meist verdeckt")
    };
    (level, format!("{note}{why}; {}.", sky_text(s)))
}

fn dramatic(s: &Sky) -> (Level, String) {
    let hm = s.mid.max(s.high);
    let (level, why) = if s.precipitation > 0.5 {
        (Level::Low, "Niederschlag")
    } else if (40.0..=85.0).contains(&s.total) && hm >= 40.0 && s.low <= 50.0 {
        (Level::High, "gegliederter Himmel mit mittleren/hohen Wolken")
    } else if (25.0..=95.0).contains(&s.total) && hm >= 20.0 {
        (Level::Medium, "Wolken vorhanden, Gliederung nur teilweise")
    } else {
        (Level::Low, "klar oder geschlossen und flach")
    };
    (level, format!("{why}; {}.", sky_text(s)))
}

/// Die fünf Chancen zur Stunde von `t`.
pub fn chances(f: &Forecast, t: f64, input: &ChanceInput) -> Vec<Chance> {
    let kinds = [
        ChanceKind::FogSea,
        ChanceKind::Alpenglow,
        ChanceKind::CloudBreaks,
        ChanceKind::Backlight,
        ChanceKind::DramaticClouds,
    ];
    kinds
        .iter()
        .map(|kind| {
            let models: Vec<ModelChance> = f
                .models
                .iter()
                .map(|m| {
                    let info = &MODELS[m.model];
                    let (level, reason) = if *kind == ChanceKind::FogSea {
                        fog_sea(f, m, t, input)
                    } else {
                        match sky(f, m, t) {
                            None => (None, format!("{}: ausserhalb des Prognosehorizonts.", info.label)),
                            Some(s) => {
                                let (l, r) = match kind {
                                    ChanceKind::Alpenglow => alpenglow(&s, input),
                                    ChanceKind::CloudBreaks => cloud_breaks(&s),
                                    ChanceKind::Backlight => backlight(&s, input),
                                    _ => dramatic(&s),
                                };
                                (Some(l), r)
                            }
                        }
                    };
                    ModelChance {
                        model_id: info.id,
                        label: info.label,
                        level,
                        reason,
                    }
                })
                .collect();
            let levels: Vec<Option<Level>> = models.iter().map(|m| m.level).collect();
            let level = aggregate(&levels);
            let rel = reliability(&levels.iter().map(|l| l.map(|x| x as u8)).collect::<Vec<_>>());
            let n = levels.iter().flatten().count();
            let summary = match (level, rel) {
                (None, _) => "keine Angabe (kein Modell liefert die nötigen Werte)".to_owned(),
                (Some(_), Reliability::Single) => "nur ein Modell: keine Aussage über die Sicherheit".to_owned(),
                (Some(_), Reliability::Differ) => format!("Modelle uneinig ({n} Modelle): grosse Unsicherheit"),
                (Some(_), _) => format!("Modelle einig ({n} Modelle)"),
            };
            Chance {
                kind: *kind,
                label: kind.label(),
                level,
                reliability: rel,
                models,
                summary,
            }
        })
        .collect()
}

/// Hinweis (Indikator) mit drei Stufen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Rating {
    /// Ungünstig.
    Poor = 1,
    /// Mässig.
    Moderate = 2,
    /// Günstig.
    Good = 3,
}

fn rating_of(values: &[Option<Rating>]) -> Option<Rating> {
    let v: Vec<f64> = values.iter().flatten().map(|r| f64::from(*r as u8)).collect();
    if v.is_empty() {
        return None;
    }
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    Some(if mean > 2.5 {
        Rating::Good
    } else if mean > 1.5 {
        Rating::Moderate
    } else {
        Rating::Poor
    })
}

/// Transparenz-Hinweis eines Modells: hohe Wolken (Cirrus) und Feuchte in 700 hPa (wenn das Modell sie liefert).
fn transparency(f: &Forecast, m: &ModelSeries, t: f64) -> Option<Rating> {
    let high = f.value(m, "cloud_cover_high", t)?;
    let rh700 = f.value(m, "relative_humidity_700hPa", t);
    let humid = rh700.unwrap_or(0.0);
    Some(if high <= 10.0 && humid <= 50.0 {
        Rating::Good
    } else if high <= 40.0 && humid <= 75.0 {
        Rating::Moderate
    } else {
        Rating::Poor
    })
}

/// Bereich eines Werts über die Modelle.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Range {
    /// Wert je Modell (Reihenfolge wie [`Forecast::models`]).
    pub values: Vec<Option<f64>>,
    /// Kleinster Wert.
    pub min: Option<f64>,
    /// Grösster Wert.
    pub max: Option<f64>,
}

fn range(f: &Forecast, api: &str, t: f64) -> Range {
    let values: Vec<Option<f64>> = f.models.iter().map(|m| f.value(m, api, t)).collect();
    let present: Vec<f64> = values.iter().flatten().copied().collect();
    let min = present.iter().copied().reduce(f64::min);
    let max = present.iter().copied().reduce(f64::max);
    Range { values, min, max }
}

/// Eine Nachtstunde des Astrowetters.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AstroHour {
    /// Beginn der Stunde (UNIX-Sekunden, UTC).
    pub t: f64,
    /// Sonnenhöhe [°].
    pub sun_elevation_deg: f64,
    /// Sonne unter −18° (astronomische Nacht).
    pub dark: bool,
    /// Mondhöhe [°].
    pub moon_elevation_deg: f64,
    /// Beleuchteter Anteil des Mondes (0…1).
    pub moon_illumination: f64,
    /// Bewölkung gesamt [%].
    pub cloud: Range,
    /// Wind am Boden [km/h].
    pub wind: Range,
    /// Höhenwind 250 hPa [km/h] (nur ECMWF und GFS).
    pub jet_wind: Range,
    /// Transparenz-Hinweis je Modell (Reihenfolge wie die Modelle).
    pub transparency_models: Vec<Option<Rating>>,
    /// Transparenz-Hinweis (Mittel der Modelle); kein Messwert.
    pub transparency: Option<Rating>,
    /// Wind am Boden: Eignung für Stativ und Langzeitbelichtung (nach dem grössten Modellwert).
    pub wind_rating: Option<Rating>,
    /// Höhenwind: Hinweis auf Luftunruhe (nach dem grössten Modellwert); **kein Seeing**.
    pub air_unrest_hint: Option<Rating>,
    /// Übereinstimmung der Modelle bei der Bewölkung.
    pub cloud_reliability: Reliability,
    /// Seeing: immer `None` («keine Angabe»), weil es keine Datenquelle dafür gibt.
    pub seeing: Option<f64>,
}

/// Astrowetter zur Stunde von `t`.
pub fn astro_hour(
    f: &Forecast,
    t: f64,
    sun_elevation_deg: f64,
    moon_elevation_deg: f64,
    moon_illumination: f64,
) -> AstroHour {
    let cloud = range(f, "cloud_cover", t);
    let wind = range(f, "wind_speed_10m", t);
    let jet = range(f, "wind_speed_250hPa", t);
    let tr: Vec<Option<Rating>> = f.models.iter().map(|m| transparency(f, m, t)).collect();
    let cloud_levels: Vec<Option<u8>> = cloud
        .values
        .iter()
        .map(|v| {
            v.map(|c| {
                if c <= 20.0 {
                    3
                } else if c <= 60.0 {
                    2
                } else {
                    1
                }
            })
        })
        .collect();
    let wind_rating = wind.max.map(|w| {
        if w <= WIND_CALM_KMH {
            Rating::Good
        } else if w <= WIND_STRONG_KMH {
            Rating::Moderate
        } else {
            Rating::Poor
        }
    });
    let air = jet.max.map(|w| {
        if w <= JET_CALM_KMH {
            Rating::Good
        } else if w <= JET_ROUGH_KMH {
            Rating::Moderate
        } else {
            Rating::Poor
        }
    });
    AstroHour {
        t,
        sun_elevation_deg,
        dark: sun_elevation_deg <= DARK_SUN,
        moon_elevation_deg,
        moon_illumination,
        transparency: rating_of(&tr),
        transparency_models: tr,
        wind_rating,
        air_unrest_hint: air,
        cloud_reliability: reliability(&cloud_levels),
        cloud,
        wind,
        jet_wind: jet,
        seeing: None,
    }
}

/// Beste Stunde der Nacht: geringste mittlere Bewölkung der Modelle unter den dunklen Stunden mit Werten
/// (bei Gleichstand die frühere). `None`, wenn keine dunkle Stunde Werte hat.
pub fn best_hour(hours: &[AstroHour]) -> Option<usize> {
    let mean = |h: &AstroHour| {
        let v: Vec<f64> = h.cloud.values.iter().flatten().copied().collect();
        (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
    };
    hours
        .iter()
        .enumerate()
        .filter(|(_, h)| h.dark)
        .filter_map(|(i, h)| mean(h).map(|m| (i, m)))
        .fold(None, |best: Option<(usize, f64)>, (i, m)| match best {
            Some((_, bm)) if bm <= m => best,
            _ => Some((i, m)),
        })
        .map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// Prognose mit einer Stunde und einem Modell (Index in `MODELS`).
    fn one(model: usize, vals: &[(&str, f64)]) -> Forecast {
        let mut series = BTreeMap::new();
        for (k, v) in vals {
            series.insert((*k).to_owned(), vec![Some(*v)]);
        }
        series.entry("temperature_2m".into()).or_insert_with(|| vec![Some(0.0)]);
        Forecast {
            latitude_deg: 46.95,
            longitude_deg: 7.45,
            elevation_m: 511.0,
            times: vec![0.0],
            models: vec![ModelSeries {
                model,
                series,
                run_init: None,
                resolution_s: None,
                update_interval_s: None,
                horizon_end: Some(0.0),
            }],
        }
    }

    fn sky_vals(low: f64, mid: f64, high: f64, total: f64) -> Vec<(&'static str, f64)> {
        vec![
            ("cloud_cover_low", low),
            ("cloud_cover_mid", mid),
            ("cloud_cover_high", high),
            ("cloud_cover", total),
            ("precipitation", 0.0),
        ]
    }

    fn input(sun_el: f64) -> ChanceInput {
        ChanceInput {
            sun_elevation_deg: sun_el,
            sun_azimuth_deg: 240.0,
            observer_height_m: Some(1200.0),
            view_azimuth_deg: Some(250.0),
        }
    }

    fn get(c: &[Chance], k: ChanceKind) -> &Chance {
        c.iter().find(|x| x.kind == k).expect("Chance")
    }

    #[test]
    fn alpenglow_needs_the_sun_at_the_horizon_and_clouds_that_catch_light() {
        let f = one(2, &sky_vals(5.0, 40.0, 60.0, 70.0));
        assert_eq!(
            get(&chances(&f, 0.0, &input(-1.0)), ChanceKind::Alpenglow).level,
            Some(Level::High)
        );
        // Mittag: kein Alpenglühen, mit Begründung.
        let noon = chances(&f, 0.0, &input(40.0));
        let c = get(&noon, ChanceKind::Alpenglow);
        assert_eq!(c.level, Some(Level::Low));
        assert!(c.models[0].reason.contains("Sonne nicht am Horizont"));
        // Horizont verhangen
        let f = one(2, &sky_vals(80.0, 40.0, 60.0, 90.0));
        assert_eq!(
            get(&chances(&f, 0.0, &input(-1.0)), ChanceKind::Alpenglow).level,
            Some(Level::Low)
        );
        // klarer Himmel: mittel
        let f = one(2, &sky_vals(0.0, 0.0, 2.0, 2.0));
        assert_eq!(
            get(&chances(&f, 0.0, &input(0.0)), ChanceKind::Alpenglow).level,
            Some(Level::Medium)
        );
    }

    #[test]
    fn cloud_breaks_need_a_broken_deck() {
        let lv = |total: f64| {
            get(
                &chances(&one(2, &sky_vals(20.0, 30.0, 30.0, total)), 0.0, &input(0.0)),
                ChanceKind::CloudBreaks,
            )
            .level
        };
        assert_eq!(lv(10.0), Some(Level::Low));
        assert_eq!(lv(40.0), Some(Level::Medium));
        assert_eq!(lv(65.0), Some(Level::High));
        assert_eq!(lv(88.0), Some(Level::Medium));
        assert_eq!(lv(100.0), Some(Level::Low));
    }

    #[test]
    fn backlight_checks_the_view_direction_and_the_sun_height() {
        let f = one(2, &sky_vals(0.0, 5.0, 5.0, 10.0));
        let mut i = input(5.0);
        assert_eq!(
            get(&chances(&f, 0.0, &i), ChanceKind::Backlight).level,
            Some(Level::High)
        );
        i.view_azimuth_deg = Some(60.0); // 180° daneben
        let c = chances(&f, 0.0, &i);
        assert_eq!(get(&c, ChanceKind::Backlight).level, Some(Level::Low));
        assert!(get(&c, ChanceKind::Backlight).models[0]
            .reason
            .contains("neben der Blickrichtung"));
        i.view_azimuth_deg = None; // ohne Blickrichtung: nur Wolken, mit Hinweis
        let c = chances(&f, 0.0, &i);
        assert_eq!(get(&c, ChanceKind::Backlight).level, Some(Level::High));
        assert!(get(&c, ChanceKind::Backlight).models[0]
            .reason
            .contains("Blickrichtung nicht bekannt"));
        assert_eq!(
            get(&chances(&f, 0.0, &input(60.0)), ChanceKind::Backlight).level,
            Some(Level::Low)
        );
    }

    #[test]
    fn dramatic_clouds_want_structure_not_a_flat_deck() {
        let lv = |l: f64, m: f64, h: f64, t: f64| {
            get(
                &chances(&one(2, &sky_vals(l, m, h, t)), 0.0, &input(0.0)),
                ChanceKind::DramaticClouds,
            )
            .level
        };
        assert_eq!(lv(10.0, 50.0, 60.0, 70.0), Some(Level::High));
        assert_eq!(lv(10.0, 20.0, 10.0, 30.0), Some(Level::Medium));
        assert_eq!(lv(0.0, 0.0, 0.0, 0.0), Some(Level::Low));
        assert_eq!(lv(100.0, 0.0, 0.0, 100.0), Some(Level::Low));
    }

    #[test]
    fn fog_sea_compares_the_standing_height_with_the_estimated_top() {
        let mut v = sky_vals(100.0, 10.0, 10.0, 100.0);
        v.extend([
            ("temperature_2m", 0.5),
            ("relative_humidity_2m", 98.0),
            ("geopotential_height_925hPa", 760.0),
            ("temperature_925hPa", 3.0),
            ("relative_humidity_925hPa", 96.0),
            ("geopotential_height_850hPa", 1480.0),
            ("temperature_850hPa", 6.0),
            ("relative_humidity_850hPa", 40.0),
        ]);
        let f = one(2, &v);
        let at = |h: f64| {
            let mut i = input(0.0);
            i.observer_height_m = Some(h);
            get(&chances(&f, 0.0, &i), ChanceKind::FogSea).level
        };
        assert_eq!(at(1600.0), Some(Level::High)); // über der Spanne 760–1480
        assert_eq!(at(1000.0), Some(Level::Medium)); // in der Spanne
        assert_eq!(at(600.0), Some(Level::Low)); // im Nebel
                                                 // ICON liefert keine Druckflächen: keine Angabe, nicht geschätzt
        let icon = one(0, &v);
        let c = chances(&icon, 0.0, &input(0.0));
        assert_eq!(get(&c, ChanceKind::FogSea).level, None);
        assert_eq!(get(&c, ChanceKind::FogSea).reliability, Reliability::None);
    }

    #[test]
    fn models_are_combined_with_their_agreement() {
        // Zwei Modelle: ECMWF und GFS widersprechen sich bei Wolkenlücken.
        let mut f = one(2, &sky_vals(20.0, 30.0, 30.0, 65.0));
        let g = one(3, &sky_vals(0.0, 0.0, 0.0, 5.0));
        f.models.push(g.models[0].clone());
        let c = chances(&f, 0.0, &input(0.0));
        let b = get(&c, ChanceKind::CloudBreaks);
        assert_eq!(
            b.models.iter().map(|m| m.level).collect::<Vec<_>>(),
            vec![Some(Level::High), Some(Level::Low)]
        );
        assert_eq!(b.reliability, Reliability::Differ);
        assert_eq!(b.level, Some(Level::Medium)); // Mittel aus hoch (3) und gering (1) = 2,0
    }

    #[test]
    fn seeing_is_never_estimated() {
        let f = one(2, &sky_vals(0.0, 0.0, 0.0, 0.0));
        let h = astro_hour(&f, 0.0, -30.0, -20.0, 0.1);
        assert_eq!(h.seeing, None);
        assert!(h.dark);
        assert_eq!(h.cloud.min, Some(0.0));
        assert_eq!(h.air_unrest_hint, None); // ohne Höhenwind keine Angabe
    }

    #[test]
    fn indicators_follow_the_documented_thresholds() {
        let mut v = sky_vals(0.0, 0.0, 5.0, 5.0);
        v.extend([
            ("wind_speed_10m", 10.0),
            ("wind_speed_250hPa", 80.0),
            ("relative_humidity_700hPa", 40.0),
        ]);
        let f = one(2, &v);
        let h = astro_hour(&f, 0.0, -30.0, -20.0, 0.1);
        assert_eq!(h.transparency, Some(Rating::Good));
        assert_eq!(h.wind_rating, Some(Rating::Good));
        assert_eq!(h.air_unrest_hint, Some(Rating::Good));
        let mut v = sky_vals(0.0, 0.0, 30.0, 30.0);
        v.extend([
            ("wind_speed_10m", 25.0),
            ("wind_speed_250hPa", 160.0),
            ("relative_humidity_700hPa", 60.0),
        ]);
        let f = one(2, &v);
        let h = astro_hour(&f, 0.0, -13.0, -20.0, 0.1);
        assert_eq!(
            (h.transparency, h.wind_rating, h.air_unrest_hint),
            (Some(Rating::Moderate), Some(Rating::Moderate), Some(Rating::Poor))
        );
        assert!(!h.dark, "bei -13° noch keine astronomische Nacht");
    }

    #[test]
    fn the_best_hour_is_the_clearest_dark_hour() {
        let f = one(2, &sky_vals(0.0, 0.0, 0.0, 30.0));
        let mut a = astro_hour(&f, 0.0, -30.0, 0.0, 0.0);
        let mut b = a.clone();
        let mut c = a.clone();
        a.cloud.values = vec![Some(60.0)];
        b.cloud.values = vec![Some(10.0)];
        c.cloud.values = vec![Some(0.0)];
        c.dark = false; // am hellsten, aber nicht dunkel
        assert_eq!(best_hour(&[a.clone(), b, c]), Some(1));
        let mut none = a;
        none.dark = false;
        assert_eq!(best_hour(&[none]), None);
    }
}
