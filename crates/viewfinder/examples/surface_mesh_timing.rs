//! Messung: Zeit und Grösse der Oberflächen-Säulen der 3D-Szene mit einer künstlichen, dicht bebauten Fläche
//! (Zufallshöhen 0–40 m in Blöcken zu 20 m) über 2,4 × 2,4 km zu 2 m. Ohne echte Daten: nur Grössenordnung.
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::provenance::DataSourceRef;
use pp_geo::obstacles::CanopyGrid;
use pp_geo::ElevationModel;
use pp_viewfinder::obstacle3d::obstacle_mesh;
use std::time::Instant;

struct Flat;
impl ElevationModel for Flat {
    fn elevation_m(&self, _: f64, _: f64) -> pp_core::CoreResult<Option<f64>> {
        Ok(Some(500.0))
    }
    fn vertical_reference(&self) -> VerticalReference {
        VerticalReference::EllipsoidWgs84
    }
    fn ground_spacing_m(&self) -> f64 {
        2.0
    }
    fn source(&self) -> DataSourceRef {
        DataSourceRef {
            id: "synthetic-test-data".into(),
            version: "timing".into(),
        }
    }
}

fn main() {
    let step = 2.0 / 111_195.0;
    let cos = 46.5_f64.to_radians().cos();
    let n = 1200usize;
    let mut seed = 12_345u32;
    let mut block = vec![0u8; (n / 10) * (n / 10)];
    for b in &mut block {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        *b = ((seed >> 24) % 41) as u8;
    }
    let heights: Vec<u8> = (0..n * n)
        .map(|i| block[(i / n / 10) * (n / 10) + (i % n) / 10])
        .collect();
    let g = CanopyGrid {
        south_deg: 46.5 - 1200.0 / 111_195.0,
        west_deg: 8.0 - 1200.0 / 111_195.0 / cos,
        step_lat_deg: step,
        step_lon_deg: step / cos,
        rows: n,
        cols: n,
        heights,
        source: DataSourceRef {
            id: "synthetic-test-data".into(),
            version: "timing".into(),
        },
    };
    let camera = GeodeticPosition::from_degrees(
        46.5,
        8.0,
        Height::new(502.0, VerticalReference::EllipsoidWgs84).expect("Höhe"),
    )
    .expect("Ort");
    for i in 0..3 {
        let t = Instant::now();
        let m = obstacle_mesh(&camera, &Flat, None, None, &[&g], 0.13).expect("Netz");
        println!(
            "Lauf {i}: {:.0} ms, {} Ecken = {:.1} MB",
            t.elapsed().as_secs_f64() * 1000.0,
            m.surface.len(),
            m.surface.len() as f64 * 12.0 / 1e6
        );
    }
}
