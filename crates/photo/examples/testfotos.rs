//! Schreibt synthetische Testfotos mit bekannten EXIF-Werten für den Handtest von P3 Etappe 6 (PRJ-001).
//! Aufruf: `cargo run -p pp-photo --example testfotos -- <Ordner>` (Vorgabe `data/testfotos`).
//! Die Dateien enthalten nur EXIF, kein Bild; die App liest davon nur die EXIF-Werte.
#![allow(missing_docs)]

use exif::experimental::Writer;
use exif::{Field, In, Rational, Tag, Value};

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

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "data/testfotos".into()));
    std::fs::create_dir_all(&dir).expect("Ordner");
    let write = |name: &str, bytes: Vec<u8>| {
        let p = dir.join(name);
        std::fs::write(&p, bytes).expect("schreiben");
        println!("{}", p.display());
    };
    // A: Zeitversatz +01:00 und GPS (Kleine Scheidegg, Richtung 105,2°), 17:12:30 MEZ
    let mut a = camera_fields(Some("+01:00"), "2026:12:24 17:12:30");
    a.extend(gps_fields([16, 12, 29]));
    write("A_versatz_gps.jpg", jpeg(&a));
    // B: ohne Versatz und ohne GPS, 17:40:00 Kamerazeit
    write("B_ohne_versatz.jpg", jpeg(&camera_fields(None, "2026:12:24 17:40:00")));
    // C: Kamerauhr 10 min vor GPS
    let mut c = camera_fields(Some("+01:00"), "2026:12:24 17:22:30");
    c.extend(gps_fields([16, 12, 29]));
    write("C_uhr_abweichend.jpg", jpeg(&c));
    // D: RAW-Behälter (TIFF wie Sony ARW), 400 mm, ohne GPS
    let mut d = camera_fields(Some("+01:00"), "2026:12:24 17:05:00");
    d.retain(|f| f.tag != Tag::FocalLength && f.tag != Tag::FocalLengthIn35mmFilm);
    d.push(field(Tag::FocalLength, Value::Rational(vec![r(400, 1)])));
    d.push(field(Tag::FocalLengthIn35mmFilm, Value::Short(vec![400])));
    write("D_tele.ARW", tiff(&d));
    // E: JPEG ohne EXIF
    write("E_ohne_exif.jpg", vec![0xFF, 0xD8, 0xFF, 0xD9]);
}
