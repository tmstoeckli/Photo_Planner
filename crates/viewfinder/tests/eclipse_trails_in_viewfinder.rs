//! VIS-004 (P3 Etappe 7): Sternspuren, Finsternisse im Sucher und Abnahme «Umschalten der Visualisierung
//! verändert keine berechneten Koordinaten».
//!
//! Sternspur: Endpunkt gegen eine unabhängige Neuberechnung des Sterns zur Endzeit (volle Reduktion).
//! Erdschatten: Abstand Mond–Schattenmitte im Bild gegen die Grösse der Finsternis (Definition).
#![allow(missing_docs)]

use pp_astro::eclipses::solar_eclipses;
use pp_astro::SofaEphemeris;
use pp_core::atmosphere::RefractionModel;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::provenance::DataSourceRef;
use pp_core::time::UtcInstant;
use pp_core::CoreResult;
use pp_geo::ElevationModel;
use pp_photo::CameraRigV1;
use pp_sky::{SkyData, StarCatalog, StarRecord};
use pp_viewfinder::sky::{compose_sky, rotate_sky, SkyInput, SkyOptions, SkyView};
use pp_viewfinder::{compose, Scene, SceneInput};

const LAT: f64 = 46.95;
const LON: f64 = 7.45;

/// Flaches Gelände (500 m); mit `wall_m` ab 2 km Entfernung eine Wand dieser Höhe.
struct Ground {
    wall_m: Option<f64>,
}
impl ElevationModel for Ground {
    fn elevation_m(&self, lat: f64, lon: f64) -> CoreResult<Option<f64>> {
        let dy = (lat - LAT) * 111_200.0;
        let dx = (lon - LON) * 111_200.0 * LAT.to_radians().cos();
        Ok(Some(match self.wall_m {
            Some(w) if dx.hypot(dy) > 2_000.0 => w,
            _ => 500.0,
        }))
    }
    fn vertical_reference(&self) -> VerticalReference {
        VerticalReference::Egm2008
    }
    fn ground_spacing_m(&self) -> f64 {
        100.0
    }
    fn source(&self) -> DataSourceRef {
        DataSourceRef {
            id: "synthetic-test-data".into(),
            version: "sky".into(),
        }
    }
}

fn record(hip: u32, ra: f64, dec: f64, pm: (f32, f32), vmag: f32) -> StarRecord {
    StarRecord {
        hip,
        ra_deg: ra,
        dec_deg: dec,
        pm_ra_mas: pm.0,
        pm_dec_mas: pm.1,
        plx_mas: f32::NAN,
        vmag,
        bv: 0.5,
    }
}

fn catalogue() -> StarCatalog {
    StarCatalog::new(vec![
        record(32349, 101.287_155_33, -16.716_115_86, (-546.01, -1223.08), -1.44),
        record(27989, 88.792_939_63, 7.407_063_99, (27.33, 10.86), 0.45),
        record(24436, 78.634_463_53, -8.201_639_19, (1.87, -0.56), 0.18),
        record(25336, 81.282_763_56, 6.349_703_26, (-8.75, -13.28), 1.64),
        record(11767, 37.946_146_89, 89.264_138_05, (44.22, -11.74), 1.97),
        record(26727, 85.189_694_23, -1.942_573_57, (3.99, 2.54), 1.74),
    ])
}

fn input(lat: f64, lon: f64, pointing: (f64, f64), focal: f64, instant: &str) -> SceneInput {
    SceneInput {
        camera: GeodeticPosition::from_degrees(lat, lon, Height::new(501.6, VerticalReference::Egm2008).expect("h"))
            .expect("Ort"),
        target: None,
        rig: CameraRigV1::from_json(&format!(
            r#"{{"schemaVersion":1,"id":"9e4f0a2b-3c5d-4e6f-8a7b-2c3d4e5f6a01","label":"Test",
            "sensorWidthMm":36,"sensorHeightMm":24,"focalLengthMm":{focal},"cropMode":"FULL_SENSOR",
            "orientation":"LANDSCAPE","rollDeg":0,"distortionProfileId":null}}"#
        ))
        .expect("Rig"),
        pointing: Some(pointing),
        instant: UtcInstant::parse_iso8601(instant).expect("Zeit"),
        max_distance_m: 10_000.0,
        refraction: RefractionModel::Geometric,
    }
}

fn scene(i: &SceneInput, dem: &Ground) -> Scene {
    compose(i, dem).expect("Szene").value
}

fn data() -> &'static SkyData {
    SkyData::embedded().as_ref().expect("mitgelieferte Daten")
}

fn sky(i: &SceneInput, cat: &StarCatalog, options: SkyOptions) -> SkyView {
    let flat = Ground { wall_m: None };
    compose_sky(
        i,
        &scene(i, &flat),
        &flat,
        &SkyInput {
            data: data(),
            catalog: Some(cat),
            options,
            target_id: None,
        },
    )
    .expect("Himmel")
}

/// Grosskreisabstand zweier Richtungen (Azimut, Höhe) [°].
fn sep_deg(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (a1, e1, a2, e2) = (a.0.to_radians(), a.1.to_radians(), b.0.to_radians(), b.1.to_radians());
    let c = e1.sin() * e2.sin() + e1.cos() * e2.cos() * (a1 - a2).cos();
    c.clamp(-1.0, 1.0).acos().to_degrees()
}

#[test]
fn star_trail_ends_where_the_star_is_later() {
    let cat = catalogue();
    // Orion um 22:00 UTC am 20.12.2026 im Südosten; 24 mm, 60 min Spur.
    let i = input(LAT, LON, (150.0, 25.0), 24.0, "2026-12-20T22:00:00Z");
    let v = sky(
        &i,
        &cat,
        SkyOptions {
            trail_minutes: 60.0,
            ..SkyOptions::default()
        },
    );
    let later = sky(
        &input(LAT, LON, (150.0, 25.0), 24.0, "2026-12-20T23:00:00Z"),
        &cat,
        SkyOptions::default(),
    );
    let mut checked = 0;
    for s in &v.stars {
        let Some(l) = later.stars.iter().find(|x| x.hip == s.hip) else {
            continue;
        };
        assert!(s.trail.len() > 8, "HIP {} Spur {}", s.hip, s.trail.len());
        assert_eq!(s.trail[0], s.image);
        let end = s.trail.last().expect("Ende");
        let d_mm = (end.x_mm - l.image.x_mm).hypot(end.y_mm - l.image.y_mm);
        // 24 mm: 0,005 mm ≈ 43″ … hier gefordert < 0,002 mm (≈ 17″)
        println!("HIP {}: Endpunkt weicht {:.5} mm ab", s.hip, d_mm);
        assert!(d_mm < 0.002, "HIP {}: {d_mm} mm", s.hip);
        let [ea, ee] = s.trail_end_deg.expect("Ende in Grad");
        assert!(
            sep_deg((ea, ee), (l.azimuth_deg, l.elevation_deg)) < 1.0 / 3600.0,
            "HIP {}",
            s.hip
        );
        checked += 1;
    }
    assert!(checked >= 4, "{checked}");
    // Ohne Dauer keine Spuren
    assert!(sky(&i, &cat, SkyOptions::default())
        .stars
        .iter()
        .all(|s| s.trail.is_empty()));
    // Ungültige Dauer
    let flat = Ground { wall_m: None };
    let err = compose_sky(
        &i,
        &scene(&i, &flat),
        &flat,
        &SkyInput {
            data: data(),
            catalog: Some(&cat),
            options: SkyOptions {
                trail_minutes: 721.0,
                ..SkyOptions::default()
            },
            target_id: None,
        },
    )
    .expect_err("zu lang");
    assert_eq!(err.code(), "E_OUT_OF_RANGE");
}

#[test]
fn rotation_keeps_distance_to_celestial_pole_and_turns_a_full_circle() {
    // Polabstand bleibt; nach einem Sterntag (86164,09 s) wieder am Ausgangspunkt.
    let pole = (0.0, LAT);
    for &(az, el) in &[(120.0, 30.0), (300.0, 60.0), (10.0, 5.0)] {
        let d0 = sep_deg((az, el), pole);
        for dt in [600.0, 3600.0, 7200.0] {
            let p = rotate_sky(LAT, az, el, dt);
            assert!((sep_deg(p, pole) - d0).abs() < 1e-9, "{az}/{el} nach {dt}s");
        }
        let full = rotate_sky(LAT, az, el, 2.0 * std::f64::consts::PI / 7.292_115e-5);
        assert!(sep_deg(full, (az, el)) < 1e-9);
    }
    // Westwärts: Stern im Süden wandert nach Westen (Azimut wächst)
    assert!(rotate_sky(LAT, 180.0, 20.0, 600.0).0 > 180.0);
}

#[test]
fn switching_the_display_changes_no_coordinates() {
    // Abnahme VIS-004: alle Darstellungsschalter umlegen; Szene und gemeinsame Sterne bleiben bitgleich.
    let cat = catalogue();
    let i = input(LAT, LON, (150.0, 25.0), 24.0, "2026-12-20T22:00:00Z");
    let flat = Ground { wall_m: None };
    let s1 = scene(&i, &flat);
    let s2 = scene(&i, &flat);
    assert_eq!(s1, s2);
    let all_on = SkyOptions {
        stars: true,
        limiting_magnitude: 6.0,
        lines: true,
        borders: true,
        labels: true,
        milky_way: true,
        deep_sky: true,
        deep_sky_magnitude: 12.0,
        trail_minutes: 45.0,
    };
    let variants = [
        SkyOptions {
            lines: false,
            borders: false,
            labels: false,
            ..all_on
        },
        SkyOptions {
            milky_way: false,
            deep_sky: false,
            ..all_on
        },
        SkyOptions {
            trail_minutes: 0.0,
            ..all_on
        },
        SkyOptions {
            limiting_magnitude: 1.0,
            deep_sky_magnitude: 6.0,
            ..all_on
        },
    ];
    let base = sky(&i, &cat, all_on);
    assert!(base.milky_way.is_some());
    for opts in variants {
        let v = sky(&i, &cat, opts);
        for s in &v.stars {
            let b = base
                .stars
                .iter()
                .find(|x| x.hip == s.hip)
                .expect("auch mit allen Schaltern");
            assert_eq!(
                (s.azimuth_deg, s.elevation_deg, s.image),
                (b.azimuth_deg, b.elevation_deg, b.image),
                "HIP {}",
                s.hip
            );
        }
        if let (Some(a), Some(b)) = (&v.milky_way, &base.milky_way) {
            assert_eq!(a, b);
        }
        for d in &v.deep_sky {
            let b = base
                .deep_sky
                .iter()
                .find(|x| x.id == d.id)
                .expect("Deep-Sky auch mit allen Schaltern");
            assert_eq!(d, b);
        }
    }
}

#[test]
fn lunar_eclipse_shadow_in_viewfinder() {
    // Totale Mondfinsternis 07.09.2025, Maximum 18:11:46 UTC (Rechnung der App), Bern: Mond knapp über dem Horizont.
    let bern = GeodeticPosition::from_degrees(
        46.948,
        7.447,
        Height::new(540.0, VerticalReference::EllipsoidWgs84).expect("h"),
    )
    .expect("Ort");
    let e = pp_astro::eclipses::lunar_eclipses(
        &SofaEphemeris,
        &bern,
        UtcInstant::parse_iso8601("2025-09-01T00:00:00Z").expect("t"),
        UtcInstant::parse_iso8601("2025-09-30T00:00:00Z").expect("t"),
    )
    .expect("Finsternis");
    let max = &e[0].max;
    let i = input(
        46.948,
        7.447,
        (max.azimuth_deg, max.elevation_airless_deg),
        600.0,
        &max.utc.to_iso8601(),
    );
    let s = scene(&i, &Ground { wall_m: None });
    let sh = s.lunar_shadow.as_ref().expect("Schatten");
    let moon = s.bodies.iter().find(|b| b.body == "moon").expect("Mond");
    assert!((sh.umbral_magnitude - e[0].umbral_magnitude).abs() < 1e-6);
    // Definition der Grösse: d = ρ_u + s_M − 2·s_M·Grösse. Abstand im Bild (Winkel) gegen diese Beziehung.
    let s_m = moon.angular_diameter_deg / 2.0;
    let d_img = sep_deg(
        (moon.azimuth_deg, moon.elevation_airless_deg),
        (sh.azimuth_deg, sh.elevation_deg),
    );
    let umbra_deg = (sh.umbra_radius_mm / 600.0).atan().to_degrees();
    let d_def = umbra_deg + s_m - 2.0 * s_m * sh.umbral_magnitude;
    println!("Abstand im Bild {:.5}°, aus der Grösse {:.5}°", d_img, d_def);
    // Unterschied: Mondhalbmesser (k) und topozentrische statt geozentrische Grösse → < 15″
    assert!((d_img - d_def).abs() < 15.0 / 3600.0, "{d_img} {d_def}");
    assert!(sh.umbral_magnitude > 1.0 && sh.image.is_some());
    // Ausserhalb der Finsternis kein Schatten
    let j = input(46.948, 7.447, (90.0, 10.0), 50.0, "2025-09-10T20:00:00Z");
    assert!(scene(&j, &Ground { wall_m: None }).lunar_shadow.is_none());
}

#[test]
fn solar_eclipse_discs_overlap_in_viewfinder() {
    // Burgos 12.08.2026, Maximum der Totalität: Mondscheibe deckt die Sonne im Bild ganz.
    let burgos = GeodeticPosition::from_degrees(
        42.344,
        -3.6969,
        Height::new(860.0, VerticalReference::EllipsoidWgs84).expect("h"),
    )
    .expect("Ort");
    let e = solar_eclipses(
        &SofaEphemeris,
        &burgos,
        UtcInstant::parse_iso8601("2026-08-01T00:00:00Z").expect("t"),
        UtcInstant::parse_iso8601("2026-08-31T00:00:00Z").expect("t"),
    )
    .expect("Finsternis");
    let max = &e[0].max;
    let i = input(
        42.344,
        -3.6969,
        (max.azimuth_deg, max.elevation_airless_deg),
        600.0,
        &max.utc.to_iso8601(),
    );
    let s = scene(&i, &Ground { wall_m: None });
    let sun = s
        .bodies
        .iter()
        .find(|b| b.body == "sun")
        .and_then(|b| b.image.map(|p| (p, b.radius_mm)))
        .expect("Sonne");
    let moon = s
        .bodies
        .iter()
        .find(|b| b.body == "moon")
        .and_then(|b| b.image.map(|p| (p, b.radius_mm)))
        .expect("Mond");
    let d = (sun.0.x_mm - moon.0.x_mm).hypot(sun.0.y_mm - moon.0.y_mm);
    println!("Abstand {d:.4} mm, Radien Sonne {:.4} mm, Mond {:.4} mm", sun.1, moon.1);
    assert!(
        d + sun.1 <= moon.1 + 0.002,
        "Sonne nicht ganz bedeckt: {d} {} {}",
        sun.1,
        moon.1
    );
}

#[test]
fn level_line_is_the_mathematical_horizon() {
    // VIS-007 (P3 Etappe 8): Waage. Blick 10° nach oben, 24 mm, ohne Roll: waagrechte Linie bei y = −f·tan 10°.
    let i = input(LAT, LON, (100.0, 10.0), 24.0, "2026-12-20T22:00:00Z");
    let s = scene(&i, &Ground { wall_m: None });
    let [a, b] = s.level_line.expect("Waage");
    let y = -24.0 * 10f64.to_radians().tan();
    assert!((a.y_mm - y).abs() < 1e-9 && (b.y_mm - y).abs() < 1e-9, "{a:?} {b:?}");
    assert!(a.x_mm < 0.0 && b.x_mm > 0.0);
}
