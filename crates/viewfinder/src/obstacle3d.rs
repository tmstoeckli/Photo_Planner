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
    BuildingLayer, CanopyGrid, BUILDING_RADIUS_M, CANOPY_NO_DATA, NEAR_EXCLUSION_M, SURFACE_MIN_HEIGHT_M,
    SURFACE_NEAR_EXCLUSION_M, VEGETATION_MIN_HEIGHT_M, VEGETATION_RADIUS_M,
};
use pp_geo::ElevationModel;

const EARTH_RADIUS_M: f64 = 6_371_008.8;

/// Umkreis der Oberfläche (swisstopo) in der 3D-Szene [m]: kleiner als in der Silhouette (1,5 km), damit die Zahl der
/// Dreiecke überschaubar bleibt.
pub const SURFACE_MESH_RADIUS_M: f64 = 1_000.0;
/// Zellgrösse der Oberfläche in der 3D-Szene [m] (der höchste Wert aus 4 × 4 Zellen zu 2 m).
pub const SURFACE_MESH_CELL_M: f64 = 8.0;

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
    /// Oberfläche (swisstopo: Gebäude, Bäume, Brücken) als Dreiecke in Säulen zu 8 m: Dach und Seiten am Rand.
    pub surface: Vec<Vertex>,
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

    columns(
        f,
        &cells,
        (rows, cols),
        &|r| g.south_deg + (row0 + r) as f64 * g.step_lat_deg,
        &|c| g.west_deg + (col0 + c) as f64 * g.step_lon_deg,
        (g.step_lat_deg / 2.0, g.step_lon_deg / 2.0),
    )
}

/// Säulen aus einem Zellenraster: Dach je Zelle, Wand zu jedem niedrigeren oder fehlenden Nachbarn.
/// `cells`: (Oberkante, Boden) je Zelle (Zeilen von Süd nach Nord, Spalten von West nach Ost).
fn columns(
    f: &Frame,
    cells: &[Option<(f64, f64)>],
    (rows, cols): (usize, usize),
    lat_of: &dyn Fn(usize) -> f64,
    lon_of: &dyn Fn(usize) -> f64,
    (hlat, hlon): (f64, f64),
) -> CoreResult<Vec<Vertex>> {
    let mut out = Vec::new();
    for r in 0..rows {
        let lat = lat_of(r);
        for c in 0..cols {
            let Some((top, ground)) = cells[r * cols + c] else {
                continue;
            };
            let lon = lon_of(c);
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

/// Oberfläche (swisstopo) als Säulen zu [`SURFACE_MESH_CELL_M`]: Zellen ab [`SURFACE_MIN_HEIGHT_M`] über Grund im
/// Umkreis [`SURFACE_MESH_RADIUS_M`]. Die Kacheln werden als ein Mosaik gelesen, die Säulen laufen über die Nähte.
fn surface(f: &Frame, grids: &[&CanopyGrid]) -> CoreResult<Vec<Vertex>> {
    if grids.is_empty() {
        return Ok(Vec::new());
    }
    let dlat = (SURFACE_MESH_CELL_M / EARTH_RADIUS_M).to_degrees();
    let dlon = dlat / f.cos_lat;
    let half = (SURFACE_MESH_RADIUS_M / SURFACE_MESH_CELL_M).ceil() as usize;
    let n = 2 * half;
    let lat_of = |r: usize| f.lat0 + (r as f64 - half as f64 + 0.5) * dlat;
    let lon_of = |c: usize| f.lon0 + (c as f64 - half as f64 + 0.5) * dlon;
    // Teilproben zu 2 m: vier je Richtung um die Zellmitte.
    let sub = [-0.375, -0.125, 0.125, 0.375];
    let mut cells: Vec<Option<(f64, f64)>> = vec![None; n * n];
    for r in 0..n {
        let lat = lat_of(r);
        for c in 0..n {
            let lon = lon_of(c);
            let (x, y) = f.xy(lat, lon);
            if !(SURFACE_NEAR_EXCLUSION_M..=SURFACE_MESH_RADIUS_M).contains(&x.hypot(y)) {
                continue;
            }
            let mut top: Option<f64> = None;
            for da in sub {
                for db in sub {
                    let (la, lo) = (lat + da * dlat, lon + db * dlon);
                    if let Some(Some(h)) = grids.iter().find_map(|g| g.height_at(la, lo)) {
                        top = Some(top.map_or(h, |t: f64| t.max(h)));
                    }
                }
            }
            let Some(h) = top.filter(|h| *h >= SURFACE_MIN_HEIGHT_M) else {
                continue;
            };
            if let Some(ground) = f.dem.elevation_m(lat, lon)? {
                cells[r * n + c] = Some((ground + h, ground));
            }
        }
    }
    columns(f, &cells, (n, n), &lat_of, &lon_of, (dlat / 2.0, dlon / 2.0))
}

/// Baut die Körper um `camera`; fehlende Ebenen bleiben leer.
pub fn obstacle_mesh(
    camera: &GeodeticPosition,
    dem: &dyn ElevationModel,
    building_layer: Option<&BuildingLayer>,
    canopy: Option<&CanopyGrid>,
    surface_grids: &[&CanopyGrid],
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
        surface: surface(&frame, surface_grids)?,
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
        let m = obstacle_mesh(&camera(), &Flat, Some(&layer), None, &[], 0.13).unwrap();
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
            obstacle_mesh(&camera(), &Flat, None, Some(&grid(h)), &[], 0.13)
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
    fn surface_columns_rise_to_the_top_over_two_tiles() {
        // Zwei Kacheln (West und Ost) mit einem 30 m hohen Block 100 m nördlich; 2-m-Zellen.
        let step = 2.0 / 111_195.0;
        let tile = |west: f64| CanopyGrid {
            south_deg: 46.5 + 100.0 / 111_195.0,
            west_deg: west,
            step_lat_deg: step,
            step_lon_deg: step / 46.5_f64.to_radians().cos(),
            rows: 20,
            cols: 20,
            heights: vec![30; 400],
            source: source(),
        };
        let (west, east) = (tile(8.0 - 40.0 * step / 46.5_f64.to_radians().cos()), tile(8.0));
        let none = obstacle_mesh(&camera(), &Flat, None, None, &[], 0.13).unwrap();
        assert!(none.surface.is_empty());
        let m = obstacle_mesh(&camera(), &Flat, None, None, &[&west, &east], 0.13).unwrap();
        assert!(
            !m.surface.is_empty() && m.surface.len().is_multiple_of(3),
            "{}",
            m.surface.len()
        );
        let top = m.surface.iter().map(|v| v[1]).fold(f32::MIN, f32::max);
        // Kamera 502 m, Dach 500 + 30 m, Erdkrümmung und Refraktion auf 100 m unter 1 m
        assert!((top - 28.0).abs() < 1.0, "{top}");
        // alle Ecken nördlich der Kamera und innerhalb des Blocks (rund 100 bis 140 m)
        assert!(
            m.surface.iter().all(|v| v[2] > 90.0 && v[2] < 150.0),
            "{:?}",
            m.surface.first()
        );
        // ohne Naht: die Säulen decken beide Kacheln ab (Ost-West-Ausdehnung über 40 m)
        let (lo, hi) = m
            .surface
            .iter()
            .fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v[0]), b.max(v[0])));
        assert!(hi - lo > 60.0, "{lo} {hi}");
    }

    #[test]
    fn rejects_a_bad_refraction_coefficient() {
        assert!(obstacle_mesh(&camera(), &Flat, None, None, &[], 2.0).is_err());
    }
}
