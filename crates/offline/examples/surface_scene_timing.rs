//! Messung: Rechenzeit der Ebene «Oberfläche» (Silhouette und Sichtlinie) mit den echten Paketen eines Paketordners.
//! Nur lesen. Aufruf: `surface_scene_timing <Paketordner> <Breite> <Länge> [Radius_m]`; Kamera 2 m über dem Gelände.
use pp_core::atmosphere::RefractionModel;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::provenance::DataSourceRef;
use pp_geo::obstacles::{obstacle_horizon_with_surface, obstacles_on_line_with_surface};
use pp_geo::{lv95_bounds, read_geotiff_lv95, ElevationModel};
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let root = std::path::PathBuf::from(&a[1]);
    let (lat, lon): (f64, f64) = (a[2].parse().expect("Breite"), a[3].parse().expect("Länge"));
    let radius: f64 = a.get(4).map_or(1500.0, |r| r.parse().expect("Radius"));
    let store = pp_offline::store::PackageStore::open(&root).expect("Speicher");
    let t = Instant::now();
    let near = pp_offline::swisssurface::near(&store, lat, lon, radius);
    println!(
        "near(): {} Kacheln: {:.1} ms",
        near.len(),
        t.elapsed().as_secs_f64() * 1000.0
    );
    let t = Instant::now();
    let again = pp_offline::swisssurface::near(&store, lat, lon, radius).len();
    println!(
        "near() zweiter Aufruf: {again} Kacheln: {:.1} ms",
        t.elapsed().as_secs_f64() * 1000.0
    );
    let t = Instant::now();
    let grids: Vec<_> = near
        .iter()
        .map(|p| pp_offline::swisssurface::load(p).expect("Kachel"))
        .collect();
    println!(
        "Laden aller Kacheln von der Platte: {:.0} ms",
        t.elapsed().as_secs_f64() * 1000.0
    );
    let surface: Vec<&_> = grids.iter().collect();
    let source = || DataSourceRef {
        id: "swisstopo-geodata".into(),
        version: "messung".into(),
    };
    // Gelände: die swissALTI3D-Kacheln, deren Gebiet den Ort umfasst.
    let mut dem = None;
    for d in std::fs::read_dir(&root).expect("Ordner").filter_map(Result::ok) {
        if !d.file_name().to_string_lossy().starts_with("swissalti3d.") {
            continue;
        }
        for f in std::fs::read_dir(d.path()).expect("Paket").filter_map(Result::ok) {
            if f.path().extension().and_then(|e| e.to_str()) != Some("tif") {
                continue;
            }
            let open = || std::io::BufReader::new(std::fs::File::open(f.path()).expect("offen"));
            if let Ok((s, w, n, e)) = lv95_bounds(open()) {
                if lat >= s && lat <= n && lon >= w && lon <= e {
                    dem = Some(read_geotiff_lv95(open(), VerticalReference::Ln02, source(), 2.0).expect("Gelände"));
                }
            }
        }
    }
    let dem = dem.expect("keine swissALTI3D-Kachel am Ort");
    let ground = dem.elevation_m(lat, lon).expect("Gelände").expect("Höhe");
    let cam = GeodeticPosition::from_degrees(
        lat,
        lon,
        Height::new(ground + 2.0, VerticalReference::Ln02).expect("Höhe"),
    )
    .expect("Kamera");
    for i in 0..4 {
        let t = Instant::now();
        let r = obstacle_horizon_with_surface(&cam, &dem, None, None, &surface, 0.1, RefractionModel::default())
            .expect("Silhouette");
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let s = &r.value.surface;
        println!(
            "Silhouette Lauf {i}: {ms:.0} ms, Ebene {:?}, Punkte {}, Deckung {:.2}",
            s.coverage,
            s.points.len(),
            s.covered_fraction
        );
    }
    // Sichtlinie: 1,3 km nach Nordosten, auf Höhe der Kamera.
    let (tlat, tlon) = (lat + 0.0083, lon + 0.0120);
    let tground = dem.elevation_m(tlat, tlon).ok().flatten().unwrap_or(ground);
    let target = GeodeticPosition::from_degrees(
        tlat,
        tlon,
        Height::new(tground + 2.0, VerticalReference::Ln02).expect("Höhe"),
    )
    .expect("Ziel");
    for i in 0..4 {
        let t = Instant::now();
        let r = obstacles_on_line_with_surface(&cam, &target, &dem, None, None, &surface, RefractionModel::default())
            .expect("Sichtlinie");
        println!(
            "Sichtlinie Lauf {i}: {:.1} ms, Oberfläche {:?}, bis {:.0} m, blockiert {}",
            t.elapsed().as_secs_f64() * 1000.0,
            r.surface.coverage,
            r.surface.checked_to_m,
            r.surface.blocked.is_some()
        );
    }
}
