//! Lichtverschmutzung (AST-008): Import eines Gebiets aus einem atlasartigen GeoTIFF (30″, Float32, Streifen,
//! PixelIsArea, wie der Falchi-Atlas), Paket lesen, Ort nachschlagen, Gebiet ausserhalb abweisen.
#![allow(missing_docs)]

use pp_offline::lightpollution::{covering, import, load, package_id, LAYER, REGISTER_ID};
use pp_offline::store::PackageStore;
use pp_offline::BBox;
use std::path::{Path, PathBuf};
use tiff::encoder::{colortype, TiffEncoder};
use tiff::tags::Tag;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pp-offline-lp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("tmp");
    d
}

const STEP: f64 = 1.0 / 120.0; // 30″

/// Raster mit 0,1°-Zellen (kein Atlas, z. B. eine andere Datei mit WGS-84-Georeferenz).
fn not_atlas(path: &Path) {
    let file = std::fs::File::create(path).expect("Datei");
    let mut enc = TiffEncoder::new(std::io::BufWriter::new(file)).expect("Encoder");
    let mut img = enc.new_image::<colortype::Gray32Float>(20, 20).expect("Bild");
    img.encoder()
        .write_tag(Tag::Unknown(33550), &[0.1_f64, 0.1, 0.0][..])
        .expect("Tag");
    img.encoder()
        .write_tag(Tag::Unknown(33922), &[0.0_f64, 0.0, 0.0, 7.0, 48.0, 0.0][..])
        .expect("Tag");
    img.encoder()
        .write_tag(
            Tag::Unknown(34735),
            &[1_u16, 1, 0, 2, 1025, 0, 1, 1, 2048, 0, 1, 4326][..],
        )
        .expect("Tag");
    img.write_data(&[500.0_f32; 400]).expect("Daten");
}

/// Atlasausschnitt 45–48° N, 5–11° O in 30″, ein Streifen je 8 Zeilen. Wert = 0,01·Spalte + Zeile/1000 [mcd/m²];
/// eine «Stadt» bei 46,95° N, 7,45° O mit 12 mcd/m².
fn atlas(path: &Path) {
    let (w, h) = (6 * 120_u32, 3 * 120_u32);
    let file = std::fs::File::create(path).expect("Datei");
    let mut enc = TiffEncoder::new(std::io::BufWriter::new(file)).expect("Encoder");
    let mut img = enc.new_image::<colortype::Gray32Float>(w, h).expect("Bild");
    img.rows_per_strip(8).expect("Streifen");
    img.encoder()
        .write_tag(Tag::Unknown(33550), &[STEP, STEP, 0.0][..])
        .expect("Tag");
    img.encoder()
        .write_tag(Tag::Unknown(33922), &[0.0_f64, 0.0, 0.0, 5.0, 48.0, 0.0][..])
        .expect("Tag");
    img.encoder()
        .write_tag(
            Tag::Unknown(34735),
            &[1_u16, 1, 0, 2, 1025, 0, 1, 1, 2048, 0, 1, 4326][..],
        )
        .expect("Tag");
    let city_r = ((48.0 - 46.95) / STEP - 0.5).round() as u32;
    let city_c = ((7.45 - 5.0) / STEP - 0.5).round() as u32;
    let data: Vec<f32> = (0..h)
        .flat_map(|r| {
            (0..w).map(move |c| {
                if r == city_r && c == city_c {
                    12.0
                } else {
                    0.01 * c as f32 / 100.0 + r as f32 / 100_000.0
                }
            })
        })
        .collect();
    img.write_data(&data).expect("Daten");
}

#[test]
fn import_region_and_look_up() {
    let dir = temp("import");
    let src = dir.join("atlas.tif");
    atlas(&src);
    let store = PackageStore::open(dir.join("packages")).expect("Speicher");
    let bbox = BBox {
        min_latitude_deg: 46.5,
        min_longitude_deg: 7.0,
        max_latitude_deg: 47.2,
        max_longitude_deg: 8.0,
    };
    let (p, grid) = import(&store, &src, bbox, "Bern".into(), "2016-06-10T00:00:00Z".into()).expect("Import");
    let m = &p.manifest;
    assert_eq!(m.id, package_id(&bbox));
    assert_eq!(m.layers, [LAYER]);
    assert_eq!(m.licence_register_id, REGISTER_ID);
    assert_eq!(m.label, "Lichtverschmutzung Falchi-Atlas (Bern, NC)");
    assert_eq!(m.resolution_m, Some(928.0));
    // 0,7° × 1° in 30″: 84 × 120 Zellen
    assert_eq!((grid.rows, grid.cols), (84, 120));
    assert!(m.size_bytes < 50_000, "{}", m.size_bytes);
    // Nachschlagen: Stadtzelle und Umgebung
    let found = covering(&store, 46.95, 7.45);
    assert_eq!(found.len(), 1);
    let g = load(&found[0]).expect("Raster");
    assert_eq!(g.sample(46.95, 7.45), Some(12.0));
    let v = g.sample(46.6, 7.9).expect("Wert");
    let c = ((7.9 - 5.0) / STEP - 0.5).round();
    assert!((v - (0.0001 * c)).abs() < 0.01, "{v}");
    assert!(covering(&store, 45.5, 7.45).is_empty(), "ausserhalb des Gebiets");
    // Prüfsummen stimmen
    assert!(store.verify(&m.id).expect("Prüfung").ok);
    // Gebiet ausserhalb des Atlas
    let outside = BBox {
        min_latitude_deg: 10.0,
        min_longitude_deg: 10.0,
        max_latitude_deg: 11.0,
        max_longitude_deg: 11.0,
    };
    let e = import(&store, &src, outside, "x".into(), "2016-06-10T00:00:00Z".into()).expect_err("ausserhalb");
    assert!(e.message.contains("ausserhalb"), "{}", e.message);
    // Anderes Raster (Zellgrösse 0,1°) wird nicht als Atlas angenommen
    not_atlas(&dir.join("hoehe.tif"));
    let e = import(
        &store,
        &dir.join("hoehe.tif"),
        bbox,
        "x".into(),
        "2016-06-10T00:00:00Z".into(),
    )
    .expect_err("kein Atlas");
    assert!(e.message.contains("30″"), "{}", e.message);
    // Keine TIFF-Datei
    std::fs::write(dir.join("kein.tif"), b"nein").expect("Datei");
    assert!(import(
        &store,
        &dir.join("kein.tif"),
        bbox,
        "x".into(),
        "2016-06-10T00:00:00Z".into()
    )
    .is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
