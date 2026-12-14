//! Mehrere Höhenkacheln als ein Höhenmodell (z. B. Copernicus-1°-Kacheln, ADR-0010).

use crate::dem::{ElevationModel, GridDem};
use pp_core::coords::VerticalReference;
use pp_core::provenance::DataSourceRef;
use pp_core::{CoreError, CoreResult};

/// Toleranz in Zellen, mit der Lücken zwischen nicht überlappenden Kacheln geschlossen werden.
const EDGE_TOLERANCE_CELLS: f64 = 1.0;

/// Satz von Rasterkacheln mit gleichem Höhenbezug und gleicher Quelle.
#[derive(Debug, Clone, Default)]
pub struct DemSet {
    tiles: Vec<GridDem>,
}

impl DemSet {
    /// Leerer Satz.
    pub fn new() -> Self {
        DemSet { tiles: Vec::new() }
    }

    /// Fügt eine Kachel hinzu. Höhenbezug und Quelle müssen zu den vorhandenen Kacheln passen.
    pub fn add(&mut self, tile: GridDem) -> CoreResult<()> {
        if let Some(first) = self.tiles.first() {
            if first.vertical_reference() != tile.vertical_reference() {
                return Err(CoreError::HeightReferenceMismatch {
                    reference: tile.vertical_reference().as_str(),
                    reason: "alle Kacheln eines Höhenmodells brauchen denselben Höhenbezug",
                });
            }
            if first.source().id != tile.source().id {
                return Err(CoreError::InvalidContract {
                    contract: "DemSet",
                    reason: "alle Kacheln eines Höhenmodells brauchen dieselbe Quelle".into(),
                });
            }
        }
        self.tiles.push(tile);
        Ok(())
    }

    /// Anzahl Kacheln.
    pub fn len(&self) -> usize {
        self.tiles.len()
    }

    /// `true`, wenn keine Kachel geladen ist.
    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    /// Ausdehnungen (Süd, West, Nord, Ost) aller Kacheln.
    pub fn bounds(&self) -> Vec<(f64, f64, f64, f64)> {
        self.tiles.iter().map(GridDem::bounds).collect()
    }
}

impl ElevationModel for DemSet {
    fn elevation_m(&self, latitude_deg: f64, longitude_deg: f64) -> CoreResult<Option<f64>> {
        for tile in &self.tiles {
            if let Some(h) = tile.elevation_m(latitude_deg, longitude_deg)? {
                return Ok(Some(h));
            }
        }
        Ok(self
            .tiles
            .iter()
            .find_map(|t| t.elevation_clamped(latitude_deg, longitude_deg, EDGE_TOLERANCE_CELLS)))
    }

    fn vertical_reference(&self) -> VerticalReference {
        self.tiles
            .first()
            .map_or(VerticalReference::Unknown, ElevationModel::vertical_reference)
    }

    fn ground_spacing_m(&self) -> f64 {
        self.tiles
            .iter()
            .map(ElevationModel::ground_spacing_m)
            .fold(f64::INFINITY, f64::min)
            .min(1_000.0)
    }

    fn source(&self) -> DataSourceRef {
        self.tiles.first().map_or(
            DataSourceRef {
                id: "synthetic-test-data".into(),
                version: "leer".into(),
            },
            ElevationModel::source,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(south: f64, west: f64, h: f32) -> GridDem {
        GridDem::new(
            south,
            west,
            0.01,
            0.01,
            2,
            2,
            vec![h; 4],
            VerticalReference::Egm2008,
            DataSourceRef {
                id: "synthetic-test-data".into(),
                version: "test".into(),
            },
        )
        .expect("Kachel")
    }

    #[test]
    fn neighbouring_tiles_without_overlap_have_no_gap() {
        let mut set = DemSet::new();
        set.add(tile(46.0, 7.0, 100.0)).expect("ok");
        set.add(tile(46.0, 7.02, 200.0)).expect("ok");
        assert_eq!(set.elevation_m(46.005, 7.005).expect("ok"), Some(100.0));
        // Zwischen 7,01 und 7,02 liegt keine Kachel: Rand der nächsten Kachel wird verwendet.
        assert!(set.elevation_m(46.005, 7.015).expect("ok").is_some());
        assert_eq!(set.elevation_m(46.5, 7.005).expect("ok"), None);
    }

    #[test]
    fn mixed_references_are_rejected() {
        let mut set = DemSet::new();
        set.add(tile(46.0, 7.0, 100.0)).expect("ok");
        let other = GridDem::new(
            46.0,
            7.02,
            0.01,
            0.01,
            2,
            2,
            vec![0.0; 4],
            VerticalReference::Ln02,
            DataSourceRef {
                id: "synthetic-test-data".into(),
                version: "test".into(),
            },
        )
        .expect("Kachel");
        assert!(set.add(other).is_err());
    }
}
