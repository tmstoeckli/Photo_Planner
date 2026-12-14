//! Prüfung mit echten Copernicus-DEM-Kacheln, falls lokal vorhanden (`data/dem/`, nicht im Repository).
//!
//! Ohne Dateien wird der Test übersprungen (Meldung auf stdout). Bezug: ADR-0010, TER-001.
//! Sollwert: Eiger-Gipfel 3967 m ü. M. (swisstopo, LN02). Ein 30-m-Oberflächenmodell glättet Gipfel;
//! LN02 und EGM2008 unterscheiden sich im Berner Oberland um weniger als 1 m. Toleranz daher −60 m / +15 m.

use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::provenance::DataSourceRef;
use pp_geo::{horizon_profile, line_of_sight, read_geotiff, DemSet, ElevationModel, LineOfSightSettings};
use std::path::PathBuf;

fn tile(name: &str) -> Option<PathBuf> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/dem")
        .join(name);
    p.exists().then_some(p)
}

fn load() -> Option<DemSet> {
    let mut set = DemSet::new();
    for name in [
        "Copernicus_DSM_COG_10_N46_00_E007_00_DEM.tif",
        "Copernicus_DSM_COG_10_N46_00_E008_00_DEM.tif",
    ] {
        let Some(path) = tile(name) else {
            println!("übersprungen: {name} fehlt in data/dem/");
            return None;
        };
        let file = std::io::BufReader::new(std::fs::File::open(path).expect("Datei"));
        let grid = read_geotiff(
            file,
            VerticalReference::Egm2008,
            DataSourceRef {
                id: "copernicus-dem".into(),
                version: "GLO-30 (lokale Testkopie)".into(),
            },
        )
        .expect("Kachel lesbar");
        set.add(grid).expect("Kachel passt");
    }
    Some(set)
}

#[test]
fn eiger_summit_height_and_view_from_maennlichen() {
    let Some(dem) = load() else { return };

    // Höchster Punkt im Umkreis von ~150 m um den Eiger-Gipfel (46,5776° N, 8,0053° E).
    let mut max: f64 = f64::MIN;
    for dy in -5..=5 {
        for dx in -5..=5 {
            let lat = 46.5776 + f64::from(dy) * 0.000_15;
            let lon = 8.0053 + f64::from(dx) * 0.000_2;
            if let Some(h) = dem.elevation_m(lat, lon).expect("ok") {
                max = max.max(h);
            }
        }
    }
    println!("Eiger, höchster DEM-Wert: {max:.1} m");
    assert!((3_907.0..=3_982.0).contains(&max), "{max}");

    // Kachelgrenze 8,0° E: kein Loch zwischen den Kacheln.
    for lat in [46.3, 46.5, 46.7] {
        assert!(dem.elevation_m(lat, 7.999_9).expect("ok").is_some());
        assert!(dem.elevation_m(lat, 7.999_99).expect("ok").is_some());
    }

    // Sicht vom Männlichen (Gipfel ≈ 2343 m) zum Eiger-Gipfel: freie Sicht erwartet.
    let h = |lat, lon, extra| {
        GeodeticPosition::from_degrees(
            lat,
            lon,
            Height::new(
                dem.elevation_m(lat, lon).expect("ok").expect("Daten") + extra,
                VerticalReference::Egm2008,
            )
            .expect("Höhe"),
        )
        .expect("Position")
    };
    let camera = h(46.6122, 7.9416, 1.6);
    let target = h(46.5776, 8.0053, 0.0);
    let los = line_of_sight(&camera, &target, &dem, LineOfSightSettings::default()).expect("Rechnung");
    println!(
        "Männlichen → Eiger: {:.0} m, Azimut {:.2}°, Höhenwinkel {:.2}°, sichtbar {}",
        los.value.distance_m, los.value.azimuth_deg, los.value.elevation_apparent_deg, los.value.visible
    );
    // Ohne Zielzone wäre der Gipfel sich selbst im Weg: das Raster neben dem Zielpunkt liegt höher.
    assert!(los.value.target_zone_m > 40.0 && los.value.target_zone_m < 80.0);
    assert!(
        los.value.visible,
        "kleinste Freiheit {:.1} m",
        los.value.min_clearance_m
    );
    assert!((115.0..135.0).contains(&los.value.azimuth_deg));

    // Horizont in Richtung Eiger: der Gipfel bildet dort die Geländekante.
    let az = los.value.azimuth_deg;
    let hz = horizon_profile(&camera, &dem, az, az, 1.0, 40_000.0, 0.13).expect("Horizont");
    let edge = hz.value.points[0];
    println!(
        "Horizont bei {az:.2}°: {:.3}° in {:.0} m (Ziel {:.3}°)",
        edge.elevation_deg, edge.distance_m, los.value.elevation_apparent_deg
    );
    assert!((edge.elevation_deg - los.value.elevation_apparent_deg).abs() < 0.3);
    assert!((edge.distance_m - los.value.distance_m).abs() < 300.0);
}
