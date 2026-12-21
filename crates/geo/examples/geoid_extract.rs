//! Schneidet aus `us_nga_egm08_25.tif` (PROJ-CDN, «Derived from work by NGA. Public Domain») den Europa-Ausschnitt,
//! den `pp_core::geoid` einbindet: `cargo run -p pp-geo --example geoid_extract -- <Eingabe.tif> <Ausgabe.bin>`.
#![allow(clippy::unwrap_used, clippy::print_stdout)]

use pp_core::geoid::{COLS, EAST_DEG, NORTH_DEG, ROWS, SOUTH_DEG, WEST_DEG};

fn main() {
    let mut args = std::env::args().skip(1);
    let (input, output) = (args.next().unwrap(), args.next().unwrap());
    let file = std::io::BufReader::new(std::fs::File::open(input).unwrap());
    // Halbe Zelle Rand, damit die Randpunkte sicher dazugehören.
    let m = 1.0 / 48.0;
    let w =
        pp_geo::geotiff::read_geotiff_window(file, SOUTH_DEG - m, WEST_DEG - m, NORTH_DEG + m, EAST_DEG + m).unwrap();
    assert_eq!((w.rows, w.cols), (ROWS, COLS));
    assert!((w.south_deg - SOUTH_DEG).abs() < 1e-9 && (w.west_deg - WEST_DEG).abs() < 1e-9);
    let bytes: Vec<u8> = w
        .values
        .iter()
        .flat_map(|&v| {
            assert!(v.is_finite() && v.abs() < 300.0, "{v}");
            ((v * 100.0).round() as i16).to_le_bytes()
        })
        .collect();
    std::fs::write(output, &bytes).unwrap();
    println!("{} Bytes", bytes.len());
}
