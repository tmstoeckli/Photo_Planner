//! Geoidundulation EGM2008 für Europa (GEO-003, TER-005; P7 Etappe D1).
//!
//! Höhen des Copernicus DEM gelten über dem Geoid EGM2008. Für die Raumgeometrie braucht es Höhen über dem
//! Ellipsoid: **h = H + N**. Eingebunden ist ein Ausschnitt 34…72° N, 25° W…45° E im Raster 2,5′ aus dem Gitter der
//! NGA (über PROJ-CDN, gemeinfrei), auf Zentimeter gerundet; dazwischen wird bilinear interpoliert.
//! Ausserhalb des Ausschnitts und für andere Höhenbezüge bleibt die Höhe unverändert (Warnung
//! `HEIGHT_NOT_TRANSFORMED`).

use crate::coords::VerticalReference;

/// Südrand [°].
pub const SOUTH_DEG: f64 = 34.0;
/// Nordrand [°].
pub const NORTH_DEG: f64 = 72.0;
/// Westrand [°].
pub const WEST_DEG: f64 = -25.0;
/// Ostrand [°].
pub const EAST_DEG: f64 = 45.0;
/// Zeilen (Süd → Nord).
pub const ROWS: usize = 913;
/// Spalten (West → Ost).
pub const COLS: usize = 1681;
/// Gitterpunkte je Grad.
const PER_DEG: f64 = 24.0;

static GRID: &[u8] = include_bytes!("../data/egm2008-europe.bin");

fn at(row: usize, col: usize) -> f64 {
    let i = 2 * (row * COLS + col);
    f64::from(i16::from_le_bytes([GRID[i], GRID[i + 1]])) / 100.0
}

/// Geoidundulation N [m] über dem WGS84-Ellipsoid; `None` ausserhalb des Ausschnitts.
pub fn undulation_m(latitude_deg: f64, longitude_deg: f64) -> Option<f64> {
    if !(SOUTH_DEG..=NORTH_DEG).contains(&latitude_deg) || !(WEST_DEG..=EAST_DEG).contains(&longitude_deg) {
        return None;
    }
    let fy = (latitude_deg - SOUTH_DEG) * PER_DEG;
    let fx = (longitude_deg - WEST_DEG) * PER_DEG;
    let (r, c) = ((fy as usize).min(ROWS - 2), (fx as usize).min(COLS - 2));
    let (ty, tx) = (fy - r as f64, fx - c as f64);
    let south = at(r, c) * (1.0 - tx) + at(r, c + 1) * tx;
    let north = at(r + 1, c) * (1.0 - tx) + at(r + 1, c + 1) * tx;
    Some(south * (1.0 - ty) + north * ty)
}

/// Randstreifen [°], in dem für die Geometrie der Randwert weiter gilt. So entsteht keine Stufe, wenn eine Sicht- oder
/// Horizontlinie den Ausschnitt verlässt.
const MARGIN_DEG: f64 = 3.0;

/// Betrag, der zu einer Höhe im Bezug `reference` an diesem Ort zu addieren ist, um die ellipsoidische Höhe zu
/// erhalten; 0, wenn nicht umgerechnet werden kann oder muss.
pub fn geoid_offset_m(reference: VerticalReference, latitude_deg: f64, longitude_deg: f64) -> f64 {
    let near = (SOUTH_DEG - MARGIN_DEG..=NORTH_DEG + MARGIN_DEG).contains(&latitude_deg)
        && (WEST_DEG - MARGIN_DEG..=EAST_DEG + MARGIN_DEG).contains(&longitude_deg);
    if reference != VerticalReference::Egm2008 || !near {
        return 0.0;
    }
    undulation_m(
        latitude_deg.clamp(SOUTH_DEG, NORTH_DEG),
        longitude_deg.clamp(WEST_DEG, EAST_DEG),
    )
    .unwrap_or(0.0)
}

/// Ob Höhen in diesem Bezug an diesem Ort richtig in die Geometrie eingehen (ellipsoidisch oder umrechenbar).
pub fn is_transformed(reference: VerticalReference, latitude_deg: f64, longitude_deg: f64) -> bool {
    reference.is_ellipsoidal()
        || (reference == VerticalReference::Egm2008 && undulation_m(latitude_deg, longitude_deg).is_some())
}
