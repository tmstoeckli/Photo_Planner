//! Belichtung, ND-Filter, Bulb und HDR-Reihen (CAL-002).
//!
//! * Lichtwert EV₁₀₀ = log₂(N²/t) − log₂(ISO/100)
//! * Filter: t' = t · 2^Stufen (Stufen mehrerer Filter addieren sich)
//! * Gleichwertig: t' = t · (N'/N)² · (ISO/ISO')
//! * HDR: tₖ = t · 2^(k·Δ), k = −(n−1)/2 … (n−1)/2

use serde::Serialize;

/// Kürzeste Zeit, wenn das Kameraprofil keine angibt [s].
pub const DEFAULT_SHUTTER_MIN_S: f64 = 1.0 / 8000.0;
/// Längste Zeit ohne Bulb, wenn das Kameraprofil keine angibt [s].
pub const DEFAULT_SHUTTER_MAX_S: f64 = 30.0;

/// Belichtungszeiten in Drittelstufen, wie Kameras sie anbieten (Anzeige, Wert [s]).
pub const STANDARD_SHUTTER: &[(&str, f64)] = &[
    ("1/8000", 1.0 / 8000.0),
    ("1/6400", 1.0 / 6400.0),
    ("1/5000", 1.0 / 5000.0),
    ("1/4000", 1.0 / 4000.0),
    ("1/3200", 1.0 / 3200.0),
    ("1/2500", 1.0 / 2500.0),
    ("1/2000", 1.0 / 2000.0),
    ("1/1600", 1.0 / 1600.0),
    ("1/1250", 1.0 / 1250.0),
    ("1/1000", 1.0 / 1000.0),
    ("1/800", 1.0 / 800.0),
    ("1/640", 1.0 / 640.0),
    ("1/500", 1.0 / 500.0),
    ("1/400", 1.0 / 400.0),
    ("1/320", 1.0 / 320.0),
    ("1/250", 1.0 / 250.0),
    ("1/200", 1.0 / 200.0),
    ("1/160", 1.0 / 160.0),
    ("1/125", 1.0 / 125.0),
    ("1/100", 1.0 / 100.0),
    ("1/80", 1.0 / 80.0),
    ("1/60", 1.0 / 60.0),
    ("1/50", 1.0 / 50.0),
    ("1/40", 1.0 / 40.0),
    ("1/30", 1.0 / 30.0),
    ("1/25", 1.0 / 25.0),
    ("1/20", 1.0 / 20.0),
    ("1/15", 1.0 / 15.0),
    ("1/13", 1.0 / 13.0),
    ("1/10", 1.0 / 10.0),
    ("1/8", 1.0 / 8.0),
    ("1/6", 1.0 / 6.0),
    ("1/5", 1.0 / 5.0),
    ("1/4", 1.0 / 4.0),
    ("1/3", 1.0 / 3.0),
    ("0,4", 0.4),
    ("0,5", 0.5),
    ("0,6", 0.6),
    ("0,8", 0.8),
    ("1", 1.0),
    ("1,3", 1.3),
    ("1,6", 1.6),
    ("2", 2.0),
    ("2,5", 2.5),
    ("3,2", 3.2),
    ("4", 4.0),
    ("5", 5.0),
    ("6", 6.0),
    ("8", 8.0),
    ("10", 10.0),
    ("13", 13.0),
    ("15", 15.0),
    ("20", 20.0),
    ("25", 25.0),
    ("30", 30.0),
];

/// Lichtwert bei ISO 100.
pub fn ev100(aperture_f: f64, shutter_s: f64, iso: f64) -> f64 {
    (aperture_f * aperture_f / shutter_s).log2() - (iso / 100.0).log2()
}

/// Belichtungszeit mit Filtern [s].
pub fn with_filter_stops(shutter_s: f64, stops: f64) -> f64 {
    shutter_s * 2f64.powf(stops)
}

/// Gleichwertige Belichtungszeit bei anderer Blende und ISO.
pub fn equivalent_shutter(shutter_s: f64, f_from: f64, iso_from: f64, f_to: f64, iso_to: f64) -> f64 {
    shutter_s * (f_to / f_from).powi(2) * (iso_from / iso_to)
}

/// Nächste Kamerazeit in Drittelstufen (Anzeige); `None` ausserhalb 1/8000 … 30 s (± ⅓ Stufe).
pub fn nearest_standard(shutter_s: f64) -> Option<&'static str> {
    let (label, v) = STANDARD_SHUTTER
        .iter()
        .min_by(|a, b| {
            let da = (a.1 / shutter_s).log2().abs();
            let db = (b.1 / shutter_s).log2().abs();
            da.total_cmp(&db)
        })
        .copied()?;
    ((v / shutter_s).log2().abs() <= 0.17).then_some(label)
}

/// Eine Aufnahme mit Zeit und Einordnung.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShutterValue {
    /// Zeit [s].
    pub seconds: f64,
    /// Nächste Kamerazeit in Drittelstufen, falls im Bereich.
    pub standard: Option<&'static str>,
    /// Länger als die längste Zeit der Kamera: Bulb nötig.
    pub bulb: bool,
    /// Kürzer als die kürzeste Zeit der Kamera: nicht möglich.
    pub too_short: bool,
}

impl ShutterValue {
    /// Einordnung einer Zeit für eine Kamera mit dem Zeitbereich `min` … `max` [s].
    pub fn new(seconds: f64, min: f64, max: f64) -> Self {
        ShutterValue {
            seconds,
            standard: if seconds <= max * 1.0001 {
                nearest_standard(seconds)
            } else {
                None
            },
            bulb: seconds > max * 1.0001,
            too_short: seconds < min * 0.9999,
        }
    }
}

/// Ein Filter in der Rechnung.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterUse {
    /// Name.
    pub label: String,
    /// Stufen.
    pub stops: f64,
    /// Geht in die Belichtungszeit ein (nicht bei Grauverlauf).
    pub counted: bool,
}

/// Gleichwertige Belichtung.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Equivalent {
    /// ISO.
    pub iso: f64,
    /// Blende.
    pub aperture_f: f64,
    /// Zeit (mit Filtern).
    pub shutter: ShutterValue,
}

/// HDR-Reihe.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HdrSeries {
    /// Abstand [EV].
    pub step_ev: f64,
    /// Zeiten von dunkel nach hell.
    pub frames: Vec<ShutterValue>,
    /// Abgedeckter Dynamikumfang [EV] (Kamera + Reihe), falls der Kamerawert bekannt ist.
    pub covered_dynamic_range_ev: Option<f64>,
    /// Empfohlene Anzahl Aufnahmen für den Dynamikumfang der Szene.
    pub recommended_frames: Option<u32>,
}

/// Ergebnis Belichtung.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Exposure {
    /// Lichtwert EV₁₀₀ der Grundbelichtung (ohne Filter).
    pub ev100: f64,
    /// Grundbelichtung (ohne Filter).
    pub base: ShutterValue,
    /// Filter im Rig und Zusatzstufen.
    pub filters: Vec<FilterUse>,
    /// Summe der wirksamen Stufen.
    pub filter_stops: f64,
    /// Lichtfaktor 2^Stufen.
    pub filter_factor: f64,
    /// Zeit mit Filtern.
    pub shutter: ShutterValue,
    /// Gleichwertige Belichtung, falls ISO oder Blende geändert.
    pub equivalent: Option<Equivalent>,
    /// HDR-Reihe.
    pub hdr: HdrSeries,
    /// Zeitbereich der Kamera [s] und ob er aus dem Profil stammt.
    pub shutter_range_s: (f64, f64),
    /// Zeitbereich aus dem Kameraprofil (sonst Annahme 1/8000 … 30 s).
    pub shutter_range_from_profile: bool,
    /// Hinweise.
    pub notes: Vec<String>,
}

/// Empfohlene HDR-Anzahl: so viele Aufnahmen, dass Kamera + (n − 1)·Δ die Szene abdeckt.
pub fn recommended_hdr_frames(scene_ev: f64, camera_ev: f64, step_ev: f64) -> u32 {
    if scene_ev <= camera_ev {
        1
    } else {
        ((scene_ev - camera_ev) / step_ev - 1e-9).ceil() as u32 + 1
    }
}

/// HDR-Zeiten um `center_s`.
pub fn hdr_times(center_s: f64, frames: u32, step_ev: f64) -> Vec<f64> {
    let half = (frames as f64 - 1.0) / 2.0;
    (0..frames)
        .map(|k| center_s * 2f64.powf((k as f64 - half) * step_ev))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nd10_acceptance() {
        // Abnahme CAL-002: 1/125 s mit ND 10 Stops = 8,192 s.
        let t = with_filter_stops(1.0 / 125.0, 10.0);
        assert!((t - 8.192).abs() < 1e-12);
        assert_eq!(nearest_standard(t), Some("8"));
        let v = ShutterValue::new(t, DEFAULT_SHUTTER_MIN_S, DEFAULT_SHUTTER_MAX_S);
        assert!(!v.bulb);
        // ND 10 + ND 6 = 16 Stufen: 524,288 s → Bulb.
        let v = ShutterValue::new(
            with_filter_stops(1.0 / 125.0, 16.0),
            DEFAULT_SHUTTER_MIN_S,
            DEFAULT_SHUTTER_MAX_S,
        );
        assert!(v.bulb && v.standard.is_none());
        assert!((v.seconds - 524.288).abs() < 1e-9);
    }

    #[test]
    fn ev_and_equivalent() {
        // f/16, 1/125 s, ISO 100: EV = log2(256·125) ≈ 14,966 (Sunny-16).
        assert!((ev100(16.0, 1.0 / 125.0, 100.0) - (32000f64).log2()).abs() < 1e-12);
        // 2 Blenden offener und ISO verdoppelt: Zeit ÷ 8.
        let t = equivalent_shutter(1.0, 8.0, 100.0, 4.0, 200.0);
        assert!((t - 0.125).abs() < 1e-12);
    }

    #[test]
    fn hdr() {
        let t = hdr_times(1.0 / 60.0, 3, 2.0);
        assert!((t[0] - 1.0 / 240.0).abs() < 1e-12 && (t[2] - 1.0 / 15.0).abs() < 1e-12);
        assert_eq!(recommended_hdr_frames(18.0, 12.0, 2.0), 4);
        assert_eq!(recommended_hdr_frames(10.0, 12.0, 2.0), 1);
    }
}
