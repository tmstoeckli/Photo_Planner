//! Höhenmodelle: Port und Rastermodell (TER-001).

use pp_core::coords::VerticalReference;
use pp_core::provenance::DataSourceRef;
use pp_core::{CoreError, CoreResult};

/// Port für Geländehöhen. Implementierungen: [`GridDem`], künftig Kachelspeicher für
/// Copernicus DEM / swissALTI3D (ADR-0010) sowie analytische Testgelände.
pub trait ElevationModel {
    /// Geländehöhe [m] an der Stelle (Breite, Länge in Grad, WGS84).
    /// `Ok(None)`, wenn das Modell dort keine Daten hat.
    fn elevation_m(&self, latitude_deg: f64, longitude_deg: f64) -> CoreResult<Option<f64>>;

    /// Höhenbezug der gelieferten Höhen.
    fn vertical_reference(&self) -> VerticalReference;

    /// Rasterweite am Boden [m] (für die Abtastung der Sichtlinie).
    fn ground_spacing_m(&self) -> f64;

    /// Datenquelle für die Provenienz (ID im Lizenzregister).
    fn source(&self) -> DataSourceRef;
}

impl<T: ElevationModel + ?Sized> ElevationModel for std::sync::Arc<T> {
    fn elevation_m(&self, latitude_deg: f64, longitude_deg: f64) -> CoreResult<Option<f64>> {
        (**self).elevation_m(latitude_deg, longitude_deg)
    }
    fn vertical_reference(&self) -> VerticalReference {
        (**self).vertical_reference()
    }
    fn ground_spacing_m(&self) -> f64 {
        (**self).ground_spacing_m()
    }
    fn source(&self) -> DataSourceRef {
        (**self).source()
    }
}

/// Regelmässiges Gitter in Breite/Länge (Zellmittelpunkte = Gitterpunkte), Zeilen von Süd nach Nord.
#[derive(Debug, Clone, PartialEq)]
pub struct GridDem {
    south_deg: f64,
    west_deg: f64,
    step_lat_deg: f64,
    step_lon_deg: f64,
    rows: usize,
    cols: usize,
    /// Höhen zeilenweise von Süd nach Nord, `NaN` = keine Daten (f32 spart bei 30-m-Kacheln die Hälfte Speicher).
    heights: Vec<f32>,
    reference: VerticalReference,
    source: DataSourceRef,
}

/// Mittlerer Erdradius für die Umrechnung der Rasterweite in Meter.
const MEAN_EARTH_RADIUS_M: f64 = 6_371_008.8;

impl GridDem {
    /// Erzeugt ein Gitter. `heights.len()` muss `rows · cols` sein; `NaN` markiert fehlende Daten.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        south_deg: f64,
        west_deg: f64,
        step_lat_deg: f64,
        step_lon_deg: f64,
        rows: usize,
        cols: usize,
        heights: Vec<f32>,
        reference: VerticalReference,
        source: DataSourceRef,
    ) -> CoreResult<Self> {
        for (v, f) in [
            (south_deg, "south"),
            (west_deg, "west"),
            (step_lat_deg, "stepLat"),
            (step_lon_deg, "stepLon"),
        ] {
            if !v.is_finite() {
                return Err(CoreError::NonFiniteValue { field: f });
            }
        }
        if step_lat_deg <= 0.0 || step_lon_deg <= 0.0 || rows < 2 || cols < 2 {
            return Err(CoreError::ValueOutOfRange {
                field: "grid",
                reason: "Schrittweiten > 0 und mindestens 2 × 2 Punkte",
            });
        }
        if heights.len() != rows * cols {
            return Err(CoreError::ValueOutOfRange {
                field: "heights",
                reason: "Anzahl Höhen ≠ Zeilen · Spalten",
            });
        }
        Ok(GridDem {
            south_deg,
            west_deg,
            step_lat_deg,
            step_lon_deg,
            rows,
            cols,
            heights,
            reference,
            source,
        })
    }

    fn at(&self, row: usize, col: usize) -> f64 {
        f64::from(self.heights[row * self.cols + col])
    }

    /// Gröberes Gitter: je `factor` × `factor` Zellen der höchste Wert (`NaN`, wenn alle Zellen ohne Daten sind). Die
    /// Gitterpunkte liegen in der Mitte ihres Blocks; Randblöcke dürfen kleiner sein. Für Horizontstrahlen in der Ferne:
    /// der Höchstwert behält die Kämme, die den Horizont bilden (Fehler nach oben, nie nach unten).
    pub fn coarsened(&self, factor: usize) -> CoreResult<GridDem> {
        if factor < 2 {
            return Ok(self.clone());
        }
        let (rows, cols) = (self.rows.div_ceil(factor), self.cols.div_ceil(factor));
        let mut out = vec![f32::NAN; rows * cols];
        for r in 0..self.rows {
            for c in 0..self.cols {
                let v = self.heights[r * self.cols + c];
                if v.is_nan() {
                    continue;
                }
                let o = &mut out[(r / factor) * cols + c / factor];
                if o.is_nan() || v > *o {
                    *o = v;
                }
            }
        }
        let half = (factor as f64 - 1.0) / 2.0;
        GridDem::new(
            self.south_deg + half * self.step_lat_deg,
            self.west_deg + half * self.step_lon_deg,
            self.step_lat_deg * factor as f64,
            self.step_lon_deg * factor as f64,
            rows.max(2),
            cols.max(2),
            if rows < 2 || cols < 2 {
                // Zu klein für ein Gitter: auf 2 × 2 Punkte auffüllen (letzte Zeile und Spalte wiederholen).
                let (nr, nc) = (rows.max(2), cols.max(2));
                (0..nr * nc)
                    .map(|i| out[(i / nc).min(rows - 1) * cols + (i % nc).min(cols - 1)])
                    .collect()
            } else {
                out
            },
            self.reference,
            self.source.clone(),
        )
    }

    /// Höhen zeilenweise von Süd nach Nord (`NaN` = keine Daten).
    pub fn values(&self) -> &[f32] {
        &self.heights
    }

    /// Gitterabstand (Breite, Länge) in Grad.
    pub fn steps_deg(&self) -> (f64, f64) {
        (self.step_lat_deg, self.step_lon_deg)
    }

    /// Anzahl (Zeilen, Spalten).
    pub fn shape(&self) -> (usize, usize) {
        (self.rows, self.cols)
    }

    /// Ausdehnung der Gitterpunkte: (Süd, West, Nord, Ost) in Grad.
    pub fn bounds(&self) -> (f64, f64, f64, f64) {
        (
            self.south_deg,
            self.west_deg,
            self.south_deg + (self.rows - 1) as f64 * self.step_lat_deg,
            self.west_deg + (self.cols - 1) as f64 * self.step_lon_deg,
        )
    }

    /// Wie [`ElevationModel::elevation_m`], aber Punkte bis `tolerance_cells` Zellen ausserhalb
    /// werden auf den Rand gezogen. Damit schliessen benachbarte Kacheln ohne Überlappung lückenlos an.
    pub fn elevation_clamped(&self, latitude_deg: f64, longitude_deg: f64, tolerance_cells: f64) -> Option<f64> {
        let fy = (latitude_deg - self.south_deg) / self.step_lat_deg;
        let fx = (longitude_deg - self.west_deg) / self.step_lon_deg;
        let max_y = (self.rows - 1) as f64;
        let max_x = (self.cols - 1) as f64;
        if !fy.is_finite() || !fx.is_finite() {
            return None;
        }
        if fy < -tolerance_cells
            || fx < -tolerance_cells
            || fy > max_y + tolerance_cells
            || fx > max_x + tolerance_cells
        {
            return None;
        }
        self.interpolate(fy.clamp(0.0, max_y), fx.clamp(0.0, max_x))
    }

    fn interpolate(&self, fy: f64, fx: f64) -> Option<f64> {
        let r0 = (fy.floor() as usize).min(self.rows - 2);
        let c0 = (fx.floor() as usize).min(self.cols - 2);
        let ty = fy - r0 as f64;
        let tx = fx - c0 as f64;
        let (h00, h01, h10, h11) = (
            self.at(r0, c0),
            self.at(r0, c0 + 1),
            self.at(r0 + 1, c0),
            self.at(r0 + 1, c0 + 1),
        );
        if [h00, h01, h10, h11].iter().any(|h| !h.is_finite()) {
            return None;
        }
        let south = h00 + (h01 - h00) * tx;
        let north = h10 + (h11 - h10) * tx;
        Some(south + (north - south) * ty)
    }
}

impl ElevationModel for GridDem {
    /// Bilineare Interpolation; keine Daten, wenn ausserhalb oder ein Eckpunkt `NaN` ist.
    fn elevation_m(&self, latitude_deg: f64, longitude_deg: f64) -> CoreResult<Option<f64>> {
        if !latitude_deg.is_finite() || !longitude_deg.is_finite() {
            return Err(CoreError::NonFiniteValue { field: "position" });
        }
        let fy = (latitude_deg - self.south_deg) / self.step_lat_deg;
        let fx = (longitude_deg - self.west_deg) / self.step_lon_deg;
        let max_y = (self.rows - 1) as f64;
        let max_x = (self.cols - 1) as f64;
        // Rundungstoleranz, damit exakt auf dem Rand liegende Punkte nicht herausfallen.
        const EPS: f64 = 1e-9;
        if fy < -EPS || fx < -EPS || fy > max_y + EPS || fx > max_x + EPS {
            return Ok(None);
        }
        Ok(self.interpolate(fy.clamp(0.0, max_y), fx.clamp(0.0, max_x)))
    }

    fn vertical_reference(&self) -> VerticalReference {
        self.reference
    }

    fn ground_spacing_m(&self) -> f64 {
        // Breitenrichtung als Massstab (in Mitteleuropa die feinere der beiden Richtungen).
        self.step_lat_deg.to_radians() * MEAN_EARTH_RADIUS_M
    }

    fn source(&self) -> DataSourceRef {
        self.source.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(heights: Vec<f32>) -> GridDem {
        GridDem::new(
            46.0,
            7.0,
            0.01,
            0.01,
            2,
            2,
            heights,
            VerticalReference::Ln02,
            DataSourceRef {
                id: "synthetic-test-data".into(),
                version: "test".into(),
            },
        )
        .expect("gültiges Gitter")
    }

    #[test]
    fn bilinear_interpolation() {
        let g = grid(vec![0.0, 100.0, 200.0, 300.0]);
        let h = g.elevation_m(46.005, 7.005).expect("ok").expect("Daten");
        assert!((h - 150.0).abs() < 1e-9);
        let corner = g.elevation_m(46.01, 7.01).expect("ok").expect("Daten");
        assert!((corner - 300.0).abs() < 1e-9);
    }

    #[test]
    fn outside_and_nodata_are_none() {
        let g = grid(vec![0.0, f32::NAN, 200.0, 300.0]);
        assert_eq!(g.elevation_m(45.99, 7.005).expect("ok"), None);
        assert_eq!(g.elevation_m(46.005, 7.005).expect("ok"), None);
    }

    #[test]
    fn clamped_lookup_closes_tile_gaps() {
        let g = grid(vec![0.0, 100.0, 200.0, 300.0]);
        assert_eq!(g.elevation_m(46.0105, 7.005).expect("ok"), None);
        let h = g.elevation_clamped(46.0105, 7.005, 1.0).expect("Daten");
        assert!((h - 250.0).abs() < 1e-9);
        assert_eq!(g.elevation_clamped(46.03, 7.005, 1.0), None);
    }

    #[test]
    fn rejects_wrong_size() {
        let e = GridDem::new(
            46.0,
            7.0,
            0.01,
            0.01,
            2,
            2,
            vec![0.0; 3],
            VerticalReference::Ln02,
            DataSourceRef {
                id: "synthetic-test-data".into(),
                version: "test".into(),
            },
        );
        assert!(e.is_err());
    }
}
