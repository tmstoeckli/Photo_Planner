//! Tests der Himmelsdaten (AST-005): Hipparcos-Leser, Sternpaket, Sternbilder, IAU-Namen, Suche.

use pp_sky::hipparcos::{parse_catalog, parse_line, write_package, StarCatalog, MAGIC, RECORD_BYTES};
use pp_sky::{search, HitKind, SkyData};

/// Baut eine Zeile im Format von `hip_main.dat` (Bytepositionen laut CDS-ReadMe, 1-basiert).
fn line(hip: u32, hms: (&str, &str), vmag: &str, deg: (&str, &str), plx: &str, pm: (&str, &str), bv: &str) -> String {
    let mut b = vec![b' '; 451];
    let mut put = |from: usize, s: &str| b[from - 1..from - 1 + s.len()].copy_from_slice(s.as_bytes());
    put(1, "H");
    put(9, &format!("{hip:>6}"));
    put(18, hms.0);
    put(30, hms.1);
    put(42, &format!("{vmag:>5}"));
    put(52, &format!("{:>12}", deg.0));
    put(65, &format!("{:>12}", deg.1));
    put(80, &format!("{plx:>7}"));
    put(88, &format!("{:>8}", pm.0));
    put(97, &format!("{:>8}", pm.1));
    put(246, &format!("{bv:>6}"));
    String::from_utf8(b).expect("ASCII")
}

fn sample() -> String {
    [
        // Sirius (Werte wie im Katalog)
        line(
            32349,
            ("06 45 08.92", "-16 42 58.0"),
            "-1.44",
            ("101.28715533", "-16.71611586"),
            "379.21",
            ("-546.01", "-1223.08"),
            "0.009",
        ),
        // Ohne Astrometrie: Ort aus RAhms/DEdms, ohne Eigenbewegung
        line(
            99999,
            ("12 00 00.00", "+45 30 00.0"),
            " 9.10",
            ("", ""),
            "",
            ("", ""),
            "",
        ),
        // Ohne Helligkeit: ausgelassen
        line(
            12345,
            ("01 00 00.00", "+10 00 00.0"),
            "",
            ("15.00000000", "10.00000000"),
            "1.00",
            ("1.00", "2.00"),
            "",
        ),
        // Wega
        line(
            91262,
            ("18 36 56.19", "+38 46 58.8"),
            " 0.03",
            ("279.23473479", "38.78368896"),
            "128.93",
            ("201.02", "287.46"),
            "-0.001",
        ),
    ]
    .join("\n")
}

#[test]
fn hipparcos_lines_are_read_with_fallback_and_skips() {
    let (stars, stats) = parse_catalog(&sample()).expect("lesbar");
    assert_eq!(stats.lines, 4);
    assert_eq!(stats.stars, 3);
    assert_eq!(stats.without_magnitude, 1);
    assert_eq!(stats.position_from_hms, 1);
    // Nach Helligkeit sortiert: Sirius, Wega, HIP 99999
    assert_eq!(stars.iter().map(|s| s.hip).collect::<Vec<_>>(), [32349, 91262, 99999]);
    let s = &stars[0];
    assert!((s.ra_deg - 101.287_155_33).abs() < 1e-9 && (s.dec_deg + 16.716_115_86).abs() < 1e-9);
    assert!((s.pm_dec_mas + 1223.08).abs() < 1e-3 && (s.plx_mas - 379.21).abs() < 1e-3);
    let h = &stars[2];
    assert!((h.ra_deg - 180.0).abs() < 1e-9 && (h.dec_deg - 45.5).abs() < 1e-9);
    assert_eq!((h.pm_ra_mas, h.pm_dec_mas), (0.0, 0.0));
    assert!(h.bv.is_nan() && h.plx_mas.is_nan());
    assert!(parse_line("H unbrauchbar").is_err());
}

#[test]
fn star_package_roundtrip_and_validation() {
    let (stars, _) = parse_catalog(&sample()).expect("lesbar");
    let bytes = write_package(&stars);
    assert_eq!(&bytes[..8], MAGIC);
    assert_eq!(bytes.len(), 12 + 3 * RECORD_BYTES);
    let cat = StarCatalog::read_package(&bytes).expect("gültig");
    assert_eq!(cat.len(), 3);
    assert_eq!(cat.by_hip(91262).map(|s| s.vmag), Some(0.03));
    assert!(cat.by_hip(99999).expect("da").bv.is_nan());
    assert_eq!(cat.brighter_than(0.03).len(), 2);
    assert_eq!(cat.brighter_than(-2.0).len(), 0);
    assert_eq!(cat.brighter_than(6.5).len(), 2);
    // Kaputt: falsche Kennung, falsche Länge
    let mut wrong = bytes.clone();
    wrong[0] = b'X';
    assert_eq!(
        StarCatalog::read_package(&wrong).map(|_| ()).unwrap_err().code,
        "E_PACKAGE"
    );
    assert!(StarCatalog::read_package(&bytes[..bytes.len() - 1]).is_err());
}

#[test]
fn embedded_constellations_and_names() {
    let data = SkyData::embedded().as_ref().expect("mitgelieferte Daten");
    // 88 IAU-Sternbilder; die Schlange (Ser) ist in d3-celestial zweigeteilt.
    assert_eq!(data.constellations.list.len(), 89);
    let ori = data.constellations.by_id("Ori").expect("Orion");
    assert_eq!(ori.name, "Orion");
    assert!(!ori.lines.is_empty());
    assert!(
        ori.label[0] > 60.0 && ori.label[0] < 100.0,
        "Orion-Beschriftung bei RA {}",
        ori.label[0]
    );
    assert!(data.constellations.borders.len() > 200);
    assert!(data
        .constellations
        .borders
        .iter()
        .flatten()
        .all(|p| (0.0..360.0).contains(&p[0]) && (-90.0..=90.0).contains(&p[1])));
    assert_eq!(data.names.len(), 451);
    let sirius = data.name_of(32349).expect("Sirius");
    assert_eq!(sirius.name, "Sirius");
    assert_eq!(sirius.bayer_greek.as_deref(), Some("α"));
    assert_eq!(sirius.constellation, "CMa");
    assert_eq!(sirius.designation, "HR 2491");
    let rigil = data
        .names
        .iter()
        .find(|n| n.name == "Rigil Kentaurus")
        .expect("Leerzeichen im Namen");
    assert_eq!(rigil.hip, Some(71683));
    assert!(data.names.iter().any(|n| n.name == "Bibhā" && n.name_ascii == "Bibha"));
}

#[test]
fn search_by_hip_name_bayer_and_constellation() {
    let data = SkyData::embedded().as_ref().expect("Daten");
    // Ohne Sternpaket: Ort aus der IAU-Liste.
    let h = search(data, None, "HIP 32349", 10);
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].label, "Sirius (α CMa, HIP 32349)");
    assert!(!h[0].in_catalog);
    // Mit Paket: Stern aus dem Katalog.
    let (stars, _) = parse_catalog(&sample()).expect("lesbar");
    let cat = StarCatalog::new(stars);
    let h = search(data, Some(&cat), "hip32349", 10);
    assert!(h[0].in_catalog && h[0].mag == Some(f64::from(-1.44f32)));
    // HIP ohne Namen, nur im Paket
    let h = search(data, Some(&cat), "99999", 10);
    assert_eq!(h[0].label, "HIP 99999");
    assert!(search(data, None, "99999", 10).is_empty());
    // Name, Gross-/Kleinschreibung und Diakritika egal
    assert_eq!(search(data, None, "sirius", 10)[0].id, "HIP 32349");
    assert_eq!(
        search(data, None, "bibha", 10)[0].label.split(' ').next(),
        Some("Bibhā")
    );
    // Bayer: griechisch, Kürzel, ausgeschrieben, mit Genitiv
    for q in ["α Ori", "alf ori", "alpha Orionis"] {
        let h = search(data, None, q, 10);
        assert_eq!(h[0].id, "HIP 27989", "{q}");
        assert!(h[0].label.starts_with("Betelgeuse"), "{q}");
    }
    let cen = search(data, None, "α Cen", 10);
    assert!(cen.iter().any(|h| h.label.starts_with("Rigil Kentaurus")));
    // Sternbild: lateinisch, deutsch, Abkürzung
    let o = search(data, None, "Orion", 10);
    assert!(o.iter().any(|h| h.kind == HitKind::Constellation && h.id == "CON Ori"));
    assert!(
        search(data, None, "Grosser Bär", 10).iter().any(|h| h.id == "CON UMa")
            || search(data, None, "Großer Bär", 10).iter().any(|h| h.id == "CON UMa")
    );
    assert!(search(data, None, "cas", 10).iter().any(|h| h.id == "CON Cas"));
    assert!(search(data, None, "", 10).is_empty());
    // Auflösen der Kennungen
    assert_eq!(
        data.resolve(Some(&cat), "HIP 91262").expect("Wega").mag,
        Some(f64::from(0.03f32))
    );
    assert_eq!(
        data.resolve(None, "CON Ori").expect("Orion").kind,
        HitKind::Constellation
    );
    assert_eq!(
        data.resolve(None, "IAU Sirius").expect("Sirius").label,
        "Sirius (α CMa, HIP 32349)"
    );
    assert_eq!(data.resolve(None, "HIP 1").map(|_| ()).unwrap_err().code, "E_NOT_FOUND");
}

/// Echter Katalog (nur lokal, `data/` ist nicht im Repository): Zählung und Stichproben.
#[test]
fn real_hipparcos_catalogue_if_present() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/stars/hipparcos/hip_main.dat");
    let Ok(text) = std::fs::read_to_string(path) else {
        eprintln!("hip_main.dat nicht vorhanden – Test übersprungen");
        return;
    };
    let (stars, stats) = parse_catalog(&text).expect("Katalog lesbar");
    assert_eq!(stats.lines, 118_218);
    assert!(stats.position_from_hms > 0 && stats.position_from_hms <= 263);
    assert_eq!(stars[0].hip, 32349, "hellster Stern ist Sirius");
    let cat = StarCatalog::new(stars);
    eprintln!(
        "Sterne {} (ohne V {}, Ort aus hms {}), bis 6,5 mag {}, Paket {} Byte",
        stats.stars,
        stats.without_magnitude,
        stats.position_from_hms,
        cat.brighter_than(6.5).len(),
        12 + stats.stars * RECORD_BYTES
    );
    assert!((8_000..10_000).contains(&cat.brighter_than(6.5).len()));
}
