//! Geoidundulation EGM2008 für Europa (GEO-003, TER-005; P7 Etappe D1) und CHGeo2004 für die Schweiz (GEO-005, ADR-0059).
//!
//! Höhen des Copernicus DEM gelten über dem Geoid EGM2008. Für die Raumgeometrie braucht es Höhen über dem
//! Ellipsoid: **h = H + N**. Eingebunden ist ein Ausschnitt 34…72° N, 25° W…45° E im Raster 2,5′ aus dem Gitter der
//! NGA (über PROJ-CDN, gemeinfrei), auf Zentimeter gerundet; dazwischen wird bilinear interpoliert.
//! Für die Schweizer Höhenbezüge **LN02** und **LHN95** liegt das Geoidmodell CHGeo2004 von swisstopo vor (Gitter 0,5′,
//! 45,75…47,85° N, 5,85…10,5° O; über PROJ-CDN, CC0, «© swisstopo»): Höhe über dem Ellipsoid = Höhe + Wert des Gitters.
//! Ausserhalb der Ausschnitte und für andere Höhenbezüge bleibt die Höhe unverändert (Warnung `HEIGHT_NOT_TRANSFORMED`).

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

/// Südrand des CHGeo2004-Gitters (Zellmitte) [°].
pub const CH_SOUTH_DEG: f64 = 45.75;
/// Nordrand [°].
pub const CH_NORTH_DEG: f64 = 47.85;
/// Westrand [°].
pub const CH_WEST_DEG: f64 = 5.85;
/// Ostrand [°].
pub const CH_EAST_DEG: f64 = 10.5;
/// Zeilen (Süd → Nord).
pub const CH_ROWS: usize = 253;
/// Spalten (West → Ost).
pub const CH_COLS: usize = 559;
/// Gitterpunkte je Grad (0,5′).
const CH_PER_DEG: f64 = 120.0;

static CH_LN02: &[u8] = include_bytes!("../data/chgeo2004-ln02.bin");
static CH_LHN95: &[u8] = include_bytes!("../data/chgeo2004-lhn95.bin");

fn ch_at(grid: &[u8], row: usize, col: usize) -> f64 {
    let i = 2 * (row * CH_COLS + col);
    f64::from(i16::from_le_bytes([grid[i], grid[i + 1]])) / 100.0
}

/// Wert des Schweizer Geoidgitters [m], der zu einer Höhe im Bezug `reference` (nur `Ln02`, `Lhn95`) zu addieren ist, um die Höhe
/// über dem Ellipsoid zu erhalten; `None` ausserhalb des Gitters oder für andere Bezüge.
pub fn swiss_undulation_m(reference: VerticalReference, latitude_deg: f64, longitude_deg: f64) -> Option<f64> {
    let grid = match reference {
        VerticalReference::Ln02 => CH_LN02,
        VerticalReference::Lhn95 => CH_LHN95,
        _ => return None,
    };
    if !(CH_SOUTH_DEG..=CH_NORTH_DEG).contains(&latitude_deg) || !(CH_WEST_DEG..=CH_EAST_DEG).contains(&longitude_deg) {
        return None;
    }
    let fy = (latitude_deg - CH_SOUTH_DEG) * CH_PER_DEG;
    let fx = (longitude_deg - CH_WEST_DEG) * CH_PER_DEG;
    let (r, c) = ((fy as usize).min(CH_ROWS - 2), (fx as usize).min(CH_COLS - 2));
    let (ty, tx) = (fy - r as f64, fx - c as f64);
    let south = ch_at(grid, r, c) * (1.0 - tx) + ch_at(grid, r, c + 1) * tx;
    let north = ch_at(grid, r + 1, c) * (1.0 - tx) + ch_at(grid, r + 1, c + 1) * tx;
    Some(south * (1.0 - ty) + north * ty)
}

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
/// Randstreifen des Schweizer Gitters [°] (gleicher Zweck, aber nur dort, wo LN02/LHN95 überhaupt gelten).
const CH_MARGIN_DEG: f64 = 0.5;

/// Betrag, der zu einer Höhe im Bezug `reference` an diesem Ort zu addieren ist, um die ellipsoidische Höhe zu
/// erhalten; 0, wenn nicht umgerechnet werden kann oder muss.
pub fn geoid_offset_m(reference: VerticalReference, latitude_deg: f64, longitude_deg: f64) -> f64 {
    if matches!(reference, VerticalReference::Ln02 | VerticalReference::Lhn95) {
        let near_ch = (CH_SOUTH_DEG - CH_MARGIN_DEG..=CH_NORTH_DEG + CH_MARGIN_DEG).contains(&latitude_deg)
            && (CH_WEST_DEG - CH_MARGIN_DEG..=CH_EAST_DEG + CH_MARGIN_DEG).contains(&longitude_deg);
        if !near_ch {
            return 0.0;
        }
        return swiss_undulation_m(
            reference,
            latitude_deg.clamp(CH_SOUTH_DEG, CH_NORTH_DEG),
            longitude_deg.clamp(CH_WEST_DEG, CH_EAST_DEG),
        )
        .unwrap_or(0.0);
    }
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
        || swiss_undulation_m(reference, latitude_deg, longitude_deg).is_some()
}
