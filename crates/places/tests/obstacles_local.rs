//! TER-004 mit echten Daten, falls lokal vorhanden (nicht im Repository): Grundkarten-Auszug
//! (`data/offline-test/protomaps.basemap.*`), ETH-Vegetationshöhe (`data/canopy/canopy-interlaken.bin`) und
//! Copernicus-Kacheln (`data/dem/`). Ohne Dateien wird der Test übersprungen.
//!
//! Plausibilität (kein unabhängiger Sollwert, die Geometrie prüft `pp-geo/tests/obstacles_reference.rs`):
//! Auf der Höhematte in Interlaken stehen Hotels im Umkreis; die Ebenen sind abgedeckt und liefern Kanten.
#![allow(missing_docs)]

use pp_core::atmosphere::RefractionModel;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::provenance::DataSourceRef;
use pp_geo::obstacles::{obstacle_horizon, CanopyGrid, Coverage, BUILDING_RADIUS_M};
use pp_geo::{read_geotiff, DemSet, ElevationModel};
use pp_offline::BBox;
use pp_places::buildings::load_buildings;
use pp_places::Source;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

fn dem() -> Option<DemSet> {
    let mut set = DemSet::new();
    for name in [
        "Copernicus_DSM_COG_10_N46_00_E007_00_DEM.tif",
        "Copernicus_DSM_COG_10_N46_00_E008_00_DEM.tif",
    ] {
        let p = root().join("dem").join(name);
        if !p.exists() {
            println!("übersprungen: {name} fehlt");
            return None;
        }
        let g = read_geotiff(
            std::io::BufReader::new(std::fs::File::open(p).expect("Datei")),
            VerticalReference::Egm2008,
            DataSourceRef {
                id: "copernicus-dem".into(),
                version: "GLO-30 (lokale Testkopie)".into(),
            },
        )
        .expect("Kachel");
        set.add(g).expect("passt");
    }
    Some(set)
}

fn basemap() -> Option<Source> {
    let dir = std::fs::read_dir(root().join("offline-test"))
        .ok()?
        .filter_map(Result::ok)
        .find(|e| e.file_name().to_string_lossy().starts_with("protomaps.basemap."))?;
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.path().join("manifest.json")).ok()?).ok()?;
    let b = &manifest["region"]["bbox"];
    Some(Source {
        package_id: manifest["id"].as_str()?.into(),
        bbox: BBox {
            min_latitude_deg: b["minLatitudeDeg"].as_f64()?,
            min_longitude_deg: b["minLongitudeDeg"].as_f64()?,
            max_latitude_deg: b["maxLatitudeDeg"].as_f64()?,
            max_longitude_deg: b["maxLongitudeDeg"].as_f64()?,
        },
        max_zoom: manifest["maxZoom"].as_u64()? as u8,
        path: dir.path().join("basemap.pmtiles"),
    })
}

#[test]
fn interlaken_hoehematte_with_real_data() {
    let (Some(dem), Some(map)) = (dem(), basemap()) else {
        println!("übersprungen: Testdaten fehlen");
        return;
    };
    let Ok(bytes) = std::fs::read(root().join("canopy/canopy-interlaken.bin")) else {
        println!("übersprungen: data/canopy/canopy-interlaken.bin fehlt");
        return;
    };
    let grid = CanopyGrid::from_bytes(
        &bytes,
        DataSourceRef {
            id: "eth-canopy-height".into(),
            version: "lokale Testkopie".into(),
        },
    )
    .expect("Raster");
    let (lat, lon) = (46.6855, 7.8590);
    let t = std::time::Instant::now();
    let (layer, problems) = load_buildings(std::slice::from_ref(&map), lat, lon, BUILDING_RADIUS_M);
    assert!(problems.is_empty(), "{problems:?}");
    let layer = layer.expect("Gebäude");
    let ground = dem.elevation_m(lat, lon).expect("ok").expect("Höhe");
    let cam = GeodeticPosition::from_degrees(
        lat,
        lon,
        Height::new(ground + 1.6, VerticalReference::Egm2008).expect("h"),
    )
    .expect("Ort");
    let h = obstacle_horizon(&cam, &dem, Some(&layer), Some(&grid), 0.1, RefractionModel::default()).expect("Horizont");
    let ms = t.elapsed().as_millis();
    let v = &h.value;
    println!(
        "Gebäude {} (geschätzt {}), Abdeckung {:?}; Bewuchs {} Zellen, {:?} {:.3}; {ms} ms",
        v.buildings.objects,
        v.buildings.estimated,
        v.buildings.coverage,
        v.vegetation.objects,
        v.vegetation.coverage,
        v.vegetation.covered_fraction
    );
    assert!(v.buildings.objects > 200, "{}", v.buildings.objects);
    assert_eq!(v.buildings.coverage, Coverage::Complete);
    assert!(v.vegetation.objects > 1000);
    assert_ne!(v.vegetation.coverage, Coverage::None);
    assert!(v.buildings.points.iter().filter(|p| p.elevation_deg > -89.0).count() > 1000);
    assert!(v.statement.contains("nicht garantiert") || v.statement.contains("soweit die Daten reichen"));
    assert!(ms < 5_000, "zu langsam: {ms} ms");
}
