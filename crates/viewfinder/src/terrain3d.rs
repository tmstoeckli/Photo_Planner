//! Geländegitter für die 3D-Szene (VIS-003, P5 Etappe 2, ADR-0038).
//!
//! Das Gitter liegt in Polarform um den Standort: Ringe (nah im Raster des Höhenmodells, fern mit wachsendem Abstand)
//! mal gleich grosse Azimutschritte. Jede Ecke wird mit derselben Richtungsrechnung wie im Sucher ([`crate::direction_to`]) in
//! Azimut, scheinbare Höhe und Schrägdistanz umgesetzt und daraus in einen kartesischen Rahmen um die Kamera
//! gelegt. Damit verwenden 3D-Szene (Foto- und Präzisionsmodus) und 2D-Sucher dieselben Koordinaten.

use crate::direction_to;
use pp_core::coords::{GeodeticPosition, Height};
use pp_core::{CoreError, CoreResult};
use pp_geo::ElevationModel;
use serde::{Deserialize, Serialize};

/// Mittlerer Erdradius [m] für die Verschiebung der Gitterpunkte (nur Probenlage; die Richtung rechnet der Kern genau).
const EARTH_RADIUS_M: f64 = 6_371_008.8;
/// Kleinster Ringabstand [m].
pub const NEAREST_RING_M: f64 = 40.0;
/// Grenzen der Gittergrösse.
pub const MAX_RINGS: usize = 400;
/// Grenzen der Azimutschritte.
pub const MAX_AZIMUTH_STEPS: usize = 1440;
/// Grösster Radius [m].
pub const MAX_RADIUS_M: f64 = 100_000.0;

/// Wahl des Gitters.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerrainMeshOptions {
    /// Radius [m], 1000 bis 100000.
    pub radius_m: f64,
    /// Anzahl Ringe (4 bis 400).
    pub rings: usize,
    /// Anzahl Azimutschritte (12 bis 1440).
    pub azimuth_steps: usize,
    /// Refraktionskoeffizient des Geländes (wie im Sucher).
    pub refraction_k: f64,
}

impl Default for TerrainMeshOptions {
    fn default() -> Self {
        Self {
            radius_m: 20_000.0,
            rings: 200,
            azimuth_steps: 1440,
            refraction_k: 0.13,
        }
    }
}

/// Geländegitter. Ecke `(ring, schritt)` steht bei `positions[3 · (ring · azimuth_steps + schritt)..][..3]`.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainMesh {
    /// Anzahl Ringe.
    pub rings: usize,
    /// Anzahl Azimutschritte (der letzte schliesst an den ersten an).
    pub azimuth_steps: usize,
    /// Horizontale Abstände der Ringe [m].
    pub ring_distance_m: Vec<f64>,
    /// Lagen als (Ost, oben, Nord) [m] relativ zur Kamera, im Rahmen der scheinbaren Richtung; `NaN` = keine Höhendaten.
    pub positions: Vec<f32>,
    /// Anzahl Ecken ohne Höhendaten.
    pub missing: usize,
    /// (Breite, Länge) [°] jeder Ecke in derselben Reihenfolge, für das Luftbild auf dem Gelände.
    pub geo_deg: Vec<f32>,
}

/// Ringabstände von [`NEAREST_RING_M`] bis `radius_m` in `n` Ringen. Der Schritt ist `max(base_m, g · Abstand)`: nah im
/// Raster des Höhenmodells (feiner trägt keine Information), fern wachsend; `g` ergibt sich aus Ringzahl und Radius.
/// Reichen die Ringe für das Raster bis zum Rand, sind sie gleichmässig verteilt.
fn ring_distances(n: usize, radius_m: f64, base_m: f64) -> Vec<f64> {
    let steps = n - 1;
    let uniform = (radius_m - NEAREST_RING_M) / steps as f64;
    let base = base_m.min(uniform);
    let walk = |g: f64| (0..steps).fold(NEAREST_RING_M, |d, _| d + base.max(g * d));
    let (mut low, mut high) = (0.0, radius_m / NEAREST_RING_M);
    for _ in 0..100 {
        let mid = 0.5 * (low + high);
        if walk(mid) < radius_m {
            low = mid;
        } else {
            high = mid;
        }
    }
    let mut d = NEAREST_RING_M;
    let mut out = vec![d];
    for _ in 0..steps {
        d += base.max(low * d);
        out.push(d);
    }
    out[steps] = radius_m;
    out
}

/// Grösste Zahl Bodenpunkte entlang einer Linie.
pub const MAX_PATH_POINTS: usize = 4_000;

/// Bodenpunkte entlang einer Linie (Breite, Länge) für die Kamerafahrt, höchstens `spacing_m` auseinander, im selben
/// Rahmen wie das Gitter (Ost, oben, Nord). Punkte ohne Höhendaten entfallen.
pub fn path_points(
    camera: &GeodeticPosition,
    dem: &dyn ElevationModel,
    line: &[(f64, f64)],
    spacing_m: f64,
    refraction_k: f64,
) -> CoreResult<Vec<f32>> {
    let bad = |field: &'static str, reason: &'static str| CoreError::ValueOutOfRange { field, reason };
    if line.len() < 2 || line.len() > 500 {
        return Err(bad("line", "zulässig: 2 bis 500 Punkte"));
    }
    if !(1.0..=1_000.0).contains(&spacing_m) || !(-1.0..=1.0).contains(&refraction_k) {
        return Err(bad("spacingM", "zulässig: 1 m bis 1000 m"));
    }
    let metres = |a: (f64, f64), b: (f64, f64)| {
        let dy = (b.0 - a.0).to_radians() * EARTH_RADIUS_M;
        let dx = (b.1 - a.1).to_radians() * EARTH_RADIUS_M * a.0.to_radians().cos();
        dx.hypot(dy)
    };
    let total: f64 = line.windows(2).map(|w| metres(w[0], w[1])).sum();
    // Lange Linien gröber abtasten, damit die Zahl der Punkte begrenzt bleibt.
    let step = spacing_m.max(total / (MAX_PATH_POINTS - line.len()) as f64);
    let mut ground = vec![line[0]];
    for w in line.windows(2) {
        let parts = (metres(w[0], w[1]) / step).ceil().max(1.0) as usize;
        for i in 1..=parts {
            let t = i as f64 / parts as f64;
            ground.push((w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t));
        }
    }
    let mut out = Vec::with_capacity(3 * ground.len());
    for (lat, lon) in ground {
        if let Some(h) = dem.elevation_m(lat, lon)? {
            let p = GeodeticPosition::from_degrees(lat, lon, Height::new(h, dem.vertical_reference())?)?;
            let (az, el, range) = direction_to(camera, &p, refraction_k);
            let (sa, ca) = az.to_radians().sin_cos();
            let (se, ce) = el.to_radians().sin_cos();
            out.extend([(range * ce * sa) as f32, (range * se) as f32, (range * ce * ca) as f32]);
        }
    }
    Ok(out)
}

/// Baut das Gitter um `camera`.
pub fn terrain_mesh(
    camera: &GeodeticPosition,
    dem: &dyn ElevationModel,
    options: TerrainMeshOptions,
) -> CoreResult<TerrainMesh> {
    let bad = |field: &'static str, reason: &'static str| CoreError::ValueOutOfRange { field, reason };
    if !options.radius_m.is_finite() || !(1_000.0..=MAX_RADIUS_M).contains(&options.radius_m) {
        return Err(bad("radiusM", "zulässig: 1000 m bis 100000 m"));
    }
    if !(4..=MAX_RINGS).contains(&options.rings) {
        return Err(bad("rings", "zulässig: 4 bis 400"));
    }
    if !(12..=MAX_AZIMUTH_STEPS).contains(&options.azimuth_steps) {
        return Err(bad("azimuthSteps", "zulässig: 12 bis 1440"));
    }
    if !options.refraction_k.is_finite() || !(-1.0..=1.0).contains(&options.refraction_k) {
        return Err(bad("refractionK", "zulässig: −1 bis 1"));
    }
    let lat0 = camera.latitude().degrees();
    let lon0 = camera.longitude().degrees();
    let cos_lat = lat0.to_radians().cos().max(1e-6);
    let reference = dem.vertical_reference();

    let base_m = dem.ground_spacing_m().clamp(10.0, 200.0);
    let ring_distance_m = ring_distances(options.rings, options.radius_m, base_m);
    let mut positions = Vec::with_capacity(options.rings * options.azimuth_steps * 3);
    let mut geo_deg = Vec::with_capacity(options.rings * options.azimuth_steps * 2);
    let mut missing = 0;
    for &d in &ring_distance_m {
        for j in 0..options.azimuth_steps {
            let az = 360.0 * j as f64 / options.azimuth_steps as f64;
            let (s, c) = az.to_radians().sin_cos();
            let lat = lat0 + (d * c / EARTH_RADIUS_M).to_degrees();
            let lon = lon0 + (d * s / (EARTH_RADIUS_M * cos_lat)).to_degrees();
            geo_deg.extend([lat as f32, lon as f32]);
            match dem.elevation_m(lat, lon)? {
                Some(h) => {
                    let p = GeodeticPosition::from_degrees(lat, lon, Height::new(h, reference)?)?;
                    let (az_t, el_t, range) = direction_to(camera, &p, options.refraction_k);
                    let (sa, ca) = az_t.to_radians().sin_cos();
                    let (se, ce) = el_t.to_radians().sin_cos();
                    positions.push((range * ce * sa) as f32);
                    positions.push((range * se) as f32);
                    positions.push((range * ce * ca) as f32);
                }
                None => {
                    missing += 1;
                    positions.extend([f32::NAN; 3]);
                }
            }
        }
    }
    Ok(TerrainMesh {
        rings: options.rings,
        azimuth_steps: options.azimuth_steps,
        ring_distance_m,
        positions,
        missing,
        geo_deg,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pp_core::coords::VerticalReference;
    use pp_core::provenance::DataSourceRef;

    /// Ebene auf konstanter Höhe, ausser einem Streifen nördlich von 46,55° (Berg) und einem Loch im Osten.
    struct Synthetic;
    impl ElevationModel for Synthetic {
        fn elevation_m(&self, lat: f64, lon: f64) -> CoreResult<Option<f64>> {
            if lon > 8.2 {
                return Ok(None);
            }
            Ok(Some(if lat > 46.55 { 1_500.0 } else { 500.0 }))
        }
        fn vertical_reference(&self) -> VerticalReference {
            VerticalReference::EllipsoidWgs84
        }
        fn ground_spacing_m(&self) -> f64 {
            30.0
        }
        fn source(&self) -> DataSourceRef {
            DataSourceRef {
                id: "synthetic-test-data".into(),
                version: "terrain3d".into(),
            }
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

    fn vertex(m: &TerrainMesh, ring: usize, step: usize) -> [f32; 3] {
        let i = 3 * (ring * m.azimuth_steps + step);
        [m.positions[i], m.positions[i + 1], m.positions[i + 2]]
    }

    /// Nah liegen die Ringe im Raster des Höhenmodells (30 m), fern wachsen die Abstände gleichmässig bis zum Radius.
    #[test]
    fn rings_follow_the_dem_near_and_grow_far() {
        let d = ring_distances(200, 20_000.0, 30.0);
        assert_eq!(d.len(), 200);
        assert!((d[0] - NEAREST_RING_M).abs() < 1e-9 && (d[199] - 20_000.0).abs() < 1e-9);
        assert!((d[1] - d[0] - 30.0).abs() < 1e-9 && (d[20] - d[19] - 30.0).abs() < 1e-9);
        assert!(d.windows(2).all(|w| w[1] - w[0] >= 30.0 - 1e-6));
        let ratio = d[198] / d[197];
        assert!((d[150] / d[149] - ratio).abs() < 1e-9 && ratio > 1.0 && ratio < 1.03);
        // Genug Ringe für das Raster: gleichmässig verteilt.
        let even = ring_distances(400, 5_000.0, 30.0);
        assert!((even[1] - even[0] - (even[399] - even[398])).abs() < 1e-6);
    }

    /// Jede Ecke liegt genau dort, wo der Sucher die Richtung rechnet: Azimut, scheinbare Höhe und Distanz stimmen.
    #[test]
    fn vertices_follow_the_viewfinder_directions() {
        let opt = TerrainMeshOptions {
            radius_m: 8_000.0,
            rings: 30,
            azimuth_steps: 72,
            refraction_k: 0.13,
        };
        let m = terrain_mesh(&camera(), &Synthetic, opt).unwrap();
        // Schritt 18 = 90° (Ost, Gelände unverändert 500 m), Ring 20.
        let v = vertex(&m, 20, 18);
        let (az, el) = (
            f64::from(v[0]).atan2(f64::from(v[2])).to_degrees(),
            f64::from(v[1])
                .atan2(f64::from(v[0]).hypot(f64::from(v[2])))
                .to_degrees(),
        );
        let d = m.ring_distance_m[20];
        let p = GeodeticPosition::from_degrees(
            46.5 + 0.0,
            8.0 + (d / (EARTH_RADIUS_M * 46.5_f64.to_radians().cos())).to_degrees(),
            Height::new(500.0, VerticalReference::EllipsoidWgs84).unwrap(),
        )
        .unwrap();
        let (az2, el2, _) = direction_to(&camera(), &p, 0.13);
        assert!((az - az2).abs() < 1e-3, "{az} {az2}");
        assert!((el - el2).abs() < 1e-3, "{el} {el2}");
        // Ebene unter der Kamera (2 m tiefer) sinkt mit der Erdkrümmung: Höhenwinkel < 0.
        assert!(el < 0.0);
    }

    /// Der Berg im Norden (1000 m über der Ebene) erscheint dort, nicht anderswo, und ragt über den Horizont.
    #[test]
    fn the_mountain_stands_where_the_terrain_is() {
        let m = terrain_mesh(
            &camera(),
            &Synthetic,
            TerrainMeshOptions {
                radius_m: 20_000.0,
                rings: 60,
                azimuth_steps: 360,
                refraction_k: 0.13,
            },
        )
        .unwrap();
        // Ring in rund 15 km: Norden (Schritt 0) liegt im Berg, Süden (Schritt 180) nicht.
        let ring = (0..m.rings)
            .min_by(|&a, &b| {
                (m.ring_distance_m[a] - 15_000.0)
                    .abs()
                    .total_cmp(&(m.ring_distance_m[b] - 15_000.0).abs())
            })
            .unwrap();
        let north = vertex(&m, ring, 0);
        let south = vertex(&m, ring, 180);
        assert!(north[1] > 800.0, "{north:?}");
        assert!(south[1] < 0.0, "{south:?}");
        assert!(north[2] > 14_000.0 && north[0].abs() < 50.0);
        assert!(south[2] < -14_000.0);
    }

    /// Zu jeder Ecke gehört ihre Lage am Boden: Norden bei grösserer Breite, Osten bei grösserer Länge.
    #[test]
    fn every_vertex_has_its_ground_position() {
        let m = terrain_mesh(
            &camera(),
            &Synthetic,
            TerrainMeshOptions {
                radius_m: 10_000.0,
                rings: 10,
                azimuth_steps: 36,
                refraction_k: 0.13,
            },
        )
        .unwrap();
        assert_eq!(m.geo_deg.len(), 2 * m.rings * m.azimuth_steps);
        let geo = |step: usize| {
            let i = 2 * (9 * m.azimuth_steps + step);
            (f64::from(m.geo_deg[i]), f64::from(m.geo_deg[i + 1]))
        };
        let dlat = (10_000.0 / EARTH_RADIUS_M).to_degrees();
        assert!((geo(0).0 - (46.5 + dlat)).abs() < 1e-5 && (geo(0).1 - 8.0).abs() < 1e-5);
        assert!((geo(9).0 - 46.5).abs() < 1e-5 && geo(9).1 > 8.1);
    }

    /// Die Linie wird dicht abgetastet, liegt wie das Gitter und lässt Stellen ohne Höhendaten aus.
    #[test]
    fn path_points_follow_the_ground() {
        let line = [(46.5, 8.0), (46.51, 8.0), (46.51, 8.3)];
        let p = path_points(&camera(), &Synthetic, &line, 50.0, 0.13).unwrap();
        let n = p.len() / 3;
        assert!(n > 200 && n < 400, "{n}");
        // Zweiter Teil endet östlich von 8,2° (ohne Daten): letzter Punkt bei rund 15 km Ost.
        assert!((f64::from(p[p.len() - 3]) - 15_300.0).abs() < 200.0);
        assert!(p[0].abs() < 1.0 && p[2].abs() < 1.0);
        assert!(path_points(&camera(), &Synthetic, &line[..1], 50.0, 0.13).is_err());
    }

    #[test]
    fn missing_data_gives_nan_and_is_counted() {
        let m = terrain_mesh(
            &camera(),
            &Synthetic,
            TerrainMeshOptions {
                radius_m: 30_000.0,
                rings: 50,
                azimuth_steps: 120,
                refraction_k: 0.13,
            },
        )
        .unwrap();
        assert!(m.missing > 0);
        let east_far = vertex(&m, 49, 30);
        assert!(east_far[0].is_nan() && east_far[1].is_nan() && east_far[2].is_nan());
        let nan = m.positions.iter().filter(|v| v.is_nan()).count();
        assert_eq!(nan, 3 * m.missing);
    }

    #[test]
    fn refraction_raises_far_vertices() {
        let flat = |k| {
            terrain_mesh(
                &camera(),
                &Synthetic,
                TerrainMeshOptions {
                    radius_m: 20_000.0,
                    rings: 20,
                    azimuth_steps: 24,
                    refraction_k: k,
                },
            )
            .unwrap()
        };
        let (a, b) = (flat(0.0), flat(0.13));
        assert!(vertex(&b, 19, 12)[1] > vertex(&a, 19, 12)[1]);
    }

    #[test]
    fn rejects_out_of_range_options() {
        let cam = camera();
        let ok = TerrainMeshOptions::default();
        for bad in [
            TerrainMeshOptions { radius_m: 500.0, ..ok },
            TerrainMeshOptions {
                radius_m: f64::NAN,
                ..ok
            },
            TerrainMeshOptions { rings: 3, ..ok },
            TerrainMeshOptions {
                azimuth_steps: 5000,
                ..ok
            },
            TerrainMeshOptions {
                refraction_k: 2.0,
                ..ok
            },
        ] {
            assert!(terrain_mesh(&cam, &Synthetic, bad).is_err());
        }
    }
}
