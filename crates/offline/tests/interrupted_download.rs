//! OFF-002: «Unterbrochener Download lässt bestehende Projekte unverändert.» Netz wird durch lokale
//! Dateien ersetzt; der Abbruch erfolgt mitten in der Grundkarte bzw. Höhenkachel.
#![allow(missing_docs)]

use pp_offline::fetch::{FileSource, RangeSource, RemoteInfo};
use pp_offline::jobs::{
    plan, run, Action, DownloadRequest, Net, GLYPHS_BASE, PROTOMAPS_BUILDS_URL, PROTOMAPS_BUILD_BASE,
};
use pp_offline::pmtiles::{self, Header, Reader};
use pp_offline::store::PackageStore;
use pp_offline::{BBox, OfflineError, OfflineResult, Progress};
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pp-offline-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("tmp");
    d
}

/// Synthetische PMTiles-Quelle: eine Kachel je ID im Gebiet bis z12, Inhalt = gzip(z/x/y als Text).
fn synthetic_pmtiles(path: &Path, bbox: &BBox) {
    let dir = temp("src");
    let ids = pmtiles::tile_ids(bbox, 0, 12);
    let mut part = std::fs::File::create(dir.join("chunks.part")).expect("part");
    let mut tiles = Vec::new();
    let mut off = 0u64;
    for id in &ids {
        let (z, x, y) = pmtiles::id_to_zxy(*id);
        let mut enc = flate2_gz(format!("{z}/{x}/{y}").as_bytes());
        // Kacheln etwas grösser machen, damit der Abbruch mitten im Lauf liegt.
        enc.extend(std::iter::repeat_n(0u8, 0));
        part.write_all(&enc).expect("w");
        tiles.push((*id, off, enc.len() as u32));
        off += enc.len() as u64;
    }
    drop(part);
    let header = Header {
        root_offset: 0,
        root_length: 0,
        metadata_offset: 0,
        metadata_length: 0,
        leaf_offset: 0,
        leaf_length: 0,
        data_offset: 0,
        data_length: off,
        addressed_tiles: 0,
        tile_entries: 0,
        tile_contents: 0,
        clustered: true,
        internal_compression: 2,
        tile_compression: 2,
        tile_type: 1,
        min_zoom: 0,
        max_zoom: 12,
        min_lon_e7: 0,
        min_lat_e7: 0,
        max_lon_e7: 0,
        max_lat_e7: 0,
        center_zoom: 0,
        center_lon_e7: 0,
        center_lat_e7: 0,
    };
    let plan = pmtiles::ExtractPlan {
        source: "synthetisch".into(),
        bbox: *bbox,
        max_zoom: 12,
        source_header: header,
        metadata: serde_json::json!({"name": "synthetisch"}),
        chunks: vec![(0, off)],
        tile_bytes: off,
        download_bytes: off,
        tiles,
    };
    // `run_extract` mit sich selbst als Quelle schreibt eine gültige PMTiles-Datei.
    pmtiles::run_extract(
        &FileSource::new(dir.join("chunks.part.src")),
        &plan,
        &dir.join("w"),
        path,
        &|_, _, _| true,
    )
    .or_else(|_| {
        std::fs::copy(dir.join("chunks.part"), dir.join("chunks.part.src")).expect("copy");
        pmtiles::run_extract(
            &FileSource::new(dir.join("chunks.part.src")),
            &plan,
            &dir.join("w2"),
            path,
            &|_, _, _| true,
        )
    })
    .expect("synthetische Quelle");
}

fn flate2_gz(b: &[u8]) -> Vec<u8> {
    // Kleiner gzip-Kopf mit unkomprimiertem Deflate-Block (ohne flate2 als Testabhängigkeit).
    let mut out = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff, 1];
    let len = b.len() as u16;
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&(!len).to_le_bytes());
    out.extend_from_slice(b);
    out.extend_from_slice(&crc32(b).to_le_bytes());
    out.extend_from_slice(&(b.len() as u32).to_le_bytes());
    out
}

fn crc32(b: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &x in b {
        c ^= u32::from(x);
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

/// «Netz» aus lokalen Dateien; bricht nach `limit` übertragenen Bytes ab (Fortschritt → false).
struct LocalNet {
    files: HashMap<String, PathBuf>,
    sent: AtomicU64,
}

impl Net for LocalNet {
    fn head(&self, url: &str) -> OfflineResult<Option<RemoteInfo>> {
        Ok(self.files.get(url).map(|p| RemoteInfo {
            size_bytes: std::fs::metadata(p).expect("meta").len(),
            md5_hex: None,
            last_modified: Some("2022-05-09T14:25:45Z".into()),
        }))
    }
    fn download(
        &self,
        url: &str,
        target: &Path,
        info: &RemoteInfo,
        done: u64,
        total: u64,
        progress: Progress,
    ) -> OfflineResult<()> {
        let src = self
            .files
            .get(url)
            .ok_or_else(|| OfflineError::new("E_DOWNLOAD_NOT_FOUND", url))?;
        let part = target.with_extension("part");
        let have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        let mut f = std::fs::File::open(src)?;
        f.seek(SeekFrom::Start(have))?;
        let mut out = std::fs::OpenOptions::new().create(true).append(true).open(&part)?;
        let mut buf = vec![0u8; 4096];
        let mut n_total = have;
        loop {
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])?;
            n_total += n as u64;
            self.sent.fetch_add(n as u64, Ordering::Relaxed);
            if !progress(done + n_total, total, "Download") {
                return Err(OfflineError::cancelled());
            }
        }
        assert_eq!(n_total, info.size_bytes);
        drop(out);
        std::fs::rename(&part, target)?;
        Ok(())
    }
    fn source(&self, url: &str) -> Box<dyn RangeSource> {
        Box::new(FileSource::new(self.files.get(url).cloned().unwrap_or_default()))
    }
    fn get(&self, url: &str) -> OfflineResult<Vec<u8>> {
        if url.starts_with(GLYPHS_BASE) {
            return Ok(vec![1, 2, 3]);
        }
        Ok(std::fs::read(
            self.files
                .get(url)
                .ok_or_else(|| OfflineError::new("E_DOWNLOAD_NOT_FOUND", url))?,
        )?)
    }
}

#[test]
fn interrupted_download_leaves_existing_packages_unchanged_and_resumes() {
    let src = temp("net");
    let bbox = BBox {
        min_latitude_deg: 46.45,
        min_longitude_deg: 7.75,
        max_latitude_deg: 46.75,
        max_longitude_deg: 8.15,
    };
    synthetic_pmtiles(&src.join("20261215.pmtiles"), &bbox);
    std::fs::write(
        src.join("builds.json"),
        r#"[{"key":"20261214.pmtiles"},{"key":"20261215.pmtiles"}]"#,
    )
    .expect("w");
    for (name, size) in [("n46e007.tif", 300_000usize), ("n46e008.tif", 200_000)] {
        std::fs::write(src.join(name), (0..size).map(|i| (i % 251) as u8).collect::<Vec<u8>>()).expect("w");
    }
    let tile = |n: &str| pp_offline::copernicus::tile_url(n);
    let net = LocalNet {
        files: HashMap::from([
            (PROTOMAPS_BUILDS_URL.to_string(), src.join("builds.json")),
            (
                format!("{PROTOMAPS_BUILD_BASE}/20261215.pmtiles"),
                src.join("20261215.pmtiles"),
            ),
            (
                tile("Copernicus_DSM_COG_10_N46_00_E007_00_DEM"),
                src.join("n46e007.tif"),
            ),
            (
                tile("Copernicus_DSM_COG_10_N46_00_E008_00_DEM"),
                src.join("n46e008.tif"),
            ),
        ]),
        sent: AtomicU64::new(0),
    };
    let store = PackageStore::open(temp("store")).expect("Speicher");

    // 1. Vorhandenes Paket: nur die westliche Kachel.
    let west = BBox {
        min_latitude_deg: 46.5,
        min_longitude_deg: 7.5,
        max_latitude_deg: 46.6,
        max_longitude_deg: 7.6,
    };
    let req = |b: BBox, basemap: bool| DownloadRequest {
        bbox: b,
        region_name: "Test".into(),
        dem: true,
        basemap,
        max_zoom: 12,
        stars: false,
        canopy: false,
        swiss_dem: false,
        swiss_surface: false,
    };
    let p = plan(&store, &net, req(west, false)).expect("Plan");
    let r = run(&store, &net, &p, &|_, _, _| true);
    assert_eq!(r.error, None);
    let before = store.get("copernicus.dem.n46e007").expect("Paket").manifest;

    // 2. Grösseres Gebiet: Kachel West vorhanden, Ost + Grundkarte neu. Abbruch nach ≈ 60 % der Bytes.
    let p = plan(&store, &net, req(bbox, true)).expect("Plan");
    let actions: Vec<_> = p.items.iter().map(|i| (i.id.as_str(), i.action)).collect();
    assert!(
        actions.contains(&("copernicus.dem.n46e007", Action::Installed)),
        "{actions:?}"
    );
    assert!(actions.contains(&("copernicus.dem.n46e008", Action::New)));
    // Abbruch mitten in der Höhenkachel (200 kB).
    let r = run(&store, &net, &p, &|done, _, _| done < 100_000);
    assert_eq!(r.error.as_ref().map(|e| e.0.as_str()), Some("E_CANCELLED"), "{r:?}");
    // Bestehendes Paket unverändert und gültig; kein halbes Paket sichtbar.
    assert_eq!(store.get("copernicus.dem.n46e007").expect("Paket").manifest, before);
    assert!(store.verify("copernicus.dem.n46e007").expect("Prüfung").ok);
    let ids: Vec<String> = store.list().0.iter().map(|p| p.manifest.id.clone()).collect();
    for id in &ids {
        assert!(store.verify(id).expect("Prüfung").ok, "{id}");
        assert!(
            r.installed.contains(id) || id == "copernicus.dem.n46e007",
            "unerwartetes Paket {id}"
        );
    }
    assert!(
        !ids.iter().any(|i| i.starts_with("protomaps.basemap")),
        "halbe Grundkarte sichtbar: {ids:?}"
    );
    assert!(store.usage().work_bytes > 0, "Arbeitsstand für das Fortsetzen fehlt");

    // 3. Fortsetzen, Abbruch beim Start der Grundkarte: Höhenkachel fertig (fortgesetzt, nicht neu).
    let sent_before = net.sent.load(Ordering::Relaxed);
    let p2 = plan(&store, &net, req(bbox, true)).expect("Plan");
    let r = run(&store, &net, &p2, &|_, _, phase| phase != "Grundkarte");
    assert_eq!(r.error.as_ref().map(|e| e.0.as_str()), Some("E_CANCELLED"), "{r:?}");
    assert_eq!(r.installed, vec!["copernicus.dem.n46e008".to_string()]);
    let resent = net.sent.load(Ordering::Relaxed) - sent_before;
    assert!(
        resent <= 104_096,
        "Höhenkachel wurde neu statt fortgesetzt geladen ({resent} Bytes)"
    );
    assert!(!store
        .list()
        .0
        .iter()
        .any(|p| p.manifest.id.starts_with("protomaps.basemap")));
    // 4. Rest fertig laden.
    let p3 = plan(&store, &net, req(bbox, true)).expect("Plan");
    let r = run(&store, &net, &p3, &|_, _, _| true);
    assert_eq!(r.error, None, "{r:?}");
    for id in ["copernicus.dem.n46e007", "copernicus.dem.n46e008", "protomaps.glyphs"] {
        assert!(store.verify(id).expect("Prüfung").ok, "{id}");
    }
    let basemap = store
        .list()
        .0
        .into_iter()
        .find(|p| p.manifest.id.starts_with("protomaps.basemap"))
        .expect("Grundkarte");
    let reader = Reader::open(FileSource::new(basemap.dir.join("basemap.pmtiles"))).expect("lesbar");
    let (z, x, y) = (12, 2137, 1446);
    assert_eq!(
        reader.tile(z, x, y).expect("ok").expect("Kachel"),
        format!("{z}/{x}/{y}").into_bytes()
    );
    assert_eq!(store.usage().work_bytes, 0, "Arbeitsordner nach Erfolg nicht leer");
    assert_eq!(store.get("copernicus.dem.n46e007").expect("Paket").manifest, before);

    // Selbst importierte Kacheln werden nicht erneut geladen.
    let p4 = pp_offline::jobs::plan_with_imports(
        &store,
        &net,
        req(
            BBox {
                min_latitude_deg: 46.5,
                min_longitude_deg: 9.5,
                max_latitude_deg: 46.6,
                max_longitude_deg: 9.6,
            },
            false,
        ),
        &["Copernicus_DSM_COG_10_N46_00_E009_00_DEM.tif".to_string()],
    )
    .expect("Plan");
    assert_eq!(p4.items[0].action, Action::Installed, "{:?}", p4.items);
    assert_eq!(p4.download_bytes, 0);

    // 5. Bereinigung entfernt nur Arbeitsreste; Löschen ist atomar.
    store.cleanup().expect("Bereinigung");
    store.delete("copernicus.dem.n46e008").expect("Löschen");
    assert!(store.get("copernicus.dem.n46e008").is_none());
    assert!(store.verify("copernicus.dem.n46e007").expect("Prüfung").ok);
}

#[test]
fn tampered_package_fails_verification() {
    let store = PackageStore::open(temp("tamper")).expect("Speicher");
    let staging = store.work_dir("test.pkg").expect("w").join("pkg");
    std::fs::create_dir_all(&staging).expect("d");
    std::fs::write(staging.join("a.bin"), b"hallo").expect("w");
    let m: pp_offline::store::Manifest = serde_json::from_str(
        r#"{"schemaVersion":1,"id":"test.pkg","label":"Test","region":{"name":"x","bbox":{"minLatitudeDeg":46,"minLongitudeDeg":7,"maxLatitudeDeg":47,"maxLongitudeDeg":8}},
            "crs":"EPSG:4326","verticalReference":"UNKNOWN","resolutionM":null,"layers":["dem"],"licenceRegisterId":"synthetic-test-data",
            "checksum":{"algorithm":"SHA-256","value":""},"sizeBytes":0,"dataDate":"2026-12-15T00:00:00Z","expiresAt":null}"#,
    )
    .expect("Manifest");
    let p = store.install(&staging, m).expect("install");
    assert_eq!(p.manifest.size_bytes, 5);
    assert!(store.verify("test.pkg").expect("ok").ok);
    std::fs::write(p.dir.join("a.bin"), b"hallO").expect("w");
    let v = store.verify("test.pkg").expect("ok");
    assert!(!v.ok && v.problems[0].contains("Prüfsumme"), "{v:?}");
    store.check_quota(10, 0).expect("passt");
    store.set_quota(100_000_000).expect("Quote");
    assert_eq!(store.check_quota(200_000_000, 0).expect_err("zu gross").code, "E_QUOTA");
}
