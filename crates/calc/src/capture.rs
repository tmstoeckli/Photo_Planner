//! Panorama, Zeitraffer und Speicherbedarf (CAL-004).
//!
//! * Panorama: Spalten = 1, wenn der Gesamtwinkel ins Einzelbild passt, sonst ⌈(W − w)/(w·(1 − ü))⌉ + 1;
//!   bei 360° ⌈360/(w·(1 − ü))⌉ (Ring ohne Rand). Zeilen gleich mit den vertikalen Winkeln.
//! * Zeitraffer: Bilder = ⌈Videodauer · Bildrate⌉, Aufnahmedauer = (Bilder − 1) · Intervall + Belichtung.
//! * Speicher: Dateigrösse aus dem Kameraprofil, sonst geschätzt (RAW 14 bit unkomprimiert, JPEG 0,4 Byte/Pixel).

use serde::Serialize;

/// Bytes je Pixel für die RAW-Schätzung (14 bit, unkomprimiert; obere Grenze).
pub const RAW_BYTES_PER_PIXEL: f64 = 14.0 / 8.0;
/// Bytes je Pixel für die JPEG-Schätzung (hohe Qualität, typischer Mittelwert).
pub const JPEG_BYTES_PER_PIXEL: f64 = 0.4;

/// Raster einer Achse: (Anzahl, Schrittwinkel [°]).
pub fn grid_axis(total_deg: f64, frame_deg: f64, overlap: f64, ring: bool) -> (u32, f64) {
    let advance = frame_deg * (1.0 - overlap);
    if ring {
        let n = (360.0 / advance - 1e-9).ceil().max(1.0) as u32;
        return (n, 360.0 / n as f64);
    }
    if total_deg <= frame_deg {
        return (1, 0.0);
    }
    let n = ((total_deg - frame_deg) / advance - 1e-9).ceil() as u32 + 1;
    (n, (total_deg - frame_deg) / (n - 1) as f64)
}

/// Panorama-Raster.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Panorama {
    /// Bildwinkel des Einzelbilds [°] (horizontal, vertikal).
    pub frame_deg: (f64, f64),
    /// Spalten.
    pub columns: u32,
    /// Zeilen.
    pub rows: u32,
    /// Aufnahmen (Spalten × Zeilen).
    pub frames: u32,
    /// Aufnahmen inklusive HDR-Reihe.
    pub frames_with_hdr: u32,
    /// Schwenkschritt horizontal und vertikal [°].
    pub step_deg: (f64, f64),
    /// Tatsächliche Überlappung horizontal und vertikal.
    pub actual_overlap: (f64, f64),
    /// Ring über 360°.
    pub full_circle: bool,
    /// Grösse des Ergebnisses [px] (zylindrisch, Bildmitte), falls Pixelabstand bekannt.
    pub result_px: Option<(f64, f64)>,
    /// Hinweise.
    pub notes: Vec<String>,
}

/// Zeitraffer.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Timelapse {
    /// Intervall [s].
    pub interval_s: f64,
    /// Belichtung [s].
    pub exposure_s: f64,
    /// Pause der Kamera [s], falls bekannt.
    pub min_gap_s: Option<f64>,
    /// Bilder.
    pub frames: u32,
    /// Videodauer [s] (Bilder / Bildrate).
    pub clip_s: f64,
    /// Bildrate.
    pub fps: f64,
    /// Aufnahmedauer [s].
    pub shooting_s: f64,
    /// Zeitraffung (Echtzeit / Video).
    pub speedup: f64,
    /// Ende (UTC), wenn eine Startzeit bekannt ist.
    pub end_utc: Option<String>,
    /// Hinweise.
    pub notes: Vec<String>,
}

/// Speicherbedarf einer Serie.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageNeed {
    /// Art der Serie (Anzeige).
    pub label: String,
    /// Aufnahmen.
    pub frames: u32,
    /// Speicher [GB].
    pub gb: f64,
    /// Passt auf die Karte.
    pub fits: bool,
}

/// Speicher.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Storage {
    /// Dateigrösse je Aufnahme [MB] (bei RAW+JPEG die Summe).
    pub file_mb: f64,
    /// Geschätzt statt aus dem Profil.
    pub estimated: bool,
    /// Aufnahmen, die auf die Karte passen.
    pub frames_on_card: u64,
    /// Kartengrösse [GB].
    pub card_gb: f64,
    /// Bedarf je Serie.
    pub needs: Vec<StorageNeed>,
    /// Hinweise.
    pub notes: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid() {
        // 120° mit 40°-Bild und 30 % Überlappung: Vorschub 28°, (120 − 40)/28 = 2,86 → 3 + 1 = 4 Spalten.
        let (n, step) = grid_axis(120.0, 40.0, 0.3, false);
        assert_eq!(n, 4);
        assert!((step - 80.0 / 3.0).abs() < 1e-12);
        // Passt ins Einzelbild.
        assert_eq!(grid_axis(30.0, 40.0, 0.3, false), (1, 0.0));
        // Ring: 360/28 = 12,86 → 13.
        assert_eq!(grid_axis(360.0, 40.0, 0.3, true).0, 13);
        // Genau passend: (100 − 40)/30 = 2 → 3 Spalten, nicht 4.
        assert_eq!(grid_axis(100.0, 40.0, 0.25, false).0, 3);
    }
}
