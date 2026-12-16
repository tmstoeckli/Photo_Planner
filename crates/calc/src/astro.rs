//! Astrobelichtung (CAL-003): NPF- und 500er-Regel, Sternspuren, Sequenzen, Startracker, Bildfeldrotation.
//!
//! * NPF vollständig (F. Michaud, Société d'astronomie populaire de Toulouse, 2010):
//!   t = k · (16,856·N + 0,0997·f + 13,713·p) / (f · cos δ), p Pixelabstand [µm], f [mm]
//! * NPF vereinfacht: t = (35·N + 30·p) / f
//! * 500er-Regel: t = 500 / f₃₅, f₃₅ = f · 43,27 mm / Diagonale
//! * Sterndrift: ω = 2π / 86 164,0905 s (siderischer Tag), Winkel auf dem Himmel = ω·t·cos δ
//! * Bildfeldrotation (feste oder azimutal nachgeführte Kamera): ω·cos φ·cos A / cos h

use serde::Serialize;

/// Siderische Drehrate der Erde [rad/s].
pub const SIDEREAL_RATE_RAD_S: f64 = 2.0 * std::f64::consts::PI / 86_164.090_5;

/// Diagonale des Kleinbildformats 36 × 24 mm.
pub const FULL_FRAME_DIAGONAL_MM: f64 = 43.266_615_305_567_87;

/// Grösste Deklination, bis zu der cos δ verwendet wird (nahe am Pol wird die Zeit sonst unendlich).
pub const MAX_ABS_DECLINATION_DEG: f64 = 89.0;

/// Angenommene Pixelzahl [MP], wenn weder Kameraprofil noch Einstellung einen Pixelabstand liefern (ADR-0018).
/// Typischer Wert heutiger Kameras; mehr Pixel ergäben eine kürzere NPF-Zeit.
pub const ASSUMED_MEGAPIXELS: f64 = 24.0;

/// NPF-Regel vollständig [s].
pub fn npf_full_s(aperture_f: f64, focal_mm: f64, pitch_um: f64, declination_deg: f64, k: f64) -> f64 {
    let cos_d = declination_deg.abs().min(MAX_ABS_DECLINATION_DEG).to_radians().cos();
    k * (16.856 * aperture_f + 0.0997 * focal_mm + 13.713 * pitch_um) / (focal_mm * cos_d)
}

/// NPF-Regel vereinfacht [s].
pub fn npf_simple_s(aperture_f: f64, focal_mm: f64, pitch_um: f64) -> f64 {
    (35.0 * aperture_f + 30.0 * pitch_um) / focal_mm
}

/// 500er-Regel [s] für die kleinbildäquivalente Brennweite.
pub fn rule_500_s(focal_eq_mm: f64) -> f64 {
    500.0 / focal_eq_mm
}

/// Länge einer Sternspur im Bild [mm] nach `t` Sekunden bei Deklination δ (Bildmitte, kleine Winkel).
pub fn trail_mm(focal_mm: f64, t: f64, declination_deg: f64) -> f64 {
    focal_mm * SIDEREAL_RATE_RAD_S * t * declination_deg.to_radians().cos()
}

/// Deklination [°] der Blickrichtung aus Breite φ, Azimut A (ab Nord) und Höhe h.
/// sin δ = sin φ · sin h + cos φ · cos h · cos A.
pub fn declination_from_pointing(latitude_deg: f64, azimuth_deg: f64, elevation_deg: f64) -> f64 {
    let (phi, a, h) = (
        latitude_deg.to_radians(),
        azimuth_deg.to_radians(),
        elevation_deg.to_radians(),
    );
    (phi.sin() * h.sin() + phi.cos() * h.cos() * a.cos())
        .clamp(-1.0, 1.0)
        .asin()
        .to_degrees()
}

/// Bildfeldrotation [rad/s] für Breite φ, Azimut A und Höhe h.
pub fn field_rotation_rad_s(latitude_deg: f64, azimuth_deg: f64, elevation_deg: f64) -> f64 {
    SIDEREAL_RATE_RAD_S * latitude_deg.to_radians().cos() * azimuth_deg.to_radians().cos()
        / elevation_deg.to_radians().cos()
}

/// Quelle der Deklination im Ergebnis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DeclinationSource {
    /// Aus der Sucherausrichtung.
    Pointing,
    /// Fest eingegeben.
    Manual,
    /// Annahme 0° (Ausrichtung oder Standort fehlt).
    Assumed,
}

/// Startracker-Rechnung.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackerResult {
    /// Name.
    pub label: String,
    /// Längste Zeit, bis der periodische Fehler die NPF-Toleranz erreicht [s]; `None` = unbekannt.
    pub max_s: Option<f64>,
    /// Drift durch den periodischen Fehler [″/s] (höchste Steigung π·PE/P).
    pub drift_arcsec_s: Option<f64>,
}

/// Bildfeldrotation.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldRotation {
    /// Rate [°/min].
    pub deg_per_min: f64,
    /// Drehung während einer Aufnahme [°].
    pub per_exposure_deg: f64,
    /// Verschiebung in der Bildecke während einer Aufnahme [px], falls Pixelabstand bekannt.
    pub corner_px: Option<f64>,
    /// Drehung über die ganze Sequenz [°].
    pub sequence_deg: f64,
}

/// Sequenz.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sequence {
    /// Aufnahmen.
    pub frames: u32,
    /// Belichtung je Aufnahme [s].
    pub exposure_s: f64,
    /// Gesamtdauer n·t + (n − 1)·Pause [s].
    pub total_s: f64,
    /// Summe der Belichtungszeit [s].
    pub integration_s: f64,
    /// Drehwinkel des Himmels um den Pol über die Sequenz [°].
    pub rotation_deg: f64,
    /// Länge der Sternspur auf dem Himmel bei δ [°] (Bogen).
    pub trail_arc_deg: f64,
    /// Ende (UTC), wenn eine Startzeit bekannt ist.
    pub end_utc: Option<String>,
}

/// Ergebnis Astro.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Astro {
    /// Deklination [°].
    pub declination_deg: f64,
    /// Herkunft der Deklination.
    pub declination_source: DeclinationSource,
    /// Pixelabstand [µm], falls bekannt.
    pub pixel_pitch_um: Option<f64>,
    /// NPF vollständig [s] (Vorgabe); `None` ohne Pixelabstand.
    pub npf_s: Option<f64>,
    /// NPF vereinfacht [s].
    pub npf_simple_s: Option<f64>,
    /// 500er-Regel [s] (zum Vergleich).
    pub rule_500_s: f64,
    /// Toleranzfaktor k.
    pub tolerance: f64,
    /// Spur bei der eingestellten Zeit (mit Filtern) [px], falls Pixelabstand bekannt.
    pub trail_px_at_shutter: Option<f64>,
    /// Eingestellte Zeit [s].
    pub shutter_s: f64,
    /// Eingestellte Zeit länger als NPF.
    pub exceeds_npf: Option<bool>,
    /// Startracker im Rig.
    pub tracker: Option<TrackerResult>,
    /// Bildfeldrotation (braucht Standort und Ausrichtung).
    pub field_rotation: Option<FieldRotation>,
    /// Sequenz.
    pub sequence: Sequence,
    /// Hinweise.
    pub notes: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn npf_reference_values() {
        // Unabhängig nachgerechnet (Python): α7R V, p = 35,7/9504 mm = 3,756313 µm, 20 mm f/2,8, δ = 0.
        let p = 35.7 / 9504.0 * 1000.0;
        let t = npf_full_s(2.8, 20.0, p, 0.0, 1.0);
        assert!((t - 5.035_056).abs() < 1e-5, "{t}");
        // δ = 60°: doppelte Zeit.
        assert!((npf_full_s(2.8, 20.0, p, 60.0, 1.0) - 2.0 * t).abs() < 1e-9);
        assert!((npf_simple_s(2.8, 20.0, p) - 10.534_470).abs() < 1e-5);
        assert!((rule_500_s(20.0) - 25.0).abs() < 1e-12);
    }

    #[test]
    fn pointing_geometry() {
        // Blick zum Himmelspol: Azimut 0, Höhe = Breite → δ = 90°, Rotation = ω.
        // asin nahe 1 ist schlecht konditioniert (Fehler ≈ √ε): Toleranz 1e-5°.
        assert!((declination_from_pointing(46.5, 0.0, 46.5) - 90.0).abs() < 1e-5);
        let r = field_rotation_rad_s(46.5, 0.0, 46.5);
        assert!((r - SIDEREAL_RATE_RAD_S).abs() < 1e-15);
        // Süden, Höhe 90 − φ: Himmelsäquator.
        assert!(declination_from_pointing(46.5, 180.0, 43.5).abs() < 1e-9);
    }
}
