//! Hindernis-Ebenen Gebäude und Bewuchs (TER-004) gegen eine unabhängige Rechnung.
//!
//! Abnahme TER-004: «Ohne Layer wird nicht behauptet, die Sicht sei garantiert frei.»
//! Die Hindernis-Ebenen rechnen in einer lokalen Tangentialebene mit Krümmungs- und Refraktionsglied.
//! Sollwerte hier: exakte Ellipsoid-Rechnung (WGS84 → ECEF → ENU des Beobachters), Höhenwinkel
//! atan2(up, horizontal) + k·horizontal/(2R) wie beim Geländehorizont. Gelände und Hindernisse SYNTHETISCH.

use pp_core::atmosphere::RefractionModel;
use pp_core::coords::ecef::geodetic_to_ecef;
use pp_core::coords::ellipsoid::WGS84;
use pp_core::coords::enu::ecef_delta_to_enu;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::provenance::DataSourceRef;
use pp_core::CoreResult;
use pp_geo::obstacles::{
    obstacle_horizon, obstacles_on_line, BuildingLayer, CanopyGrid, Coverage, Footprint, ObstacleKind,
};
use pp_geo::ElevationModel;

const LAT0: f64 = 46.5;
const LON0: f64 = 8.0;
const GROUND: f64 = 500.0;
const EYE: f64 = 1.6;

/// Ebenes Gelände auf 500 m (ellipsoidisch).
struct Flat;

impl ElevationModel for Flat {
    fn elevation_m(&self, _lat: f64, _lon: f64) -> CoreResult<Option<f64>> {
        Ok(Some(GROUND))
    }
    fn vertical_reference(&self) -> VerticalReference {
        VerticalReference::EllipsoidWgs84
    }
    fn ground_spacing_m(&self) -> f64 {
        30.0
    }
    fn source(&self) -> DataSourceRef {
        DataSourceRef {
            id: "synthetic-test-data".into(),
            version: "obstacles".into(),
        }
    }
}

fn radii() -> (f64, f64) {
    let e2 = WGS84.e2();
    let s = LAT0.to_radians().sin();
    let w2 = 1.0 - e2 * s * s;
    let n = WGS84.a / w2.sqrt();
    let m = WGS84.a * (1.0 - e2) / (w2 * w2.sqrt());
    (m, n)
}

/// Meter östlich/nördlich der Kamera → (Breite, Länge).
fn at(east: f64, north: f64) -> (f64, f64) {
    let (m, n) = radii();
    (
        LAT0 + (north / m).to_degrees(),
        LON0 + (east / (n * LAT0.to_radians().cos())).to_degrees(),
    )
}

fn camera() -> GeodeticPosition {
    GeodeticPosition::from_degrees(
        LAT0,
        LON0,
        Height::new(GROUND + EYE, VerticalReference::EllipsoidWgs84).expect("Höhe"),
    )
    .expect("Position")
}

/// Unabhängiger Sollwert: (Azimut °, scheinbarer Höhenwinkel °, horizontale Distanz m) eines Punkts.
fn reference(lat: f64, lon: f64, h: f64, k: f64) -> (f64, f64, f64) {
    let (la0, lo0) = (LAT0.to_radians(), LON0.to_radians());
    let o = geodetic_to_ecef(la0, lo0, GROUND + EYE, &WGS84);
    let p = geodetic_to_ecef(lat.to_radians(), lon.to_radians(), h, &WGS84);
    let enu = ecef_delta_to_enu(p - o, la0, lo0);
    let hor = enu.east.hypot(enu.north);
    let (m, n) = radii();
    let r = (m * n).sqrt();
    (
        enu.east.atan2(enu.north).to_degrees().rem_euclid(360.0),
        (enu.up.atan2(hor) + k * hor / (2.0 * r)).to_degrees(),
        hor,
    )
}

fn src() -> DataSourceRef {
    DataSourceRef {
        id: "synthetic-test-data".into(),
        version: "obstacles".into(),
    }
}

/// Mauer 200 m breit, 5 m tief, 20 m hoch, 300 m nördlich der Kamera.
fn wall() -> BuildingLayer {
    let ring = vec![at(-100.0, 300.0), at(100.0, 300.0), at(100.0, 305.0), at(-100.0, 305.0)];
    BuildingLayer {
        footprints: vec![Footprint {
            ring,
            height_m: 20.0,
            estimated: false,
        }],
        covered: vec![[LAT0 - 0.1, LON0 - 0.1, LAT0 + 0.1, LON0 + 0.1]],
        source: src(),
    }
}

/// Bewuchsraster 10 m um die Kamera; Waldstreifen 25 m hoch zwischen 400 m und 450 m südlich.
fn forest(half_extent_m: f64, east_only: bool) -> CanopyGrid {
    let (m, n) = radii();
    let step_lat = 10.0 / m * 180.0 / std::f64::consts::PI;
    let step_lon = 10.0 / (n * LAT0.to_radians().cos()) * 180.0 / std::f64::consts::PI;
    let cells = (2.0 * half_extent_m / 10.0) as usize + 1;
    let (south, west) = at(if east_only { 0.0 } else { -half_extent_m }, -half_extent_m);
    let cols = if east_only { cells / 2 + 1 } else { cells };
    let mut heights = vec![0u8; cells * cols];
    for r in 0..cells {
        let north = -half_extent_m + r as f64 * 10.0;
        if (-450.0..=-400.0).contains(&north) {
            for c in 0..cols {
                heights[r * cols + c] = 25;
            }
        }
    }
    CanopyGrid {
        south_deg: south,
        west_deg: west,
        step_lat_deg: step_lat,
        step_lon_deg: step_lon,
        rows: cells,
        cols,
        heights,
        source: src(),
    }
}

#[test]
fn building_edge_matches_exact_ellipsoid_geometry() {
    let model = RefractionModel::default();
    let k = model.atmosphere().terrain_k;
    let r = obstacle_horizon(&camera(), &Flat, Some(&wall()), None, 0.25, model).expect("Horizont");
    let b = &r.value.buildings;
    assert_eq!(b.kind, ObstacleKind::Building);
    assert_eq!(b.coverage, Coverage::Complete);
    assert_eq!(b.objects, 1);
    let mut checked = 0;
    for az in [0.0_f64, 10.0, 18.0, 345.0] {
        let p = b.points[(az / r.value.step_deg).round() as usize];
        // Strahl trifft die Südkante der Mauer (y = 300 m) in 300/cos(az).
        let d = 300.0 / az.to_radians().cos();
        let (lat, lon) = at(d * az.to_radians().sin(), 300.0);
        let (raz, rel, rhor) = reference(lat, lon, GROUND + 20.0, k);
        assert!((raz - az).abs() < 1e-3, "Azimut {raz} statt {az}");
        assert!(
            (p.elevation_deg - rel).abs() < 1e-3,
            "az {az}: {} statt {rel}",
            p.elevation_deg
        );
        assert!(
            (p.distance_m - rhor).abs() < 0.5,
            "az {az}: Distanz {} statt {rhor}",
            p.distance_m
        );
        assert_eq!(p.height_m, 20.0);
        checked += 1;
    }
    assert_eq!(checked, 4);
    // Ausserhalb der Mauer (|x| > 100 m bei 300 m → |az| > 18,4°): kein Hindernis.
    for az in [25.0, 90.0, 180.0, 330.0] {
        let p = b.points[(az / r.value.step_deg).round() as usize];
        assert_eq!(p.elevation_deg, -90.0, "az {az}");
    }
    // Ohne Bewuchsdaten: keine Behauptung freier Sicht.
    assert_eq!(r.value.vegetation.coverage, Coverage::None);
    assert!(r.value.statement.contains("nicht garantiert"), "{}", r.value.statement);
}

#[test]
fn vegetation_edge_and_coverage() {
    let model = RefractionModel::Geometric;
    let r = obstacle_horizon(&camera(), &Flat, None, Some(&forest(1_100.0, false)), 0.25, model).expect("Horizont");
    let v = &r.value.vegetation;
    assert_eq!(v.coverage, Coverage::Complete);
    let p = v.points[(180.0 / r.value.step_deg).round() as usize];
    // Nächste Zelle mit Bewuchs: Zellmitte 400 m südlich (Raster ab −1100 m in 10-m-Schritten).
    let (lat, lon) = at(0.0, -400.0);
    let (_, rel, rhor) = reference(lat, lon, GROUND + 25.0, 0.0);
    assert!((p.elevation_deg - rel).abs() < 1e-3, "{} statt {rel}", p.elevation_deg);
    assert!((p.distance_m - rhor).abs() < 0.5);
    // Nach Norden kein Bewuchs
    assert_eq!(v.points[0].elevation_deg, -90.0);
    // Halbes Raster: nur teilweise abgedeckt
    let half = obstacle_horizon(&camera(), &Flat, None, Some(&forest(1_100.0, true)), 0.25, model).expect("Horizont");
    assert_eq!(half.value.vegetation.coverage, Coverage::Partial);
    assert!((half.value.vegetation.covered_fraction - 0.5).abs() < 0.03);
    // Beide Ebenen vollständig → Aussage «frei, soweit die Daten reichen», nie «garantiert frei».
    let both = obstacle_horizon(
        &camera(),
        &Flat,
        Some(&wall()),
        Some(&forest(1_100.0, false)),
        0.25,
        model,
    )
    .expect("Horizont");
    assert!(both.value.statement.contains("soweit die Daten reichen"));
    assert!(!both.value.statement.contains("garantiert"));
}

#[test]
fn line_of_sight_through_wall_and_forest() {
    let model = RefractionModel::default();
    let k = model.atmosphere().terrain_k;
    let pos = |east: f64, north: f64, h: f64| {
        let (lat, lon) = at(east, north);
        GeodeticPosition::from_degrees(
            lat,
            lon,
            Height::new(h, VerticalReference::EllipsoidWgs84).expect("Höhe"),
        )
        .expect("Position")
    };
    // Ziel 1 km nördlich am Boden: Mauer (20 m) verdeckt.
    let t = pos(0.0, 1_000.0, GROUND + 2.0);
    let s = obstacles_on_line(&camera(), &t, &Flat, Some(&wall()), None, model).expect("Prüfung");
    let hit = s.buildings.blocked.expect("verdeckt");
    assert!((hit.distance_m - 302.0).abs() <= 2.0, "{}", hit.distance_m);
    // Sollwert für «über der Sichtlinie»: Winkel der Mauerkante minus Winkel des Ziels, mal Distanz.
    let (wl, wo) = at(0.0, hit.distance_m);
    let (_, el_wall, _) = reference(wl, wo, GROUND + 20.0, k);
    let (_, el_target, _) = reference(t.latitude().degrees(), t.longitude().degrees(), GROUND + 2.0, k);
    let expected = (el_wall - el_target).to_radians() * hit.distance_m;
    assert!(
        (hit.above_line_m - expected).abs() < 0.05,
        "{} statt {expected}",
        hit.above_line_m
    );
    assert!(s.blocked && s.statement.starts_with("Verdeckt durch Gebäude"));
    // Hoch gelegenes Ziel: frei über die Mauer, aber Bewuchs unbekannt → nicht garantiert.
    let high = pos(0.0, 1_000.0, GROUND + 500.0);
    let s = obstacles_on_line(&camera(), &high, &Flat, Some(&wall()), None, model).expect("Prüfung");
    assert!(!s.blocked);
    assert_eq!(s.buildings.coverage, Coverage::Complete);
    assert_eq!(s.vegetation.coverage, Coverage::None);
    assert!(s.statement.contains("nicht garantiert"));
    assert!(s.buildings.min_clearance_m.expect("über Mauer") > 0.0);
    // Ziel im Süden hinter dem Wald
    let south = pos(0.0, -900.0, GROUND + 5.0);
    let s = obstacles_on_line(&camera(), &south, &Flat, None, Some(&forest(1_100.0, false)), model).expect("Prüfung");
    let hit = s.vegetation.blocked.expect("Wald verdeckt");
    assert!((395.0..=410.0).contains(&hit.distance_m), "{}", hit.distance_m);
    assert_eq!(hit.height_m, 25.0);
    assert!(!hit.estimated, "400 m entfernt: Lage sicher");
    assert!(!s.statement.contains("unsicher"), "{}", s.statement);
}

#[test]
fn near_vegetation_is_marked_uncertain() {
    let model = RefractionModel::Geometric;
    // Einzelner Baum 20 m hoch in der Zelle 30 m südlich der Kamera.
    let mut g = forest(1_100.0, false);
    g.heights.iter_mut().for_each(|h| *h = 0);
    let row = ((1_100.0 - 30.0) / 10.0) as usize;
    let col = (1_100.0 / 10.0) as usize;
    g.heights[row * g.cols + col] = 20;
    let r = obstacle_horizon(&camera(), &Flat, None, Some(&g), 0.25, model).expect("Horizont");
    let v = &r.value.vegetation;
    assert_eq!((v.objects, v.estimated), (1, 1));
    let p = v.points[(180.0 / r.value.step_deg).round() as usize];
    assert!(p.estimated && (p.distance_m - 30.0).abs() < 0.5, "{p:?}");
    assert!(v.note.contains("davon 1 näher als 50 m (Lage unsicher)"), "{}", v.note);
    // Sichtlinie nach Süden: verdeckt, aber als unsicher gekennzeichnet.
    let (lat, lon) = at(0.0, -900.0);
    let t = GeodeticPosition::from_degrees(
        lat,
        lon,
        Height::new(GROUND + 2.0, VerticalReference::EllipsoidWgs84).expect("h"),
    )
    .expect("Position");
    let s = obstacles_on_line(&camera(), &t, &Flat, None, Some(&g), model).expect("Prüfung");
    let hit = s.vegetation.blocked.expect("Baum verdeckt");
    assert!(hit.estimated && (25.0..=35.0).contains(&hit.distance_m), "{hit:?}");
    assert!(s.statement.contains("Lage unsicher"), "{}", s.statement);
}

#[test]
fn observer_inside_building_and_estimated_heights() {
    let mut layer = wall();
    layer.footprints.push(Footprint {
        ring: vec![at(-5.0, -5.0), at(5.0, -5.0), at(5.0, 5.0), at(-5.0, 5.0)],
        height_m: 30.0,
        estimated: false,
    });
    layer.footprints.push(Footprint {
        ring: vec![at(-10.0, -200.0), at(10.0, -200.0), at(10.0, -190.0), at(-10.0, -190.0)],
        height_m: 10.0,
        estimated: true,
    });
    let r = obstacle_horizon(&camera(), &Flat, Some(&layer), None, 0.5, RefractionModel::Geometric).expect("Horizont");
    let b = &r.value.buildings;
    assert_eq!(b.objects, 2, "Gebäude am Standort wird ausgelassen");
    assert_eq!(b.estimated, 1);
    assert!(b.note.contains("Standort liegt in einem Gebäudegrundriss"));
    assert!(b.points[(180.0 / r.value.step_deg).round() as usize].estimated);
    assert!(r.warnings.iter().any(|w| w.message.contains("ohne Höhenangabe")));
}

#[test]
fn rejects_bad_step_and_reference_mismatch() {
    assert!(obstacle_horizon(&camera(), &Flat, None, None, 0.0, RefractionModel::default()).is_err());
    let ortho = GeodeticPosition::from_degrees(
        LAT0,
        LON0,
        Height::new(500.0, VerticalReference::Egm2008).expect("Höhe"),
    )
    .expect("Position");
    assert!(obstacle_horizon(&ortho, &Flat, None, None, 0.5, RefractionModel::default()).is_err());
    let none = obstacle_horizon(&camera(), &Flat, None, None, 0.5, RefractionModel::default()).expect("ohne Daten");
    assert_eq!(none.value.buildings.coverage, Coverage::None);
    assert!(none.value.statement.contains("nicht garantiert"));
    assert!(none.value.buildings.points.iter().all(|p| p.elevation_deg == -90.0));
}
