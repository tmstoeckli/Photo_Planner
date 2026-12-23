//! Messung: Dauer von `PackageStore::list` und `swisssurface::near` auf einem echten Paketordner (nur lesen).
//! Aufruf: `list_timing <Ordner> <Breite> <Länge>`.
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let root = std::path::PathBuf::from(&a[1]);
    let (lat, lon): (f64, f64) = (a[2].parse().expect("Breite"), a[3].parse().expect("Länge"));
    // `open` legt nur `.work` an, falls es fehlt; hier existiert der Ordner schon.
    let store = pp_offline::store::PackageStore::open(&root).expect("Speicher");
    for i in 0..3 {
        let t = Instant::now();
        let (list, broken) = store.list();
        println!(
            "Lauf {i}: list() {} Pakete, {} defekt: {:.1} ms",
            list.len(),
            broken.len(),
            t.elapsed().as_secs_f64() * 1000.0
        );
    }
    let t = Instant::now();
    let near = pp_offline::swisssurface::near(&store, lat, lon, 1500.0);
    println!(
        "near(): {} Kacheln: {:.1} ms",
        near.len(),
        t.elapsed().as_secs_f64() * 1000.0
    );
    let t = Instant::now();
    let g = store.get("swisssurface.2646-1163");
    println!("get(): {} {:.1} ms", g.is_some(), t.elapsed().as_secs_f64() * 1000.0);
    horizon_timing(&store, lat, lon);
}

/// Zeit der Silhouette mit den Kacheln um den Ort und dem verzögert geladenen swissALTI3D-Gelände (wie in der App).
pub fn horizon_timing(store: &pp_offline::store::PackageStore, lat: f64, lon: f64) {
    use pp_core::atmosphere::RefractionModel;
    use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
    use pp_core::provenance::DataSourceRef;
    use pp_geo::{lv95_bounds, read_geotiff_lv95, LazyTiles, TileBounds};
    let mut paths = Vec::new();
    let mut bounds = Vec::new();
    for p in store
        .snapshot()
        .installed
        .iter()
        .filter(|p| p.manifest.layers.iter().any(|l| l == "swissdem"))
    {
        for f in &p.manifest.files {
            let path = p.dir.join(&f.path);
            if path.extension().and_then(|e| e.to_str()) != Some("tif") {
                continue;
            }
            if let Ok((s, w, n, e)) = lv95_bounds(std::io::BufReader::new(std::fs::File::open(&path).expect("offen"))) {
                bounds.push(TileBounds {
                    south_deg: s,
                    west_deg: w,
                    north_deg: n,
                    east_deg: e,
                });
                paths.push(path);
            }
        }
    }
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
    let n = bounds.len();
    let lazy = std::sync::Arc::new(LazyTiles::new(
        bounds,
        Box::new(loader),
        100_000_000,
        VerticalReference::Egm2008,
        src(),
        2.0,
    ));
    println!("Gelände: {n} Kacheln im Index");
    let t = Instant::now();
    lazy.prefetch(lat, lon, 60_000.0, 300);
    println!("Gelände vorladen: {:.1} s", t.elapsed().as_secs_f64());
    let t = Instant::now();
    let grids: Vec<_> = pp_offline::swisssurface::near(store, lat, lon, 1500.0)
        .iter()
        .filter_map(|p| pp_offline::swisssurface::load(p).ok())
        .collect();
    println!(
        "Oberflächen-Kacheln lesen: {} Stück, {:.1} ms",
        grids.len(),
        t.elapsed().as_secs_f64() * 1000.0
    );
    let refs: Vec<&pp_geo::obstacles::CanopyGrid> = grids.iter().collect();
    let cam = GeodeticPosition::from_degrees(lat, lon, Height::new(1102.0, VerticalReference::Egm2008).expect("Höhe"))
        .expect("Kamera");
    for i in 0..3 {
        let t = Instant::now();
        let r = pp_geo::obstacles::obstacle_horizon_with_surface(
            &cam,
            lazy.as_ref(),
            None,
            None,
            &refs,
            0.1,
            RefractionModel::default(),
        )
        .expect("Silhouette");
        println!(
            "Silhouette {i}: {:.0} ms, Abdeckung {:.2}",
            t.elapsed().as_secs_f64() * 1000.0,
            r.value.surface.covered_fraction
        );
    }
}
