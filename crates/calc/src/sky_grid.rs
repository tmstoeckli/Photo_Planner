//! Panorama-Raster am Himmel (CAL-004, UC-02, P3 Etappe 10, ADR-0027): legt das Raster des Panorama-Rechners
//! auf einen Ausschnitt in Azimut und Höhe und liefert jede Aufnahme mit Ausrichtung und **tatsächlichem Umriss**
//! (Rand des Bildes über die Kameraprojektion samt Verzeichnung zurückgerechnet).
//!
//! * Zeilen: Höhenbereich mit dem vertikalen Bildwinkel und der Überlappung wie im Rechner
//!   (`grid_axis`); Mitten von unten nach oben.
//! * Spalten **je Zeile**: Ein geneigtes Bild deckt nicht über seine ganze Höhe denselben Azimutbereich ab (nach
//!   oben geneigt wird es unten schmaler). Massgebend ist die schmalste Stelle zwischen linkem und rechtem Rand
//!   (an 9 Punkten je Rand bestimmt); damit hält die gewählte Überlappung über die ganze Bildhöhe. Über 360°
//!   (Ausschnitt ≥ 360°) wird ein Ring ohne Rand gelegt.
//! * Reihenfolge: Zeile für Zeile von unten nach oben, in jeder Zeile im Uhrzeigersinn (von «Azimut von» nach
//!   «Azimut bis»). Roll 0°; Hoch-/Querformat aus der Kombination.

use crate::capture::grid_axis;
use pp_core::units::Angle;
use pp_core::{CoreError, CoreResult};
use pp_photo::camera::field_of_view;
use pp_photo::{CameraPointing, CameraRig};
use serde::{Deserialize, Serialize};

/// Höchstzahl der Aufnahmen im Raster.
pub const MAX_TILES: u32 = 2000;
/// Höchste Mitte einer Zeile [°] (darüber ist der Azimut der Achse nicht mehr bestimmt).
pub const MAX_ROW_ELEVATION_DEG: f64 = 89.0;
/// Punkte je Bildrand für Umriss und Breite.
pub const EDGE_SAMPLES: usize = 9;

/// Ausschnitt am Himmel.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SkyExtent {
    /// Azimut links [°]; der Ausschnitt läuft im Uhrzeigersinn bis `azimuthToDeg`.
    pub azimuth_from_deg: f64,
    /// Azimut rechts [°]; gleich `azimuthFromDeg` (oder 360° Unterschied) = ganzer Ring.
    pub azimuth_to_deg: f64,
    /// Untere Höhe [°].
    pub elevation_from_deg: f64,
    /// Obere Höhe [°].
    pub elevation_to_deg: f64,
}

impl SkyExtent {
    /// Azimutbreite im Uhrzeigersinn (0 < Breite ≤ 360°).
    pub fn azimuth_span_deg(&self) -> f64 {
        let w = (self.azimuth_to_deg - self.azimuth_from_deg).rem_euclid(360.0);
        if w < 1e-9 {
            360.0
        } else {
            w
        }
    }

    fn validate(&self) -> CoreResult<()> {
        let finite = [
            self.azimuth_from_deg,
            self.azimuth_to_deg,
            self.elevation_from_deg,
            self.elevation_to_deg,
        ]
        .iter()
        .all(|v| v.is_finite());
        if !finite
            || !(-30.0..=90.0).contains(&self.elevation_from_deg)
            || !(-30.0..=90.0).contains(&self.elevation_to_deg)
            || self.elevation_to_deg <= self.elevation_from_deg
        {
            return Err(CoreError::ValueOutOfRange {
                field: "extent",
                reason: "Höhen −30° bis 90°, obere Höhe über der unteren",
            });
        }
        Ok(())
    }
}

/// Aufnahmedauer einer Reihe von `frames` Bildern mit Belichtung `shutter_s` und Pause `gap_s` zwischen zwei
/// Bildern [s]: n·t + (n − 1)·Pause (ohne Schwenkzeit des Kopfes).
pub fn shooting_s(frames: u32, shutter_s: f64, gap_s: f64) -> f64 {
    let n = f64::from(frames);
    n * shutter_s + (n - 1.0).max(0.0) * gap_s
}

/// Eine Aufnahme des Rasters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkyTile {
    /// Nummer in der Aufnahmereihenfolge (ab 1).
    pub index: u32,
    /// Zeile (ab 1, unten).
    pub row: u32,
    /// Spalte in der Zeile (ab 1, links).
    pub column: u32,
    /// Azimut der Achse [°].
    pub azimuth_deg: f64,
    /// Höhe der Achse [°].
    pub elevation_deg: f64,
    /// Umriss im Uhrzeigersinn ab oben links als (Azimut, Höhe) [°].
    pub outline: Vec<[f64; 2]>,
}

/// Eine Zeile des Rasters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkyRow {
    /// Zeile (ab 1, unten).
    pub row: u32,
    /// Höhe der Achse [°].
    pub elevation_deg: f64,
    /// Schmalste Azimutbreite eines Bildes dieser Zeile [°].
    pub effective_width_deg: f64,
    /// Spalten.
    pub columns: u32,
    /// Schwenkschritt [°].
    pub step_deg: f64,
    /// Überlappung an der schmalsten Stelle (1 bei einer Spalte).
    pub overlap: f64,
}

/// Raster am Himmel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkyGrid {
    /// Ausschnitt (Höhen ggf. begrenzt).
    pub extent: SkyExtent,
    /// Bildwinkel des Einzelbilds horizontal, vertikal [°] (tatsächlich, mit Verzeichnung).
    pub frame_deg: (f64, f64),
    /// Gewählte Überlappung.
    pub overlap: f64,
    /// Ring über 360°.
    pub full_circle: bool,
    /// Zeilen.
    pub rows: Vec<SkyRow>,
    /// Vertikaler Schwenkschritt [°].
    pub vertical_step_deg: f64,
    /// Tatsächliche vertikale Überlappung.
    pub vertical_overlap: f64,
    /// Aufnahmen in Aufnahmereihenfolge.
    pub tiles: Vec<SkyTile>,
    /// Hinweise.
    pub notes: Vec<String>,
}

fn pointing(az: f64, el: f64) -> CameraPointing {
    CameraPointing {
        azimuth: Angle::from_degrees(az),
        elevation: Angle::from_degrees(el),
        roll: Angle::from_degrees(0.0),
    }
}

/// Legt das Raster für die Kombination `rig` und die Überlappung `overlap` (0,05–0,8) auf `extent`.
pub fn sky_grid(rig: &CameraRig, overlap: f64, extent: SkyExtent) -> CoreResult<SkyGrid> {
    if !overlap.is_finite() || !(0.05..=0.8).contains(&overlap) {
        return Err(CoreError::ValueOutOfRange {
            field: "overlap",
            reason: "Überlappung 5 % bis 80 %",
        });
    }
    extent.validate()?;
    let frame = rig.active_frame();
    let fov = field_of_view(rig).value;
    let (h, v) = (fov.horizontal_deg, fov.vertical_deg);
    let (hw, hh) = (frame.width_mm / 2.0, frame.height_mm / 2.0);
    let mut notes = Vec::new();

    // Zeilen
    let v_span = extent.elevation_to_deg - extent.elevation_from_deg;
    let (n_rows, v_step) = grid_axis(v_span, v, overlap, false);
    let mut row_el: Vec<f64> = (0..n_rows)
        .map(|j| {
            if n_rows == 1 {
                extent.elevation_from_deg + v_span / 2.0
            } else {
                extent.elevation_from_deg + v / 2.0 + f64::from(j) * v_step
            }
        })
        .collect();
    if row_el.iter().any(|&e| e > MAX_ROW_ELEVATION_DEG) {
        notes.push(format!(
            "Oberste Zeile auf {MAX_ROW_ELEVATION_DEG}° begrenzt (Achse nahe am Zenit); der Zenit selbst ist nicht gesondert geprüft."
        ));
        for e in &mut row_el {
            *e = e.min(MAX_ROW_ELEVATION_DEG);
        }
    }
    if row_el.iter().any(|&e| e < -MAX_ROW_ELEVATION_DEG) {
        for e in &mut row_el {
            *e = e.max(-MAX_ROW_ELEVATION_DEG);
        }
    }

    let span = extent.azimuth_span_deg();
    let ring = span >= 360.0 - 1e-9;
    let mut rows = Vec::with_capacity(row_el.len());
    let mut tiles = Vec::new();
    let mut total: u32 = 0;
    for (j, &el) in row_el.iter().enumerate() {
        // schmalste Breite zwischen linkem und rechtem Rand
        let p0 = pointing(0.0, el);
        let width = (0..EDGE_SAMPLES)
            .map(|k| {
                let y = -hh + 2.0 * hh * k as f64 / (EDGE_SAMPLES - 1) as f64;
                let (l, _) = p0.unproject(&frame, -hw, y);
                let (r, _) = p0.unproject(&frame, hw, y);
                // im Uhrzeigersinn von links nach rechts; über den Zenit hinaus wird das Bild breiter (bis 360°)
                (r.degrees() - l.degrees()).rem_euclid(360.0)
            })
            .fold(f64::INFINITY, f64::min);
        let (cols, step) = grid_axis(span, width, overlap, ring);
        total = total.saturating_add(cols);
        if total > MAX_TILES {
            return Err(CoreError::ValueOutOfRange {
                field: "extent",
                reason: "mehr als 2000 Aufnahmen: Ausschnitt verkleinern oder Brennweite verkürzen",
            });
        }
        rows.push(SkyRow {
            row: j as u32 + 1,
            elevation_deg: el,
            effective_width_deg: width,
            columns: cols,
            step_deg: step,
            overlap: if cols > 1 { 1.0 - step / width } else { 1.0 },
        });
        for i in 0..cols {
            let az = if ring {
                extent.azimuth_from_deg + f64::from(i) * step
            } else if cols == 1 {
                extent.azimuth_from_deg + span / 2.0
            } else {
                extent.azimuth_from_deg + width / 2.0 + f64::from(i) * step
            }
            .rem_euclid(360.0);
            let p = pointing(az, el);
            let n = EDGE_SAMPLES - 1;
            let edge = |x0: f64, y0: f64, x1: f64, y1: f64| {
                (0..n).map(move |k| {
                    let t = k as f64 / n as f64;
                    (x0 + t * (x1 - x0), y0 + t * (y1 - y0))
                })
            };
            let outline = edge(-hw, hh, hw, hh)
                .chain(edge(hw, hh, hw, -hh))
                .chain(edge(hw, -hh, -hw, -hh))
                .chain(edge(-hw, -hh, -hw, hh))
                .map(|(x, y)| {
                    let (a, e) = p.unproject(&frame, x, y);
                    [a.degrees(), e.degrees()]
                })
                .collect();
            tiles.push(SkyTile {
                index: tiles.len() as u32 + 1,
                row: j as u32 + 1,
                column: i + 1,
                azimuth_deg: az,
                elevation_deg: el,
                outline,
            });
        }
    }
    if h > 90.0 {
        notes.push("Weitwinkel über 90°: Rechnung für rechtwinklige Abbildung; Fisheye nicht abgebildet.".into());
    }
    Ok(SkyGrid {
        extent,
        frame_deg: (h, v),
        overlap,
        full_circle: ring,
        rows,
        vertical_step_deg: v_step,
        vertical_overlap: if n_rows > 1 { 1.0 - v_step / v } else { 1.0 },
        tiles,
        notes,
    })
}
