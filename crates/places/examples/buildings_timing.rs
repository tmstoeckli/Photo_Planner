//! Messung: Gebäude aus den Grundkarten und das Bewuchspaket an einem Ort (nur lesen).
//! Aufruf: `buildings_timing <Paketordner> <Breite> <Länge>`.
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let store = pp_offline::store::PackageStore::open(&a[1]).expect("Speicher");
    let (lat, lon): (f64, f64) = (a[2].parse().expect("Breite"), a[3].parse().expect("Länge"));
    let sources: Vec<pp_places::Source> = store
        .snapshot()
        .installed
        .iter()
        .filter(|p| p.manifest.layers.iter().any(|l| l == "basemap"))
        .map(|p| pp_places::Source {
            package_id: p.manifest.id.clone(),
            bbox: p.manifest.region.bbox,
            max_zoom: p.manifest.max_zoom.unwrap_or(14),
            path: p.dir.join("basemap.pmtiles"),
        })
        .collect();
    for i in 0..2 {
        let t = Instant::now();
        let (layer, problems) =
            pp_places::buildings::load_buildings(&sources, lat, lon, pp_geo::obstacles::BUILDING_RADIUS_M);
        println!(
            "Gebäude {i}: {} Grundkarten, {:.0} ms, {} Grundrisse, {} Meldungen",
            sources.len(),
            t.elapsed().as_secs_f64() * 1000.0,
            layer.map_or(0, |l| l.footprints.len()),
            problems.len()
        );
    }
    for p in pp_offline::canopy::covering(&store, lat, lon) {
        let t = Instant::now();
        let g = pp_offline::canopy::load(&p);
        println!(
            "Bewuchs {}: {:.0} ms, ok {}",
            p.manifest.id,
            t.elapsed().as_secs_f64() * 1000.0,
            g.is_ok()
        );
    }
}
