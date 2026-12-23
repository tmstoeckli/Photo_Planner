//! Messung: Horizontmaske (60 km) über die verzögert geladenen swissALTI3D-Kacheln eines Paketordners, wie in der
//! App (Vorladen, Speichergrenze, Index). Nur lesen. Aufruf: `lazy_scene_timing <Paketordner> <Breite> <Länge>`.
use pp_core::atmosphere::RefractionModel;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::provenance::DataSourceRef;
use pp_geo::{lv95_bounds, read_geotiff_lv95, LazyTiles, TileBounds};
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
    let paths = Arc::new(paths);
    let make = |budget: usize, coarse: Option<(usize, f64)>| {
        let paths = paths.clone();
        let loader = move |i: usize| {
            let f = std::fs::File::open(&paths[i]).map_err(|e| pp_core::CoreError::InvalidContract {
                contract: "GeoTIFF",
                reason: e.to_string(),
            })?;
            read_geotiff_lv95(std::io::BufReader::new(f), VerticalReference::Egm2008, src(), 2.0)
        };
        let l = LazyTiles::new(
            bounds.clone(),
            Box::new(loader),
            budget,
            VerticalReference::Egm2008,
            src(),
            2.0,
        );
        Arc::new(match coarse {
            Some((f, near)) => l.with_coarse(f, near),
            None => l,
        })
    };
    let cam = GeodeticPosition::from_degrees(
        lat,
        lon,
        Height::new(
            a.get(4).map_or(1100.0, |s| s.parse().expect("Höhe")),
            VerticalReference::Egm2008,
        )
        .expect("Höhe"),
    )
    .expect("Kamera");
    let run = |label: &str, lazy: &Arc<LazyTiles>| {
        let t = Instant::now();
        let n = lazy.prefetch(lat, lon, 60_000.0, 800);
        let tp = t.elapsed().as_secs_f64();
        let t = Instant::now();
        let r = pp_geo::horizon_mask(&cam, lazy.as_ref(), 0.1, 60_000.0, RefractionModel::default()).expect("Maske");
        println!(
            "{label}: Vorladen {n} Ladevorgänge {tp:.1} s, Maske {:.2} s, fein im Speicher {}, grob {}",
            t.elapsed().as_secs_f64(),
            lazy.resident(),
            lazy.coarse_resident()
        );
        let cov: Vec<f64> = r.value.points.iter().map(|p| p.coverage_m).collect();
        println!(
            "  Strahlen bis: kleinste {:.0} m, mittlere {:.0} m, grösste {:.0} m",
            cov.iter().cloned().fold(f64::MAX, f64::min),
            cov.iter().sum::<f64>() / cov.len() as f64,
            cov.iter().cloned().fold(0.0, f64::max)
        );
        r.value.points.iter().map(|p| p.elevation_deg).collect::<Vec<f64>>()
    };
    {
        let l = make(300_000_000, None);
        l.prefetch(lat, lon, 60_000.0, 800);
        let mut line = String::new();
        for k in 0..30 {
            let d = f64::from(k) * 100.0;
            let h = pp_geo::ElevationModel::elevation_m(l.as_ref(), lat + d / 111_195.0, lon).expect("ok");
            line.push_str(&format!("{d:.0}:{} ", h.map_or("–".to_string(), |h| format!("{h:.0}"))));
        }
        println!("Nordlinie: {line}");
    }
    let fine = run("nur fein (Budget 300 Mio.)", &make(300_000_000, None));
    let coarse = run(
        "grob ab 5 km (Budget 60 Mio.)",
        &make(
            60_000_000,
            Some((a.get(5).map_or(8, |s| s.parse().expect("Faktor")), 5_000.0)),
        ),
    );
    let _ = (fine, coarse);
    // Direkter Vergleich der Höhen: 60 000 Punkte in 5 bis 40 km Abstand (feine Kachel gegen grobe Fassung)
    let f = make(300_000_000, None);
    let c = make(
        60_000_000,
        Some((a.get(5).map_or(8, |s| s.parse().expect("Faktor")), 5_000.0)),
    );
    f.prefetch(lat, lon, 60_000.0, 800);
    c.prefetch(lat, lon, 60_000.0, 800);
    let mut seed = 7u64;
    let mut rnd = || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let (mut n, mut both, mut lower, mut sum, mut max_up, mut max_down) = (0u32, 0u32, 0u32, 0.0, 0.0_f64, 0.0_f64);
    let mut over20 = 0u32;
    for _ in 0..60_000 {
        let (az, d) = (rnd() * std::f64::consts::TAU, 5_000.0 + rnd() * 35_000.0);
        let (la, lo) = (
            lat + d * az.cos() / 111_195.0,
            lon + d * az.sin() / (111_195.0 * lat.to_radians().cos()),
        );
        let (hf, hc) = (
            pp_geo::ElevationModel::elevation_m(f.as_ref(), la, lo).expect("ok"),
            pp_geo::ElevationModel::elevation_m(c.as_ref(), la, lo).expect("ok"),
        );
        n += 1;
        if let (Some(hf), Some(hc)) = (hf, hc) {
            both += 1;
            let dh = hc - hf;
            sum += dh;
            max_up = max_up.max(dh);
            max_down = max_down.min(dh);
            if dh < -1.0 {
                lower += 1;
            }
            if dh.abs() > 20.0 {
                over20 += 1;
            }
        }
    }
    println!(
        "Höhen {n} Punkte, {both} in beiden: grob − fein Mittel {:.2} m, höchster Zuschlag {max_up:.1} m, grösste Absenkung {max_down:.1} m, tiefer als fein um mehr als 1 m: {lower}, Betrag über 20 m: {over20}",
        sum / f64::from(both)
    );
}
