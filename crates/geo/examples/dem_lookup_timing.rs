//! Messung: Kosten von 600 000 Höhenabfragen an einem 2-m-Gitter (swissALTI3D-Kachel). Aufruf: `<alti.tif>`.
use pp_core::coords::VerticalReference;
use pp_core::provenance::DataSourceRef;
use pp_geo::ElevationModel;
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let g = pp_geo::read_geotiff_lv95(
        std::io::BufReader::new(std::fs::File::open(&a[1]).expect("lesbar")),
        VerticalReference::Ln02,
        DataSourceRef {
            id: "swisstopo-geodata".into(),
            version: "probe".into(),
        },
        2.0,
    )
    .expect("einlesen");
    let (s, w, n, e) = g.bounds();
    let t = Instant::now();
    let mut sum = 0.0;
    for i in 0..600_000u32 {
        let f = f64::from(i % 1000) / 1000.0;
        let h = f64::from(i / 1000) / 600.0;
        sum += g
            .elevation_m(s + (n - s) * f, w + (e - w) * h)
            .expect("Höhe")
            .unwrap_or(0.0);
    }
    println!(
        "600000 Abfragen: {:.0} ms (Summe {sum:.0})",
        t.elapsed().as_secs_f64() * 1000.0
    );
}
