//! Gelände auf dem Telefon (P6 Etappe 4): Kachelliste und Horizont aus einer künstlichen Höhenkachel.
#![allow(missing_docs, clippy::unwrap_used)]

use pp_mobile::terrain;
use serde_json::{json, Value};
use std::fs::File;
use std::path::PathBuf;
use tiff::encoder::{colortype, TiffEncoder};
use tiff::tags::Tag;

/// Kachel 46…47° N, 7…8° E mit 0,001° Raster: Ebene auf 500 m, östlich von 7,6° E eine 1500 m hohe Hochfläche.
fn tile(name: &str) -> PathBuf {
    let (cols, rows) = (1000_u32, 1000_u32);
    let data: Vec<f32> = (0..rows)
        .flat_map(|_| {
            (0..cols).map(|c| {
                if 7.0 + f64::from(c) * 0.001 >= 7.6 {
                    1500.0
                } else {
                    500.0
                }
            })
        })
        .collect();
    let path = std::env::temp_dir().join(format!("pp-mobile-{}-{name}.tif", std::process::id()));
    let mut enc = TiffEncoder::new(File::create(&path).unwrap()).unwrap();
    let mut img = enc.new_image::<colortype::Gray32Float>(cols, rows).unwrap();
    img.encoder()
        .write_tag(Tag::Unknown(33550), &[0.001_f64, 0.001, 0.0][..])
        .unwrap();
    img.encoder()
        .write_tag(Tag::Unknown(33922), &[0.0_f64, 0.0, 0.0, 7.0, 47.0, 0.0][..])
        .unwrap();
    img.encoder()
        .write_tag(
            Tag::Unknown(34735),
            &[1_u16, 1, 0, 2, 1025, 0, 1, 2, 2048, 0, 1, 4326][..],
        )
        .unwrap();
    img.write_data(&data).unwrap();
    path
}

fn ask(v: Value) -> Result<Value, pp_mobile::MobileError> {
    terrain(&v.to_string()).map(|s| serde_json::from_str(&s).unwrap())
}

#[test]
fn the_tiles_of_the_surroundings_are_listed_with_the_home_tile_first() {
    let r = ask(json!({"op":"tiles","latitudeDeg":46.95,"longitudeDeg":7.45,"radiusM":60000.0})).unwrap();
    let names: Vec<&str> = r["tiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(names.len(), 6);
    assert_eq!(names[0], "Copernicus_DSM_COG_10_N46_00_E007_00_DEM");
    assert!(names.contains(&"Copernicus_DSM_COG_10_N47_00_E008_00_DEM"));
    let url = r["tiles"][0]["url"].as_str().unwrap();
    assert!(url.starts_with("https://copernicus-dem-30m.s3.amazonaws.com/") && url.ends_with("_DEM.tif"));
    let small = ask(json!({"op":"tiles","latitudeDeg":46.5,"longitudeDeg":7.5,"radiusM":20000.0})).unwrap();
    assert_eq!(small["tiles"].as_array().unwrap().len(), 1);
}

#[test]
fn a_plateau_in_the_east_raises_the_horizon_there() {
    let path = tile("plateau");
    let r = ask(
        json!({"op":"horizon","latitudeDeg":46.5,"longitudeDeg":7.5,"radiusM":20000.0,
        "files":[path.to_str().unwrap()]}),
    )
    .unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(r["groundHeightM"], 500.0);
    assert_eq!(r["complete"], true);
    let points = r["points"].as_array().unwrap();
    assert_eq!(points.len(), 721);
    let at = |az: f64| {
        points
            .iter()
            .find(|p| (p[0].as_f64().unwrap() - az).abs() < 1e-6)
            .unwrap()[1]
            .as_f64()
            .unwrap()
    };
    // Kante 0,1° östlich ≈ 7,67 km, 998 m über dem Auge: atan ≈ 7,4°, abzüglich Krümmung.
    assert!((7.0..7.6).contains(&at(90.0)), "Ost: {}", at(90.0));
    // Nach Westen nur Ebene: knapp unter der Waagrechten.
    assert!((-0.2..0.0).contains(&at(270.0)), "West: {}", at(270.0));
}

#[test]
fn missing_data_and_bad_requests_are_named() {
    let path = tile("leer");
    let elsewhere = ask(
        json!({"op":"horizon","latitudeDeg":10.5,"longitudeDeg":10.5,"radiusM":20000.0,
        "files":[path.to_str().unwrap()]}),
    );
    std::fs::remove_file(&path).unwrap();
    assert_eq!(elsewhere.unwrap_err().code, "E_MOBILE_TERRAIN");
    for bad in [
        json!({"op":"tiles","latitudeDeg":85.0,"longitudeDeg":0.0,"radiusM":20000.0}),
        json!({"op":"tiles","latitudeDeg":46.0,"longitudeDeg":7.0,"radiusM":1.0}),
        json!({"op":"download"}),
    ] {
        assert_eq!(ask(bad).unwrap_err().code, "E_MOBILE_REQUEST");
    }
}
