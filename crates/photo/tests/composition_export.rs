//! VIS-007 (P3 Etappe 8): Ziel auf einen Bildpunkt legen und Metadaten im exportierten Bild.
#![allow(missing_docs)]

use pp_core::units::Angle;
use pp_photo::export::{embed, jpeg_segments, png_chunks, read_xmp, ExportFormat, ExportMetadata};
use pp_photo::{aim_for_image_point, CameraPointing, CameraRigV1};

fn frame(focal: f64, portrait: bool) -> pp_photo::camera::ActiveFrame {
    CameraRigV1::from_json(&format!(
        r#"{{"schemaVersion":1,"id":"9e4f0a2b-3c5d-4e6f-8a7b-2c3d4e5f6a01","label":"Test",
        "sensorWidthMm":36,"sensorHeightMm":24,"focalLengthMm":{focal},"cropMode":"FULL_SENSOR",
        "orientation":"{}","rollDeg":0,"distortionProfileId":null}}"#,
        if portrait { "PORTRAIT" } else { "LANDSCAPE" }
    ))
    .expect("Rig")
    .active_frame()
}

#[test]
fn target_lands_on_requested_image_point() {
    // Drittel- und Goldener-Schnitt-Punkte, Ecken nahe; verschiedene Brennweiten, Roll und Hochformat.
    let points = [
        (1.0 / 3.0, 1.0 / 3.0),
        (-1.0 / 3.0, 1.0 / 3.0),
        (0.236, -0.236),
        (0.0, 0.0),
        (0.9, -0.9),
    ];
    for (focal, portrait, roll, el) in [
        (24.0, false, 0.0, 5.0),
        (200.0, true, 0.0, 30.0),
        (50.0, false, 7.5, -10.0),
        (14.0, false, -3.0, 30.0),
    ] {
        let f = frame(focal, portrait);
        for &(u, v) in &points {
            let (x, y) = (u * f.width_mm / 2.0, v * f.height_mm / 2.0);
            let (az, elv) = (Angle::from_degrees(123.4), Angle::from_degrees(el));
            let p = aim_for_image_point(&f, Angle::from_degrees(roll), az, elv, x, y)
                .unwrap_or_else(|| panic!("{focal} {portrait} {roll} {el} {u} {v}"));
            let img = p.project(&f, az, elv).expect("vor der Kamera");
            assert!(
                (img.u - u).abs() < 1e-9 && (img.v - v).abs() < 1e-9,
                "{focal} {u} {v}: {img:?}"
            );
            assert_eq!(p.roll, Angle::from_degrees(roll));
            // Umkehrung: Bildpunkt → Richtung
            let (a2, e2) = p.unproject(&f, x, y);
            assert!((a2.degrees() - 123.4).abs() < 1e-7 && (e2.degrees() - el).abs() < 1e-7);
        }
    }
    // Bildmitte = Richtung selbst
    let f = frame(50.0, false);
    let p = aim_for_image_point(
        &f,
        Angle::from_degrees(0.0),
        Angle::from_degrees(10.0),
        Angle::from_degrees(20.0),
        0.0,
        0.0,
    )
    .expect("Mitte");
    assert!((p.azimuth.degrees() - 10.0).abs() < 1e-9 && (p.elevation.degrees() - 20.0).abs() < 1e-9);
    // Nicht erreichbar: Ziel im Zenit-Bereich nach unten an den Rand bei Weitwinkel → Achse > 89°
    assert!(aim_for_image_point(
        &f,
        Angle::from_degrees(0.0),
        Angle::from_degrees(0.0),
        Angle::from_degrees(88.0),
        0.0,
        -11.0
    )
    .is_none());
    let _ = CameraPointing {
        azimuth: Angle::from_degrees(0.0),
        elevation: Angle::from_degrees(0.0),
        roll: Angle::from_degrees(0.0),
    };
}

fn meta() -> ExportMetadata {
    ExportMetadata {
        title: "Mond über dem Eiger".into(),
        description: "24.12.2026 17:10 MEZ · 46.58500° N 7.96140° O · 600 mm · Az 105.2° H 3.1° <&>".into(),
        fields: vec![
            ("utc".into(), "2026-12-24T16:10:00Z".into()),
            ("focalLengthMm".into(), "600".into()),
        ],
    }
}

/// 2×1-PNG (RGB) mit unkomprimiertem Deflate-Block.
fn tiny_png() -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, 2, 1);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().expect("Kopf");
    w.write_image_data(&[255, 0, 0, 0, 0, 255]).expect("Daten");
    w.finish().expect("Ende");
    out
}

#[test]
fn png_keeps_image_and_carries_metadata() {
    let src = tiny_png();
    let out = embed(&src, ExportFormat::Png, &meta()).expect("eingebettet");
    // Bilddaten unverändert, Datei weiter lesbar
    let dec = png::Decoder::new(out.as_slice());
    let mut r = dec.read_info().expect("lesbar");
    let mut buf = vec![0; r.output_buffer_size()];
    r.next_frame(&mut buf).expect("Bild");
    assert_eq!(&buf[..6], &[255, 0, 0, 0, 0, 255]);
    let texts: Vec<(String, String)> = r
        .info()
        .utf8_text
        .iter()
        .map(|t| (t.keyword.clone(), t.get_text().expect("Text")))
        .collect();
    assert!(
        texts.contains(&("Title".into(), "Mond über dem Eiger".into())),
        "{texts:?}"
    );
    assert!(texts.iter().any(|(k, v)| k == "Description" && v.ends_with("<&>")));
    // Alle Blöcke mit korrekter Prüfsumme, IEND am Schluss, Original-Blöcke in Reihenfolge erhalten
    let a = png_chunks(&src).expect("Quelle");
    let b = png_chunks(&out).expect("Export");
    let kinds: Vec<_> = b.iter().map(|c| c.0).collect();
    assert_eq!(kinds.last(), Some(b"IEND"));
    let originals: Vec<_> = b.iter().filter(|c| &c.0 != b"iTXt").collect();
    assert_eq!(originals.len(), a.len());
    let x = read_xmp(&out, ExportFormat::Png).expect("lesbar").expect("XMP");
    assert!(x.contains("<pp:utc>2026-12-24T16:10:00Z</pp:utc>") && x.contains("&lt;&amp;&gt;"));
}

#[test]
fn jpeg_keeps_image_and_carries_metadata() {
    // Kopf wie aus dem Browser: SOI, APP0 (JFIF), DQT, SOS mit Daten, EOI
    let mut src = vec![0xFF, 0xD8];
    src.extend([
        0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0, 1, 1, 0, 0, 1, 0, 1, 0, 0,
    ]);
    src.extend([0xFF, 0xDB, 0x00, 0x04, 0x00, 0x01]);
    src.extend([0xFF, 0xDA, 0x00, 0x03, 0x00, 0x12, 0x34, 0x56, 0xFF, 0xD9]);
    let out = embed(&src, ExportFormat::Jpeg, &meta()).expect("eingebettet");
    let segs = jpeg_segments(&out).expect("gültig");
    assert_eq!(
        segs.iter().map(|s| s.0).collect::<Vec<_>>(),
        vec![0xE0, 0xE1, 0xFE, 0xDB, 0xDA]
    );
    // Ausser den neuen Segmenten Byte für Byte gleich
    let app1 = 4 + segs[1].1.len();
    let com = 4 + segs[2].1.len();
    let mut rebuilt = out[..20].to_vec();
    rebuilt.extend_from_slice(&out[20 + app1 + com..]);
    assert_eq!(rebuilt, src);
    let x = read_xmp(&out, ExportFormat::Jpeg).expect("lesbar").expect("XMP");
    assert!(x.contains("<dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">Mond über dem Eiger</rdf:li>"));
    assert!(String::from_utf8_lossy(segs[2].1).starts_with("Mond über dem Eiger – 24.12.2026"));
}

#[test]
fn invalid_input_is_rejected() {
    assert_eq!(
        embed(b"kein Bild", ExportFormat::Png, &meta()).unwrap_err().code(),
        "E_EXPORT"
    );
    assert!(embed(b"kein Bild", ExportFormat::Jpeg, &meta()).is_err());
    let mut m = meta();
    m.fields.push(("1x".into(), "a".into()));
    assert!(embed(&tiny_png(), ExportFormat::Png, &m).is_err());
    m.fields.pop();
    m.description = "x".repeat(70_000);
    assert!(embed(&[0xFF, 0xD8, 0xFF, 0xDA, 0x00, 0x02], ExportFormat::Jpeg, &m).is_err());
}
