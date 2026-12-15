//! OFF-001: Kern-UC-01 ausschliesslich aus Offline-Paketen (`data/offline-test/`, nicht im Repository,
//! angelegt mit `cargo run -p pp-offline --example offline_testdata -- run`). Kein Netzzugriff:
//! Paketspeicher, Grundkarte, Schriften, Relief und Suche lesen nur lokale Dateien.
//! Ohne Testpakete wird der Test übersprungen.
#![allow(missing_docs)]

use pp_astro::SofaEphemeris;
use pp_core::coords::VerticalReference;
use pp_core::provenance::DataSourceRef;
use pp_geo::{read_geotiff, DemSet};
use pp_offline::fetch::FileSource;
use pp_offline::pmtiles::{tile_range, Reader};
use pp_offline::relief::{self, Layer};
use pp_offline::store::PackageStore;
use pp_offline::BBox;
use pp_search::{run_search, SearchRequest};

fn varint(b: &[u8], i: &mut usize) -> u64 {
    let (mut v, mut s) = (0u64, 0);
    loop {
        let c = b[*i];
        *i += 1;
        v |= u64::from(c & 0x7f) << s;
        if c < 0x80 {
            return v;
        }
        s += 7;
    }
}

/// Protobuf-Feld: (Nummer, Zahl oder Bytes).
type Field<'a> = (u64, Result<u64, &'a [u8]>);

/// Minimaler Protobuf-Leser.
fn fields(b: &[u8]) -> Vec<Field<'_>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let key = varint(b, &mut i);
        match key & 7 {
            0 => out.push((key >> 3, Ok(varint(b, &mut i)))),
            2 => {
                let l = varint(b, &mut i) as usize;
                out.push((key >> 3, Err(&b[i..i + l])));
                i += l;
            }
            5 => i += 4,
            1 => i += 8,
            _ => panic!("unbekannter Protobuf-Typ"),
        }
    }
    out
}

/// Gipfel (Name, Höhe) aus der Ebene `pois` einer MVT-Kachel.
fn peaks(tile: &[u8]) -> Vec<(String, i64)> {
    let mut out = Vec::new();
    for (_, layer) in fields(tile).into_iter().filter(|(f, _)| *f == 3) {
        let layer = fields(layer.expect_err("Ebene"));
        let name = layer
            .iter()
            .find(|(f, _)| *f == 1)
            .and_then(|(_, v)| v.err())
            .unwrap_or_default();
        if name != b"pois" {
            continue;
        }
        let keys: Vec<&[u8]> = layer
            .iter()
            .filter(|(f, _)| *f == 3)
            .filter_map(|(_, v)| v.err())
            .collect();
        let values: Vec<Vec<Field<'_>>> = layer
            .iter()
            .filter(|(f, _)| *f == 4)
            .filter_map(|(_, v)| v.err())
            .map(fields)
            .collect();
        for (_, feature) in layer.iter().filter(|(f, _)| *f == 2) {
            let f = fields(feature.expect_err("Objekt"));
            let Some(Err(tags)) = f.iter().find(|(n, _)| *n == 2).map(|(_, v)| *v) else {
                continue;
            };
            let mut i = 0;
            let mut t = Vec::new();
            while i < tags.len() {
                t.push(varint(tags, &mut i) as usize);
            }
            let (mut name, mut kind, mut ele) = (None, None, None);
            for kv in t.chunks(2) {
                let v = &values[kv[1]][0];
                match (keys[kv[0]], v) {
                    (b"name", (1, Err(s))) => name = Some(String::from_utf8_lossy(s).into_owned()),
                    (b"kind", (1, Err(s))) => kind = Some(String::from_utf8_lossy(s).into_owned()),
                    // sint_value (Feld 6, ZigZag) oder int_value/uint_value.
                    (b"elevation", (6, Ok(z))) => ele = Some(((z >> 1) as i64) ^ -((z & 1) as i64)),
                    (b"elevation", (4 | 5, Ok(z))) => ele = Some(*z as i64),
                    _ => {}
                }
            }
            if let (Some(n), Some("peak"), Some(e)) = (name, kind.as_deref(), ele) {
                out.push((n, e));
            }
        }
    }
    out
}

#[test]
fn uc01_runs_from_offline_packages_only() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/offline-test");
    if !root.exists() {
        println!("übersprungen: data/offline-test/ fehlt");
        return;
    }
    let store = PackageStore::open(&root).expect("Speicher");
    let (packages, broken) = store.list();
    assert!(broken.is_empty(), "{broken:?}");
    for p in &packages {
        assert!(store.verify(&p.manifest.id).expect("Prüfung").ok, "{}", p.manifest.id);
    }

    // Höhenmodell nur aus Paketen.
    let mut dem = DemSet::new();
    for p in packages.iter().filter(|p| p.manifest.layers == ["dem"]) {
        assert_eq!(p.manifest.licence_register_id, "copernicus-dem");
        for f in &p.manifest.files {
            let grid = read_geotiff(
                std::io::BufReader::new(std::fs::File::open(p.dir.join(&f.path)).expect("Datei")),
                VerticalReference::Egm2008,
                DataSourceRef {
                    id: "copernicus-dem".into(),
                    version: format!("GLO-30 (Paket {})", p.manifest.id),
                },
            )
            .expect("Kachel");
            dem.add(grid).expect("passt");
        }
    }
    assert_eq!(dem.len(), 2, "beide Höhenkacheln (7° und 8° O) erwartet");

    // UC-01: Termin Männlichen → Eiger (wie P2 Etappe 3, dort mit data/dem/).
    let r: SearchRequest = serde_json::from_value(serde_json::json!({
        "mode": "DATES", "body": "moon",
        "target": { "latitudeDeg": 46.5776, "longitudeDeg": 8.0053 },
        "observer": { "latitudeDeg": 46.6122, "longitudeDeg": 7.9416, "heightAboveGroundM": 1.6 },
        "startUtc": "2027-06-01T00:00:00Z", "endUtc": "2027-07-01T00:00:00Z",
        "composition": { "horizontalDiameters": 0, "verticalDiameters": 0.5, "toleranceDiameters": 1.0 }
    }))
    .expect("Auftrag");
    let res = run_search(&r, &dem, &SofaEphemeris, &|_, _| true).expect("Suche").value;
    let best = res.candidates.first().expect("Treffer");
    assert!(best.utc.starts_with("2027-06-23T23:5"), "{}", best.utc);

    // Grundkarte: Eiger mit Höhe in der Gipfelebene (z14-Kachel am Ziel).
    let basemap = packages
        .iter()
        .find(|p| p.manifest.layers == ["basemap"])
        .expect("Grundkarte");
    let reader = Reader::open(FileSource::new(basemap.dir.join("basemap.pmtiles"))).expect("lesbar");
    let at = BBox {
        min_latitude_deg: 46.5776,
        min_longitude_deg: 8.0053,
        max_latitude_deg: 46.5777,
        max_longitude_deg: 8.0054,
    };
    let (x, _, y, _) = tile_range(&at, 14);
    let mut found = Vec::new();
    for dx in 0..=1 {
        for dy in 0..=1 {
            if let Some(t) = reader.tile(14, x + dx, y + dy).expect("Kachel") {
                found.extend(peaks(&t));
            }
        }
    }
    let eiger = found
        .iter()
        .find(|(n, _)| n == "Eiger")
        .unwrap_or_else(|| panic!("Eiger fehlt: {found:?}"));
    // OSM-Wert (Tag `ele`): 3970 m; amtlich 3967 m.
    assert!((eiger.1 - 3967).abs() <= 5, "Eiger {} m", eiger.1);

    // Schriften und Relief lokal.
    let glyphs = packages
        .iter()
        .find(|p| p.manifest.layers == ["glyphs"])
        .expect("Schriften");
    assert!(
        std::fs::metadata(glyphs.dir.join("glyphs/Noto Sans Regular/0-255.pbf"))
            .expect("Datei")
            .len()
            > 1000
    );
    let (rx, _, ry, _) = tile_range(&at, 12);
    let png = relief::render(&dem, Layer::Hillshade, 12, rx, ry)
        .expect("ok")
        .expect("Relief");
    assert!(png.len() > 10_000, "Schummerung fast leer ({} Bytes)", png.len());
    assert!(relief::render(&dem, Layer::Contours, 12, rx, ry).expect("ok").is_some());
}
