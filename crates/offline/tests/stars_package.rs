//! Sternpaket (AST-005): Prognose, Download über ein lokales «Netz», Umwandlung, Übernahme, Import.

use pp_offline::fetch::{FileSource, RangeSource, RemoteInfo};
use pp_offline::jobs::{plan, run, Action, DownloadRequest, ItemKind, Net};
use pp_offline::stars::{install_from_file, load, STARS_ID, STARS_URL};
use pp_offline::store::PackageStore;
use pp_offline::{BBox, OfflineError, OfflineResult, Progress};
use std::path::{Path, PathBuf};

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pp-offline-stars-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("tmp");
    d
}

/// Synthetischer Katalog im Format von `hip_main.dat` (gekürzte Zeilen bis Byte 104).
fn synthetic_catalogue(path: &Path, n: u32) {
    let mut text = String::with_capacity(n as usize * 112);
    for i in 1..=n {
        let mut b = vec![b' '; 110];
        let mut put = |from: usize, s: &str| b[from - 1..from - 1 + s.len()].copy_from_slice(s.as_bytes());
        put(1, "H");
        put(9, &format!("{i:>6}"));
        put(18, "00 00 00.00");
        put(30, "+00 00 00.0");
        put(42, &format!("{:>5.2}", 1.0 + f64::from(i % 1100) / 100.0));
        put(52, &format!("{:>12.8}", f64::from(i % 3600) / 10.0));
        put(65, &format!("{:>12.8}", f64::from(i % 1700) / 10.0 - 85.0));
        put(80, &format!("{:>7.2}", 1.5));
        put(88, &format!("{:>8.2}", 10.0));
        put(97, &format!("{:>8.2}", -5.0));
        text.push_str(std::str::from_utf8(&b).expect("ASCII"));
        text.push('\n');
    }
    std::fs::write(path, text).expect("Katalog");
}

struct LocalNet {
    file: PathBuf,
}

impl Net for LocalNet {
    fn head(&self, url: &str) -> OfflineResult<Option<RemoteInfo>> {
        assert_eq!(url, STARS_URL);
        Ok(Some(RemoteInfo {
            size_bytes: std::fs::metadata(&self.file)?.len(),
            md5_hex: None,
            last_modified: Some("2021-02-26T10:00:00Z".into()),
        }))
    }
    fn download(
        &self,
        _url: &str,
        target: &Path,
        info: &RemoteInfo,
        done: u64,
        total: u64,
        progress: Progress,
    ) -> OfflineResult<()> {
        std::fs::copy(&self.file, target)?;
        assert!(progress(done + info.size_bytes, total, "Download"));
        Ok(())
    }
    fn source(&self, _url: &str) -> Box<dyn RangeSource> {
        Box::new(FileSource::new(self.file.clone()))
    }
    fn get(&self, url: &str) -> OfflineResult<Vec<u8>> {
        Err(OfflineError::new("E_DOWNLOAD_NOT_FOUND", url))
    }
}

#[test]
fn star_catalogue_is_planned_downloaded_converted_and_installed() {
    let dir = temp("run");
    let source = dir.join("hip_main.dat");
    synthetic_catalogue(&source, 100_500);
    let store = PackageStore::open(dir.join("packages")).expect("Speicher");
    let net = LocalNet { file: source.clone() };
    let request = DownloadRequest {
        bbox: BBox {
            min_latitude_deg: 46.5,
            min_longitude_deg: 7.5,
            max_latitude_deg: 46.6,
            max_longitude_deg: 7.6,
        },
        region_name: "Test".into(),
        dem: false,
        basemap: false,
        max_zoom: 12,
        stars: true,
        canopy: false,
        swiss_dem: false,
        swiss_surface: false,
    };
    let p = plan(&store, &net, request.clone()).expect("Plan");
    assert_eq!(p.items.len(), 1);
    let item = &p.items[0];
    assert_eq!(
        (item.kind, item.action, item.id.as_str()),
        (ItemKind::Stars, Action::New, STARS_ID)
    );
    assert_eq!(item.download_bytes, std::fs::metadata(&source).expect("meta").len());
    assert_eq!(p.hosts, ["vizier.cfa.harvard.edu"]);

    let report = run(&store, &net, &p, &|_, _, _| true);
    assert_eq!(report.error, None);
    assert_eq!(report.installed, [STARS_ID]);
    let installed = store.get(STARS_ID).expect("Paket");
    let m = &installed.manifest;
    assert_eq!(m.crs, "ICRS");
    assert_eq!(m.layers, ["stars"]);
    assert_eq!(m.licence_register_id, "hipparcos");
    assert_eq!(m.source_url.as_deref(), Some(STARS_URL));
    assert_eq!(m.data_date, "2021-02-26T10:00:00Z");
    assert_eq!(m.files.len(), 1);
    assert_eq!(m.files[0].size_bytes, 12 + 100_500 * 40);
    assert!(store.verify(STARS_ID).expect("Prüfung").ok);
    let catalogue = load(&installed).expect("lesbar");
    assert_eq!(catalogue.len(), 100_500);
    assert!(catalogue.brighter_than(1.0).iter().all(|s| s.vmag <= 1.0));
    // Rohdaten und Arbeitsordner sind aufgeräumt.
    assert!(store.usage().work_bytes == 0, "Arbeitsordner leer");

    // Zweite Prognose: bereits vorhanden.
    let again = plan(&store, &net, request).expect("Plan");
    assert_eq!(again.items[0].action, Action::Installed);
    assert_eq!(again.download_bytes, 0);
}

#[test]
fn star_catalogue_import_rejects_incomplete_files() {
    let dir = temp("small");
    let source = dir.join("hip_main.dat");
    synthetic_catalogue(&source, 500);
    let store = PackageStore::open(dir.join("packages")).expect("Speicher");
    let e = install_from_file(&store, &source, None, "2026-12-16T00:00:00Z".into())
        .map(|_| ())
        .unwrap_err();
    assert_eq!(e.code, "E_PACKAGE");
    assert!(e.message.contains("nur 500 Sterne"), "{}", e.message);
    assert!(store.get(STARS_ID).is_none());
}
