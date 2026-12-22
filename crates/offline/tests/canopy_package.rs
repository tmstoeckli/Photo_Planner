//! Vegetationshöhe (TER-004): Prognose, Gebietsauszug über eine Kachelgrenze, Übernahme, Laden.
//!
//! Zwei SYNTHETISCHE «ETH-Kacheln» (UInt8, 1/12000°, Streifen) mit bekanntem Muster: Wert = (globale
//! Spalte + 3 · globale Zeile) mod 200, eine Zelle 255 (keine Daten). Sollwerte folgen aus dem Muster.

use pp_offline::canopy::{self, STEP_DEG};
use pp_offline::fetch::{FileSource, RangeSource, RemoteInfo};
use pp_offline::jobs::{plan, run, Action, DownloadRequest, ItemKind, Net};
use pp_offline::store::PackageStore;
use pp_offline::{BBox, OfflineError, OfflineResult, Progress};
use std::path::{Path, PathBuf};
use tiff::encoder::{colortype, TiffEncoder};
use tiff::tags::Tag;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pp-offline-canopy-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("tmp");
    d
}

/// Globaler Zellindex (Zellmitte = (Index + 0,5) · Schritt).
fn global(deg: f64) -> i64 {
    (deg / STEP_DEG - 0.5).round() as i64
}

fn pattern(row_g: i64, col_g: i64) -> u8 {
    if row_g == global(46.550_04) && col_g == global(8.990_04) {
        255
    } else {
        ((col_g + 3 * row_g).rem_euclid(200)) as u8
    }
}

/// Raster 46,5–46,6° N × `west`…`west`+0,1° O.
fn tile(path: &Path, west: f64) {
    let (w, h) = (1200_u32, 1200_u32);
    let file = std::fs::File::create(path).expect("Datei");
    let mut enc = TiffEncoder::new(std::io::BufWriter::new(file)).expect("Encoder");
    let mut img = enc.new_image::<colortype::Gray8>(w, h).expect("Bild");
    img.rows_per_strip(64).expect("Streifen");
    img.encoder()
        .write_tag(Tag::Unknown(33550), &[STEP_DEG, STEP_DEG, 0.0][..])
        .expect("Tag");
    img.encoder()
        .write_tag(Tag::Unknown(33922), &[0.0_f64, 0.0, 0.0, west, 46.6, 0.0][..])
        .expect("Tag");
    img.encoder()
        .write_tag(
            Tag::Unknown(34735),
            &[1_u16, 1, 0, 2, 1025, 0, 1, 1, 2048, 0, 1, 4326][..],
        )
        .expect("Tag");
    img.encoder().write_tag(Tag::Unknown(42113), "255").expect("Tag");
    let north_g = global(46.6 - STEP_DEG / 2.0);
    let west_g = global(west + STEP_DEG / 2.0);
    let data: Vec<u8> = (0..h as i64)
        .flat_map(|r| (0..w as i64).map(move |c| pattern(north_g - r, west_g + c)))
        .collect();
    img.write_data(&data).expect("Daten");
}

struct LocalNet {
    dir: PathBuf,
}

impl LocalNet {
    fn path(&self, url: &str) -> PathBuf {
        self.dir.join(url.rsplit('/').next().expect("Name"))
    }
}

impl Net for LocalNet {
    fn head(&self, url: &str) -> OfflineResult<Option<RemoteInfo>> {
        assert!(url.starts_with(canopy::BASE_URL), "{url}");
        let p = self.path(url);
        if !p.exists() {
            return Ok(None);
        }
        Ok(Some(RemoteInfo {
            size_bytes: std::fs::metadata(&p)?.len(),
            md5_hex: None,
            last_modified: Some("2022-01-20T20:31:27Z".into()),
        }))
    }
    fn download(&self, _: &str, _: &Path, _: &RemoteInfo, _: u64, _: u64, _: Progress) -> OfflineResult<()> {
        panic!("Vegetationshöhe wird nie ganz geladen");
    }
    fn source(&self, url: &str) -> Box<dyn RangeSource> {
        Box::new(FileSource::new(self.path(url)))
    }
    fn get(&self, url: &str) -> OfflineResult<Vec<u8>> {
        Err(OfflineError::new("E_DOWNLOAD_NOT_FOUND", url))
    }
}

fn request(b: BBox) -> DownloadRequest {
    DownloadRequest {
        bbox: b,
        region_name: "Test".into(),
        dem: false,
        basemap: false,
        max_zoom: 12,
        stars: false,
        canopy: true,
        swiss_dem: false,
        swiss_surface: false,
    }
}

#[test]
fn canopy_region_across_tile_border() {
    let dir = temp("run");
    let tiles = dir.join("tiles");
    std::fs::create_dir_all(&tiles).expect("Ordner");
    tile(&tiles.join(canopy::tile_name(45, 6)), 8.9);
    tile(&tiles.join(canopy::tile_name(45, 9)), 9.0);
    let store = PackageStore::open(dir.join("packages")).expect("Speicher");
    let net = LocalNet { dir: tiles };
    let b = BBox {
        min_latitude_deg: 46.52,
        min_longitude_deg: 8.95,
        max_latitude_deg: 46.58,
        max_longitude_deg: 9.05,
    };
    let p = plan(&store, &net, request(b)).expect("Plan");
    assert_eq!(p.items.len(), 1);
    let item = &p.items[0];
    assert_eq!((item.kind, item.action), (ItemKind::Canopy, Action::New));
    assert_eq!(p.hosts, ["libdrive.ethz.ch"]);
    assert!(item.download_bytes > 0);
    assert_eq!(item.disk_bytes, canopy::disk_bytes(&b));

    let report = run(&store, &net, &p, &|_, _, _| true);
    assert_eq!(report.error, None);
    let installed = store.get(&item.id).expect("Paket");
    assert_eq!(installed.manifest.layers, ["canopy"]);
    assert_eq!(installed.manifest.licence_register_id, "eth-canopy-height");
    assert_eq!(installed.manifest.data_date, "2022-01-20T20:31:27Z");
    assert!(store.verify(&item.id).expect("Prüfung").ok);
    let g = canopy::load(&installed).expect("lesbar");
    // Zellen, deren Mitte im Gebiet liegt
    let count = |a: f64, b: f64| ((b / STEP_DEG - 0.5).floor() - (a / STEP_DEG - 0.5).ceil()) as usize + 1;
    assert_eq!(g.rows, count(46.52, 46.58));
    assert_eq!(g.cols, count(8.95, 9.05));
    // Werte beidseits der Kachelgrenze und die Lücke
    // Abfrage in Zellmitten (Zellgrenzen wären mehrdeutig)
    let mid = |d: f64| ((d / STEP_DEG).floor() + 0.5) * STEP_DEG;
    for (lat, lon) in [
        (46.53, 8.96),
        (46.57, 8.999_9),
        (46.57, 9.000_1),
        (46.521, 9.049),
        (46.550_01, 8.990_01),
    ] {
        let (lat, lon) = (mid(lat), mid(lon));
        let expected = pattern(global(lat), global(lon));
        let got = g.height_at(lat, lon).expect("im Raster");
        assert_eq!(got, (expected != 255).then_some(f64::from(expected)), "{lat} {lon}");
    }
    let c = canopy::covering(&store, 46.55, 9.0);
    assert_eq!(c.len(), 1);
    assert!(canopy::covering(&store, 46.7, 9.0).is_empty());
    // Zweite Prognose: vorhanden
    let again = plan(&store, &net, request(b)).expect("Plan");
    assert_eq!(again.items[0].action, Action::Installed);
    // Zu grosses Gebiet
    let big = BBox {
        max_latitude_deg: 47.2,
        ..b
    };
    assert_eq!(
        plan(&store, &net, request(big)).expect_err("zu gross").code,
        "E_OUT_OF_RANGE"
    );
    // Gebiet ohne Kachel: «fehlt»
    let sea = BBox {
        min_latitude_deg: 10.0,
        min_longitude_deg: 10.0,
        max_latitude_deg: 10.1,
        max_longitude_deg: 10.1,
    };
    assert_eq!(
        plan(&store, &net, request(sea)).expect("Plan").items[0].action,
        Action::Missing
    );
}
