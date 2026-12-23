//! Wandelt die Geoidgitter CHGeo2004 von swisstopo (PROJ-CDN, CC0, «(c) swisstopo») in die Binärdateien, die `pp_core::geoid` einbindet:
//! `cargo run -p pp-geo --example chgeo_extract -- <LN02.tif> <LHN95.tif> <Ausgabeordner>`.
//! Die Gitter sind in ETRS89 (EPSG:4258) angegeben; gelesen werden sie als WGS 84 (Unterschied unter einem Meter, für Geoidgitter unerheblich).
#![allow(clippy::unwrap_used, clippy::print_stdout)]

use pp_core::geoid::{CH_COLS, CH_NORTH_DEG, CH_ROWS, CH_SOUTH_DEG, CH_WEST_DEG};

fn convert(input: &str, output: &std::path::Path) {
    let file = std::io::BufReader::new(std::fs::File::open(input).unwrap());
    // Halbe Zelle Rand, damit die Randpunkte sicher dazugehören.
    let m = 1.0 / 240.0;
    let w = pp_geo::geotiff::read_geotiff_window_etrs89(
        file,
        CH_SOUTH_DEG - m,
        CH_WEST_DEG - m,
        CH_NORTH_DEG + m,
        pp_core::geoid::CH_EAST_DEG + m,
    )
    .unwrap();
    assert_eq!((w.rows, w.cols), (CH_ROWS, CH_COLS));
    assert!((w.south_deg - CH_SOUTH_DEG).abs() < 1e-6 && (w.west_deg - CH_WEST_DEG).abs() < 1e-6);
    assert!((w.step_lat_deg - 1.0 / 120.0).abs() < 1e-9 && (w.step_lon_deg - 1.0 / 120.0).abs() < 1e-9);
    let bytes: Vec<u8> = w
        .values
        .iter()
        .flat_map(|&v| {
            assert!(v.is_finite() && (40.0..60.0).contains(&v), "{v}");
            ((v * 100.0).round() as i16).to_le_bytes()
        })
        .collect();
    std::fs::write(output, &bytes).unwrap();
    println!("{} → {}: {} Bytes", input, output.display(), bytes.len());
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (ln02, lhn95, dir) = (args.next().unwrap(), args.next().unwrap(), args.next().unwrap());
    let dir = std::path::PathBuf::from(dir);
    convert(&ln02, &dir.join("chgeo2004-ln02.bin"));
    convert(&lhn95, &dir.join("chgeo2004-lhn95.bin"));
}
