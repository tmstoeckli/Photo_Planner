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

/// VIS-001, Referenzlandmarken: Eiger, Mönch und Jungfrau bilden vom Männlichen aus die
/// Geländekante in ihrer Richtung. Gipfel nach Landeskarte (swisstopo), Höhen ü. M.
/// Geprüft wird, dass die Kante im Horizont auf den DEM-Gipfel fällt (Richtung und Distanz).
#[test]
fn landmarks_form_the_horizon_from_maennlichen() {
    let Some(dem) = load() else { return };
    let ground = |lat: f64, lon: f64| dem.elevation_m(lat, lon).expect("ok").expect("Daten");
    let camera = GeodeticPosition::from_degrees(
        46.6122,
        7.9416,
        Height::new(ground(46.6122, 7.9416) + 1.6, VerticalReference::Egm2008).expect("Höhe"),
    )
    .expect("Position");
    for (name, lat, lon, official_m) in [
        ("Eiger", 46.5775, 8.0053, 3967.0),
        ("Mönch", 46.5589, 7.9972, 4107.0),
        ("Jungfrau", 46.5364, 7.9625, 4158.0),
    ] {
        // Höchster DEM-Wert im Umkreis von ≈ 150 m: Lage und Höhe des Gipfels im Modell.
        let mut best = (f64::MIN, lat, lon);
        for dy in -5..=5 {
            for dx in -5..=5 {
                let (la, lo) = (lat + f64::from(dy) * 0.000_15, lon + f64::from(dx) * 0.000_2);
                if let Some(h) = dem.elevation_m(la, lo).expect("ok") {
                    if h > best.0 {
                        best = (h, la, lo);
                    }
                }
            }
        }
        // Copernicus (Radar-Oberflächenmodell) unterschätzt steile Gipfel: gemessen Eiger −14 m,
        // Mönch −11 m, Jungfrau −66 m (GLO-30, geprüft 2026-12-14). Toleranz daher −80 m / +15 m.
        assert!(
            (official_m - 80.0..=official_m + 15.0).contains(&best.0),
            "{name}: DEM {:.1} m",
            best.0
        );
        let summit = GeodeticPosition::from_degrees(
            best.1,
            best.2,
            Height::new(best.0, VerticalReference::Egm2008).expect("Höhe"),
        )
        .expect("Position");
        let m = pp_geo::measure(&camera, &summit, 0.13).expect("Messung").value;
        let hz = horizon_profile(&camera, &dem, m.azimuth_deg, m.azimuth_deg, 1.0, 40_000.0, 0.13).expect("Horizont");
        let edge = hz.value.points[0];
        println!(
            "{name}: DEM {:.1} m (amtlich {official_m} m), Azimut {:.2}°, Gipfel {:.3}°, Horizont {:.3}° in {:.0} m (Gipfel in {:.0} m)",
            best.0, m.azimuth_deg, m.elevation_apparent_deg, edge.elevation_deg, edge.distance_m, m.geodesic_distance_m
        );
        assert!(
            (edge.elevation_deg - m.elevation_apparent_deg).abs() < 0.3,
            "{name}: Horizont weicht ab"
        );
        assert!(
            (edge.distance_m - m.geodesic_distance_m).abs() < 400.0,
            "{name}: Kante liegt nicht am Gipfel"
        );
    }
}

/// TER-003 Referenzgipfel: Eiger, Mönch und Jungfrau in der 360°-Horizontmaske vom Männlichen.
///
/// (a) Verfahren: In Richtung des höchsten DEM-Punkts am Gipfel liegt die Maske nicht unter dessen
///     Höhenwinkel (−0,03°, Abtastung); näheres Gelände darf sie anheben. Exaktheit: Kegeltest in `horizon.rs`. (b) Referenz: Lokales Maximum der Maske in Richtung der amtlichen Gipfelkoordinaten
///     (T-05, swisstopo). Das 30-m-Oberflächenmodell verschiebt scharfe Gipfel um bis zu ≈ 70 m und schneidet
///     sie bis ≈ 70 m ab (gemessen 2026-12-15: Jungfrau 4091,7 m statt 4158 m, 67 m nördlich). Toleranz daher
///     distanzabhängig: seitlich 80 m, Höhe −80 m / +15 m, in Winkel umgerechnet.
#[test]
fn horizon_mask_shows_reference_peaks_from_maennlichen() {
    use pp_core::atmosphere::RefractionModel;
    use pp_core::coords::ecef::geodetic_to_ecef;
    use pp_core::coords::ellipsoid::WGS84;
    use pp_core::coords::enu::ecef_delta_to_enu;
    use pp_geo::horizon_mask;
    let Some(dem) = load() else { return };
    let ground = dem.elevation_m(46.6122, 7.9416).expect("ok").expect("Daten");
    let h_cam = ground + 1.6;
    let camera = GeodeticPosition::from_degrees(
        46.6122,
        7.9416,
        Height::new(h_cam, VerticalReference::Egm2008).expect("h"),
    )
    .expect("p");
    let mask = horizon_mask(&camera, &dem, 0.05, 60_000.0, RefractionModel::Standard)
        .expect("Maske")
        .value;
    assert_eq!(mask.points.len(), 7_200);
    let (lat, lon) = (46.6122_f64.to_radians(), 7.9416_f64.to_radians());
    let o = geodetic_to_ecef(lat, lon, h_cam, &WGS84);
    // (Azimut, Höhenwinkel mit k = 0,13 wie die Maske, horizontale Distanz). Höhen LN02 ≈ EGM2008 (< 1 m).
    let direction = |plat: f64, plon: f64, h: f64| {
        let p = geodetic_to_ecef(plat.to_radians(), plon.to_radians(), h, &WGS84);
        let enu = ecef_delta_to_enu(p - o, lat, lon);
        let horizontal = enu.east.hypot(enu.north);
        let refr = (0.13 * horizontal / (2.0 * 6_367_000.0)).to_degrees();
        (enu.azimuth().degrees(), enu.elevation().degrees() + refr, horizontal)
    };
    let at = |az: f64| {
        let i = (az.rem_euclid(360.0) / mask.step_deg).round() as usize % mask.points.len();
        mask.points[i]
    };
    for (name, plat, plon, h) in [
        ("Eiger", 46.5775, 8.0053, 3967.0),
        ("Mönch", 46.5589, 7.9972, 4107.0),
        ("Jungfrau", 46.5364, 7.9625, 4158.0),
    ] {
        // (a) höchster DEM-Punkt im Umkreis von ≈ 200 m
        let mut dem_top = (f64::MIN, 0.0, 0.0);
        for dy in -20..=20 {
            for dx in -20..=20 {
                let (a, b) = (plat + f64::from(dy) * 0.0001, plon + f64::from(dx) * 0.000_14);
                if let Some(z) = dem.elevation_m(a, b).expect("ok") {
                    if z > dem_top.0 {
                        dem_top = (z, a, b);
                    }
                }
            }
        }
        let (daz, del, _) = direction(dem_top.1, dem_top.2, dem_top.0);
        let m = at(daz);
        // Kein Geländepunkt darf über der Maske liegen (näheres Gelände kann sie höher machen).
        assert!(
            m.elevation_deg >= del - 0.03,
            "{name}: Maske {} unter DEM-Gipfel {del}",
            m.elevation_deg
        );

        // (b) amtlicher Gipfel
        let (az, el, dist) = direction(plat, plon, h);
        let (_, el_lo, _) = direction(plat, plon, h - 80.0);
        let (_, el_hi, _) = direction(plat, plon, h + 15.0);
        let az_tol = (80.0 / dist).to_degrees();
        let top = mask
            .points
            .iter()
            .filter(|p| (p.azimuth_deg - az).abs() <= az_tol)
            .max_by(|a, b| a.elevation_deg.total_cmp(&b.elevation_deg))
            .expect("Punkte");
        println!(
            "{name}: Maske Az {:.2}° / {:.3}° (Band {:?}); amtlich Az {az:.2}° / {el:.3}° ({:.1} km, Toleranz ±{az_tol:.2}°); \
             DEM-Gipfel {:.1} m",
            top.azimuth_deg,
            top.elevation_deg,
            top.elevation_band_deg,
            dist / 1000.0,
            dem_top.0
        );
        assert!(
            (el_lo..=el_hi).contains(&top.elevation_deg),
            "{name}: {} nicht in [{el_lo}, {el_hi}]",
            top.elevation_deg
        );
        let [lo, hi] = top.elevation_band_deg.expect("Band");
        assert!(lo < top.elevation_deg && top.elevation_deg < hi);
    }
}
