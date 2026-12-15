//! Dämmerung, goldene/blaue Stunde und frei gewählte Sonnenhöhen (AST-002).
//!
//! Alle Schwellen beziehen sich auf die **Höhe des Sonnenmittelpunkts ohne Refraktion** (geometrisch,
//! «airless»), wie die Dämmerungsdefinitionen des Astronomical Almanac. Einzige Ausnahme ist die Grenze
//! Tag/bürgerliche Dämmerung: Sie liegt bei −50′ (= Auf-/Untergang des Oberrands mit 34′ Refraktion und
//! 16′ Halbmesser, Almanach-Konvention).
//!
//! | Band | Mittelpunktshöhe h |
//! |---|---|
//! | Nacht | h < −18° |
//! | Astronomische Dämmerung | −18° ≤ h < −12° |
//! | Nautische Dämmerung | −12° ≤ h < −6° |
//! | Bürgerliche Dämmerung | −6° ≤ h < −50′ |
//! | Tag | h ≥ −50′ |
//! | Blaue Stunde | −6° ≤ h < −4° |
//! | Goldene Stunde | −4° ≤ h < +6° |
//!
//! Blaue und goldene Stunde sind fotografische Konventionen ohne Norm; die Werte oben sind die hier
//! verwendete, dokumentierte Festlegung (verbreitet in Planungswerkzeugen). Andere Grenzen lassen sich
//! über [`elevation_crossings`] mit frei gewählten Höhen bestimmen.
//!
//! Verfahren: Sonnenbahn wie in [`crate::events`] (10-min-Stützpunkte, kubisch interpoliert), Abtastung
//! in 60-s-Schritten, Bisektion auf < 0,1 s. Bänder, die kürzer als ein Abtastschritt sind (Sonne streift
//! eine Schwelle), können fehlen. Referenz: T-06b (JPL Horizons).

use crate::ephemeris::{Body, Ephemeris};
use crate::events::{at, check_span, observed_limb_elevation_deg, roots, Limb, RefractionMode, SkyPath};
use pp_core::coords::GeodeticPosition;
use pp_core::time::UtcInstant;
use pp_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

/// Mittelpunktshöhe beim Auf-/Untergang nach Almanach-Konvention [°] (−34′ − 16′).
pub const SUNRISE_CENTER_ELEVATION_DEG: f64 = -50.0 / 60.0;
/// Abtastschritt der Schwellensuche [s].
const STEP_S: f64 = 60.0;
/// Höchstzahl frei gewählter Höhen je Abfrage.
pub const MAX_CUSTOM_LEVELS: usize = 16;

/// Helligkeitsband der Sonne.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SunBand {
    /// Nacht (h < −18°).
    Night,
    /// Astronomische Dämmerung (−18° … −12°).
    AstronomicalTwilight,
    /// Nautische Dämmerung (−12° … −6°).
    NauticalTwilight,
    /// Bürgerliche Dämmerung (−6° … −50′).
    CivilTwilight,
    /// Tag (h ≥ −50′).
    Day,
    /// Blaue Stunde (−6° … −4°).
    BlueHour,
    /// Goldene Stunde (−4° … +6°).
    GoldenHour,
}

impl SunBand {
    /// Alle Bänder in Anzeigereihenfolge.
    pub const ALL: [SunBand; 7] = [
        SunBand::Night,
        SunBand::AstronomicalTwilight,
        SunBand::NauticalTwilight,
        SunBand::CivilTwilight,
        SunBand::Day,
        SunBand::BlueHour,
        SunBand::GoldenHour,
    ];

    /// Untere und obere Grenze der Mittelpunktshöhe ohne Refraktion [°] (untere inklusive).
    pub fn limits_deg(self) -> (f64, f64) {
        match self {
            SunBand::Night => (-90.0, -18.0),
            SunBand::AstronomicalTwilight => (-18.0, -12.0),
            SunBand::NauticalTwilight => (-12.0, -6.0),
            SunBand::CivilTwilight => (-6.0, SUNRISE_CENTER_ELEVATION_DEG),
            SunBand::Day => (SUNRISE_CENTER_ELEVATION_DEG, 90.0),
            SunBand::BlueHour => (-6.0, -4.0),
            SunBand::GoldenHour => (-4.0, 6.0),
        }
    }
}

/// Zeitraum, in dem die Sonne in einem Band steht.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BandInterval {
    /// Band.
    pub band: SunBand,
    /// Untere Grenze [°].
    pub lower_deg: f64,
    /// Obere Grenze [°].
    pub upper_deg: f64,
    /// Beginn (UTC); bei `starts_before_window` der Fensteranfang.
    pub start: UtcInstant,
    /// Ende (UTC); bei `ends_after_window` das Fensterende.
    pub end: UtcInstant,
    /// Das Band hat schon vor dem Fenster begonnen.
    pub starts_before_window: bool,
    /// Das Band dauert über das Fenster hinaus.
    pub ends_after_window: bool,
    /// `true`, wenn die Sonne im Band steigt (Morgen), `false` fallend (Abend); bei einem Band, das die
    /// Sonne nicht verlässt (Polartag/-nacht), nach der Steigung in der Mitte.
    pub rising: bool,
}

/// Durchgang des Sonnenmittelpunkts durch eine frei gewählte Höhe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElevationCrossing {
    /// Gewählte Höhe [°].
    pub level_deg: f64,
    /// Zeitpunkt (UTC).
    pub utc: UtcInstant,
    /// `true` = steigend.
    pub rising: bool,
    /// Azimut [°].
    pub azimuth_deg: f64,
}

fn elevation(path: &SkyPath, t: f64, mode: RefractionMode) -> f64 {
    let (_, el, sd) = path.at(t);
    observed_limb_elevation_deg(el, sd, Limb::Center, mode)
}

/// Zeitabschnitte in `[a, b]`, in denen `lower ≤ h < upper`.
fn intervals(path: &SkyPath, a: f64, b: f64, lower: f64, upper: f64) -> CoreResult<Vec<(f64, f64)>> {
    let mut cuts = vec![a, b];
    for level in [lower, upper] {
        if level.abs() < 90.0 {
            let mut f = |t: f64| Ok(elevation(path, t, RefractionMode::None) - level);
            cuts.extend(roots(a, b, STEP_S, &mut f)?.into_iter().map(|(t, _)| t));
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();
    let mut out: Vec<(f64, f64)> = Vec::new();
    for w in cuts.windows(2) {
        let h = elevation(path, 0.5 * (w[0] + w[1]), RefractionMode::None);
        if (lower..upper).contains(&h) {
            match out.last_mut() {
                Some(last) if last.1 == w[0] => last.1 = w[1],
                _ => out.push((w[0], w[1])),
            }
        }
    }
    Ok(out)
}

/// Alle Bänder ([`SunBand::ALL`]) im Zeitfenster, nach Beginn sortiert.
pub fn sun_bands(
    ephemeris: &impl Ephemeris,
    observer: &GeodeticPosition,
    from: UtcInstant,
    to: UtcInstant,
) -> CoreResult<Vec<BandInterval>> {
    let (a, b) = check_span(from, to, STEP_S)?;
    let path = SkyPath::new(ephemeris, Body::Sun, observer, a, b)?;
    let mut out = Vec::new();
    for band in SunBand::ALL {
        let (lower, upper) = band.limits_deg();
        for (s, e) in intervals(&path, a, b, lower, upper)? {
            let mid = 0.5 * (s + e);
            let rising = elevation(&path, (mid + 30.0).min(b), RefractionMode::None)
                > elevation(&path, (mid - 30.0).max(a), RefractionMode::None);
            out.push(BandInterval {
                band,
                lower_deg: lower,
                upper_deg: upper,
                start: at(s)?,
                end: at(e)?,
                starts_before_window: s <= a,
                ends_after_window: e >= b,
                rising,
            });
        }
    }
    out.sort_by_key(|x| x.start);
    Ok(out)
}

/// Durchgänge des Sonnenmittelpunkts durch frei gewählte Höhen `levels_deg` (je −90°…+90°, höchstens
/// [`MAX_CUSTOM_LEVELS`]), nach Zeit sortiert. `mode` legt fest, ob die Höhe geometrisch
/// ([`RefractionMode::None`]) oder beobachtet ([`RefractionMode::Standard`]) gemeint ist.
pub fn elevation_crossings(
    ephemeris: &impl Ephemeris,
    observer: &GeodeticPosition,
    from: UtcInstant,
    to: UtcInstant,
    levels_deg: &[f64],
    mode: RefractionMode,
) -> CoreResult<Vec<ElevationCrossing>> {
    if levels_deg.len() > MAX_CUSTOM_LEVELS {
        return Err(CoreError::ValueOutOfRange {
            field: "sunElevationsDeg",
            reason: "höchstens 16 Sonnenhöhen",
        });
    }
    if levels_deg.iter().any(|l| !(l.is_finite() && l.abs() <= 90.0)) {
        return Err(CoreError::ValueOutOfRange {
            field: "sunElevationsDeg",
            reason: "Sonnenhöhe muss zwischen −90° und +90° liegen",
        });
    }
    let (a, b) = check_span(from, to, STEP_S)?;
    if levels_deg.is_empty() {
        return Ok(Vec::new());
    }
    let path = SkyPath::new(ephemeris, Body::Sun, observer, a, b)?;
    let mut out = Vec::new();
    for &level in levels_deg {
        let mut f = |t: f64| Ok(elevation(&path, t, mode) - level);
        for (t, rising) in roots(a, b, STEP_S, &mut f)? {
            out.push(ElevationCrossing {
                level_deg: level,
                utc: at(t)?,
                rising,
                azimuth_deg: path.at(t).0,
            });
        }
    }
    out.sort_by_key(|x| x.utc);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SofaEphemeris;
    use pp_core::coords::{Height, VerticalReference};

    fn site(lat: f64, lon: f64) -> GeodeticPosition {
        GeodeticPosition::from_degrees(
            lat,
            lon,
            Height::new(50.0, VerticalReference::EllipsoidWgs84).expect("h"),
        )
        .expect("p")
    }

    fn utc(s: &str) -> UtcInstant {
        UtcInstant::parse_iso8601(s).expect("utc")
    }

    #[test]
    fn main_bands_tile_the_window_without_gaps() {
        let bands = sun_bands(
            &SofaEphemeris,
            &site(46.948, 7.4474),
            utc("2027-03-20T00:00:00Z"),
            utc("2027-03-21T00:00:00Z"),
        )
        .expect("bands");
        let main: Vec<_> = bands
            .iter()
            .filter(|b| !matches!(b.band, SunBand::BlueHour | SunBand::GoldenHour))
            .collect();
        assert!(main.first().expect("first").starts_before_window);
        assert!(main.last().expect("last").ends_after_window);
        for w in main.windows(2) {
            assert_eq!(w[0].end, w[1].start, "{:?} → {:?}", w[0].band, w[1].band);
        }
        // Äquinoktium Bern: je zweimal Nacht-Übergänge, eine Tagphase, zwei goldene und blaue Stunden.
        let count = |b: SunBand| bands.iter().filter(|x| x.band == b).count();
        assert_eq!(count(SunBand::Day), 1);
        assert_eq!(count(SunBand::GoldenHour), 2);
        assert_eq!(count(SunBand::BlueHour), 2);
        assert_eq!(count(SunBand::CivilTwilight), 2);
        let golden: Vec<_> = bands.iter().filter(|x| x.band == SunBand::GoldenHour).collect();
        assert!(golden[0].rising && !golden[1].rising);
    }

    #[test]
    fn midnight_sun_is_one_day_band() {
        let bands = sun_bands(
            &SofaEphemeris,
            &site(69.6492, 18.9553),
            utc("2027-06-21T00:00:00Z"),
            utc("2027-06-22T00:00:00Z"),
        )
        .expect("bands");
        let day: Vec<_> = bands.iter().filter(|b| b.band == SunBand::Day).collect();
        assert_eq!(day.len(), 1);
        assert!(day[0].starts_before_window && day[0].ends_after_window);
        assert!(bands
            .iter()
            .all(|b| matches!(b.band, SunBand::Day | SunBand::GoldenHour)));
    }

    #[test]
    fn custom_levels_are_validated() {
        let (f, t) = (utc("2027-03-20T00:00:00Z"), utc("2027-03-21T00:00:00Z"));
        let p = site(46.948, 7.4474);
        assert!(elevation_crossings(&SofaEphemeris, &p, f, t, &[91.0], RefractionMode::None).is_err());
        assert!(elevation_crossings(&SofaEphemeris, &p, f, t, &[f64::NAN], RefractionMode::None).is_err());
        assert!(elevation_crossings(&SofaEphemeris, &p, f, t, &[0.0; 17], RefractionMode::None).is_err());
        assert!(elevation_crossings(&SofaEphemeris, &p, f, t, &[], RefractionMode::None)
            .expect("leer")
            .is_empty());
        let c = elevation_crossings(&SofaEphemeris, &p, f, t, &[20.0, 60.0], RefractionMode::None).expect("c");
        // 20° wird morgens und abends erreicht, 60° nie (Kulmination ≈ 43°).
        assert_eq!(c.len(), 2);
        assert!(c[0].rising && !c[1].rising && c[0].azimuth_deg < 180.0 && c[1].azimuth_deg > 180.0);
    }

    #[test]
    fn observed_level_is_reached_earlier_in_the_morning() {
        let (f, t) = (utc("2027-03-20T00:00:00Z"), utc("2027-03-21T00:00:00Z"));
        let p = site(46.948, 7.4474);
        let geo = elevation_crossings(&SofaEphemeris, &p, f, t, &[2.0], RefractionMode::None).expect("g");
        let obs = elevation_crossings(&SofaEphemeris, &p, f, t, &[2.0], RefractionMode::Standard).expect("o");
        let dt = geo[0].utc.unix_seconds() - obs[0].utc.unix_seconds();
        // Refraktion bei 2° ≈ 0,3° → bei ≈ 0,15°/min Steigung rund 2 min früher.
        assert!((60.0..200.0).contains(&dt), "{dt}");
    }
}
