//! Abnahme AST-005: «Katalogobjekte nach ID suchbar und korrekt im Sucher projiziert.»
//!
//! Sterne aus einem kleinen synthetischen Katalog (Werte wie Hipparcos), synthetisches Gelände.
//! Geprüft: Ausrichtung auf ein gesuchtes Objekt zentriert es; Azimut/Höhe stimmen mit SOFA `atco13`
//! überein; Grenzhelligkeit, Gelände-Verdeckung, Linien und Beschriftungen; ohne Paket die IAU-Liste.
#![allow(missing_docs)]

use pp_core::atmosphere::RefractionModel;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::provenance::DataSourceRef;
use pp_core::time::UtcInstant;
use pp_core::CoreResult;
use pp_geo::ElevationModel;
use pp_photo::CameraRigV1;
use pp_sky::{search, SkyData, StarCatalog, StarRecord};
use pp_viewfinder::sky::{compose_sky, SkyInput, SkyOptions};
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

#[test]
fn searched_star_is_centred_and_matches_sofa() {
    let cat = catalogue();
    let flat = Ground { wall_m: None };
    let hit = &search(data(), Some(&cat), "Sirius", 5)[0];
    assert_eq!(hit.id, "HIP 32349");
    let sky = |target: &str| SkyInput {
        data: data(),
        catalog: Some(&cat),
        options: SkyOptions::default(),
        target_id: Some(target.into()),
    };
    // 1. Erste Szene (Blick irgendwohin) liefert Azimut/Höhe des Ziels.
    let i0 = input(Some((90.0, 10.0)), RefractionModel::Geometric, 50.0);
    let t0 = compose_sky(&i0, &scene(&i0, &flat), &flat, &sky(&hit.id))
        .expect("Himmel")
        .target
        .expect("Ziel");
    assert!(t0.visible && t0.from_catalog && t0.elevation_deg > 5.0, "{t0:?}");
    assert_eq!(t0.label, "Sirius (α CMa, HIP 32349)");
    // 2. Gegen SOFA atco13 (ICRS → beobachtet, ohne Refraktion, Katalog auf J2000 fortgeschrieben).
    let s = cat.by_hip(32349).expect("Sirius").catalog_star();
    let (ra0, dec0) = pp_astro::stars::ra_dec(s.direction_at(2000.0));
    let jd_utc = pp_core::time::time_scales(i0.instant, None).expect("t").value.jd_utc;
    let (aob, zob, ..) = sofars::astro::atco13(
        ra0,
        dec0,
        s.pm_ra_cos_dec_rad_per_year / dec0.cos(),
        s.pm_dec_rad_per_year,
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
    // 3. Sucher auf das Ziel ausrichten: Ziel und Stern liegen in der Bildmitte.
    for model in [RefractionModel::Geometric, RefractionModel::Standard] {
        let probe = compose_sky(&i0, &scene(&i0, &flat), &flat, &sky(&hit.id))
            .expect("Himmel")
            .target
            .expect("Ziel");
        let probe = if model == RefractionModel::Geometric {
            probe
        } else {
            let im = input(Some((90.0, 10.0)), model, 50.0);
            compose_sky(&im, &scene(&im, &flat), &flat, &sky(&hit.id))
                .expect("Himmel")
                .target
                .expect("Ziel")
        };
        let i1 = input(Some((probe.azimuth_deg, probe.elevation_deg)), model, 200.0);
        let view = compose_sky(&i1, &scene(&i1, &flat), &flat, &sky(&hit.id)).expect("Himmel");
        let t = view.target.expect("Ziel");
        let img = t.image.expect("vor der Kamera");
        assert!(img.u.abs() < 1e-9 && img.v.abs() < 1e-9, "{model:?}: {img:?}");
        let star = view.stars.iter().find(|s| s.hip == 32349).expect("Sirius im Bild");
        assert!(star.image.u.abs() < 1e-9 && star.image.v.abs() < 1e-9);
        assert_eq!(star.name.as_deref(), Some("Sirius"));
    }
    // Mit Refraktion steht der Stern höher (Sæmundsson, Standardatmosphäre).
    let is = input(Some((90.0, 10.0)), RefractionModel::Standard, 50.0);
    let ts = compose_sky(&is, &scene(&is, &flat), &flat, &sky(&hit.id))
        .expect("Himmel")
        .target
        .expect("Ziel");
    assert!(ts.elevation_deg > ts.elevation_airless_deg);
    assert!((ts.elevation_airless_deg - t0.elevation_deg).abs() < 1e-9);
}

#[test]
fn limiting_magnitude_lines_labels_and_polaris() {
    let cat = catalogue();
    let flat = Ground { wall_m: None };
    // Orion im Weitwinkel suchen und ausrichten.
    let hit = search(data(), Some(&cat), "Orion", 5)
        .into_iter()
        .find(|h| h.id == "CON Ori")
        .expect("Orion");
    let opts = SkyOptions {
        limiting_magnitude: 0.5,
        borders: true,
        ..SkyOptions::default()
    };
    let i0 = input(Some((90.0, 10.0)), RefractionModel::Standard, 24.0);
    let mk = |opts: SkyOptions| SkyInput {
        data: data(),
        catalog: Some(&cat),
        options: opts,
        target_id: Some(hit.id.clone()),
    };
    let t = compose_sky(&i0, &scene(&i0, &flat), &flat, &mk(opts))
        .expect("Himmel")
        .target
        .expect("Ziel");
    let i1 = input(
        Some((t.azimuth_deg, t.elevation_deg.max(5.0))),
        RefractionModel::Standard,
        24.0,
    );
    let v = compose_sky(&i1, &scene(&i1, &flat), &flat, &mk(opts)).expect("Himmel");
    // Grenzhelligkeit 0,5 mag: nur Sirius (−1,44), Rigel (0,18), Beteigeuze (0,45) – sofern im Bild.
    assert!(
        v.stars.iter().all(|s| s.mag <= 0.5),
        "{:?}",
        v.stars.iter().map(|s| s.hip).collect::<Vec<_>>()
    );
    assert!(v.stars.iter().any(|s| s.hip == 27989) && v.stars.iter().any(|s| s.hip == 24436));
    assert!(
        !v.stars.iter().any(|s| s.hip == 25336),
        "Bellatrix (1,64 mag) liegt unter der Grenze"
    );
    assert!(v.catalog_loaded && v.catalog_stars == 6);
    assert!(!v.lines.is_empty(), "Orion-Figur");
    assert!(!v.borders.is_empty(), "Grenzen");
    assert!(v.labels.iter().any(|l| l.id == "Ori" && l.name == "Orion"));
    assert!(v.lines.iter().flatten().all(|p| p.u.is_finite() && p.v.is_finite()));
    // Ausgeschaltet: keine Linien, keine Beschriftung, keine Sterne.
    let off = SkyOptions {
        stars: false,
        lines: false,
        borders: false,
        labels: false,
        ..opts
    };
    let v = compose_sky(&i1, &scene(&i1, &flat), &flat, &mk(off)).expect("Himmel");
    assert!(v.stars.is_empty() && v.lines.is_empty() && v.borders.is_empty() && v.labels.is_empty());
    // Polarstern: Höhe ≈ geografische Breite (Abstand zum Pol < 0,75°).
    let pol = SkyInput {
        target_id: Some("HIP 11767".into()),
        ..mk(SkyOptions::default())
    };
    let g = input(Some((0.0, 45.0)), RefractionModel::Geometric, 50.0);
    let p = compose_sky(&g, &scene(&g, &flat), &flat, &pol)
        .expect("Himmel")
        .target
        .expect("Polaris");
    assert!((p.elevation_deg - LAT).abs() < 0.75, "Polaris {:.3}°", p.elevation_deg);
    assert!(
        (p.dec_of_date_deg - 89.4).abs() < 0.2,
        "δ des Datums {:.3}°",
        p.dec_of_date_deg
    );
    // Ungültige Grenzhelligkeit
    let bad = SkyOptions {
        limiting_magnitude: 13.0,
        ..SkyOptions::default()
    };
    assert!(compose_sky(&g, &scene(&g, &flat), &flat, &mk(bad)).is_err());
}

#[test]
fn terrain_hides_stars_and_target() {
    let cat = catalogue();
    let wall = Ground { wall_m: Some(2_600.0) }; // ab 2 km eine Wand: Geländekante bei etwa 45°
    let sky = SkyInput {
        data: data(),
        catalog: Some(&cat),
        options: SkyOptions {
            limiting_magnitude: 6.0,
            ..SkyOptions::default()
        },
        target_id: Some("HIP 32349".into()),
    };
    let i = input(Some((150.0, 20.0)), RefractionModel::Standard, 50.0); // Bild reicht bis etwa 33° Höhe
    let s = scene(&i, &wall);
    let v = compose_sky(&i, &s, &wall, &sky).expect("Himmel");
    let t = v.target.expect("Ziel");
    assert!(
        t.terrain_elevation_deg > 40.0,
        "Geländekante {:.1}°",
        t.terrain_elevation_deg
    );
    assert!(!t.visible, "Sirius hinter der Wand");
    assert!(v.stars.is_empty(), "keine Sterne unter der Geländekante");
    assert!(v.lines.iter().flatten().all(|p| p.v > -2.0));
}

#[test]
fn without_package_named_stars_from_iau_list() {
    let flat = Ground { wall_m: None };
    let sky = SkyInput {
        data: data(),
        catalog: None,
        options: SkyOptions::default(),
        target_id: Some("HIP 27989".into()),
    };
    let i = input(Some((110.0, 30.0)), RefractionModel::Standard, 14.0);
    let v = compose_sky(&i, &scene(&i, &flat), &flat, &sky).expect("Himmel");
    assert!(!v.catalog_loaded);
    assert!(v.notes.iter().any(|n| n.contains("Sternkatalog nicht installiert")));
    assert!(v.notes.iter().any(|n| n.contains("IAU-Namensliste")));
    assert!(!v.stars.is_empty() && v.stars.iter().all(|s| s.name.is_some() && s.mag <= 6.0));
    let t = v.target.expect("Beteigeuze");
    assert!(!t.from_catalog && t.label.starts_with("Betelgeuse"));
}

/// Ein im Projekt gespeichertes Objekt, das hier fehlt (Stern ohne Katalog und ohne Namen): Hinweis statt Fehler.
#[test]
fn unknown_target_is_a_note_not_an_error() {
    let flat = Ground { wall_m: None };
    let sky = SkyInput {
        data: data(),
        catalog: None,
        options: SkyOptions::default(),
        target_id: Some("HIP 99999999".into()),
    };
    let i = input(Some((110.0, 30.0)), RefractionModel::Standard, 14.0);
    let v = compose_sky(&i, &scene(&i, &flat), &flat, &sky).expect("Himmel");
    assert!(v.target.is_none());
    assert!(v
        .notes
        .iter()
        .any(|n| n.contains("HIP 99999999") && n.contains("nicht gefunden")));
}

/// Abnahme AST-004: «Referenzdaten ergeben eine stimmige galaktische Ausrichtung.»
/// Galaktisches Zentrum (Sgr A*) gegen SOFA `atco13`; Ausrichtung zentriert es; Band und Äquator liegen im Bild.
#[test]
fn milky_way_centre_matches_sofa_and_band_is_drawn() {
    let flat = Ground { wall_m: None };
    let sky = SkyInput {
        data: data(),
        catalog: None,
        options: SkyOptions::default(),
        target_id: None,
    };
    let summer = |pointing: Option<(f64, f64)>, focal: f64| SceneInput {
        instant: UtcInstant::parse_iso8601("2027-08-10T21:00:00Z").expect("Zeit"),
        ..input(pointing, RefractionModel::Geometric, focal)
    };
    let i0 = summer(Some((180.0, 20.0)), 24.0);
    let mw = compose_sky(&i0, &scene(&i0, &flat), &flat, &sky)
        .expect("Himmel")
        .milky_way
        .expect("Milchstrasse");
    let c = &mw.center;
    // SOFA atco13 für Sgr A* (ICRS, ohne Eigenbewegung, ohne Refraktion).
    let jd_utc = pp_core::time::time_scales(i0.instant, None).expect("t").value.jd_utc;
    let (aob, zob, ..) = sofars::astro::atco13(
        pp_astro::galactic::SGR_A_STAR_RA_DEG.to_radians(),
        pp_astro::galactic::SGR_A_STAR_DEC_DEG.to_radians(),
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
        0.0,
    )
    .expect("atco13");
    let (az_ref, el_ref) = (aob.to_degrees().rem_euclid(360.0), 90.0 - zob.to_degrees());
    assert!(
        ((c.azimuth_deg - az_ref + 540.0).rem_euclid(360.0) - 180.0).abs() * 3600.0 < 2.0,
        "Az {:.5} vs {:.5}",
        c.azimuth_deg,
        az_ref
    );
    assert!(
        (c.elevation_deg - el_ref).abs() * 3600.0 < 2.0,
        "Höhe {:.5} vs {:.5}",
        c.elevation_deg,
        el_ref
    );
    // Im August um 23 Uhr MESZ steht das Zentrum tief im Süden (Breite 47°: höchstens 90 − 47 − 29 = 14°).
    assert!(c.elevation_deg > 5.0 && c.elevation_deg < 14.1, "{c:?}");
    assert!((170.0..230.0).contains(&c.azimuth_deg), "{c:?}");
    // Ausrichten: Zentrum in der Bildmitte, Band und Äquator im Bild.
    let i1 = summer(Some((c.azimuth_deg, c.elevation_deg)), 24.0);
    let mw = compose_sky(&i1, &scene(&i1, &flat), &flat, &sky)
        .expect("Himmel")
        .milky_way
        .expect("Milchstrasse");
    let img = mw.center.image.expect("im Bild");
    assert!(img.u.abs() < 1e-3 && img.v.abs() < 1e-3, "{img:?}");
    assert!(mw.center.visible);
    assert!(mw.band.len() >= 5, "Band: {} Vierecke", mw.band.len());
    assert!(mw.equator.iter().map(Vec::len).sum::<usize>() >= 10, "Äquator");
    // Der Äquator läuft durch das Zentrum: ein Äquatorpunkt liegt nahe der Bildmitte.
    let nearest = mw
        .equator
        .iter()
        .flatten()
        .map(|p| p.u.hypot(p.v))
        .fold(f64::MAX, f64::min);
    assert!(nearest < 0.05, "Abstand Äquator–Mitte {nearest}");
    // Ausgeschaltet
    let off = SkyInput {
        options: SkyOptions {
            milky_way: false,
            ..SkyOptions::default()
        },
        ..sky
    };
    assert!(compose_sky(&i1, &scene(&i1, &flat), &flat, &off)
        .expect("Himmel")
        .milky_way
        .is_none());
    // Fehlt das Feld in den Einstellungen, ist die Milchstrasse eingeschaltet.
    let o: SkyOptions =
        serde_json::from_str(r#"{"stars":true,"limitingMagnitude":6,"lines":true,"borders":false,"labels":true}"#)
            .expect("JSON");
    assert!(o.milky_way);
}
