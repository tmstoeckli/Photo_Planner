//! Referenzfall 4: Sichtlinie durch künstliches Gelände (TER-002).
//!
//! Abnahme (Pflichtenheft TER-002): «Künstliche Testgelände mit bekannten Hindernissen ergeben
//! erwartete Sichtbarkeiten.» Die Sollwerte folgen analytisch aus der Kreisnäherung der Erde:
//! Höhe der Sehne über Grund bei Abstand s = h1 + (h2−h1)·s/D − s·(D−s)/(2R),
//! mit Refraktion zusätzlich + k·s·(D−s)/(2R). Das Gelände ist SYNTHETISCH.

use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::provenance::DataSourceRef;
use pp_core::CoreResult;
use pp_geo::{line_of_sight, ElevationModel, GridDem, LineOfSightSettings};

const LAT0: f64 = 46.5;
const LON0: f64 = 8.0;

/// Meridiankrümmungsradius M bei 46,5° (WGS84) – Pfade verlaufen in den Tests entlang des Meridians.
fn meridian_radius() -> f64 {
    let a = 6_378_137.0_f64;
    let f = 1.0 / 298.257_223_563;
    let e2 = f * (2.0 - f);
    let s = LAT0.to_radians().sin();
    a * (1.0 - e2) / (1.0 - e2 * s * s).powf(1.5)
}

/// Breite eines Punkts `distance_m` nördlich der Kamera.
fn lat_at(distance_m: f64) -> f64 {
    LAT0 + (distance_m / meridian_radius()).to_degrees()
}

fn distance_of(lat_deg: f64) -> f64 {
    (lat_deg - LAT0).to_radians() * meridian_radius()
}

/// Analytisches Testgelände.
struct Terrain<F: Fn(f64) -> Option<f64>> {
    /// Geländehöhe als Funktion des Abstands nördlich der Kamera.
    height_at: F,
    reference: VerticalReference,
}

impl<F: Fn(f64) -> Option<f64>> ElevationModel for Terrain<F> {
    fn elevation_m(&self, latitude_deg: f64, _longitude_deg: f64) -> CoreResult<Option<f64>> {
        Ok((self.height_at)(distance_of(latitude_deg)))
    }
    fn vertical_reference(&self) -> VerticalReference {
        self.reference
    }
    fn ground_spacing_m(&self) -> f64 {
        2.0
    }
    fn source(&self) -> DataSourceRef {
        DataSourceRef {
            id: "synthetic-test-data".into(),
            version: "reference-04".into(),
        }
    }
}

fn flat_with(walls: Vec<(f64, f64, f64)>) -> Terrain<impl Fn(f64) -> Option<f64>> {
    Terrain {
        height_at: move |s: f64| {
            Some(
                walls
                    .iter()
                    .filter(|(from, to, _)| (*from..=*to).contains(&s))
                    .map(|(_, _, h)| *h)
                    .fold(0.0, f64::max),
            )
        },
        reference: VerticalReference::EllipsoidWgs84,
    }
}

fn point(distance_m: f64, height_m: f64) -> GeodeticPosition {
    GeodeticPosition::from_degrees(
        lat_at(distance_m),
        LON0,
        Height::new(height_m, VerticalReference::EllipsoidWgs84).expect("Höhe"),
    )
    .expect("Position")
}

fn settings(k: f64) -> LineOfSightSettings {
    LineOfSightSettings {
        refraction_coefficient: k,
        sample_spacing_m: Some(5.0),
        target_zone_m: None,
    }
}

#[test]
fn earth_curvature_hides_low_target() {
    // Zwei Punkte je 2 m über flachem Gelände: Grenzabstand ohne Refraktion √(8·R·h) ≈ 10,1 km.
    let r = meridian_radius();
    let terrain = flat_with(vec![]);
    for (d, k, expect_visible) in [
        (9_500.0, 0.0, true),
        (10_500.0, 0.0, false),
        (10_500.0, 0.13, true),
        (11_200.0, 0.13, false),
    ] {
        let res = line_of_sight(&point(0.0, 2.0), &point(d, 2.0), &terrain, settings(k)).expect("Rechnung");
        let los = &res.value;
        assert_eq!(los.visible, expect_visible, "D = {d} m, k = {k}");
        // Minimale Freiheit in der Mitte: h − (1−k)·D²/(8R)
        let expected = 2.0 - (1.0 - k) * d * d / (8.0 * r);
        assert!(
            (los.min_clearance_m - expected).abs() < 0.02,
            "D = {d}, k = {k}: {} vs {expected}",
            los.min_clearance_m
        );
        assert!((los.min_clearance_distance_m - d / 2.0).abs() < 10.0);
    }
}

#[test]
fn wall_blocks_or_clears_as_expected() {
    // Kamera 2 m, Ziel 10 km entfernt auf 50 m; Strahl bei 5 km ≈ 26 − 25e6/(2R) ≈ 24,04 m.
    let r = meridian_radius();
    let ray_at_5km = 2.0 + 48.0 * 0.5 - 5_000.0 * 5_000.0 / (2.0 * r);
    assert!((ray_at_5km - 24.04).abs() < 0.01);

    let blocked = line_of_sight(
        &point(0.0, 2.0),
        &point(10_000.0, 50.0),
        &flat_with(vec![(4_990.0, 5_010.0, 30.0)]),
        settings(0.0),
    )
    .expect("Rechnung")
    .value;
    assert!(!blocked.visible);
    let obstruction = blocked.first_obstruction.expect("Abschattungspunkt");
    assert!(
        (4_985.0..=5_000.0).contains(&obstruction.distance_m),
        "{}",
        obstruction.distance_m
    );
    assert!((obstruction.terrain_m - 30.0).abs() < 1e-9);

    let clear = line_of_sight(
        &point(0.0, 2.0),
        &point(10_000.0, 50.0),
        &flat_with(vec![(4_990.0, 5_010.0, 20.0)]),
        settings(0.0),
    )
    .expect("Rechnung")
    .value;
    assert!(clear.visible);
    // Freiheit am Wandrand bei 4 990 m: Strahl ≈ 24,0 m − 20 m. (Die kleinste Freiheit der ganzen
    // Strecke liegt direkt vor der Kamera: dort ist der Strahl nur 2 m über Grund.)
    let ray_4990 = 2.0 + 48.0 * 0.499 - 4_990.0 * 5_010.0 / (2.0 * r);
    let at_wall = clear
        .profile
        .iter()
        .filter(|p| (4_990.0..=5_010.0).contains(&p.distance_m))
        .map(|p| p.clearance_m)
        .fold(f64::INFINITY, f64::min);
    assert!((at_wall - (ray_4990 - 20.0)).abs() < 0.05, "{at_wall}");
    assert!((clear.min_clearance_m - 2.0).abs() < 0.05);
    assert_eq!(clear.visible_segments.len(), 1);
}

#[test]
fn two_walls_give_three_visible_segments() {
    let los = line_of_sight(
        &point(0.0, 2.0),
        &point(10_000.0, 50.0),
        &flat_with(vec![(3_000.0, 3_100.0, 100.0), (7_000.0, 7_100.0, 100.0)]),
        settings(0.0),
    )
    .expect("Rechnung")
    .value;
    assert!(!los.visible);
    assert_eq!(los.visible_segments.len(), 3, "{:?}", los.visible_segments);
    let [first_end, second_start] = [los.visible_segments[0][1], los.visible_segments[1][0]];
    assert!((2_990.0..3_000.0).contains(&first_end), "{first_end}");
    assert!((3_100.0..3_110.0).contains(&second_start), "{second_start}");
}

#[test]
fn elevation_angle_and_refraction() {
    // Ziel 20 km entfernt, 1000 m höher: geometrischer Höhenwinkel ≈ atan((Δh − D²/(2R))/D).
    let r = meridian_radius();
    let res = line_of_sight(
        &point(0.0, 500.0),
        &point(20_000.0, 1_500.0),
        &flat_with(vec![]),
        settings(0.13),
    )
    .expect("Rechnung")
    .value;
    let expected = ((1_000.0 - 20_000.0_f64.powi(2) / (2.0 * r)) / 20_000.0)
        .atan()
        .to_degrees();
    assert!(
        (res.elevation_geometric_deg - expected).abs() < 0.002,
        "{}",
        res.elevation_geometric_deg
    );
    let refraction = (0.13 * 20_000.0 / (2.0 * r)).to_degrees();
    // Der Kern rechnet mit dem Gaussschen Radius √(M·N), der Test mit M: Abweichung ≈ 0,2 %.
    assert!((res.elevation_apparent_deg - res.elevation_geometric_deg - refraction).abs() < 1e-4);
    assert!(
        res.azimuth_deg < 0.001 || res.azimuth_deg > 359.999,
        "{}",
        res.azimuth_deg
    );
}

#[test]
fn missing_elevation_data_is_an_error() {
    let terrain = Terrain {
        height_at: |s: f64| if s < 6_000.0 { Some(0.0) } else { None },
        reference: VerticalReference::EllipsoidWgs84,
    };
    let err = line_of_sight(&point(0.0, 2.0), &point(10_000.0, 50.0), &terrain, settings(0.0)).expect_err("Fehler");
    assert_eq!(err.code(), "E_DEM_NO_DATA");
}

#[test]
fn mixed_height_references_are_rejected() {
    let terrain = Terrain {
        height_at: |_s: f64| Some(0.0),
        reference: VerticalReference::Ln02,
    };
    let err = line_of_sight(&point(0.0, 2.0), &point(10_000.0, 50.0), &terrain, settings(0.0)).expect_err("Fehler");
    assert_eq!(err.code(), "E_HEIGHT_REFERENCE_MISMATCH");
}

#[test]
fn grid_dem_with_ridge() {
    // Rastermodell 10 × 40 Punkte, ~111 m Rasterweite, Grat von 200 m quer zur Sichtlinie.
    let step = 0.001;
    let (rows, cols) = (40, 10);
    let ridge_row = 20;
    let heights: Vec<f32> = (0..rows)
        .flat_map(|r| (0..cols).map(move |_| if r == ridge_row { 200.0 } else { 0.0 }))
        .collect();
    let dem = GridDem::new(
        LAT0 - 0.001,
        LON0 - 0.005,
        step,
        step,
        rows,
        cols,
        heights,
        VerticalReference::EllipsoidWgs84,
        DataSourceRef {
            id: "synthetic-test-data".into(),
            version: "reference-04".into(),
        },
    )
    .expect("Gitter");
    let camera = point(0.0, 10.0);
    let target_lat = LAT0 + 0.035;
    let target = GeodeticPosition::from_degrees(
        target_lat,
        LON0,
        Height::new(10.0, VerticalReference::EllipsoidWgs84).expect("Höhe"),
    )
    .expect("Position");
    let res = line_of_sight(&camera, &target, &dem, LineOfSightSettings::default()).expect("Rechnung");
    assert!(!res.value.visible);
    let ridge_lat = LAT0 - 0.001 + ridge_row as f64 * step;
    let obstruction = res.value.first_obstruction.expect("Grat");
    assert!(obstruction.latitude_deg < ridge_lat && obstruction.latitude_deg > ridge_lat - step);
    assert_eq!(res.sources[0].id, "synthetic-test-data");
}

#[test]
fn terrain_next_to_target_is_ignored_within_target_zone() {
    // Gelände 3 m vor dem Ziel liegt 1 m über dem Zielpunkt (typisch für einen Gipfel im Raster).
    let terrain = flat_with(vec![(9_990.0, 9_997.0, 51.0)]);
    let mut s = settings(0.0);
    s.target_zone_m = Some(15.0);
    let los = line_of_sight(&point(0.0, 2.0), &point(10_000.0, 50.0), &terrain, s)
        .expect("Rechnung")
        .value;
    assert!(los.visible);
    assert_eq!(los.target_zone_m, 15.0);
    s.target_zone_m = Some(0.0);
    let los = line_of_sight(&point(0.0, 2.0), &point(10_000.0, 50.0), &terrain, s)
        .expect("Rechnung")
        .value;
    assert!(!los.visible);
}

/// TER-005: Modellwechsel ändert die Sichtbarkeit reproduzierbar; der Vergleich ist dieselbe Rechnung
/// wie eine vollständige Neuberechnung mit dem anderen k.
#[test]
fn variants_equal_full_recomputation() {
    use pp_core::atmosphere::RefractionModel;
    use pp_geo::refraction_variants;
    // Wie `earth_curvature_hides_low_target`: 10,5 km bei 2 m Höhe ist nur mit Refraktion sichtbar.
    let terrain = flat_with(vec![]);
    let (cam, tgt) = (point(0.0, 2.0), point(10_500.0, 2.0));
    let base = line_of_sight(&cam, &tgt, &terrain, settings(0.13))
        .expect("Rechnung")
        .value;
    let variants = refraction_variants(&base, RefractionModel::Standard);
    let ids: Vec<&str> = variants.iter().map(|v| v.id.as_str()).collect();
    assert_eq!(ids, ["geometric", "model", "bandMin", "bandMax"]);
    for v in &variants {
        let full = line_of_sight(&cam, &tgt, &terrain, settings(v.terrain_k))
            .expect("Rechnung")
            .value;
        assert_eq!(v.visible, full.visible, "{}", v.id);
        assert!((v.min_clearance_m - full.min_clearance_m).abs() < 1e-6, "{}", v.id);
        assert!(
            (v.elevation_apparent_deg - full.elevation_apparent_deg).abs() < 1e-12,
            "{}",
            v.id
        );
        assert_eq!(
            v.first_obstruction_distance_m,
            full.first_obstruction.map(|p| p.distance_m),
            "{}",
            v.id
        );
    }
    // geometrisch verdeckt, Standard frei, Band: k = 0,03 verdeckt, k = 0,23 frei
    let vis: Vec<bool> = variants.iter().map(|v| v.visible).collect();
    assert_eq!(vis, [false, true, false, true]);
    // gleiche Eingaben → gleiche Ausgaben
    assert_eq!(variants, refraction_variants(&base, RefractionModel::Standard));
    // geometrisches Modell: kein Band
    assert_eq!(refraction_variants(&base, RefractionModel::Geometric).len(), 2);
}
