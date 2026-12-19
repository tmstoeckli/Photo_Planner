//! Tests des mitgelieferten OpenNGC-Auszugs (AST-006): Vollständigkeit, Bezeichnungen, Suche, Auflösung.

use pp_sky::deepsky::{designation, GERMAN_NAMES};
use pp_sky::{search, HitKind, SkyData};

fn data() -> &'static SkyData {
    SkyData::embedded().as_ref().expect("mitgelieferte Daten")
}

#[test]
fn extract_is_complete() {
    let c = &data().deep_sky;
    assert_eq!(c.len(), 13_371, "Objekte ohne NonEx und Duplikate");
    assert_eq!(c.duplicates, 652, "alle Duplikate einem Hauptobjekt zugeordnet");
    for m in 1..=110u16 {
        let o = c.find(&format!("M {m}")).unwrap_or_else(|| panic!("M {m} fehlt"));
        assert!(o.messier == Some(m) || m == 102, "M {m} → {}", o.id);
    }
    // M 102 ist in OpenNGC ein Duplikat von M 101
    assert_eq!(c.find("M102").expect("M102").id, "NGC5457");
    for (id, name) in GERMAN_NAMES {
        let o = c.by_id(id).unwrap_or_else(|| panic!("{id} ({name}) fehlt"));
        assert_eq!(o.name_de.as_deref(), Some(*name));
    }
    let ngc = c.objects.iter().filter(|o| o.id.starts_with("NGC")).count();
    let ic = c.objects.iter().filter(|o| o.id.starts_with("IC")).count();
    assert!(ngc > 7_700 && ic > 5_000, "NGC {ngc}, IC {ic}");
}

/// Örter und Grössen bekannter Objekte gegen unabhängige Werte (SIMBAD, gerundet; Toleranz 1,5′ bzw. 25 % – Grössen sind je nach Quelle und Isophote verschieden).
#[test]
fn known_objects_match_independent_values() {
    let c = &data().deep_sky;
    // (Bezeichnung, RA°, Dec°, grosse Achse ′ ungefähr)
    let cases: &[(&str, f64, f64, Option<f64>)] = &[
        ("M 31", 10.684_7, 41.269_1, Some(178.0)), // SIMBAD 00 42 44.33 +41 16 07.5
        ("M 42", 83.822_1, -5.391_1, Some(90.0)),  // 05 35 17.3 −05 23 28 (Nebelzentrum)
        ("M 51", 202.469_6, 47.195_3, Some(13.7)), // 13 29 52.7 +47 11 43
        ("M 57", 283.396_3, 33.029_2, Some(1.4)),  // 18 53 35.1 +33 01 45
        ("M 13", 250.423_5, 36.461_3, Some(20.0)), // 16 41 41.6 +36 27 41 (sichtbar ≈ 20′)
        ("M 45", 56.85, 24.116_7, None), // 03 47 24 +24 07 00 (Haufenmitte; Ausdehnung je nach Quelle 110′–150′)
    ];
    for &(d, ra, dec, maj) in cases {
        let o = c.find(d).unwrap_or_else(|| panic!("{d}"));
        let dra = (o.ra_deg - ra) * dec.to_radians().cos() * 60.0;
        let ddec = (o.dec_deg - dec) * 60.0;
        assert!(dra.hypot(ddec) < 1.5, "{d}: Ort {:.2}′ daneben", dra.hypot(ddec));
        let m = o.major_arcmin.expect("Grösse");
        if let Some(maj) = maj {
            assert!((m - maj).abs() / maj < 0.25, "{d}: grosse Achse {m}′");
        }
    }
    let m31 = c.find("M31").expect("M31");
    assert_eq!(m31.kind_de(), "Galaxie");
    assert_eq!(m31.position_angle_deg, Some(35.0));
    assert_eq!(m31.label(), "M 31 · Andromedagalaxie (NGC 224)");
    assert_eq!(designation(&m31.id), "NGC 224");
}

#[test]
fn search_by_designation_and_name() {
    let d = data();
    let first = |q: &str| {
        search(d, None, q, 10)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("{q}: nichts"))
    };
    for q in [
        "M31",
        "m 31",
        "Messier 31",
        "NGC 224",
        "ngc0224",
        "Andromedagalaxie",
        "andromeda galaxy",
    ] {
        let h = first(q);
        assert_eq!(h.id, "DSO NGC0224", "{q}");
        assert_eq!(h.kind, HitKind::DeepSky);
        assert_eq!(h.object_type.as_deref(), Some("Galaxie"));
    }
    assert_eq!(first("NGC 7000").id, "DSO NGC7000");
    assert_eq!(first("IC 434").id, "DSO IC0434");
    assert_eq!(first("Plejaden").id, "DSO Mel022");
    assert_eq!(first("Pferdekopf").id, "DSO B033");
    // Varianten mit Zusatzbuchstaben folgen dem genauen Treffer
    let v = search(d, None, "NGC 5866", 10);
    assert_eq!(v[0].id, "DSO NGC5866");
    assert!(v.iter().any(|h| h.id == "DSO NGC5866B"));
    // Sterne bleiben vorne, Deep-Sky-Namen folgen
    let o = search(d, None, "Orion", 20);
    assert_eq!(o[0].kind, HitKind::Constellation);
    assert!(o.iter().any(|h| h.id == "DSO NGC1976"));
    // Reine Zahl bleibt eine HIP-Nummer
    assert_eq!(search(d, None, "32349", 5)[0].kind, HitKind::Star);
}

#[test]
fn resolve_deep_sky_target() {
    let d = data();
    let t = d.resolve(None, "DSO NGC1976").expect("M42");
    assert_eq!(t.kind, HitKind::DeepSky);
    assert_eq!(t.label, "M 42 · Orionnebel (NGC 1976)");
    let o = t.deep_sky.expect("Objekt");
    assert_eq!(o.major_arcmin, Some(90.0));
    assert!((t.star.ra_rad.to_degrees() - o.ra_deg).abs() < 1e-12);
    assert!(d.resolve(None, "DSO IC0067").is_err(), "NonEx");
    assert!(d.resolve(None, "DSO M102").is_err(), "nur Kennungen von Hauptobjekten");
}

#[test]
fn resolve_plugin_target_is_self_contained_and_checked() {
    let d = data();
    let t = d
        .resolve(None, "PLG 10.6847;41.2687;3.4;Andromedagalaxie (Plugin)")
        .expect("Plugin-Ziel");
    assert_eq!(t.label, "Andromedagalaxie (Plugin)");
    assert_eq!(t.mag, Some(3.4));
    assert!((t.star.ra_rad.to_degrees() - 10.6847).abs() < 1e-12);
    assert!((t.star.dec_rad.to_degrees() - 41.2687).abs() < 1e-12);
    assert!(d
        .resolve(None, "PLG 10.0;20.0;-;Ohne Helligkeit; mit Strichpunkt")
        .expect("ohne mag")
        .mag
        .is_none());
    for bad in [
        "PLG 360;0;1;x",
        "PLG -1;0;1;x",
        "PLG 10;91;1;x",
        "PLG 10;0;99;x",
        "PLG 10;0;1;",
        "PLG 10;0;1",
        "PLG NaN;0;1;x",
        "PLG a;b;c;d",
    ] {
        assert!(d.resolve(None, bad).is_err(), "{bad}");
    }
}
