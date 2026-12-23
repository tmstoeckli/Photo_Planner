//! Messung: Horizontmaske (60 km) über die verzögert geladenen swissALTI3D-Kacheln eines Paketordners, wie in der
//! App (Vorladen, Speichergrenze, Index). Nur lesen. Aufruf: `lazy_scene_timing <Paketordner> <Breite> <Länge>`.
use pp_core::atmosphere::RefractionModel;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::provenance::DataSourceRef;
use pp_geo::{lv95_bounds, read_geotiff_lv95, ElevationModel, LazyTiles, TileBounds};
use std::sync::Arc;
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let root = std::path::PathBuf::from(&a[1]);
    let (lat, lon): (f64, f64) = (a[2].parse().expect("Breite"), a[3].parse().expect("Länge"));
    let mut files = Vec::new();
    for d in std::fs::read_dir(&root).expect("Ordner").filter_map(Result::ok) {
        if !d.file_name().to_string_lossy().starts_with("swissalti3d.") {
            continue;
        }
        for f in std::fs::read_dir(d.path()).expect("Paket").filter_map(Result::ok) {
            if f.path().extension().and_then(|e| e.to_str()) == Some("tif") {
                files.push(f.path());
            }
        }
    }
    files.sort();
    let t = Instant::now();
    let mut bounds = Vec::new();
    let mut paths = Vec::new();
    for p in files {
        if let Ok((s, w, n, e)) = lv95_bounds(std::io::BufReader::new(std::fs::File::open(&p).expect("offen"))) {
            bounds.push(TileBounds {
                south_deg: s,
                west_deg: w,
                north_deg: n,
                east_deg: e,
            });
            paths.push(p);
        }
    }
    println!("Index: {} Kacheln in {:.1} s", paths.len(), t.elapsed().as_secs_f64());
    let src = || DataSourceRef {
        id: "swisstopo-geodata".into(),
        version: "probe".into(),
    };
    let loader = move |i: usize| {
        let f = std::fs::File::open(&paths[i]).map_err(|e| pp_core::CoreError::InvalidContract {
            contract: "GeoTIFF",
            reason: e.to_string(),
        })?;
        read_geotiff_lv95(std::io::BufReader::new(f), VerticalReference::Egm2008, src(), 2.0)
    };
    let budget: usize = a.get(4).map_or(100_000_000, |s| s.parse().expect("Budget"));
    let lazy = Arc::new(LazyTiles::new(
        bounds,
        Box::new(loader),
        budget,
        VerticalReference::Egm2008,
        src(),
        2.0,
    ));
    let cam = GeodeticPosition::from_degrees(lat, lon, Height::new(1100.0, VerticalReference::Egm2008).expect("Höhe"))
        .expect("Kamera");
    for run in 0..3 {
        let t = Instant::now();
        let n = lazy.prefetch(lat, lon, 60_000.0, 300);
        let tp = t.elapsed().as_secs_f64();
        let t = Instant::now();
        let r = pp_geo::horizon_mask(&cam, lazy.as_ref(), 0.1, 60_000.0, RefractionModel::default()).expect("Maske");
        println!(
            "Lauf {run}: Vorladen {n} Kacheln {tp:.1} s, Maske {:.1} s ({} Punkte), geladen gesamt {}, im Speicher {}",
            t.elapsed().as_secs_f64(),
            r.value.points.len(),
            lazy.loads(),
            lazy.resident()
        );
    }
    let _ = lazy.ground_spacing_m();
}
