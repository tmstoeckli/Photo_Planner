//! EXIF-Leser (PRJ-001, CAM-003): synthetische Fotos, mit dem Schreiber von kamadak-exif erzeugt.
//! Sollwerte von Hand: Grad-Minuten-Sekunden → Grad, Ortszeit mit Versatz → UTC, Zeitumstellung Europe/Zurich.
#![allow(missing_docs)]

use exif::experimental::Writer;
use exif::{Field, In, Rational, Tag, Value};
use pp_core::time::local::TimeZoneId;
use pp_photo::exif::read_photo;
use std::path::PathBuf;

fn r(num: u32, denom: u32) -> Rational {
    Rational { num, denom }
}

fn ascii(s: &str) -> Value {
    Value::Ascii(vec![s.as_bytes().to_vec()])
}

fn field(tag: Tag, value: Value) -> Field {
    Field {
        tag,
        ifd_num: In::PRIMARY,
        value,
    }
}

/// Grunddaten wie eine Sony α7R V mit 200–600 mm bei 560 mm (SYNTHETISCH).
fn camera_fields(offset: Option<&str>, date_time: &str) -> Vec<Field> {
    let mut f = vec![
        field(Tag::Make, ascii("SONY")),
        field(Tag::Model, ascii("ILCE-7RM5")),
        field(Tag::LensModel, ascii("FE 200-600mm F5.6-6.3 G OSS")),
        field(Tag::FocalLength, Value::Rational(vec![r(560, 1)])),
        field(Tag::FocalLengthIn35mmFilm, Value::Short(vec![560])),
        field(Tag::FNumber, Value::Rational(vec![r(80, 10)])),
        field(Tag::ExposureTime, Value::Rational(vec![r(1, 250)])),
        field(Tag::PhotographicSensitivity, Value::Short(vec![400])),
        field(Tag::DateTimeOriginal, ascii(date_time)),
        field(Tag::PixelXDimension, Value::Long(vec![9504])),
        field(Tag::PixelYDimension, Value::Long(vec![6336])),
        field(Tag::Orientation, Value::Short(vec![1])),
    ];
    if let Some(o) = offset {
        f.push(field(Tag::OffsetTimeOriginal, ascii(o)));
    }
    f
}

/// GPS: 46° 35′ 6,06″ N, 7° 57′ 41,04″ O, 2061,4 m, Richtung 105,2° (geografisch), 16:12:29 UTC.
fn gps_fields(time: [u32; 3]) -> Vec<Field> {
    vec![
        field(Tag::GPSLatitudeRef, ascii("N")),
        field(Tag::GPSLatitude, Value::Rational(vec![r(46, 1), r(35, 1), r(606, 100)])),
        field(Tag::GPSLongitudeRef, ascii("E")),
        field(
            Tag::GPSLongitude,
            Value::Rational(vec![r(7, 1), r(57, 1), r(4104, 100)]),
        ),
        field(Tag::GPSAltitudeRef, Value::Byte(vec![0])),
        field(Tag::GPSAltitude, Value::Rational(vec![r(20614, 10)])),
        field(Tag::GPSImgDirectionRef, ascii("T")),
        field(Tag::GPSImgDirection, Value::Rational(vec![r(1052, 10)])),
        field(Tag::GPSDateStamp, ascii("2026:12:24")),
        field(
            Tag::GPSTimeStamp,
            Value::Rational(vec![r(time[0], 1), r(time[1], 1), r(time[2], 1)]),
        ),
    ]
}

fn tiff(fields: &[Field]) -> Vec<u8> {
    let mut w = Writer::new();
    for f in fields {
        w.push_field(f);
    }
    let mut buf = std::io::Cursor::new(Vec::new());
    w.write(&mut buf, true).expect("TIFF");
    buf.into_inner()
}

/// Minimales JPEG: SOI, APP1 «Exif», EOI.
fn jpeg(fields: &[Field]) -> Vec<u8> {
    let t = tiff(fields);
    let len = u16::try_from(2 + 6 + t.len()).expect("klein");
    let mut out = vec![0xFF, 0xD8, 0xFF, 0xE1];
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(b"Exif\0\0");
    out.extend_from_slice(&t);
    out.extend_from_slice(&[0xFF, 0xD9]);
    out
}

fn temp(name: &str, bytes: &[u8]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pp-exif-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("Ordner");
    let p = dir.join(name);
    std::fs::write(&p, bytes).expect("schreiben");
    p
}

fn zurich() -> TimeZoneId {
    TimeZoneId::parse("Europe/Zurich").expect("Zone")
}

#[test]
fn jpeg_with_offset_and_gps() {
    let mut f = camera_fields(Some("+01:00"), "2026:12:24 17:12:30");
    f.extend(gps_fields([16, 12, 29]));
    let p = temp("DSC01234.JPG", &jpeg(&f));
    let photo = read_photo(&p, Some(zurich())).expect("lesbar");
    let e = &photo.exif;
    assert_eq!(photo.file_name, "DSC01234.JPG");
    assert_eq!(photo.size_bytes, std::fs::metadata(&p).expect("m").len());
    assert_eq!(e.make.as_deref(), Some("SONY"));
    assert_eq!(e.model.as_deref(), Some("ILCE-7RM5"));
    assert_eq!(e.lens_model.as_deref(), Some("FE 200-600mm F5.6-6.3 G OSS"));
    assert_eq!(e.focal_length_mm, Some(560.0));
    assert_eq!(e.focal_length_35mm_mm, Some(560.0));
    assert_eq!(e.f_number, Some(8.0));
    assert_eq!(e.exposure_time_s, Some(0.004));
    assert_eq!(e.iso, Some(400));
    assert_eq!(
        (e.width_px, e.height_px, e.orientation),
        (Some(9504), Some(6336), Some(1))
    );
    assert_eq!(e.date_time_original.as_deref(), Some("2026-12-24T17:12:30"));
    assert_eq!(e.offset_time_original.as_deref(), Some("+01:00"));
    let g = e.gps.as_ref().expect("GPS");
    // 46 + 35/60 + 6,06/3600 = 46,585016…; 7 + 57/60 + 41,04/3600 = 7,9614
    assert!((g.latitude_deg - 46.585_016_666_7).abs() < 1e-9, "{}", g.latitude_deg);
    assert!((g.longitude_deg - 7.9614).abs() < 1e-9, "{}", g.longitude_deg);
    assert_eq!(g.altitude_m, Some(2061.4));
    assert_eq!(g.img_direction_deg, Some(105.2));
    assert_eq!(g.direction_ref.as_deref(), Some("TRUE"));
    assert_eq!(g.gps_utc.as_deref(), Some("2026-12-24T16:12:29Z"));
    // 17:12:30 +01:00 = 16:12:30 UTC; GPS weicht 1 s ab → kein Hinweis.
    assert_eq!(photo.capture_utc.as_deref(), Some("2026-12-24T16:12:30Z"));
    assert_eq!(photo.capture_time_source, "EXIF_OFFSET");
    assert!(photo.notes.is_empty(), "{:?}", photo.notes);
}

#[test]
fn camera_clock_differs_from_gps() {
    let mut f = camera_fields(Some("+01:00"), "2026:12:24 17:22:30");
    f.extend(gps_fields([16, 12, 29]));
    let photo = read_photo(&temp("clock.jpg", &jpeg(&f)), None).expect("lesbar");
    assert_eq!(photo.capture_time_source, "EXIF_OFFSET");
    assert_eq!(photo.capture_utc.as_deref(), Some("2026-12-24T16:22:30Z"));
    assert!(
        photo.notes.iter().any(|n| n.contains("um 10 min ab")),
        "{:?}",
        photo.notes
    );
}

#[test]
fn time_without_offset_uses_gps_then_time_zone() {
    // Ohne Versatz, mit GPS → GPS-Zeit
    let mut f = camera_fields(None, "2026:12:24 17:12:30");
    f.extend(gps_fields([16, 12, 29]));
    let photo = read_photo(&temp("gps.jpg", &jpeg(&f)), Some(zurich())).expect("lesbar");
    assert_eq!(
        (photo.capture_utc.as_deref(), photo.capture_time_source.as_str()),
        (Some("2026-12-24T16:12:29Z"), "GPS")
    );
    // Ohne Versatz und ohne GPS → Zeitzone: Winter MEZ (+1 h), Sommer MESZ (+2 h)
    let winter = read_photo(
        &temp("w.jpg", &jpeg(&camera_fields(None, "2026:12:24 17:12:30"))),
        Some(zurich()),
    )
    .expect("w");
    assert_eq!(
        (winter.capture_utc.as_deref(), winter.capture_time_source.as_str()),
        (Some("2026-12-24T16:12:30Z"), "TIME_ZONE")
    );
    assert!(winter.notes.iter().any(|n| n.contains("Europe/Zurich")));
    let summer = read_photo(
        &temp("s.jpg", &jpeg(&camera_fields(None, "2026:07:01 21:00:00"))),
        Some(zurich()),
    )
    .expect("s");
    assert_eq!(summer.capture_utc.as_deref(), Some("2026-07-01T19:00:00Z"));
    // Doppelte Stunde am 25.10.2026 (02:30 MESZ = 00:30 UTC, 02:30 MEZ = 01:30 UTC): die frühere, mit Hinweis
    let fold = read_photo(
        &temp("f.jpg", &jpeg(&camera_fields(None, "2026:10:25 02:30:00"))),
        Some(zurich()),
    )
    .expect("f");
    assert_eq!(fold.capture_utc.as_deref(), Some("2026-10-25T00:30:00Z"));
    assert!(
        fold.notes.iter().any(|n| n.contains("doppelten Stunde")),
        "{:?}",
        fold.notes
    );
    // Ohne Zeitzone: keine Zeit, nichts geraten
    let none = read_photo(&temp("n.jpg", &jpeg(&camera_fields(None, "2026:12:24 17:12:30"))), None).expect("n");
    assert_eq!((none.capture_utc, none.capture_time_source.as_str()), (None, "NONE"));
}

#[test]
fn raw_tiff_container_and_southern_western_hemisphere() {
    // TIFF-basiert wie Sony ARW; Süd/West, Höhe unter dem Meeresspiegel, magnetische Richtung.
    let mut f = camera_fields(Some("-03:00"), "2026:03:01 22:00:00");
    f.extend([
        field(Tag::GPSLatitudeRef, ascii("S")),
        field(Tag::GPSLatitude, Value::Rational(vec![r(33, 1), r(30, 1), r(0, 1)])),
        field(Tag::GPSLongitudeRef, ascii("W")),
        field(Tag::GPSLongitude, Value::Rational(vec![r(70, 1), r(15, 1), r(0, 1)])),
        field(Tag::GPSAltitudeRef, Value::Byte(vec![1])),
        field(Tag::GPSAltitude, Value::Rational(vec![r(12, 1)])),
        field(Tag::GPSImgDirectionRef, ascii("M")),
        field(Tag::GPSImgDirection, Value::Rational(vec![r(270, 1)])),
    ]);
    let photo = read_photo(&temp("DSC09999.ARW", &tiff(&f)), None).expect("lesbar");
    let g = photo.exif.gps.expect("GPS");
    assert_eq!((g.latitude_deg, g.longitude_deg), (-33.5, -70.25));
    assert_eq!(g.altitude_m, Some(-12.0));
    assert_eq!(g.direction_ref.as_deref(), Some("MAGNETIC"));
    assert_eq!(g.gps_utc, None);
    // 22:00 −03:00 = 01:00 UTC am Folgetag
    assert_eq!(photo.capture_utc.as_deref(), Some("2026-03-02T01:00:00Z"));
}

#[test]
fn file_without_exif_and_missing_file() {
    let photo = read_photo(&temp("plain.jpg", &[0xFF, 0xD8, 0xFF, 0xD9]), Some(zurich())).expect("lesbar");
    assert_eq!(photo.exif, pp_photo::exif::PhotoExif::default());
    assert_eq!((photo.capture_utc, photo.capture_time_source.as_str()), (None, "NONE"));
    assert!(
        photo.notes.iter().any(|n| n.contains("Keine lesbaren EXIF-Daten")),
        "{:?}",
        photo.notes
    );
    assert!(photo.notes.iter().any(|n| n.contains("Kein GPS-Ort")));
    let err = read_photo(&std::env::temp_dir().join("pp-exif-gibt-es-nicht.jpg"), None).expect_err("fehlt");
    assert_eq!(err.code(), "E_PHOTO");
}
