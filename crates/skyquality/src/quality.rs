//! Himmelsqualität zu einem Zeitpunkt und Fenster der Nacht (AST-008, AST-004).
//!
//! Einzelkriterien, jedes mit eigener Bewertung (gut / mittel / schlecht / unbekannt):
//! * **Dunkelheit:** Sonnenhöhe (Mittelpunkt, ohne Refraktion) – Nacht unter −18°.
//! * **Mond:** unter dem Horizont oder schmale Sichel (≤ 10 % beleuchtet) stört nicht.
//! * **Lichtverschmutzung:** geschätzte Bortle-Klasse aus dem Falchi-Atlas (nur mit Paket).
//! * **Galaktisches Zentrum:** beobachtete Höhe von Sgr A\*.
//!
//! Die Gesamtbewertung ist das schlechteste der Kriterien Dunkelheit, Mond und Lichtverschmutzung (Schätzung).
//! Fenster werden in 5-Minuten-Schritten bestimmt.

use crate::light::LightPollution;
use pp_astro::galactic::{SGR_A_STAR_DEC_DEG, SGR_A_STAR_RA_DEG};
use pp_astro::stars::StarFrame;
use pp_astro::{moon_illumination, track, Body, EarthOrientation, Ephemeris, SunBand};
use pp_core::atmosphere::RefractionModel;
use pp_core::coords::GeodeticPosition;
use pp_core::time::UtcInstant;
use pp_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

/// Schrittweite der Fenster [s].
pub const STEP_S: f64 = 300.0;
/// Sonne unter dieser Höhe: astronomische Nacht [°].
pub const NIGHT_SUN_DEG: f64 = -18.0;
/// Mond gilt bis zu diesem beleuchteten Anteil als nicht störend.
pub const MOON_HARMLESS_FRACTION: f64 = 0.10;
/// Mond mit höchstens diesem Anteil stört nur mässig.
pub const MOON_FAIR_FRACTION: f64 = 0.40;
/// Mond unter dieser Höhe (Mittelpunkt, ohne Refraktion; Oberrand am Horizont) [°].
pub const MOON_DOWN_DEG: f64 = -0.833;
/// Standard: galaktisches Zentrum ab dieser beobachteten Höhe sichtbar [°].
pub const DEFAULT_GC_MIN_ELEVATION_DEG: f64 = 10.0;
/// Galaktisches Zentrum ab dieser Höhe «gut» [°].
pub const GC_GOOD_ELEVATION_DEG: f64 = 20.0;

/// Bewertung eines Kriteriums.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Rating {
    /// Gut.
    Good,
    /// Mittel.
    Fair,
    /// Schlecht.
    Poor,
    /// Nicht bestimmbar (keine Daten).
    Unknown,
}

/// Einzelkriterium.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Criterion {
    /// `DARKNESS`, `MOON`, `LIGHT_POLLUTION` oder `GALACTIC_CENTER`.
    pub id: String,
    /// Bezeichnung.
    pub label: String,
    /// Bewertung.
    pub rating: Rating,
    /// Begründung in Worten (mit Messgrösse).
    pub summary: String,
    /// `true`, wenn der Wert eine Schätzung ist (Modell, Näherung).
    pub estimate: bool,
}

/// Zeitraum.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Interval {
    /// Beginn (erster Schritt, der die Bedingung erfüllt).
    pub start: UtcInstant,
    /// Ende (letzter Schritt, der die Bedingung erfüllt).
    pub end: UtcInstant,
}

/// Höchststand des galaktischen Zentrums in der astronomischen Nacht.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GalacticCenterPeak {
    /// Zeitpunkt.
    pub utc: UtcInstant,
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Beobachtete Höhe [°].
    pub elevation_deg: f64,
}

/// Fenster einer Nacht.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NightWindow {
    /// Beginn des untersuchten Zeitraums.
    pub from: UtcInstant,
    /// Ende des untersuchten Zeitraums.
    pub to: UtcInstant,
    /// Schrittweite [s].
    pub step_s: f64,
    /// Verwendete Mindesthöhe des Zentrums [°].
    pub gc_min_elevation_deg: f64,
    /// Astronomische Nacht (Sonne unter −18°).
    pub dark: Vec<Interval>,
    /// Nacht und galaktisches Zentrum über der Mindesthöhe.
    pub galactic_center: Vec<Interval>,
    /// Wie `galactic_center`, zusätzlich ohne störenden Mond.
    pub galactic_center_moonless: Vec<Interval>,
    /// Höchststand des Zentrums während der astronomischen Nacht.
    pub galactic_center_peak: Option<GalacticCenterPeak>,
}

/// Bericht der Himmelsqualität.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkyQualityReport {
    /// Zeitpunkt der Einzelkriterien.
    pub utc: UtcInstant,
    /// Sonnenhöhe (Mittelpunkt, ohne Refraktion) [°].
    pub sun_elevation_deg: f64,
    /// Sonnenphase (Nacht, astronomische/nautische/bürgerliche Dämmerung, Tag).
    pub sun_band: SunBand,
    /// Mondhöhe (Mittelpunkt, ohne Refraktion) [°].
    pub moon_elevation_deg: f64,
    /// Beleuchteter Anteil des Mondes (0 … 1).
    pub moon_illuminated_fraction: f64,
    /// Winkelabstand Mond – galaktisches Zentrum [°].
    pub moon_galactic_center_separation_deg: f64,
    /// Azimut des galaktischen Zentrums [°].
    pub galactic_center_azimuth_deg: f64,
    /// Beobachtete Höhe des galaktischen Zentrums [°].
    pub galactic_center_elevation_deg: f64,
    /// Lichtverschmutzung (nur mit Atlas-Paket).
    pub light_pollution: Option<LightPollution>,
    /// Einzelkriterien.
    pub criteria: Vec<Criterion>,
    /// Gesamtbewertung (Schätzung): schlechtestes von Dunkelheit, Mond und Lichtverschmutzung.
    pub overall: Rating,
    /// Fenster der Nacht.
    pub night: NightWindow,
    /// Hinweise.
    pub notes: Vec<String>,
}

/// Eingaben.
pub struct QualityInput<'a> {
    /// Beobachter.
    pub observer: &'a GeodeticPosition,
    /// Zeitpunkt der Einzelkriterien.
    pub instant: UtcInstant,
    /// Untersuchter Zeitraum (z. B. Mittag bis Mittag).
    pub window_from: UtcInstant,
    /// Ende des Zeitraums (höchstens 48 h nach dem Beginn).
    pub window_to: UtcInstant,
    /// Lichtverschmutzung am Ort, falls ein Atlas-Paket den Ort abdeckt.
    pub light: Option<LightPollution>,
    /// Refraktionsmodell für die Höhe des Zentrums.
    pub refraction: RefractionModel,
    /// Mindesthöhe des Zentrums [°].
    pub gc_min_elevation_deg: f64,
}

/// Sonnenphase aus der Sonnenhöhe (ohne die überlappenden Bänder blaue/goldene Stunde).
pub fn sun_band(elevation_deg: f64) -> SunBand {
    [
        SunBand::Night,
        SunBand::AstronomicalTwilight,
        SunBand::NauticalTwilight,
        SunBand::CivilTwilight,
    ]
    .into_iter()
    .find(|b| elevation_deg < b.limits_deg().1)
    .unwrap_or(SunBand::Day)
}

/// Bewertung der Dunkelheit.
pub fn rate_darkness(band: SunBand) -> Rating {
    match band {
        SunBand::Night => Rating::Good,
        SunBand::AstronomicalTwilight => Rating::Fair,
        _ => Rating::Poor,
    }
}

/// Bewertung der Mondstörung.
pub fn rate_moon(elevation_deg: f64, fraction: f64) -> Rating {
    if elevation_deg < MOON_DOWN_DEG || fraction <= MOON_HARMLESS_FRACTION {
        Rating::Good
    } else if fraction <= MOON_FAIR_FRACTION {
        Rating::Fair
    } else {
        Rating::Poor
    }
}

/// Bewertung der Lichtverschmutzung aus der Bortle-Schätzung.
pub fn rate_light(bortle: u8) -> Rating {
    match bortle {
        0..=3 => Rating::Good,
        4..=5 => Rating::Fair,
        _ => Rating::Poor,
    }
}

/// Bewertung der Höhe des galaktischen Zentrums.
pub fn rate_galactic_center(elevation_deg: f64, min_deg: f64) -> Rating {
    if elevation_deg >= GC_GOOD_ELEVATION_DEG.max(min_deg) {
        Rating::Good
    } else if elevation_deg >= min_deg {
        Rating::Fair
    } else {
        Rating::Poor
    }
}

fn band_text(b: SunBand) -> &'static str {
    match b {
        SunBand::Night => "astronomische Nacht",
        SunBand::AstronomicalTwilight => "astronomische Dämmerung",
        SunBand::NauticalTwilight => "nautische Dämmerung",
        SunBand::CivilTwilight => "bürgerliche Dämmerung",
        _ => "Tag",
    }
}

/// Winkelabstand zweier Richtungen (Azimut/Höhe) [°].
pub(crate) fn separation_deg(az1: f64, el1: f64, az2: f64, el2: f64) -> f64 {
    let (a1, e1, a2, e2) = (az1.to_radians(), el1.to_radians(), az2.to_radians(), el2.to_radians());
    let c = e1.sin() * e2.sin() + e1.cos() * e2.cos() * (a1 - a2).cos();
    c.clamp(-1.0, 1.0).acos().to_degrees()
}

/// Zusammenhängende Läufe erfüllter Schritte als Zeiträume.
pub(crate) fn runs(times: &[UtcInstant], flags: &[bool]) -> Vec<Interval> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for i in 0..=flags.len() {
        let on = flags.get(i).copied().unwrap_or(false);
        match (on, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                out.push(Interval {
                    start: times[s],
                    end: times[i - 1],
                });
                start = None;
            }
            _ => {}
        }
    }
    out
}

/// Bewertet den Himmel zu `instant` und bestimmt die Fenster im Zeitraum.
pub fn assess(ephemeris: &impl Ephemeris, input: &QualityInput) -> CoreResult<SkyQualityReport> {
    let span = input.window_to.unix_seconds() - input.window_from.unix_seconds();
    if !(span > STEP_S && span <= 48.0 * 3600.0) {
        return Err(CoreError::ValueOutOfRange {
            field: "window",
            reason: "Zeitraum muss länger als 5 min und höchstens 48 h sein",
        });
    }
    if !input.gc_min_elevation_deg.is_finite() || !(-5.0..=60.0).contains(&input.gc_min_elevation_deg) {
        return Err(CoreError::ValueOutOfRange {
            field: "gcMinElevationDeg",
            reason: "zulässig: −5° bis 60°",
        });
    }
    let atm = input.refraction.atmosphere();
    let gc = |t: UtcInstant| -> CoreResult<(f64, f64, f64)> {
        let (frame, _) = StarFrame::topocentric(ephemeris, input.observer, t, EarthOrientation::default())?;
        let (az, el) = frame.horizontal_fixed(SGR_A_STAR_RA_DEG.to_radians(), SGR_A_STAR_DEC_DEG.to_radians());
        Ok((az.degrees(), el.degrees(), atm.apparent_elevation_deg(el.degrees())))
    };

    // Zeitpunkt
    let t0 = input.instant;
    let t1 = UtcInstant::from_unix_seconds(t0.unix_seconds() + 60.0)?;
    let sun = track(ephemeris, Body::Sun, input.observer, t0, t1, 60.0)?[0].clone();
    let moon = track(ephemeris, Body::Moon, input.observer, t0, t1, 60.0)?[0].clone();
    let illum = moon_illumination(ephemeris, input.observer, t0)?;
    let (gc_az, gc_el_airless, gc_el) = gc(t0)?;
    let band = sun_band(sun.elevation_airless_deg);
    let separation = separation_deg(moon.azimuth_deg, moon.elevation_airless_deg, gc_az, gc_el_airless);

    let mut criteria = Vec::new();
    let darkness = rate_darkness(band);
    criteria.push(Criterion {
        id: "DARKNESS".into(),
        label: "Dunkelheit".into(),
        rating: darkness,
        summary: format!("Sonne {:.1}° ({})", sun.elevation_airless_deg, band_text(band)),
        estimate: false,
    });
    let moon_rating = rate_moon(moon.elevation_airless_deg, illum.illuminated_fraction);
    criteria.push(Criterion {
        id: "MOON".into(),
        label: "Mond".into(),
        rating: moon_rating,
        summary: if moon.elevation_airless_deg < MOON_DOWN_DEG {
            format!(
                "unter dem Horizont ({:.1}°), {:.0} % beleuchtet",
                moon.elevation_airless_deg,
                illum.illuminated_fraction * 100.0
            )
        } else {
            format!(
                "{:.1}° hoch, {:.0} % beleuchtet, {:.0}° vom galaktischen Zentrum",
                moon.elevation_airless_deg,
                illum.illuminated_fraction * 100.0,
                separation
            )
        },
        estimate: false,
    });
    let mut notes = Vec::new();
    let light_rating = match &input.light {
        Some(l) => {
            let r = rate_light(l.bortle_estimate);
            criteria.push(Criterion {
                id: "LIGHT_POLLUTION".into(),
                label: "Lichtverschmutzung".into(),
                rating: r,
                summary: format!(
                    "Bortle ≈ {} (Schätzung), {:.2} mag/″² im Zenit, künstlich {:.0} % des natürlichen Himmels",
                    l.bortle_estimate,
                    l.zenith_sqm,
                    l.ratio_to_natural * 100.0
                ),
                estimate: true,
            });
            r
        }
        None => {
            criteria.push(Criterion {
                id: "LIGHT_POLLUTION".into(),
                label: "Lichtverschmutzung".into(),
                rating: Rating::Unknown,
                summary: "nicht verfügbar – kein Falchi-Atlas für diesen Ort importiert".into(),
                estimate: true,
            });
            notes.push(
                "Ohne Lichtverschmutzung bewertet: Die Gesamtbewertung berücksichtigt nur Dunkelheit und Mond.".into(),
            );
            Rating::Unknown
        }
    };
    criteria.push(Criterion {
        id: "GALACTIC_CENTER".into(),
        label: "Galaktisches Zentrum".into(),
        rating: rate_galactic_center(gc_el, input.gc_min_elevation_deg),
        summary: format!("Azimut {gc_az:.1}°, Höhe {gc_el:.1}°"),
        estimate: false,
    });
    let overall = [darkness, moon_rating, light_rating]
        .into_iter()
        .filter(|r| *r != Rating::Unknown)
        .max()
        .unwrap_or(Rating::Unknown);

    // Fenster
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
    let mut dark = Vec::with_capacity(times.len());
    let mut gc_ok = Vec::with_capacity(times.len());
    let mut gc_moonless = Vec::with_capacity(times.len());
    let mut peak: Option<GalacticCenterPeak> = None;
    for (i, t) in times.iter().enumerate() {
        let is_dark = suns[i].elevation_airless_deg < NIGHT_SUN_DEG;
        let (az, _, el) = gc(*t)?;
        let up = is_dark && el >= input.gc_min_elevation_deg;
        let moon_ok = moons[i].elevation_airless_deg < MOON_DOWN_DEG
            || moon_illumination(ephemeris, input.observer, *t)?.illuminated_fraction <= MOON_HARMLESS_FRACTION;
        dark.push(is_dark);
        gc_ok.push(up);
        gc_moonless.push(up && moon_ok);
        if is_dark && peak.as_ref().is_none_or(|p| el > p.elevation_deg) {
            peak = Some(GalacticCenterPeak {
                utc: *t,
                azimuth_deg: az,
                elevation_deg: el,
            });
        }
    }
    let night = NightWindow {
        from: input.window_from,
        to: input.window_to,
        step_s: STEP_S,
        gc_min_elevation_deg: input.gc_min_elevation_deg,
        dark: runs(&times, &dark),
        galactic_center: runs(&times, &gc_ok),
        galactic_center_moonless: runs(&times, &gc_moonless),
        galactic_center_peak: peak,
    };
    if night.dark.is_empty() {
        notes.push("In diesem Zeitraum wird es nicht astronomisch dunkel (Sonne bleibt über −18°).".into());
    }
    Ok(SkyQualityReport {
        utc: t0,
        sun_elevation_deg: sun.elevation_airless_deg,
        sun_band: band,
        moon_elevation_deg: moon.elevation_airless_deg,
        moon_illuminated_fraction: illum.illuminated_fraction,
        moon_galactic_center_separation_deg: separation,
        galactic_center_azimuth_deg: gc_az,
        galactic_center_elevation_deg: gc_el,
        light_pollution: input.light.clone(),
        criteria,
        overall,
        night,
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ratings() {
        assert_eq!(sun_band(-30.0), SunBand::Night);
        assert_eq!(sun_band(-15.0), SunBand::AstronomicalTwilight);
        assert_eq!(sun_band(-8.0), SunBand::NauticalTwilight);
        assert_eq!(sun_band(-3.0), SunBand::CivilTwilight);
        assert_eq!(sun_band(10.0), SunBand::Day);
        assert_eq!(rate_darkness(SunBand::Night), Rating::Good);
        assert_eq!(rate_darkness(SunBand::AstronomicalTwilight), Rating::Fair);
        assert_eq!(rate_darkness(SunBand::CivilTwilight), Rating::Poor);
        assert_eq!(rate_moon(-5.0, 1.0), Rating::Good, "Vollmond unter dem Horizont");
        assert_eq!(rate_moon(30.0, 0.05), Rating::Good);
        assert_eq!(rate_moon(30.0, 0.3), Rating::Fair);
        assert_eq!(rate_moon(30.0, 0.9), Rating::Poor);
        assert_eq!(rate_light(2), Rating::Good);
        assert_eq!(rate_light(5), Rating::Fair);
        assert_eq!(rate_light(7), Rating::Poor);
        assert_eq!(rate_galactic_center(25.0, 10.0), Rating::Good);
        assert_eq!(rate_galactic_center(12.0, 10.0), Rating::Fair);
        assert_eq!(rate_galactic_center(-30.0, 10.0), Rating::Poor);
        assert!(Rating::Good < Rating::Fair && Rating::Fair < Rating::Poor);
    }

    #[test]
    fn separation_and_runs() {
        assert!((separation_deg(0.0, 0.0, 90.0, 0.0) - 90.0).abs() < 1e-9);
        assert!((separation_deg(10.0, 90.0, 200.0, 0.0) - 90.0).abs() < 1e-9);
        let t: Vec<UtcInstant> = (0..6)
            .map(|i| UtcInstant::from_unix_seconds(f64::from(i) * 300.0).expect("t"))
            .collect();
        let r = runs(&t, &[false, true, true, false, true, true]);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].start, t[1]);
        assert_eq!(r[0].end, t[2]);
        assert_eq!(r[1].end, t[5]);
    }
}
