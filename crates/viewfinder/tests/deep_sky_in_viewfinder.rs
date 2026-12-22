//! Abnahme AST-006 / UC-03: «UC-03 liefert Objektposition und Bildausschnitt aus dem Kameraprofil.»
//!
//! Deep-Sky-Ziel (M 31 aus dem mitgelieferten OpenNGC-Auszug) im Sucher: Ort gegen SOFA `atco13`, Ausrichten zentriert
//! es, Umriss (Ellipse) mit richtiger Grösse und Lage (Positionswinkel gegen die Nordrichtung im Bild), Bildausschnitt
//! aus dem Kameraprofil, Objektbahn, Deep-Sky-Ebene mit Grenzhelligkeit.
#![allow(missing_docs)]

use pp_core::atmosphere::RefractionModel;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::provenance::DataSourceRef;
use pp_core::time::UtcInstant;
use pp_core::CoreResult;
use pp_geo::ElevationModel;
use pp_photo::CameraRigV1;
use pp_sky::{search, SkyData};
use pp_viewfinder::sky::{compose_sky, SkyInput, SkyOptions, SkyTargetView, OUTLINE_POINTS};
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

fn input(pointing: Option<(f64, f64)>, model: RefractionModel, focal: f64) -> SceneInput {
    SceneInput {
        camera: GeodeticPosition::from_degrees(LAT, LON, Height::new(501.6, VerticalReference::Egm2008).expect("h"))
            .expect("Ort"),
        target: None,
        rig: CameraRigV1::from_json(&format!(
            r#"{{"schemaVersion":1,"id":"9e4f0a2b-3c5d-4e6f-8a7b-2c3d4e5f6a01","label":"Test",
            "sensorWidthMm":36,"sensorHeightMm":24,"focalLengthMm":{focal},"cropMode":"FULL_SENSOR",
            "orientation":"LANDSCAPE","rollDeg":0,"distortionProfileId":null}}"#
        ))
        .expect("Rig"),
        pointing,
        instant: UtcInstant::parse_iso8601("2026-12-20T22:00:00Z").expect("Zeit"),
        max_distance_m: 10_000.0,
        refraction: model,
    }
}

fn scene(i: &SceneInput, dem: &Ground) -> Scene {
    compose(i, dem).expect("Szene").value
}

fn data() -> &'static SkyData {
    SkyData::embedded().as_ref().expect("mitgelieferte Daten")
}

fn target(
    i: &SceneInput,
    flat: &Ground,
    id: &str,
    options: SkyOptions,
) -> (SkyTargetView, pp_viewfinder::sky::SkyView) {
    let view = compose_sky(
        i,
        &scene(i, flat),
        flat,
        &SkyInput {
            data: data(),
            catalog: None,
            options,
            target_id: Some(id.into()),
        },
    )
    .expect("Himmel");
    (view.target.clone().expect("Ziel"), view)
}

#[test]
fn andromeda_position_outline_and_framing() {
    let flat = Ground { wall_m: None };
    let hit = &search(data(), None, "M31", 5)[0];
    assert_eq!(hit.id, "DSO NGC0224");
    // 1. Ort gegen SOFA atco13 (ohne Refraktion)
    let i0 = input(Some((270.0, 30.0)), RefractionModel::Geometric, 50.0);
    let (t0, _) = target(&i0, &flat, &hit.id, SkyOptions::default());
    assert!(t0.visible && t0.elevation_deg > 20.0, "{t0:?}");
    assert_eq!(t0.label, "M 31 · Andromedagalaxie (NGC 224)");
    let o = data().deep_sky.by_id("NGC0224").expect("M31");
    let jd_utc = pp_core::time::time_scales(i0.instant, None).expect("t").value.jd_utc;
    let (aob, zob, ..) = sofars::astro::atco13(
        o.ra_deg.to_radians(),
        o.dec_deg.to_radians(),
        0.0,
        0.0,
        0.0,
        0.0,
        2_451_545.0,
        jd_utc - 2_451_545.0,
        0.0,
        LON.to_radians(),
        LAT.to_radians(),
        501.6,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.55,
    )
    .expect("atco13");
    let d_az =
        ((t0.azimuth_deg - aob.to_degrees() + 540.0).rem_euclid(360.0) - 180.0) * t0.elevation_deg.to_radians().cos();
    let d_el = t0.elevation_deg - (90.0 - zob.to_degrees());
    assert!(
        d_az.abs() * 3600.0 < 1.0 && d_el.abs() * 3600.0 < 1.0,
        "Δaz {:.3}″ Δh {:.3}″",
        d_az * 3600.0,
        d_el * 3600.0
    );

    // 2. Ausrichten zentriert das Objekt; Umriss mit grosser Achse 2·f·tan(a/2) und Positionswinkel 35°.
    let f = 300.0;
    let i1 = input(Some((t0.azimuth_deg, t0.elevation_deg)), RefractionModel::Geometric, f);
    let (t1, view) = target(&i1, &flat, &hit.id, SkyOptions::default());
    let c = t1.image.expect("vor der Kamera");
    assert!(c.u.abs() < 1e-9 && c.v.abs() < 1e-9, "{c:?}");
    let d = t1.deep_sky.as_ref().expect("Deep-Sky-Angaben");
    assert_eq!(d.kind_de, "Galaxie");
    assert_eq!(d.outline.len(), OUTLINE_POINTS);
    let (a, b) = (d.outline[0], d.outline[OUTLINE_POINTS / 2]);
    let maj = o.major_arcmin.expect("Grösse") / 60.0;
    let expect_mm = 2.0 * f * (maj / 2.0).to_radians().tan();
    let got_mm = (a.x_mm - b.x_mm).hypot(a.y_mm - b.y_mm);
    assert!(
        (got_mm / expect_mm - 1.0).abs() < 0.005,
        "{got_mm} mm statt {expect_mm} mm"
    );
    // Nordrichtung im Bild aus einem Punkt 0,1° nördlich (unabhängig vom Ellipsenaufbau), Osten aus +0,1°/cos δ.
    let fov = scene(&i1, &flat).field_of_view.frame;
    let probe = |ra: f64, dec: f64| {
        let (frame, _) = pp_astro::stars::StarFrame::topocentric(
            &pp_astro::SofaEphemeris,
            &i1.camera,
            i1.instant,
            pp_astro::EarthOrientation::default(),
        )
        .expect("Rahmen");
        let (az, el) = frame.horizontal_fixed(ra.to_radians(), dec.to_radians());
        let p = pp_photo::CameraPointing {
            azimuth: pp_core::units::Angle::from_degrees(t1.azimuth_deg),
            elevation: pp_core::units::Angle::from_degrees(t1.elevation_deg),
            roll: pp_core::units::Angle::from_degrees(0.0),
        };
        p.project(&fov, az, el).expect("Bild")
    };
    let centre = probe(o.ra_deg, o.dec_deg);
    let north = probe(o.ra_deg, o.dec_deg + 0.1);
    let east = probe(o.ra_deg + 0.1 / o.dec_deg.to_radians().cos(), o.dec_deg);
    let ang = |p: pp_photo::ImagePoint| (p.y_mm - centre.y_mm).atan2(p.x_mm - centre.x_mm);
    let major_dir = (a.y_mm - centre.y_mm).atan2(a.x_mm - centre.x_mm);
    let diff = |x: f64, y: f64| ((x - y).to_degrees() + 540.0).rem_euclid(360.0) - 180.0;
    // Positionswinkel: von Nord zur grossen Achse 35° in Richtung Ost
    let pa = diff(major_dir, ang(north));
    let towards_east = diff(ang(east), ang(north)).signum();
    assert!((pa * towards_east - 35.0).abs() < 0.5, "PA im Bild {pa:.2}°");

    // 3. Bildausschnitt aus dem Kameraprofil (36 × 24 mm, 300 mm)
    let fr = d.framing.as_ref().expect("Bildausschnitt");
    assert!((fr.major_deg - maj).abs() < 1e-12);
    assert!((fr.frame_width_deg - 2.0 * (18.0_f64 / f).atan().to_degrees()).abs() < 1e-9);
    let h_expect = 24.0 / (4.0 * (maj / 2.0).to_radians().tan());
    assert!(
        (fr.focal_for_half_height_mm - h_expect).abs() < 1e-6,
        "{}",
        fr.focal_for_half_height_mm
    );
    assert!((fr.focal_for_half_height_mm - 232.0).abs() < 1.0);
    // Ausdehnung der gedrehten Ellipse (Halbachsen a, b, Winkel φ zur Waagrechten): halbe Breite
    // √(a²cos²φ + b²sin²φ), halbe Höhe √(a²sin²φ + b²cos²φ); bei 3° Grösse genügt die Kleinwinkel-Näherung (< 1 %).
    let (sa, sb, phi) = (maj / 2.0, fr.minor_deg / 2.0, fr.orientation_deg.to_radians());
    let hw = (sa * sa * phi.cos().powi(2) + sb * sb * phi.sin().powi(2)).sqrt();
    let hh = (sa * sa * phi.sin().powi(2) + sb * sb * phi.cos().powi(2)).sqrt();
    assert!(
        (fr.width_fraction / (2.0 * hw / fr.frame_width_deg) - 1.0).abs() < 0.02,
        "{fr:?}"
    );
    assert!(
        (fr.height_fraction / (2.0 * hh / fr.frame_height_deg) - 1.0).abs() < 0.02,
        "{fr:?}"
    );
    assert!(fr.fits && fr.height_fraction > 0.5, "{fr:?}");
    let o_axis = diff(major_dir, 0.0);
    let o_axis = if o_axis > 90.0 {
        o_axis - 180.0
    } else if o_axis <= -90.0 {
        o_axis + 180.0
    } else {
        o_axis
    };
    assert!(
        (fr.orientation_deg - o_axis).abs() < 0.01,
        "{} vs {o_axis}",
        fr.orientation_deg
    );
    // Gleiches Objekt mit 600 mm: passt nicht mehr; mit 50 mm: kleiner Anteil
    let (t600, _) = target(
        &input(
            Some((t0.azimuth_deg, t0.elevation_deg)),
            RefractionModel::Geometric,
            600.0,
        ),
        &flat,
        &hit.id,
        SkyOptions::default(),
    );
    let f600 = t600.deep_sky.expect("DS").framing.expect("Ausschnitt");
    assert!(!f600.fits && f600.height_fraction > 1.0, "{f600:?}");
    let (t50, _) = target(
        &input(
            Some((t0.azimuth_deg, t0.elevation_deg)),
            RefractionModel::Geometric,
            50.0,
        ),
        &flat,
        &hit.id,
        SkyOptions::default(),
    );
    let f50 = t50.deep_sky.expect("DS").framing.expect("Ausschnitt");
    assert!(
        f50.fits && f50.width_fraction < 0.2 && f50.height_fraction < 0.2,
        "{f50:?}"
    );

    // 4. Deep-Sky-Ebene: M 31, M 32 und M 110 im Bild; ausgeschaltet keine.
    for m in ["M 31", "M 32", "M 110"] {
        assert!(view.deep_sky.iter().any(|v| v.designation == m), "{m} fehlt");
    }
    let m31 = view.deep_sky.iter().find(|v| v.designation == "M 31").expect("M31");
    assert_eq!(m31.outline.len(), OUTLINE_POINTS);
    assert_eq!(m31.name.as_deref(), Some("Andromedagalaxie"));
    let (_, off) = target(
        &i1,
        &flat,
        &hit.id,
        SkyOptions {
            deep_sky: false,
            ..SkyOptions::default()
        },
    );
    assert!(off.deep_sky.is_empty());
    // Grenzhelligkeit 5: nur M 31 (3,4 mag) bleibt, M 32 (8,1) und M 110 (8,1) entfallen
    let (_, bright) = target(
        &i1,
        &flat,
        &hit.id,
        SkyOptions {
            deep_sky_magnitude: 5.0,
            ..SkyOptions::default()
        },
    );
    assert!(bright.deep_sky.iter().any(|v| v.designation == "M 31"));
    assert!(!bright.deep_sky.iter().any(|v| v.designation == "M 32"));
}

#[test]
fn object_path_and_limits() {
    let flat = Ground { wall_m: None };
    let i = input(Some((270.0, 30.0)), RefractionModel::Standard, 50.0);
    let (t, _) = target(&i, &flat, "DSO NGC1976", SkyOptions::default());
    // ± 6 h in 10-Minuten-Schritten, auf volle 10 Minuten
    assert_eq!(t.path.len(), 73);
    assert!(t
        .path
        .iter()
        .all(|p| (p.utc.unix_seconds() as i64).rem_euclid(600) == 0));
    let now = t
        .path
        .iter()
        .find(|p| p.utc == i.instant)
        .expect("Zeitpunkt in der Bahn");
    assert!((now.azimuth_deg - t.azimuth_deg).abs() < 1e-9 && (now.elevation_deg - t.elevation_deg).abs() < 1e-9);
    // Orionnebel: Kulmination ≈ 90 − (46,95 + 5,4) ≈ 37,7° (mit Refraktion etwas höher)
    let top = t.path.iter().map(|p| p.elevation_deg).fold(f64::MIN, f64::max);
    assert!((top - 37.7).abs() < 0.3, "{top}");
    // Sterne haben eine Bahn, aber keine Deep-Sky-Angaben
    let (sirius, _) = target(&i, &flat, "IAU Sirius", SkyOptions::default());
    assert!(sirius.deep_sky.is_none() && sirius.path.len() == 73);
    // Ungültige Grenzhelligkeit
    let bad = compose_sky(
        &i,
        &scene(&i, &flat),
        &flat,
        &SkyInput {
            data: data(),
            catalog: None,
            options: SkyOptions {
                deep_sky_magnitude: 20.0,
                ..SkyOptions::default()
            },
            target_id: None,
        },
    );
    assert!(bad.is_err());
}

/// Ein Ziel aus einem Katalog-Plugin (`PLG …`) steht im Sucher an derselben Stelle wie dasselbe Objekt aus OpenNGC.
#[test]
fn plugin_target_matches_the_same_catalog_position() {
    let flat = Ground { wall_m: None };
    let i = input(Some((270.0, 30.0)), RefractionModel::Standard, 50.0);
    let (own, _) = target(&i, &flat, "DSO NGC1976", SkyOptions::default());
    let o = SkyData::embedded()
        .as_ref()
        .expect("Daten")
        .deep_sky
        .by_id("NGC1976")
        .expect("M42")
        .clone();
    let id = format!("PLG {};{};-;Orionnebel (Plugin Test)", o.ra_deg, o.dec_deg);
    let (plugin, _) = target(&i, &flat, &id, SkyOptions::default());
    assert_eq!(plugin.label, "Orionnebel (Plugin Test)");
    assert!(plugin.deep_sky.is_none());
    // OpenNGC trägt für M 42 eine Eigenbewegung ein; das Plugin-Ziel hat keine: Unterschied weit unter 0,01°.
    assert!(
        (plugin.azimuth_deg - own.azimuth_deg).abs() < 0.01,
        "{} {}",
        plugin.azimuth_deg,
        own.azimuth_deg
    );
    assert!((plugin.elevation_deg - own.elevation_deg).abs() < 0.01);
}

/// Punkt im Vieleck (Strahlverfahren) in Bildkoordinaten.
fn inside(poly: &[pp_photo::ImagePoint], u: f64, v: f64) -> bool {
    let mut c = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (&poly[i], &poly[j]);
        if (a.v > v) != (b.v > v) && u < (b.u - a.u) * (v - a.v) / (b.v - a.v) + a.u {
            c = !c;
        }
        j = i;
    }
    c
}

fn extent(poly: &[pp_photo::ImagePoint]) -> (f64, f64) {
    let (mut u0, mut u1, mut v0, mut v1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for p in poly {
        u0 = u0.min(p.u);
        u1 = u1.max(p.u);
        v0 = v0.min(p.v);
        v1 = v1.max(p.v);
    }
    (u1 - u0, v1 - v0)
}

#[test]
fn the_orion_nebula_has_real_contours_around_its_centre_and_andromeda_keeps_the_ellipse() {
    let flat = Ground { wall_m: None };
    let hit = &search(data(), None, "M42", 5)[0];
    assert_eq!(hit.id, "DSO NGC1976");
    // Sucher auf das Objekt ausrichten (erst grob, dann auf die berechnete Richtung), 100 mm.
    let rough = input(Some((180.0, 35.0)), RefractionModel::Geometric, 100.0);
    let (t0, _) = target(&rough, &flat, &hit.id, SkyOptions::default());
    assert!(t0.visible, "{t0:?}");
    let i = input(
        Some((t0.azimuth_deg, t0.elevation_deg)),
        RefractionModel::Geometric,
        100.0,
    );
    let (t, _) = target(&i, &flat, &hit.id, SkyOptions::default());
    let deep = t.deep_sky.as_ref().expect("Deep-Sky-Angaben");
    // Mehrere Umrisse (Helligkeitsstufen, Teile), jeder geschlossen und im Bild.
    assert!(deep.contours.len() >= 3, "{}", deep.contours.len());
    for c in &deep.contours {
        assert!(c.len() >= 3);
        assert!(c.iter().all(|p| p.u.abs() < 1.5 && p.v.abs() < 1.5));
    }
    // Der Mittelpunkt (Bildmitte, weil ausgerichtet) liegt in mindestens einem Umriss.
    assert!(
        deep.contours.iter().any(|c| inside(c, 0.0, 0.0)),
        "Mitte liegt in keinem Umriss"
    );
    // Grösse gegen die Datei: der grösste Umriss (schwächste Helligkeitsstufe) misst dort 224′ × 173′ (RA·cos δ, Dec, aus
    // der Datei gemessen), die Katalog-Ellipse 90′ × 60′; die Bildflächen verhalten sich wie (224·173)/(90·60) = 7,2.
    let (ew, eh) = extent(&deep.outline);
    let sizes: Vec<(f64, f64)> = deep.contours.iter().map(|c| extent(c)).collect();
    let (cw, ch) = sizes
        .iter()
        .fold((0.0_f64, 0.0_f64), |a, b| (a.0.max(b.0), a.1.max(b.1)));
    let ratio = (cw * ch) / (ew * eh);
    assert!(
        (6.5..8.0).contains(&ratio),
        "Fläche des grössten Umrisses {ratio:.2}-fach der Ellipse"
    );
    // Die Umrisse sind ineinander gestaffelt: der kleinste (21′ × 20′) ist deutlich kleiner als der grösste.
    let smallest = sizes.iter().map(|s| s.0 * s.1).fold(f64::MAX, f64::min);
    assert!(smallest < 0.05 * cw * ch, "kleinster Umriss {smallest:.4}");

    // Ohne echte Umrisse bleibt es bei der Ellipse.
    let m31 = &search(data(), None, "M31", 5)[0];
    let i31 = input(Some((270.0, 30.0)), RefractionModel::Geometric, 50.0);
    let (t31, _) = target(&i31, &flat, &m31.id, SkyOptions::default());
    let d31 = t31.deep_sky.as_ref().expect("M 31");
    assert!(d31.contours.is_empty());
    assert_eq!(d31.outline.len(), OUTLINE_POINTS);
}
