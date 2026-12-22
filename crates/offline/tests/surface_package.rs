//! swissSURFACE3D: Plan aus dem Katalog, Download mit Prüfsumme, Umrechnung zur Höhe über Grund, Paket.
//!
//! SYNTHETISCHE LV95-Kacheln: Gelände 1000 m konstant (2 m), Oberfläche 1000 m mit einem 50 m × 50 m grossen «Gebäude»
//! von 1040 m in der Mitte (0,5 m). Sollwert: 40 m über Grund im Gebäude, 0 m daneben.

use pp_offline::fetch::{sha256_file, FileSource, RangeSource, RemoteInfo};
use pp_offline::jobs::{plan, run, Action, DownloadRequest, ItemKind, Net};
use pp_offline::store::PackageStore;
use pp_offline::swisssurface;
use pp_offline::{BBox, OfflineError, OfflineResult, Progress};
use std::path::{Path, PathBuf};
use tiff::encoder::{colortype, TiffEncoder};
use tiff::tags::Tag;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pp-offline-surface-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("tmp");
    d
}

/// 1-km-Kachel mit Südwestecke (E km, N km), `n` × `n` Zellen von `scale` m; `data` zeilenweise von Norden.
fn tile_data(path: &Path, e_km: u32, n_km: u32, n: u32, scale: f64, data: &[f32]) {
    let file = std::fs::File::create(path).expect("Datei");
    let mut enc = TiffEncoder::new(std::io::BufWriter::new(file)).expect("Encoder");
    let mut img = enc.new_image::<colortype::Gray32Float>(n, n).expect("Bild");
    img.encoder()
        .write_tag(Tag::Unknown(33550), &[scale, scale, 0.0][..])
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
    img.write_data(data).expect("Daten");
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
        let page = usize::from(url.contains("swisssurface3d-raster"));
        self.pages
            .get(page)
            .map(|p| p.clone().into_bytes())
            .ok_or_else(|| OfflineError::new("E_DOWNLOAD_NOT_FOUND", url))
    }
}

fn feature(id: &str, asset: &str, url_dir: &str, gsd: f64, sha: &str) -> serde_json::Value {
    serde_json::json!({
        "id": id,
        "assets": { asset: {
            "href": format!("https://data.geo.admin.ch/{url_dir}/{id}/{asset}"),
            "eo:gsd": gsd,
            "checksum:multihash": format!("1220{sha}")
        }}
    })
}

/// Aufbau: Gelände- und Oberflächenkachel 2646-1163. `bad_sha`: Prüfsumme der Oberfläche falsch.
fn setup(name: &str, bad_sha: bool) -> (PathBuf, PackageStore, CatalogNet) {
    let dir = temp(name);
    let files = dir.join("files");
    std::fs::create_dir_all(&files).expect("Ordner");
    let alti = files.join("swissalti3d_2019_2646-1163_2_2056_5728.tif");
    let dsm = files.join("swisssurface3d-raster_2022_2646-1163_0.5_2056_5728.tif");
    tile_data(&alti, 2646, 1163, 500, 2.0, &vec![1000.0; 250_000]);
    let mut d = vec![1000.0_f32; 4_000_000];
    for row in 950..1050 {
        for col in 950..1050 {
            d[row * 2000 + col] = 1040.0;
        }
    }
    tile_data(&dsm, 2646, 1163, 2000, 0.5, &d);
    let sha_alti = sha256_file(&alti).expect("sha");
    let sha_dsm = if bad_sha {
        "00".repeat(32)
    } else {
        sha256_file(&dsm).expect("sha")
    };
    let alti_page = serde_json::json!({ "features": [feature(
        "swissalti3d_2019_2646-1163", "swissalti3d_2019_2646-1163_2_2056_5728.tif", "ch.swisstopo.swissalti3d", 2.0, &sha_alti)], "links": [] });
    let surf_page = serde_json::json!({ "features": [feature(
        "swisssurface3d-raster_2022_2646-1163", "swisssurface3d-raster_2022_2646-1163_0.5_2056_5728.tif", "ch.swisstopo.swisssurface3d-raster", 0.5, &sha_dsm)], "links": [] });
    let store = PackageStore::open(dir.join("packages")).expect("Speicher");
    (
        dir,
        store,
        CatalogNet {
            dir: files,
            pages: vec![alti_page.to_string(), surf_page.to_string()],
        },
    )
}

fn request(surface: bool, ground: bool) -> DownloadRequest {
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
        swiss_dem: ground,
        swiss_surface: surface,
    }
}

#[test]
fn surface_needs_the_ground_model_in_the_same_request() {
    let (dir, store, net) = setup("needs", false);
    let e = plan(&store, &net, request(true, false)).expect_err("ohne Gelände");
    assert!(e.message.contains("swissALTI3D"), "{}", e.message);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn run_turns_the_surface_tile_into_a_small_height_above_ground_package() {
    let (dir, store, net) = setup("run", false);
    let p = plan(&store, &net, request(true, true)).expect("Plan");
    assert_eq!(p.hosts, ["data.geo.admin.ch"]);
    assert_eq!(p.surface_tiles.len(), 1);
    let item = p
        .items
        .iter()
        .find(|i| i.kind == ItemKind::SwissSurface)
        .expect("Eintrag");
    assert_eq!(item.action, Action::New);
    assert_eq!(item.download_bytes, swisssurface::TILE_BYTES_ESTIMATE);
    assert!(
        item.disk_bytes < item.download_bytes / 20,
        "das Paket ist viel kleiner als die Datei"
    );
    let report = run(&store, &net, &p, &|_, _, _| true);
    assert_eq!(report.error, None);
    let inst = store.get("swisssurface.2646-1163").expect("Paket");
    let m = &inst.manifest;
    assert_eq!(m.layers, ["surface"]);
    assert_eq!(m.licence_register_id, "swisstopo-geodata");
    assert!(m.data_date.starts_with("2022-"));
    assert!(store.verify(&m.id).expect("Prüfung").ok);
    // keine grosse Datei im Paket und im Arbeitsordner
    let size: u64 = std::fs::read_dir(&inst.dir)
        .expect("Ordner")
        .filter_map(Result::ok)
        .map(|e| e.metadata().map(|x| x.len()).unwrap_or(0))
        .sum();
    assert!(size < 400_000, "Paket {size} Byte");
    let grid = swisssurface::load(&inst).expect("Raster");
    let b = m.region.bbox;
    let (lat, lon) = (
        (b.min_latitude_deg + b.max_latitude_deg) / 2.0,
        (b.min_longitude_deg + b.max_longitude_deg) / 2.0,
    );
    assert_eq!(grid.height_at(lat, lon), Some(Some(40.0)), "im Gebäude 40 m über Grund");
    // 300 m weiter nördlich: freies Feld
    assert_eq!(grid.height_at(lat + 300.0 / 111_000.0, lon), Some(Some(0.0)));
    // Nähe-Suche findet das Paket, ein Ort 50 km weiter nicht
    assert_eq!(swisssurface::near(&store, lat, lon, 500.0).len(), 1);
    assert!(swisssurface::near(&store, lat + 0.5, lon, 500.0).is_empty());
    // Zweiter Plan: nichts mehr zu laden
    let again = plan(&store, &net, request(true, true)).expect("Plan");
    let it = again
        .items
        .iter()
        .find(|i| i.kind == ItemKind::SwissSurface)
        .expect("Eintrag");
    assert_eq!((it.action, it.download_bytes), (Action::Installed, 0));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn wrong_catalogue_checksum_rejects_the_surface_tile() {
    let (dir, store, net) = setup("sha", true);
    let p = plan(&store, &net, request(true, true)).expect("Plan");
    let report = run(&store, &net, &p, &|_, _, _| true);
    let (code, message) = report.error.expect("Fehler");
    assert_eq!(code, "E_CHECKSUM");
    assert!(message.contains("2646-1163"), "{message}");
    assert!(store.get("swisssurface.2646-1163").is_none());
    assert!(store.get("swissalti3d.2646-1163").is_some(), "das Gelände bleibt");
    let _ = std::fs::remove_dir_all(dir);
}
