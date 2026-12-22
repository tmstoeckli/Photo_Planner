//! Lädt den Testauszug Berner Oberland in `data/offline-test/` (git-ignoriert).
//! `cargo run -p pp-offline --example offline_testdata -- plan|run`
#![allow(missing_docs)]

use pp_offline::jobs::{plan, run, DownloadRequest, HttpNet};
use pp_offline::store::PackageStore;
use pp_offline::BBox;

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "plan".into());
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/offline-test");
    let store = PackageStore::open(&root).expect("Speicher");
    let req = DownloadRequest {
        bbox: BBox {
            min_latitude_deg: 46.45,
            min_longitude_deg: 7.75,
            max_latitude_deg: 46.75,
            max_longitude_deg: 8.15,
        },
        region_name: "Berner Oberland (Test)".into(),
        dem: true,
        basemap: true,
        max_zoom: 14,
        stars: false,
        canopy: false,
        swiss_dem: false,
        swiss_surface: false,
    };
    let t = std::time::Instant::now();
    let p = plan(&store, &HttpNet, req).expect("Plan");
    println!(
        "Plan in {:?}: {} MB laden, {} MB zusätzlich, Hosts {:?}, Build {:?}",
        t.elapsed(),
        p.download_bytes / 1_000_000,
        p.additional_disk_bytes / 1_000_000,
        p.hosts,
        p.build
    );
    for i in &p.items {
        println!(
            "  {:?} {:?} {} – {} KB",
            i.kind,
            i.action,
            i.label,
            i.download_bytes / 1000
        );
    }
    if let Some(b) = &p.basemap_plan {
        println!("  Grundkarte: {} Kacheln, {} Blöcke", b.tiles.len(), b.chunks.len());
    }
    if mode == "run" {
        let t = std::time::Instant::now();
        let r = run(&store, &HttpNet, &p, &|d, tot, ph| {
            eprint!("\r{ph}: {:.1} / {:.1} MB   ", d as f64 / 1e6, tot as f64 / 1e6);
            true
        });
        println!("\nLauf in {:?}: {:?}", t.elapsed(), r);
    }
}
