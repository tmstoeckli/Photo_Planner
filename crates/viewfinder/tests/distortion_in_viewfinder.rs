//! VIS-002 (P3 Etappe 9), Abnahme «Profil ein/aus zeigt erwartete, reproduzierbare Projektion»:
//! Alle Lagen im Sucher (Gelände, Sonne, Mond, Bahnen, Ziel, Sterne, Spuren, Linien) nutzen dieselbe Projektion.
//! Mit eingeschalteter Verzeichnung liegt jeder Bildpunkt genau dort, wo die Brown-Conrady-Formel den
//! Lochkamera-Bildpunkt hinschiebt; berechnete Richtungen (Azimut, Höhe) ändern sich nicht.
#![allow(missing_docs)]

use pp_core::atmosphere::RefractionModel;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::provenance::DataSourceRef;
use pp_core::time::UtcInstant;
use pp_core::units::Angle;
use pp_core::CoreResult;
use pp_geo::ElevationModel;
use pp_photo::{CameraPointing, CameraRigV1, ImagePoint};
use pp_sky::{SkyData, StarCatalog, StarRecord};
use pp_viewfinder::sky::{compose_sky, SkyInput, SkyOptions, SkyView};
use pp_viewfinder::{compose, Scene, SceneInput};

const LAT: f64 = 46.95;
const LON: f64 = 7.45;
const K: (f64, f64, f64) = (-0.06, 0.012, -0.002);
const R_NORM: f64 = 21.633_307_652_783_937;

/// Hügeliges Gelände um 500 m.
struct Hills;
impl ElevationModel for Hills {
    fn elevation_m(&self, lat: f64, lon: f64) -> CoreResult<Option<f64>> {
        let dy = (lat - LAT) * 111_200.0;
        let dx = (lon - LON) * 111_200.0 * LAT.to_radians().cos();
        let d = dx.hypot(dy);
        Ok(Some(
            500.0
                + if d > 1_500.0 {
                    300.0 + 120.0 * (dx / 900.0).sin()
                } else {
                    0.0
                },
        ))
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
            version: "distortion".into(),
        }
    }
}

fn catalogue() -> StarCatalog {
    let r = |hip, ra, dec, vmag| StarRecord {
        hip,
        ra_deg: ra,
        dec_deg: dec,
        pm_ra_mas: 0.0,
        pm_dec_mas: 0.0,
        plx_mas: f32::NAN,
        vmag,
        bv: 0.5,
    };
    StarCatalog::new(vec![
        r(32349, 101.287_155_33, -16.716_115_86, -1.44),
        r(27989, 88.792_939_63, 7.407_063_99, 0.45),
        r(24436, 78.634_463_53, -8.201_639_19, 0.18),
        r(25336, 81.282_763_56, 6.349_703_26, 1.64),
        r(26727, 85.189_694_23, -1.942_573_57, 1.74),
        r(26311, 84.053_388_94, -1.201_919_83, 1.69),
        r(26207, 83.784_486_31, 9.934_155_67, 3.39),
    ])
}

fn input(distortion: Option<bool>) -> SceneInput {
    let d = distortion.map_or(String::new(), |on| {
        format!(
            r#","distortion":{{"k1":{},"k2":{},"k3":{},"lensFocalLengthMm":20,"interpolated":false,"enabled":{on}}}"#,
            K.0, K.1, K.2
        )
    });
    SceneInput {
        camera: GeodeticPosition::from_degrees(LAT, LON, Height::new(501.6, VerticalReference::Egm2008).expect("h"))
            .expect("Ort"),
        target: Some(
            GeodeticPosition::from_degrees(
                LAT - 0.02,
                LON + 0.01,
                Height::new(800.0, VerticalReference::Egm2008).expect("h"),
            )
            .expect("Ziel"),
        ),
        rig: CameraRigV1::from_json(&format!(
            r#"{{"schemaVersion":1,"id":"9e4f0a2b-3c5d-4e6f-8a7b-2c3d4e5f6a01","label":"Test",
            "sensorWidthMm":36,"sensorHeightMm":24,"focalLengthMm":20,"cropMode":"FULL_SENSOR",
            "orientation":"LANDSCAPE","rollDeg":4,"distortionProfileId":null{d}}}"#
        ))
        .expect("Rig"),
        pointing: Some((140.0, 12.0)),
        instant: UtcInstant::parse_iso8601("2026-12-20T22:00:00Z").expect("Zeit"),
        max_distance_m: 10_000.0,
        refraction: RefractionModel::Standard,
    }
}

fn run(i: &SceneInput, cat: &StarCatalog) -> (Scene, SkyView) {
    let scene = compose(i, &Hills).expect("Szene").value;
    let sky = compose_sky(
        i,
        &scene,
        &Hills,
        &SkyInput {
            data: SkyData::embedded().as_ref().expect("Daten"),
            catalog: Some(cat),
            options: SkyOptions {
                trail_minutes: 30.0,
                ..SkyOptions::default()
            },
            target_id: None,
        },
    )
    .expect("Himmel");
    (scene, sky)
}

/// Unabhängig: Brown-Conrady direkt auf den Lochkamera-Bildpunkt (r ≤ 1,5 × Sensorecke).
fn expected(p: &ImagePoint) -> Option<(f64, f64)> {
    let r = p.x_mm.hypot(p.y_mm) / R_NORM;
    if r > 1.5 {
        return None;
    }
    let f = 1.0 + K.0 * r.powi(2) + K.1 * r.powi(4) + K.2 * r.powi(6);
    Some((p.x_mm * f, p.y_mm * f))
}

fn check(pin: &ImagePoint, dis: &ImagePoint, what: &str, n: &mut usize) {
    if let Some((x, y)) = expected(pin) {
        assert!(
            (dis.x_mm - x).abs() < 1e-9 && (dis.y_mm - y).abs() < 1e-9,
            "{what}: {dis:?} statt ({x}, {y})"
        );
        assert!(
            (dis.u - x / 18.0).abs() < 1e-9 && (dis.v - y / 12.0).abs() < 1e-9,
            "{what}: u/v"
        );
        *n += 1;
    }
}

#[test]
fn profile_on_moves_every_layer_by_the_formula_and_keeps_directions() {
    let cat = catalogue();
    let (pin, pin_sky) = run(&input(None), &cat);
    let (dis, dis_sky) = run(&input(Some(true)), &cat);
    let mut n = 0;

    // Gelände: Die Abtastung folgt dem tatsächlichen (breiteren) Bildwinkel; jeder Punkt wird mit der
    // Lochkamera des Bildes ohne Profil projiziert und dann nach der Formel verschoben.
    let camera = CameraPointing {
        azimuth: Angle::from_degrees(pin.pointing.azimuth_deg),
        elevation: Angle::from_degrees(pin.pointing.elevation_deg),
        roll: Angle::from_degrees(pin.pointing.roll_deg),
    };
    assert_eq!(pin.pointing, dis.pointing);
    for b in &dis.horizon {
        let a = camera
            .project(
                &pin.field_of_view.frame,
                Angle::from_degrees(b.azimuth_deg),
                Angle::from_degrees(b.elevation_deg),
            )
            .expect("vor der Kamera");
        check(&a, &b.image, "Gelände", &mut n);
    }
    // Sonne, Mond, Bahnen, Ziel
    for (a, b) in pin.bodies.iter().zip(&dis.bodies) {
        assert_eq!(
            (a.azimuth_deg, a.elevation_apparent_deg, a.visibility),
            (b.azimuth_deg, b.elevation_apparent_deg, b.visibility)
        );
        if let (Some(p), Some(q)) = (&a.image, &b.image) {
            check(p, q, &a.body, &mut n);
        }
    }
    for (a, b) in pin.tracks.iter().zip(&dis.tracks) {
        assert_eq!(a.points.len(), b.points.len());
        for (p, q) in a.points.iter().zip(&b.points) {
            assert_eq!((p.azimuth_deg, p.elevation_deg), (q.azimuth_deg, q.elevation_deg));
            check(&p.image, &q.image, "Bahn", &mut n);
        }
    }
    let (ta, tb) = (pin.target.as_ref().expect("Ziel"), dis.target.as_ref().expect("Ziel"));
    assert_eq!((ta.azimuth_deg, ta.elevation_deg), (tb.azimuth_deg, tb.elevation_deg));
    check(
        ta.image.as_ref().expect("im Bild"),
        tb.image.as_ref().expect("im Bild"),
        "Ziel",
        &mut n,
    );

    // Sterne und Spuren (dieselben Sterne, sofern sie nahe am Bild bleiben)
    let mut stars = 0;
    for a in &pin_sky.stars {
        if let Some(b) = dis_sky.stars.iter().find(|s| s.hip == a.hip) {
            assert_eq!((a.azimuth_deg, a.elevation_deg), (b.azimuth_deg, b.elevation_deg));
            check(&a.image, &b.image, "Stern", &mut n);
            assert_eq!(a.trail.len(), b.trail.len());
            for (p, q) in a.trail.iter().zip(&b.trail) {
                check(p, q, "Spur", &mut n);
            }
            stars += 1;
        }
    }
    assert!(stars >= 3, "zu wenige Sterne im Bild: {stars}");
    assert!(n > 300, "zu wenige Punkte geprüft: {n}");

    // Waage: Richtung durch die Bildmitte bleibt; gebogener Horizont nur mit Verzeichnung
    assert_eq!(pin.level_line, dis.level_line);
    assert!(pin.level_horizon.is_none());
    let curve = dis.level_horizon.as_ref().expect("Horizontkurve");
    assert!(curve.len() > 50);
    // Bildwinkel: tatsächlicher Bildwinkel grösser (Tonne)
    assert!(dis.field_of_view.horizontal_deg > pin.field_of_view.horizontal_deg);
}

#[test]
fn profile_off_equals_no_profile_and_on_is_reproducible() {
    let cat = catalogue();
    let none = run(&input(None), &cat);
    let off = run(&input(Some(false)), &cat);
    assert_eq!(none, off, "ausgeschaltet = keine Angabe (Lochkamera)");
    let on1 = run(&input(Some(true)), &cat);
    let on2 = run(&input(Some(true)), &cat);
    assert_eq!(on1, on2, "reproduzierbar");
    // Sternbildlinien mit Verzeichnung feiner abgetastet (gebogene Strecken)
    let count = |v: &SkyView| v.lines.iter().map(Vec::len).sum::<usize>();
    assert!(count(&on1.1) >= count(&none.1));
}
