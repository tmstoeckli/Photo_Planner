//! swissALTI3D (ADR-0056): Plan aus dem Katalog (zwei Seiten), Download mit Prüfsumme, Übernahme als Pakete.
//!
//! Zwei SYNTHETISCHE LV95-Kacheln (1 km, 2 m, konstante Höhe); der «Katalog» ist ein Zwischenspeicher mit
//! echt aufgebauten Katalogantworten. Sollwerte: Prüfsumme = SHA-256 der erzeugten Dateien.

use pp_offline::fetch::{sha256_file, FileSource, RangeSource, RemoteInfo};
use pp_offline::jobs::{plan, run, Action, DownloadRequest, ItemKind, Net};
use pp_offline::store::PackageStore;
use pp_offline::swissalti;
use pp_offline::{BBox, OfflineError, OfflineResult, Progress};
use std::path::{Path, PathBuf};
use tiff::encoder::{colortype, TiffEncoder};
use tiff::tags::Tag;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pp-offline-swiss-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("tmp");
    d
}

/// 1-km-Kachel mit Südwestecke (E km, N km), 2 m, konstante Höhe.
fn tile(path: &Path, e_km: u32, n_km: u32, height: f32) {
    let file = std::fs::File::create(path).expect("Datei");
    let mut enc = TiffEncoder::new(std::io::BufWriter::new(file)).expect("Encoder");
    let mut img = enc.new_image::<colortype::Gray32Float>(500, 500).expect("Bild");
    img.encoder()
        .write_tag(Tag::Unknown(33550), &[2.0_f64, 2.0, 0.0][..])
        .expect("Tag");
    // PixelIsArea: Passpunkt = nordwestliche Ecke der Kachel.
    img.encoder()
        .write_tag(
            Tag::Unknown(33922),
            &[
                0.0_f64,
                0.0,
                0.0,
                f64::from(e_km) * 1000.0,
                f64::from(n_km + 1) * 1000.0,
                0.0,
            ][..],
        )
        .expect("Tag");
    img.encoder()
        .write_tag(
            Tag::Unknown(34735),
            &[1_u16, 1, 0, 3, 1024, 0, 1, 1, 1025, 0, 1, 1, 3072, 0, 1, 2056][..],
        )
        .expect("Tag");
    img.write_data(&vec![height; 250_000]).expect("Daten");
}

struct CatalogNet {
    dir: PathBuf,
    pages: Vec<String>,
}

impl CatalogNet {
    fn path(&self, url: &str) -> PathBuf {
        self.dir.join(url.rsplit('/').next().expect("Name"))
    }
}

impl Net for CatalogNet {
    fn head(&self, url: &str) -> OfflineResult<Option<RemoteInfo>> {
        assert!(url.starts_with("https://data.geo.admin.ch/"), "{url}");
        let p = self.path(url);
        if !p.exists() {
            return Ok(None);
        }
        Ok(Some(RemoteInfo {
            size_bytes: std::fs::metadata(&p)?.len(),
            md5_hex: None,
            last_modified: None,
        }))
    }
    fn download(&self, url: &str, target: &Path, _: &RemoteInfo, _: u64, _: u64, _: Progress) -> OfflineResult<()> {
        std::fs::copy(self.path(url), target)?;
        Ok(())
    }
    fn source(&self, url: &str) -> Box<dyn RangeSource> {
        Box::new(FileSource::new(self.path(url)))
    }
    fn get(&self, url: &str) -> OfflineResult<Vec<u8>> {
        assert!(url.starts_with("https://data.geo.admin.ch/"), "{url}");
        let page = if url.contains("cursor=2") { 1 } else { 0 };
        self.pages
            .get(page)
            .map(|p| p.clone().into_bytes())
            .ok_or_else(|| OfflineError::new("E_DOWNLOAD_NOT_FOUND", url))
    }
}

fn feature(name: &str, sha: &str) -> serde_json::Value {
    let asset = format!("swissalti3d_2019_{name}_2_2056_5728.tif");
    serde_json::json!({
        "id": format!("swissalti3d_2019_{name}"),
        "assets": { asset.clone(): {
            "href": format!("https://data.geo.admin.ch/ch.swisstopo.swissalti3d/swissalti3d_2019_{name}/{asset}"),
            "eo:gsd": 2.0,
            "checksum:multihash": format!("1220{sha}")
        }}
    })
}

/// Aufbau: zwei Kacheln in den Dateien, zwei Katalogseiten (je eine Kachel). `bad_sha`: Prüfsumme der zweiten falsch.
fn setup(name: &str, bad_sha: bool) -> (PathBuf, PackageStore, CatalogNet) {
    let dir = temp(name);
    let files = dir.join("files");
    std::fs::create_dir_all(&files).expect("Ordner");
    let a = files.join("swissalti3d_2019_2646-1163_2_2056_5728.tif");
    let b = files.join("swissalti3d_2019_2647-1163_2_2056_5728.tif");
    tile(&a, 2646, 1163, 1111.0);
    tile(&b, 2647, 1163, 2222.0);
    let sha_a = sha256_file(&a).expect("sha");
    let sha_b = if bad_sha {
        "00".repeat(32)
    } else {
        sha256_file(&b).expect("sha")
    };
    let page1 = serde_json::json!({
        "features": [feature("2646-1163", &sha_a)],
        "links": [{"rel": "next", "href": "https://data.geo.admin.ch/api/stac/v0.9/collections/ch.swisstopo.swissalti3d/items?cursor=2"}]
    });
    let page2 = serde_json::json!({ "features": [feature("2647-1163", &sha_b)], "links": [] });
    let store = PackageStore::open(dir.join("packages")).expect("Speicher");
    (
        dir,
        store,
        CatalogNet {
            dir: files,
            pages: vec![page1.to_string(), page2.to_string()],
        },
    )
}

fn request() -> DownloadRequest {
    DownloadRequest {
        bbox: BBox {
            min_latitude_deg: 46.60,
            min_longitude_deg: 8.00,
            max_latitude_deg: 46.65,
            max_longitude_deg: 8.10,
        },
        region_name: "Test".into(),
        dem: false,
        basemap: false,
        max_zoom: 12,
        stars: false,
        canopy: false,
        swiss_dem: true,
        swiss_surface: false,
    }
}

#[test]
fn plan_follows_both_catalogue_pages_and_run_installs_verified_packages() {
    let (dir, store, net) = setup("run", false);
    let p = plan(&store, &net, request()).expect("Plan");
    assert_eq!(p.hosts, ["data.geo.admin.ch"]);
    assert_eq!(p.swiss_tiles.len(), 2);
    assert_eq!(p.items.len(), 1);
    let item = &p.items[0];
    assert_eq!((item.kind, item.action), (ItemKind::SwissDem, Action::New));
    assert_eq!(item.download_bytes, 2 * swissalti::TILE_BYTES_ESTIMATE);
    assert!(
        item.label.contains("2 Kacheln") && item.label.contains("geschätzt"),
        "{}",
        item.label
    );

    let report = run(&store, &net, &p, &|_, _, _| true);
    assert_eq!(report.error, None);
    for (name, _) in [("2646-1163", 0), ("2647-1163", 0)] {
        let inst = store.get(&format!("swissalti3d.{name}")).expect("Paket");
        let m = &inst.manifest;
        assert_eq!(m.layers, ["swissdem"]);
        assert_eq!((m.crs.as_str(), m.vertical_reference.as_str()), ("EPSG:2056", "LN02"));
        assert_eq!(m.licence_register_id, "swisstopo-geodata");
        assert_eq!(m.resolution_m, Some(2.0));
        assert!(m.data_date.starts_with("2019-"));
        assert!(store.verify(&m.id).expect("Prüfung").ok);
        // Ausdehnung aus dem Dateikopf: Bern-Gegend ist es nicht, aber ein Kilometer ≈ 0,009° Breite.
        let b = m.region.bbox;
        assert!(
            (b.max_latitude_deg - b.min_latitude_deg - 0.009).abs() < 0.0005,
            "{b:?}"
        );
    }
    // Zweiter Plan: nichts mehr zu laden.
    let again = plan(&store, &net, request()).expect("Plan");
    assert_eq!(
        (again.items[0].kind, again.items[0].action),
        (ItemKind::SwissDem, Action::Installed)
    );
    assert_eq!(again.download_bytes, 0);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn wrong_catalogue_checksum_rejects_the_tile_and_keeps_the_good_one() {
    let (dir, store, net) = setup("sha", true);
    let p = plan(&store, &net, request()).expect("Plan");
    let report = run(&store, &net, &p, &|_, _, _| true);
    let (code, message) = report.error.expect("Fehler");
    assert_eq!(code, "E_CHECKSUM");
    assert!(message.contains("2647-1163"), "{message}");
    assert!(store.get("swissalti3d.2646-1163").is_some(), "die erste Kachel bleibt");
    assert!(
        store.get("swissalti3d.2647-1163").is_none(),
        "die falsche wird nicht übernommen"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn oversized_regions_are_refused_before_any_download() {
    let (dir, store, net) = setup("big", false);
    let mut r = request();
    // Gebiet über dem Höchstmass des Auftrags (Grad), nicht erst der Kachelzahl.
    r.bbox.max_latitude_deg = 80.0;
    assert!(plan(&store, &net, r).is_err());
    let _ = std::fs::remove_dir_all(dir);
}
