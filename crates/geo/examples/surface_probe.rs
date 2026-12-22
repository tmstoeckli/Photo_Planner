//! Messung: swissSURFACE3D (0,5 m) minus swissALTI3D (2 m) auf dem 2-m-Gitter einer Kachel.
//! Aufruf: `surface_probe <dsm.tif> <alti.tif>`; liest nur, schreibt nichts.
use pp_core::atmosphere::RefractionModel;
use pp_core::coords::VerticalReference;
use pp_core::coords::{GeodeticPosition, Height};
use pp_core::provenance::DataSourceRef;
use pp_geo::obstacles::{CanopyGrid, CANOPY_NO_DATA};
use pp_geo::ElevationModel;
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let src = || DataSourceRef {
        id: "swisstopo-geodata".into(),
        version: "probe".into(),
    };
    let t = Instant::now();
    let dsm = pp_geo::read_geotiff_lv95(
        std::io::BufReader::new(std::fs::File::open(&a[1]).expect("DSM lesbar")),
        VerticalReference::Ln02,
        src(),
        2.0,
    )
    .expect("DSM einlesen");
    let t_dsm = t.elapsed();
    let alti = pp_geo::read_geotiff_lv95(
        std::io::BufReader::new(std::fs::File::open(&a[2]).expect("ALTI lesbar")),
        VerticalReference::Ln02,
        src(),
        2.0,
    )
    .expect("ALTI einlesen");
    println!(
        "Einlesen DSM {:.2} s, Gitter {:?}/{:?}",
        t_dsm.as_secs_f64(),
        dsm.shape(),
        alti.shape()
    );
    let g = CanopyGrid::above_ground(&dsm, &alti, src()).expect("Höhe über Grund");
    let n = g.heights.len();
    let nodata = g.heights.iter().filter(|h| **h == CANOPY_NO_DATA).count();
    let mut hist = [0usize; 6];
    let mut max = 0u8;
    for h in g.heights.iter().filter(|h| **h != CANOPY_NO_DATA) {
        max = max.max(*h);
        hist[match *h {
            0..=1 => 0,
            2..=4 => 1,
            5..=9 => 2,
            10..=19 => 3,
            20..=39 => 4,
            _ => 5,
        }] += 1;
    }
    println!("Zellen {n}, ohne Daten {nodata}, höchste Höhe über Grund {max} m");
    println!(
        "0-1 m {} | 2-4 m {} | 5-9 m {} | 10-19 m {} | 20-39 m {} | ab 40 m {}",
        hist[0], hist[1], hist[2], hist[3], hist[4], hist[5]
    );

    // Silhouette im 2-m-Raster: Kamera in der Kachelmitte, 2 m über Grund; dieselbe Rechnung wie für den Bewuchs.
    let (s0, w0, n0, e0) = alti.bounds();
    let (lat, lon) = ((s0 + n0) / 2.0, (w0 + e0) / 2.0);
    let ground = alti.elevation_m(lat, lon).expect("Gelände").expect("Höhe");
    let cam = GeodeticPosition::from_degrees(
        lat,
        lon,
        Height::new(ground + 2.0, VerticalReference::Ln02).expect("Höhe"),
    )
    .expect("Kamera");
    let mut best = f64::MAX;
    let mut res = None;
    for _ in 0..5 {
        let t = Instant::now();
        let r = pp_geo::obstacles::obstacle_horizon(&cam, &alti, None, Some(&g), 0.1, RefractionModel::default())
            .expect("Silhouette");
        best = best.min(t.elapsed().as_secs_f64() * 1000.0);
        res = Some(r);
    }
    let v = &res.expect("Ergebnis").value.vegetation;
    println!(
        "Silhouette (Raster 2 m, Umkreis {} m): {best:.0} ms, {} Zellen berücksichtigt, Abdeckung {:.2}",
        v.radius_m, v.objects, v.covered_fraction
    );
}
