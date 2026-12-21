//! Gebäude und Bewuchs für die 3D-Szene (VIS-003, P8 Etappe V3, ADR-0051).
//!
//! Dieselben Daten und Regeln wie die Hindernis-Silhouetten ([`pp_geo::obstacles`]): Gebäude bis 2 km mit flachem
//! Dach (Gelände in der Mitte des Grundrisses + Höhe), Bewuchs bis 1 km ab 10 m Höhe, nicht näher als 15 m; das
//! Gebäude, in dessen Grundriss der Standort liegt, bleibt weg. Jede Ecke wird wie das Gelände mit
//! [`crate::direction_to`] in den Rahmen um die Kamera gelegt.

use crate::direction_to;
use pp_core::coords::{GeodeticPosition, Height};
use pp_core::{CoreError, CoreResult};
use pp_geo::obstacles::{
    BuildingLayer, CanopyGrid, BUILDING_RADIUS_M, CANOPY_NO_DATA, NEAR_EXCLUSION_M, VEGETATION_MIN_HEIGHT_M,
    VEGETATION_RADIUS_M,
};
use pp_geo::ElevationModel;

const EARTH_RADIUS_M: f64 = 6_371_008.8;

/// Lage (Ost, oben, Nord) [m] relativ zur Kamera.
pub type Vertex = [f32; 3];

/// Ein Gebäude: Fuss und Dachkante je Ecke des Grundrisses.
#[derive(Debug, Clone, PartialEq)]
pub struct BuildingSolid {
    /// Fusspunkte auf dem Gelände.
    pub base: Vec<Vertex>,
    /// Dachecken (gleiche Reihenfolge).
    pub top: Vec<Vertex>,
    /// Höhe angenommen.
    pub estimated: bool,
}

/// Hindernisse als Körper.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ObstacleMesh {
    /// Gebäude.
    pub buildings: Vec<BuildingSolid>,
    /// Bewuchs als Dreiecke (je drei Ecken): Kronendach und Seiten am Rand.
    pub vegetation: Vec<Vertex>,
}

struct Frame<'a> {
    camera: &'a GeodeticPosition,
    dem: &'a dyn ElevationModel,
    k: f64,
    lat0: f64,
    lon0: f64,
    cos_lat: f64,
}

impl Frame<'_> {
    /// Waagrechte Lage (Ost, Nord) [m], nur für Umkreis und Grundrissprüfung.
    fn xy(&self, lat: f64, lon: f64) -> (f64, f64) {
        (
            (lon - self.lon0).to_radians() * EARTH_RADIUS_M * self.cos_lat,
            (lat - self.lat0).to_radians() * EARTH_RADIUS_M,
        )
    }

    fn vertex(&self, lat: f64, lon: f64, height_m: f64) -> CoreResult<Vertex> {
        let p = GeodeticPosition::from_degrees(lat, lon, Height::new(height_m, self.dem.vertical_reference())?)?;
        let (az, el, range) = direction_to(self.camera, &p, self.k);
        let (sa, ca) = az.to_radians().sin_cos();
        let (se, ce) = el.to_radians().sin_cos();
        Ok([(range * ce * sa) as f32, (range * se) as f32, (range * ce * ca) as f32])
    }
}

fn contains_origin(ring: &[(f64, f64)]) -> bool {
    let mut inside = false;
    let mut j = ring.len() - 1;
    for i in 0..ring.len() {
        let ((xi, yi), (xj, yj)) = (ring[i], ring[j]);
        if (yi > 0.0) != (yj > 0.0) && 0.0 < (xj - xi) * -yi / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn buildings(f: &Frame, layer: &BuildingLayer) -> CoreResult<Vec<BuildingSolid>> {
    let mut out = Vec::new();
    for print in &layer.footprints {
        let mut ring = print.ring.as_slice();
        if ring.len() > 1 && ring.first() == ring.last() {
            ring = &ring[..ring.len() - 1];
        }
        if ring.len() < 3 || print.height_m.is_nan() || print.height_m <= 0.0 {
            continue;
        }
        let local: Vec<(f64, f64)> = ring.iter().map(|&(la, lo)| f.xy(la, lo)).collect();
        if local.iter().all(|(x, y)| x.hypot(*y) > BUILDING_RADIUS_M) || contains_origin(&local) {
            continue;
        }
        let n = ring.len() as f64;
        let (clat, clon) = ring
            .iter()
            .fold((0.0, 0.0), |(a, b), (la, lo)| (a + la / n, b + lo / n));
        let Some(ground) = f.dem.elevation_m(clat, clon)? else {
            continue;
        };
        let top_m = ground + print.height_m;
        let mut solid = BuildingSolid {
            base: Vec::with_capacity(ring.len()),
            top: Vec::with_capacity(ring.len()),
            estimated: print.estimated,
        };
        for &(lat, lon) in ring {
            let foot = f.dem.elevation_m(lat, lon)?.unwrap_or(ground).min(top_m);
            solid.base.push(f.vertex(lat, lon, foot)?);
            solid.top.push(f.vertex(lat, lon, top_m)?);
        }
        out.push(solid);
    }
    Ok(out)
}

fn vegetation(f: &Frame, g: &CanopyGrid) -> CoreResult<Vec<Vertex>> {
    let dlat = (VEGETATION_RADIUS_M / EARTH_RADIUS_M).to_degrees();
    let dlon = dlat / f.cos_lat;
    let index = |v: f64, max: usize| (v.max(0.0) as usize).min(max);
    let row0 = index(((f.lat0 - dlat - g.south_deg) / g.step_lat_deg).floor(), g.rows);
    let row1 = index(((f.lat0 + dlat - g.south_deg) / g.step_lat_deg).ceil() + 1.0, g.rows);
    let col0 = index(((f.lon0 - dlon - g.west_deg) / g.step_lon_deg).floor(), g.cols);
    let col1 = index(((f.lon0 + dlon - g.west_deg) / g.step_lon_deg).ceil() + 1.0, g.cols);

    // Kronenhöhe (absolut) und Boden je Zelle mit Bewuchs.
    let (rows, cols) = (row1.saturating_sub(row0), col1.saturating_sub(col0));
    let mut cells: Vec<Option<(f64, f64)>> = vec![None; rows * cols];
    for r in 0..rows {
        let lat = g.south_deg + (row0 + r) as f64 * g.step_lat_deg;
        for c in 0..cols {
            let lon = g.west_deg + (col0 + c) as f64 * g.step_lon_deg;
            let v = g.heights[(row0 + r) * g.cols + col0 + c];
            let (x, y) = f.xy(lat, lon);
            if v == CANOPY_NO_DATA
                || f64::from(v) < VEGETATION_MIN_HEIGHT_M
                || !(NEAR_EXCLUSION_M..=VEGETATION_RADIUS_M).contains(&x.hypot(y))
            {
                continue;
            }
            if let Some(ground) = f.dem.elevation_m(lat, lon)? {
                cells[r * cols + c] = Some((ground + f64::from(v), ground));
            }
        }
    }

    let mut out = Vec::new();
    let (hlat, hlon) = (g.step_lat_deg / 2.0, g.step_lon_deg / 2.0);
    for r in 0..rows {
        let lat = g.south_deg + (row0 + r) as f64 * g.step_lat_deg;
        for c in 0..cols {
            let Some((top, ground)) = cells[r * cols + c] else {
                continue;
            };
            let lon = g.west_deg + (col0 + c) as f64 * g.step_lon_deg;
            // Ecken im Umlauf: SW, SO, NO, NW.
            let corners = [
                (lat - hlat, lon - hlon),
                (lat - hlat, lon + hlon),
                (lat + hlat, lon + hlon),
                (lat + hlat, lon - hlon),
            ];
            let mut up = [[0.0_f32; 3]; 4];
            for (v, &(la, lo)) in up.iter_mut().zip(&corners) {
                *v = f.vertex(la, lo, top)?;
            }
            out.extend([up[0], up[1], up[2], up[0], up[2], up[3]]);
            // Nachbar je Kante: Süd, Ost, Nord, West.
            let neighbours = [
                (r.checked_sub(1), Some(c)),
                (Some(r), Some(c + 1)),
                (Some(r + 1), Some(c)),
                (Some(r), c.checked_sub(1)),
            ];
            for (edge, (nr, nc)) in neighbours.into_iter().enumerate() {
                let beside = match (nr, nc) {
                    (Some(nr), Some(nc)) if nr < rows && nc < cols => cells[nr * cols + nc],
                    _ => None,
                };
                let foot = beside.map_or(ground, |(other, _)| other);
                if foot >= top {
                    continue;
                }
                let (a, b) = (edge, (edge + 1) % 4);
                let low_a = f.vertex(corners[a].0, corners[a].1, foot)?;
                let low_b = f.vertex(corners[b].0, corners[b].1, foot)?;
                out.extend([low_a, low_b, up[b], low_a, up[b], up[a]]);
            }
        }
    }
    Ok(out)
}

/// Baut die Körper um `camera`; fehlende Ebenen bleiben leer.
pub fn obstacle_mesh(
    camera: &GeodeticPosition,
    dem: &dyn ElevationModel,
    building_layer: Option<&BuildingLayer>,
    canopy: Option<&CanopyGrid>,
    refraction_k: f64,
) -> CoreResult<ObstacleMesh> {
    if !refraction_k.is_finite() || !(-1.0..=1.0).contains(&refraction_k) {
        return Err(CoreError::ValueOutOfRange {
            field: "refractionK",
            reason: "zulässig: −1 bis 1",
        });
    }
    let lat0 = camera.latitude().degrees();
    let frame = Frame {
        camera,
        dem,
        k: refraction_k,
        lat0,
        lon0: camera.longitude().degrees(),
        cos_lat: lat0.to_radians().cos().max(1e-6),
    };
    Ok(ObstacleMesh {
        buildings: building_layer
            .map(|l| buildings(&frame, l))
            .transpose()?
            .unwrap_or_default(),
        vegetation: canopy.map(|g| vegetation(&frame, g)).transpose()?.unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pp_core::coords::VerticalReference;
    use pp_core::provenance::DataSourceRef;
    use pp_geo::obstacles::Footprint;

    struct Flat;
    impl ElevationModel for Flat {
        fn elevation_m(&self, _: f64, _: f64) -> CoreResult<Option<f64>> {
            Ok(Some(500.0))
        }
        fn vertical_reference(&self) -> VerticalReference {
            VerticalReference::EllipsoidWgs84
        }
        fn ground_spacing_m(&self) -> f64 {
            30.0
        }
        fn source(&self) -> DataSourceRef {
            source()
        }
    }

    fn source() -> DataSourceRef {
        DataSourceRef {
            id: "synthetic-test-data".into(),
            version: "obstacle3d".into(),
        }
    }

    fn camera() -> GeodeticPosition {
        GeodeticPosition::from_degrees(
            46.5,
            8.0,
            Height::new(502.0, VerticalReference::EllipsoidWgs84).unwrap(),
        )
        .unwrap()
    }

    /// Quadrat mit halber Kante `half` Grad um (lat, lon), Ring geschlossen wie in OSM.
    fn square(lat: f64, lon: f64, half: f64) -> Footprint {
        Footprint {
            ring: vec![
                (lat - half, lon - half),
                (lat - half, lon + half),
                (lat + half, lon + half),
                (lat + half, lon - half),
                (lat - half, lon - half),
            ],
            height_m: 12.0,
            estimated: false,
        }
    }

    #[test]
    fn buildings_stand_to_the_north_with_their_height() {
        let layer = BuildingLayer {
            // Nördlich, um den Standort (entfällt) und zu weit weg (entfällt).
            footprints: vec![
                square(46.502, 8.0, 1e-4),
                square(46.5, 8.0, 1e-4),
                square(46.6, 8.0, 1e-4),
            ],
            covered: vec![],
            source: source(),
        };
        let m = obstacle_mesh(&camera(), &Flat, Some(&layer), None, 0.13).unwrap();
        assert_eq!(m.buildings.len(), 1);
        let b = &m.buildings[0];
        assert_eq!((b.base.len(), b.top.len()), (4, 4));
        assert!(b.base[0][2] > 200.0 && b.base[0][2] < 230.0, "{:?}", b.base[0]);
        for (low, high) in b.base.iter().zip(&b.top) {
            assert!((high[1] - low[1] - 12.0).abs() < 0.01, "{low:?} {high:?}");
        }
        assert!(m.vegetation.is_empty());
    }

    fn grid(heights: Vec<u8>) -> CanopyGrid {
        CanopyGrid {
            south_deg: 46.501,
            west_deg: 8.0,
            step_lat_deg: 1e-4,
            step_lon_deg: 1e-4,
            rows: 1,
            cols: heights.len(),
            heights,
            source: source(),
        }
    }

    #[test]
    fn vegetation_has_a_roof_and_walls_only_at_the_edge() {
        let count = |h: Vec<u8>| {
            obstacle_mesh(&camera(), &Flat, None, Some(&grid(h)), 0.13)
                .unwrap()
                .vegetation
                .len()
        };
        // Dach und vier Wände zu je zwei Dreiecken.
        assert_eq!(count(vec![20]), 30);
        // Zwei gleich hohe Nachbarn: die gemeinsame Wand entfällt auf beiden Seiten.
        assert_eq!(count(vec![20, 20]), 48);
        // Zu niedrig oder ohne Daten: nichts.
        assert_eq!(count(vec![5, CANOPY_NO_DATA]), 0);
    }

    #[test]
    fn rejects_a_bad_refraction_coefficient() {
        assert!(obstacle_mesh(&camera(), &Flat, None, None, 2.0).is_err());
    }
}
