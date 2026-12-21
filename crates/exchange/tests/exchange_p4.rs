//! P4 Etappe 2 (PRJ-002): Roundtrip des Projektexports und Referenzbeispiele für GPX, KML, ICS, CSV und PDF.
//!
//! Die Beispiele liegen versioniert unter `tests/reference/golden/P4-05_exchange/`. Dieser Test erzeugt sie neu und
//! verlangt, dass sie unverändert sind; so bleibt die unabhängige Prüfung mit
//! `tests/reference/tools/validate_exchange_p4.py` (offizielle XSD-Schemas GPX 1.1 und KML 2.2, eigener ICS-Leser
//! nach RFC 5545, CSV- und PDF-Leser) für genau diese Dateien gültig. Neu schreiben: `PP_UPDATE_GOLDEN=1`.

use pp_core::coords::{Height, VerticalReference};
use pp_exchange::csv::{CsvOptions, Separator, Table};
use pp_exchange::envelope;
use pp_exchange::geo::{ExportShape, GeoExport, GeoPoint, PointKind, SightLine, ViewFan};
use pp_exchange::ics::{Calendar, CalendarEvent};
use pp_exchange::pdf::{Align, Block, Report, TableColumn};
use serde_json::{json, Value};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn golden_dir() -> PathBuf {
    root().join("tests/reference/golden/P4-05_exchange")
}

/// Vergleicht mit der versionierten Datei (oder schreibt sie mit `PP_UPDATE_GOLDEN=1`).
fn check_golden(name: &str, bytes: &[u8]) {
    let path = golden_dir().join(name);
    if std::env::var("PP_UPDATE_GOLDEN").as_deref() == Ok("1") {
        std::fs::write(&path, bytes).expect("schreiben");
        return;
    }
    let stored = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e} (PP_UPDATE_GOLDEN=1 setzen)", path.display()));
    assert!(
        stored == bytes,
        "{name} weicht vom versionierten Stand ab; Prüfung mit validate_exchange_p4.py wiederholen und PP_UPDATE_GOLDEN=1"
    );
}

const EXPORTED: &str = "2026-12-18T10:00:00Z";

fn ln02(m: f64) -> Option<Height> {
    Some(Height {
        meters: m,
        reference: VerticalReference::Ln02,
    })
}

fn geo_sample() -> GeoExport {
    GeoExport {
        title: "Mond über dem Eiger".into(),
        description: Some("Variante «Vollmond Februar»".into()),
        exported_utc: EXPORTED.into(),
        points: vec![
            GeoPoint {
                kind: PointKind::Observer,
                label: "Gurten Kulm".into(),
                latitude_deg: 46.9188,
                longitude_deg: 7.4396,
                height: ln02(858.0),
                description: Some("Aussichtsturm, Kamera 1,6 m über Grund".into()),
            },
            GeoPoint {
                kind: PointKind::Observer,
                label: "Niesen & Kulm".into(),
                latitude_deg: 46.6466,
                longitude_deg: 7.6513,
                height: Some(Height {
                    meters: 2412.3,
                    reference: VerticalReference::EllipsoidWgs84,
                }),
                description: None,
            },
            GeoPoint {
                kind: PointKind::Target,
                label: "Eiger".into(),
                latitude_deg: 46.5776,
                longitude_deg: 8.0053,
                height: ln02(3967.0),
                description: None,
            },
            GeoPoint {
                kind: PointKind::Target,
                label: "Bern, Projektionszentrum LV95".into(),
                latitude_deg: 46.95108,
                longitude_deg: 7.43864,
                height: None,
                description: None,
            },
        ],
        lines: vec![SightLine {
            label: "Gurten Kulm → Eiger".into(),
            from: [46.9188, 7.4396],
            to: [46.5776, 8.0053],
            description: Some("frei; 56,3 km".into()),
        }],
        fans: vec![ViewFan {
            label: "Bildwinkel 200 mm (Vollformat)".into(),
            latitude_deg: 46.9188,
            longitude_deg: 7.4396,
            azimuth_deg: 131.0,
            horizontal_fov_deg: 10.3,
            radius_m: 60_000.0,
        }],
        shapes: vec![],
    }
}

fn calendar_sample() -> Calendar {
    Calendar {
        name: "PhotoPlanner – Mond über dem Eiger".into(),
        stamp_utc: EXPORTED.into(),
        events: vec![
            CalendarEvent {
                uid: "session-5f0c2c1e-0d7b-4b55-9a45-0a9d3b2f6c01".into(),
                summary: "Fotoeinsatz: Gurten, Vollmond".into(),
                description: Some(
                    "Checkliste: Stativ; Ersatzakku, Stirnlampe (Rotlicht)\nZeitablauf: 17:30 Ankunft, 17:52 Mondaufgang \
                     hinter dem Eiger – Belichtung 1/250 s, f/8, ISO 400; Backslash \\ bleibt."
                        .into(),
                ),
                location: Some("Gurten Kulm, Bern".into()),
                geo: Some([46.9188, 7.4396]),
                start_utc: "2027-02-20T16:00:00Z".into(),
                end_utc: Some("2027-02-20T18:30:00Z".into()),
                categories: vec!["Fotoeinsatz".into()],
                alarms_minutes_before: vec![1440, 120],
            },
            CalendarEvent {
                uid: "planet-OPPOSITION-MARS-2027-02-19T15:49:31Z".into(),
                summary: "Mars in Opposition".into(),
                description: Some("Zeit ± 29 min (Ephemeride SOFA plan94); Abstand zur Gegenrichtung 0,4°".into()),
                location: Some("Bern".into()),
                geo: Some([46.948, 7.4474]),
                start_utc: "2027-02-19T15:49:31Z".into(),
                end_utc: None,
                categories: vec!["Planeten".into(), "Opposition".into()],
                alarms_minutes_before: vec![],
            },
            CalendarEvent {
                uid: "transit-MERCURY-2032-11-13".into(),
                summary: "Merkurtransit".into(),
                description: None,
                location: None,
                geo: None,
                start_utc: "2032-11-13T06:41:28Z".into(),
                end_utc: Some("2032-11-13T11:07:48Z".into()),
                categories: vec![],
                alarms_minutes_before: vec![4320],
            },
        ],
    }
}

fn table_sample() -> Table {
    serde_json::from_value(json!({
        "columns": [
            {"title": "Ereignis", "kind": "TEXT"},
            {"title": "Zeit", "kind": "TIME"},
            {"title": "Abstand", "kind": "NUMBER", "unit": "°", "decimals": 3},
            {"title": "Ort", "kind": "POSITION"}
        ],
        "rows": [
            ["Mars, Opposition", "2027-02-19T15:49:31Z", 0.412, [46.948, 7.4474]],
            ["Sommerzeit: Venus – Jupiter", "2027-08-26T02:51:50Z", 0.495, [46.948, 7.4474]],
            ["swisstopo-Rechenbeispiel", null, null, [46.044130555555555, 8.730497222222222]],
            ["LV95-Projektionszentrum", null, null, [46.95108, 7.43864]],
            ["ausserhalb LV95; mit \"Anführungszeichen\"", "2027-01-01T00:00:00Z", null, [-33.8568, 151.2153]]
        ]
    }))
    .expect("Tabelle")
}

fn report_sample() -> Report {
    let jpeg = std::fs::read(golden_dir().join("viewfinder-sample.jpg")).expect("Beispielbild");
    let mut rows = Vec::new();
    for i in 0..70 {
        rows.push(vec![
            format!("{:02}.02.2027 {:02}:00", 1 + i % 28, i % 24),
            format!("{:.1}°", 90.0 + i as f64 * 1.7),
            format!("{:.1}°", -5.0 + i as f64 * 0.3),
            if i % 9 == 0 {
                "verdeckt ab 3,2 km (Gelände: Copernicus DEM GLO-30, Höhe über EGM2008)".into()
            } else {
                "frei".into()
            },
        ]);
    }
    Report {
        title: "Mond über dem Eiger".into(),
        subtitle: Some("Layoutbeispiel – Werte nur zur Darstellung".into()),
        footer: "PhotoPlanner Pro · Zeiten MEZ/MESZ (Europe/Zurich) und UTC · Koordinaten WGS84 und LV95".into(),
        created_utc: EXPORTED.into(),
        blocks: vec![
            Block::Heading {
                text: "Standort und Ziel".into(),
            },
            Block::KeyValues {
                rows: vec![
                    [
                        "Standort".into(),
                        "Gurten Kulm · 46,918800° N, 7,439600° O (WGS84)".into(),
                    ],
                    ["Ziel".into(), "Eiger · 3967 m ü. M. (LN02)".into()],
                    ["Zeit".into(), "20.02.2027 17:52:10 MEZ (UTC+1) = 16:52:10 UTC".into()],
                    [
                        "Mond".into(),
                        "Azimut 131,2°, Höhe 1,9° (scheinbar, mit Refraktion) · Phase 99 %".into(),
                    ],
                ],
            },
            Block::Image {
                jpeg_base64: encode(&jpeg),
                caption: Some("Sucher: 200 mm an Vollformat, Bildwinkel 10,3° × 6,9°".into()),
                max_height_mm: Some(80.0),
            },
            Block::Paragraph {
                text: "Ein Absatz mit Umlauten (Höhe, Grösse, Übersicht), Sonderzeichen ± ° × « » – und Zeichen, die \
                       WinAnsi nicht kennt: ≤ → ′ ☉. Die Tabelle unten ist lang und bricht über die Seite um; ihre \
                       Kopfzeile wird wiederholt."
                    .into(),
            },
            Block::Table {
                columns: vec![
                    TableColumn {
                        title: "Zeit (MEZ)".into(),
                        align: Align::Left,
                    },
                    TableColumn {
                        title: "Azimut".into(),
                        align: Align::Right,
                    },
                    TableColumn {
                        title: "Höhe".into(),
                        align: Align::Right,
                    },
                    TableColumn {
                        title: "Sicht".into(),
                        align: Align::Left,
                    },
                ],
                rows,
            },
            Block::Note {
                text: "Hinweis: Rechenwerte ohne Wetter; Ephemeride SOFA (ERFA), Höhenmodell Copernicus DEM GLO-30."
                    .into(),
            },
        ],
    }
}

fn encode(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                s.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

#[test]
fn project_export_round_trip_for_all_contract_fixtures() {
    let dir = root().join("tests/contracts/valid");
    let mut n = 0;
    for entry in std::fs::read_dir(&dir).expect("Fixtures") {
        let path = entry.expect("Eintrag").path();
        let name = path.file_name().and_then(|f| f.to_str()).unwrap_or("").to_string();
        if !name.starts_with("project.") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("lesbar");
        let (export, info) = envelope::wrap(&text, "0.1.0", EXPORTED).expect("Export");
        let back = envelope::unwrap(&export).expect("Import");
        assert_eq!(back.info.as_ref(), Some(&info), "{name}");
        let a: Value = serde_json::from_str(&text).expect("json");
        let b: Value = serde_json::from_str(&back.project_json).expect("json");
        assert_eq!(a, b, "{name}: Projekt nach Roundtrip verändert");
        // Zweiter Durchgang ergibt dieselbe Datei (Reproduzierbarkeit).
        let (again, _) = envelope::wrap(&back.project_json, "0.1.0", EXPORTED).expect("Export");
        assert_eq!(again, export, "{name}");
        n += 1;
        if name == "project.with-sessions.v1.json" {
            check_golden("sample.ppproj.json", export.as_bytes());
        }
    }
    assert!(n >= 6, "{n} Projekt-Fixtures");
}

#[test]
fn gpx_and_kml_samples() {
    let doc = geo_sample();
    let gpx = pp_exchange::gpx::write(&doc).expect("GPX");
    let kml = pp_exchange::kml::write(&doc).expect("KML");
    check_golden("sample.gpx", gpx.as_bytes());
    check_golden("sample.kml", kml.as_bytes());
    // Roundtrip der Punkte: Koordinaten auf 1e-7° (≈ 1 cm), Namen, Art.
    for text in [&gpx, &kml] {
        let back = pp_exchange::geo::import_points(text).expect("Import");
        assert_eq!(back.points.len(), doc.points.len());
        for (a, b) in doc.points.iter().zip(&back.points) {
            assert_eq!(a.label, b.label);
            assert_eq!(Some(a.kind), b.kind);
            assert!((a.latitude_deg - b.latitude_deg).abs() <= 5e-8);
            assert!((a.longitude_deg - b.longitude_deg).abs() <= 5e-8);
        }
    }
}

#[test]
fn gpx_and_kml_shapes() {
    let mut doc = geo_sample();
    let points = vec![[46.95, 7.44], [46.96, 7.45], [46.94, 7.46]];
    doc.shapes = vec![
        ExportShape {
            label: "Weg <1>".into(),
            closed: false,
            points: points.clone(),
            description: Some("Länge 2,4 km".into()),
        },
        ExportShape {
            label: "Wiese".into(),
            closed: true,
            points,
            description: None,
        },
    ];
    let gpx = pp_exchange::gpx::write(&doc).expect("GPX");
    let kml = pp_exchange::kml::write(&doc).expect("KML");
    check_golden("shapes.gpx", gpx.as_bytes());
    check_golden("shapes.kml", kml.as_bytes());
    // Linie 3 Punkte, Fläche geschlossen 4 Punkte.
    assert_eq!(gpx.matches("<trkpt ").count(), 7);
    assert!(kml.contains("<LineString>") && kml.contains("<LinearRing>"));
    doc.shapes[1].points.truncate(2);
    assert!(pp_exchange::kml::write(&doc).is_err());
}

#[test]
fn ics_sample() {
    let ics = pp_exchange::ics::write(&calendar_sample()).expect("ICS");
    check_golden("sample.ics", ics.as_bytes());
    assert!(ics.contains("DTSTART:20270219T154931Z\r\n"));
    assert!(ics.lines().all(|l| l.len() <= 75));
}

#[test]
fn csv_sample_and_lv95_against_swisstopo() {
    let opts = CsvOptions {
        separator: Separator::Semicolon,
        time_zone: "Europe/Zurich".into(),
    };
    let csv = pp_exchange::csv::write(&table_sample(), &opts).expect("CSV");
    check_golden("sample.csv", csv.as_bytes());
    // T-01: swisstopo-Rechenbeispiel und Projektionszentrum, Toleranz 1,5 m wie dort.
    let lines: Vec<Vec<&str>> = csv.split("\r\n").map(|l| l.split(';').collect()).collect();
    let en = |row: usize| -> (f64, f64) {
        let f = &lines[row];
        let n = f.len();
        (f[n - 2].parse().expect("E"), f[n - 1].parse().expect("N"))
    };
    let (e, n) = en(3);
    assert!(
        (e - 2_699_999.76).abs() < 1.5 && (n - 1_099_999.97).abs() < 1.5,
        "{e} {n}"
    );
    let (e, n) = en(4);
    assert!(
        (e - 2_600_000.0).abs() < 1.5 && (n - 1_200_000.0).abs() < 1.5,
        "{e} {n}"
    );
    // Ortszeit: Winter UTC+1, Sommer UTC+2 (T-02).
    assert!(lines[1][2] == "2027-02-19T16:49:31+01:00");
    assert!(lines[2][2] == "2027-08-26T04:51:50+02:00");
}

#[test]
fn lv95_without_height_is_within_fifteen_centimetres() {
    // Lage mit Höhe 0 statt 4600 m über dem Ellipsoid (höchste Gipfel der Schweiz): Einfluss auf Ost/Nord.
    use pp_core::coords::lv95::wgs84_to_lv95;
    use pp_core::coords::GeodeticPosition;
    let (lat, lon) = (46.5776, 8.0053);
    let (e0, n0) = pp_exchange::csv::lv95(lat, lon).expect("in LV95");
    let h = Height::new(4600.0, VerticalReference::EllipsoidWgs84).expect("Höhe");
    let p = wgs84_to_lv95(&GeodeticPosition::from_degrees(lat, lon, h).expect("Ort")).expect("LV95");
    let d = ((p.value.east - e0).powi(2) + (p.value.north - n0).powi(2)).sqrt();
    assert!(d < 0.15, "Lageeinfluss {d} m");
    eprintln!("LV95 ohne Höhe: Lageeinfluss {d:.3} m bei 4600 m");
}

#[test]
fn pdf_sample_is_well_formed() {
    let pdf = pp_exchange::pdf::render(&report_sample()).expect("PDF");
    check_golden("sample.pdf", &pdf);
    let text = String::from_utf8_lossy(&pdf);
    assert!(pdf.starts_with(b"%PDF-1.4\n"));
    assert!(text.ends_with("%%EOF\n"));
    // Querverweistabelle: jeder Eintrag zeigt auf «n 0 obj».
    let startxref: usize = text
        .rsplit("startxref\n")
        .next()
        .and_then(|s| s.lines().next())
        .and_then(|s| s.parse().ok())
        .expect("startxref");
    assert!(pdf[startxref..].starts_with(b"xref\n"));
    let table = String::from_utf8_lossy(&pdf[startxref..]).to_string();
    let mut lines = table.lines().skip(1);
    let header = lines.next().expect("Kopf");
    let count: usize = header.split(' ').nth(1).and_then(|s| s.parse().ok()).expect("Anzahl");
    let entries: Vec<&str> = lines.skip(1).take(count - 1).collect();
    for (i, e) in entries.iter().enumerate() {
        let off: usize = e[..10].parse().expect("Offset");
        let expect = format!("{} 0 obj", i + 1);
        assert!(pdf[off..].starts_with(expect.as_bytes()), "Objekt {}", i + 1);
    }
    let pages = text.matches("/Type /Page ").count();
    assert!(pages >= 2, "lange Tabelle bricht um: {pages} Seiten");
    assert!(text.contains(&format!("Seite {pages} von {pages}")));
    assert_eq!(text.matches("/Subtype /Image").count(), 1);
}

#[test]
fn rejects_bad_input() {
    let mut g = geo_sample();
    g.points[0].latitude_deg = 123.0;
    assert_eq!(
        pp_exchange::gpx::write(&g).map_err(|e| e.code()).err(),
        Some("E_EXCHANGE_INVALID_INPUT")
    );
    let mut r = report_sample();
    r.blocks = vec![Block::Image {
        jpeg_base64: encode(b"\x89PNG\r\n\x1a\n"),
        caption: None,
        max_height_mm: None,
    }];
    assert!(pp_exchange::pdf::render(&r).is_err(), "nur JPEG");
}

#[test]
fn independent_validation_covers_exactly_these_samples() {
    // Das Ergebnis von validate_exchange_p4.py nennt die Prüfsummen der geprüften Dateien.
    use sha2::{Digest, Sha256};
    let path = root().join("tests/reference/golden/P4-05_exchange_validation.json");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&path).expect("Prüfergebnis")).expect("json");
    assert_eq!(v["allOk"], Value::Bool(true), "unabhängige Prüfung nicht bestanden");
    let sums = v["samplesSha256"].as_object().expect("samplesSha256");
    for entry in std::fs::read_dir(golden_dir()).expect("Ordner") {
        let p = entry.expect("Eintrag").path();
        let name = p.file_name().and_then(|f| f.to_str()).unwrap_or("").to_string();
        let digest: String = Sha256::digest(std::fs::read(&p).expect("lesbar"))
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            sums.get(&name).and_then(Value::as_str),
            Some(digest.as_str()),
            "{name}: nach der unabhängigen Prüfung verändert – validate_exchange_p4.py erneut ausführen"
        );
    }
}
