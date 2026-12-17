//! Lichtverschmutzung (AST-008): Raster der künstlichen Zenit-Leuchtdichte aus dem Falchi-Atlas
//! (Falchi et al. 2016, GFZ, CC BY-NC 4.0) und die Umrechnung in Himmelshelligkeit und Bortle-Klasse.
//!
//! Paketformat `lightpollution.bin` (Little Endian):
//! Kennung `PPLPA001`, Zeilen u32, Spalten u32, Süd f64, West f64, Schritt Breite f64, Schritt Länge f64 [°]
//! (Zellmitten), dann Zeilen × Spalten Werte f32 in mcd/m², zeilenweise von Süd nach Nord; NaN = keine Daten.

use pp_core::{CoreError, CoreResult};
use pp_geo::GridWindow;
use serde::{Deserialize, Serialize};

/// Kennung des Paketformats.
pub const MAGIC: &[u8; 8] = b"PPLPA001";
/// Dateiname im Paket.
pub const PACKAGE_FILE: &str = "lightpollution.bin";
const HEADER_BYTES: usize = 8 + 4 + 4 + 4 * 8;
/// Natürliche Zenit-Leuchtdichte [mcd/m²], wie im Atlas angenommen (22,0 mag/″²).
pub const NATURAL_MCD_M2: f64 = 0.171_168;
/// Höchstens so viele Zellen je Paket (≈ 10° × 10° bei 30″).
pub const MAX_CELLS: usize = 1_500_000;

fn bad(reason: impl Into<String>) -> CoreError {
    CoreError::InvalidContract {
        contract: "lightpollution.bin",
        reason: reason.into(),
    }
}

/// Regionales Raster der künstlichen Zenit-Leuchtdichte.
#[derive(Debug, Clone, PartialEq)]
pub struct LightGrid {
    /// Breite der südlichsten Zellmitte [°].
    pub south_deg: f64,
    /// Länge der westlichsten Zellmitte [°].
    pub west_deg: f64,
    /// Zellgrösse Breite [°].
    pub step_lat_deg: f64,
    /// Zellgrösse Länge [°].
    pub step_lon_deg: f64,
    /// Zeilen.
    pub rows: usize,
    /// Spalten.
    pub cols: usize,
    /// Werte [mcd/m²], Süd → Nord; NaN = keine Daten.
    pub values: Vec<f32>,
}

impl LightGrid {
    /// Aus einem GeoTIFF-Ausschnitt; leere oder zu grosse Ausschnitte und Ausschnitte ohne Daten werden abgewiesen.
    pub fn from_window(w: GridWindow) -> CoreResult<LightGrid> {
        if w.rows == 0 || w.cols == 0 || w.values.len() != w.rows * w.cols {
            return Err(bad("leerer Ausschnitt"));
        }
        if w.rows * w.cols > MAX_CELLS {
            return Err(bad(format!(
                "Ausschnitt zu gross ({} Zellen, höchstens {MAX_CELLS}); kleineres Gebiet wählen",
                w.rows * w.cols
            )));
        }
        if !w.values.iter().any(|v| v.is_finite()) {
            return Err(bad("Ausschnitt enthält keine Daten (ausserhalb der Atlas-Abdeckung?)"));
        }
        if w.values.iter().any(|v| v.is_finite() && *v < 0.0) {
            return Err(bad("negative Leuchtdichten – ist das der Falchi-Atlas (mcd/m²)?"));
        }
        Ok(LightGrid {
            south_deg: w.south_deg,
            west_deg: w.west_deg,
            step_lat_deg: w.step_lat_deg,
            step_lon_deg: w.step_lon_deg,
            rows: w.rows,
            cols: w.cols,
            values: w.values,
        })
    }

    /// Nördlichste Zellmitte [°].
    pub fn north_deg(&self) -> f64 {
        self.south_deg + (self.rows as f64 - 1.0) * self.step_lat_deg
    }

    /// Östlichste Zellmitte [°].
    pub fn east_deg(&self) -> f64 {
        self.west_deg + (self.cols as f64 - 1.0) * self.step_lon_deg
    }

    /// Wert der Zelle, in der der Ort liegt (Atlaszellen sind Flächenmittel; keine Interpolation).
    /// `None` ausserhalb des Rasters oder ohne Daten.
    pub fn sample(&self, lat: f64, lon: f64) -> Option<f64> {
        let fy = ((lat - self.south_deg) / self.step_lat_deg).round();
        let fx = ((lon - self.west_deg) / self.step_lon_deg).round();
        if !(fy >= 0.0 && fx >= 0.0 && fy < self.rows as f64 && fx < self.cols as f64) {
            return None;
        }
        let v = self.values[fy as usize * self.cols + fx as usize];
        v.is_finite().then_some(f64::from(v))
    }

    /// Kodiert das Paket.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER_BYTES + self.values.len() * 4);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&(self.rows as u32).to_le_bytes());
        out.extend_from_slice(&(self.cols as u32).to_le_bytes());
        for v in [self.south_deg, self.west_deg, self.step_lat_deg, self.step_lon_deg] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for v in &self.values {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out
    }

    /// Liest und prüft ein Paket.
    pub fn from_bytes(bytes: &[u8]) -> CoreResult<LightGrid> {
        if bytes.len() < HEADER_BYTES || &bytes[..8] != MAGIC {
            return Err(bad("keine Lichtverschmutzungs-Datei (Kennung fehlt)"));
        }
        let u32_at = |o: usize| u32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]) as usize;
        let f64_at = |o: usize| {
            let mut b = [0_u8; 8];
            b.copy_from_slice(&bytes[o..o + 8]);
            f64::from_le_bytes(b)
        };
        let (rows, cols) = (u32_at(8), u32_at(12));
        let (south, west, slat, slon) = (f64_at(16), f64_at(24), f64_at(32), f64_at(40));
        if rows == 0 || cols == 0 || rows * cols > MAX_CELLS {
            return Err(bad("ungültige Rastergrösse"));
        }
        if bytes.len() != HEADER_BYTES + rows * cols * 4 {
            return Err(bad("Länge passt nicht zur Rastergrösse"));
        }
        if !(slat > 0.0 && slon > 0.0 && (-90.0..=90.0).contains(&south) && (-180.0..=180.0).contains(&west)) {
            return Err(bad("ungültige Georeferenz"));
        }
        let values = bytes[HEADER_BYTES..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect();
        Ok(LightGrid {
            south_deg: south,
            west_deg: west,
            step_lat_deg: slat,
            step_lon_deg: slon,
            rows,
            cols,
            values,
        })
    }
}

/// Lichtverschmutzung am Standort (alle Werte im Zenit; Schätzung).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LightPollution {
    /// Künstliche Leuchtdichte aus dem Atlas [mcd/m²].
    pub artificial_mcd_m2: f64,
    /// Verhältnis künstlich / natürlich.
    pub ratio_to_natural: f64,
    /// Gesamte Himmelshelligkeit im Zenit [mag/″²] (künstlich + natürliche 22,0).
    pub zenith_sqm: f64,
    /// Geschätzte Bortle-Klasse (1 … 9).
    pub bortle_estimate: u8,
    /// Paket, aus dem der Wert stammt.
    pub source_label: String,
}

/// Himmelshelligkeit [mag/″²] aus der Leuchtdichte [mcd/m²]: m = −2,5 · log₁₀(L / 108 000 000).
pub fn sqm_from_mcd(mcd_m2: f64) -> f64 {
    -2.5 * (mcd_m2 / 108_000_000.0).log10()
}

/// Bortle-Klasse aus der Himmelshelligkeit im Zenit (Näherung; Grenzen in ADR-0020).
pub fn bortle_from_sqm(sqm: f64) -> u8 {
    const LIMITS: [(f64, u8); 8] = [
        (21.99, 1),
        (21.89, 2),
        (21.69, 3),
        (20.49, 4),
        (19.50, 5),
        (18.94, 6),
        (18.38, 7),
        (17.80, 8),
    ];
    LIMITS.iter().find(|(m, _)| sqm >= *m).map_or(9, |(_, c)| *c)
}

impl LightPollution {
    /// Aus der künstlichen Leuchtdichte des Atlas.
    pub fn from_artificial(artificial_mcd_m2: f64, source_label: String) -> LightPollution {
        let a = artificial_mcd_m2.max(0.0);
        let sqm = sqm_from_mcd(a + NATURAL_MCD_M2);
        LightPollution {
            artificial_mcd_m2: a,
            ratio_to_natural: a / NATURAL_MCD_M2,
            zenith_sqm: sqm,
            bortle_estimate: bortle_from_sqm(sqm),
            source_label,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> LightGrid {
        LightGrid::from_window(GridWindow {
            south_deg: 46.0,
            west_deg: 7.0,
            step_lat_deg: 0.5,
            step_lon_deg: 0.5,
            rows: 2,
            cols: 3,
            values: vec![0.1, 0.2, f32::NAN, 1.0, 2.0, 3.0],
        })
        .expect("Raster")
    }

    #[test]
    fn natural_sky_is_22_mag_and_bortle_scale() {
        assert!((sqm_from_mcd(NATURAL_MCD_M2) - 22.0).abs() < 1e-4);
        let dark = LightPollution::from_artificial(0.0, "t".into());
        assert_eq!(dark.bortle_estimate, 1);
        assert!(dark.ratio_to_natural == 0.0);
        // Künstlich = natürlich → doppelt so hell, 0,75 mag heller (21,25): Klasse 4
        let p = LightPollution::from_artificial(NATURAL_MCD_M2, "t".into());
        assert!(
            (p.zenith_sqm - (22.0 - 2.5 * 2_f64.log10())).abs() < 1e-4,
            "{}",
            p.zenith_sqm
        );
        assert_eq!(p.bortle_estimate, 4);
        // Vorort: 3 mcd/m² → 18,83 mag/″² → Klasse 7; Stadt: 6 mcd/m² → 18,11 → 8; 10 mcd/m² → 17,57 → 9
        let p = LightPollution::from_artificial(3.0, "t".into());
        assert!((p.zenith_sqm - 18.83).abs() < 0.01, "{}", p.zenith_sqm);
        assert_eq!(p.bortle_estimate, 7);
        assert_eq!(LightPollution::from_artificial(6.0, "t".into()).bortle_estimate, 8);
        let city = LightPollution::from_artificial(10.0, "t".into());
        assert!((city.zenith_sqm - 17.57).abs() < 0.01, "{}", city.zenith_sqm);
        assert_eq!(city.bortle_estimate, 9);
        assert_eq!(bortle_from_sqm(17.0), 9);
        assert_eq!(bortle_from_sqm(21.95), 2);
        assert_eq!(bortle_from_sqm(21.7), 3);
        assert_eq!(bortle_from_sqm(19.0), 6);
    }

    #[test]
    fn sample_nearest_cell_and_gaps() {
        let g = grid();
        assert_eq!(g.sample(46.0, 7.0), Some(0.1f32 as f64));
        assert_eq!(g.sample(46.4, 7.9), Some(3.0));
        assert_eq!(g.sample(46.1, 8.0), None, "keine Daten");
        assert_eq!(g.sample(45.0, 7.0), None, "ausserhalb");
        assert!((g.north_deg() - 46.5).abs() < 1e-12 && (g.east_deg() - 8.0).abs() < 1e-12);
    }

    #[test]
    fn package_roundtrip_and_validation() {
        let g = grid();
        let bytes = g.to_bytes();
        let back = LightGrid::from_bytes(&bytes).expect("lesbar");
        assert_eq!(back.rows, 2);
        assert_eq!(back.sample(46.5, 7.5), Some(2.0));
        assert!(LightGrid::from_bytes(&bytes[..bytes.len() - 1]).is_err());
        assert!(LightGrid::from_bytes(b"PPSTAR01xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx").is_err());
        // Ohne Daten, negativ
        let w = |v: f32| GridWindow {
            south_deg: 0.0,
            west_deg: 0.0,
            step_lat_deg: 1.0,
            step_lon_deg: 1.0,
            rows: 1,
            cols: 1,
            values: vec![v],
        };
        assert!(LightGrid::from_window(w(f32::NAN)).is_err());
        assert!(LightGrid::from_window(w(-1.0)).is_err());
    }
}
