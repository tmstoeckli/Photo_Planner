//! Entwicklungswerkzeug (P3 Etappe 5): liest das Testgebiet um Interlaken aus der ETH-Vegetationskachel
//! N45E006 per Range-Anfragen und schreibt `data/canopy/canopy-interlaken.bin` (git-ignoriert).
//!
//! Gegenprobe: Für einige Zellen wird der Wert unabhängig mit dem `tiff`-Decoder direkt aus der
//! entfernten Datei gelesen (Kachelindex und Pixellage aus dem Dateikopf selbst gerechnet).
//!
//! `cargo run -p pp-offline --example canopy_extract`

use pp_offline::canopy;
use pp_offline::fetch::{HttpSource, RangeReader, RangeSource};
use pp_offline::BBox;
use std::sync::Arc;
use tiff::decoder::{Decoder, DecodingResult, Limits};

const SIZE: u64 = 407_025_206;

fn main() {
    let b = BBox {
        min_latitude_deg: 46.55,
        min_longitude_deg: 7.70,
        max_latitude_deg: 46.85,
        max_longitude_deg: 8.00,
    };
    let name = canopy::tile_name(45, 6);
    let url = canopy::tile_url(&name);
    let est = canopy::plan_bytes(
        vec![(
            name.clone(),
            Box::new(HttpSource::new(&url)) as Box<dyn RangeSource>,
            SIZE,
        )],
        &b,
    )
    .expect("Prognose");
    println!("Prognose: {est} Bytes");
    let fetched = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let f2 = fetched.clone();
    let grid = canopy::extract(
        vec![(
            name.clone(),
            Box::new(HttpSource::new(&url)) as Box<dyn RangeSource>,
            SIZE,
        )],
        &b,
        Arc::new(move |n| {
            f2.store(n, std::sync::atomic::Ordering::Relaxed);
            true
        }),
    )
    .expect("Auszug");
    println!(
        "geladen: {} Bytes; Raster {} × {} Zellen, Süd {:.6}, West {:.6}",
        fetched.load(std::sync::atomic::Ordering::Relaxed),
        grid.rows,
        grid.cols,
        grid.south_deg,
        grid.west_deg
    );
    let out = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/canopy");
    std::fs::create_dir_all(&out).expect("Ordner");
    std::fs::write(out.join("canopy-interlaken.bin"), grid.to_bytes()).expect("schreiben");

    // Gegenprobe mit dem tiff-Decoder
    let mut dec = Decoder::new(RangeReader::new(HttpSource::new(&url), SIZE))
        .expect("TIFF")
        .with_limits(Limits::unlimited());
    let (cw, ch) = dec.chunk_dimensions();
    let (width, _) = dec.dimensions().expect("Grösse");
    let across = width.div_ceil(cw);
    let mut known = 0;
    for (lat, lon) in [
        (46.6863_f64, 7.8632_f64),
        (46.70, 7.75),
        (46.62, 7.95),
        (46.80, 7.72),
        (46.66, 7.88),
        (46.58, 7.81),
    ] {
        // Kachel N45E006: Nordwestecke 48° N / 6° O, Zelle 1/12000°
        let px = ((lon - 6.0) * 12000.0).floor() as u32;
        let py = ((48.0 - lat) * 12000.0).floor() as u32;
        let idx = (py / ch) * across + px / cw;
        let data = match dec.read_chunk(idx).expect("Teilkachel") {
            DecodingResult::U8(v) => v,
            _ => panic!("kein UInt8"),
        };
        let (dw, _) = dec.chunk_data_dimensions(idx);
        let stride = data.len() / (data.len() / dw as usize).max(1);
        let direct = data[((py % ch) as usize) * stride + (px % cw) as usize];
        let ours = grid.height_at(lat, lon).expect("im Raster");
        println!("{lat:.4} N {lon:.4} O: direkt {direct}, Auszug {ours:?}");
        assert_eq!(ours, (direct != 255).then_some(f64::from(direct)));
        known += 1;
    }
    println!("Gegenprobe: {known} Zellen gleich");
}
