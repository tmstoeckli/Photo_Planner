//! Scheibenkontakte am echten Geländehorizont (AST-001), falls Copernicus-Kacheln lokal vorliegen
//! (`data/dem/`, nicht im Repository). Ohne Dateien wird der Test übersprungen.
//!
//! Fall: Mond über dem Eiger vom Männlichen in der Nacht 23./24. Juni 2027 (Planung aus P1 Etappe 2).
//! Erwartet: Oberrand, Mitte und Unterrand erscheinen nacheinander über dem Gelände, in Richtung des
//! Eigers (Azimut ≈ 128,7°) auf ≈ 15,6° Höhe; die Scheibe braucht dafür einige Minuten.
//! Gemessen (2026-12-14): Mond erscheint 23:21 UTC über einem Vorgipfel (Az 122°), verschwindet
//! 23:38 hinter der Eigerflanke und erscheint 23:45 links vom Gipfel (Az 126,7°, 15,1°); Unterrand
//! frei 23:52 UTC (01:52 MESZ).
#![allow(missing_docs)]

use pp_astro::Limb;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::provenance::DataSourceRef;
use pp_core::time::UtcInstant;
use pp_geo::{read_geotiff, DemSet, ElevationModel};
use pp_viewfinder::day_events;
use std::path::PathBuf;

fn load() -> Option<DemSet> {
    let mut set = DemSet::new();
    for name in [
        "Copernicus_DSM_COG_10_N46_00_E007_00_DEM.tif",
        "Copernicus_DSM_COG_10_N46_00_E008_00_DEM.tif",
    ] {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/dem")
            .join(name);
        if !p.exists() {
            println!("übersprungen: {name} fehlt in data/dem/");
            return None;
        }
        let grid = read_geotiff(
            std::io::BufReader::new(std::fs::File::open(p).expect("Datei")),
            VerticalReference::Egm2008,
            DataSourceRef {
                id: "copernicus-dem".into(),
                version: "GLO-30 (lokale Testkopie)".into(),
            },
        )
        .expect("Kachel");
        set.add(grid).expect("passt");
    }
    Some(set)
}

#[test]
fn moon_rises_over_the_eiger_from_maennlichen() {
    let Some(dem) = load() else { return };
    let ground = dem.elevation_m(46.6122, 7.9416).expect("ok").expect("Daten");
    let camera = GeodeticPosition::from_degrees(
        46.6122,
        7.9416,
        Height::new(ground + 1.6, VerticalReference::Egm2008).expect("h"),
    )
    .expect("p");
    let utc = |s: &str| UtcInstant::parse_iso8601(s).expect("utc");
    let r = day_events(
        &camera,
        &dem,
        utc("2027-06-23T20:00:00Z"),
        utc("2027-06-24T04:00:00Z"),
        utc("2027-06-23T23:52:00Z"),
        40_000.0,
        &[],
        pp_core::atmosphere::RefractionModel::Standard,
    )
    .expect("Rechnung")
    .value;
    let moon = r.bodies.iter().find(|b| b.body == "moon").expect("Mond");
    for c in &moon.terrain_contacts {
        println!(
            "{} {:?} {} Az {:.2}° Horizont {:.2}°",
            c.utc.to_iso8601(),
            c.limb,
            if c.rising { "erscheint" } else { "verschwindet" },
            c.azimuth_deg,
            c.horizon_elevation_deg
        );
    }
    let near_eiger: Vec<_> = moon
        .terrain_contacts
        .iter()
        .filter(|c| c.rising && (c.azimuth_deg - 128.7).abs() < 2.5)
        .collect();
    let upper = near_eiger
        .iter()
        .find(|c| c.limb == Limb::Upper)
        .expect("Oberrand erscheint am Eiger");
    let lower = near_eiger
        .iter()
        .find(|c| c.limb == Limb::Lower)
        .expect("Unterrand erscheint am Eiger");
    assert!((14.5..16.5).contains(&upper.horizon_elevation_deg), "{upper:?}");
    let dur = lower.utc.unix_seconds() - upper.utc.unix_seconds();
    assert!((60.0..1_200.0).contains(&dur), "Dauer {dur} s");
    println!(
        "Mond über dem Eiger: Oberrand {} → Unterrand {} ({:.0} s)",
        upper.utc.to_iso8601(),
        lower.utc.to_iso8601(),
        dur
    );
}
