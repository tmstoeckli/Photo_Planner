//! Vegetationshöhe (TER-004, ADR-0022): Gebietsauszug aus der ETH Global Canopy Height 2020
//! (Lang, Jetz, Schindler & Wegner 2023, CC BY 4.0).
//!
//! Die ETH stellt Kacheln von 3° × 3° als Cloud-optimiertes GeoTIFF bereit (10 m, UInt8 in Metern,
//! 255 = keine Daten, LZW). Die App liest per Range-Anfragen nur die Teilkacheln des Gebiets und speichert
//! sie als `canopy.bin` ([`pp_geo::obstacles::CanopyGrid`]). Gebiete über eine Kachelgrenze werden aus
//! mehreren Kacheln zusammengesetzt (alle Kacheln teilen dasselbe 1/12000°-Raster).

use crate::fetch::{self, RangeReader, RangeSource};
use crate::store::{Installed, PackageStore};
use crate::{BBox, OfflineError, OfflineResult};
use pp_core::provenance::DataSourceRef;
use pp_geo::obstacles::{CanopyGrid, CANOPY_NO_DATA};
use pp_geo::GridWindow;
use sha2::{Digest, Sha256};

/// Registereintrag.
pub const REGISTER_ID: &str = "eth-canopy-height";
/// Ebene im Manifest.
pub const LAYER: &str = "canopy";
/// Datei im Paket.
pub const PACKAGE_FILE: &str = "canopy.bin";
/// Öffentliche Freigabe der ETH (Nextcloud, WebDAV ohne Anmeldung), Ordner der 3°-Kacheln.
pub const BASE_URL: &str = "https://libdrive.ethz.ch/public.php/dav/files/cO8or7iOe5dT2Rt/3deg_cogs";
/// Version für Provenienz und Manifest.
pub const VERSION: &str = "ETH Global Canopy Height 2020 v1 (10 m)";
/// Grösste Gebietskante für die Vegetationshöhe [°] (0,5° ≈ 55 km × 38 km ≈ 30 MB im Paket).
pub const MAX_EXTENT_DEG: f64 = 0.5;
/// Zellgrösse der ETH-Kacheln [°].
pub const STEP_DEG: f64 = 1.0 / 12_000.0;

/// Datenquelle für die Provenienz.
pub fn source_ref() -> DataSourceRef {
    DataSourceRef {
        id: REGISTER_ID.into(),
        version: VERSION.into(),
    }
}

/// Untere linke Ecke der 3°-Kachel, die den Punkt enthält.
pub fn tile_corner(lat: f64, lon: f64) -> (i32, i32) {
    ((lat / 3.0).floor() as i32 * 3, (lon / 3.0).floor() as i32 * 3)
}

/// Dateiname einer Kachel, z. B. `ETH_GlobalCanopyHeight_10m_2020_N45E006_Map.tif`.
pub fn tile_name(lat: i32, lon: i32) -> String {
    format!(
        "ETH_GlobalCanopyHeight_10m_2020_{}{:02}{}{:03}_Map.tif",
        if lat < 0 { 'S' } else { 'N' },
        lat.abs(),
        if lon < 0 { 'W' } else { 'E' },
        lon.abs()
    )
}

/// Adresse einer Kachel.
pub fn tile_url(name: &str) -> String {
    format!("{BASE_URL}/{name}")
}

/// Kacheln (untere linke Ecken), die das Gebiet berühren.
pub fn tiles_for(b: &BBox) -> Vec<(i32, i32)> {
    let (s, w) = tile_corner(b.min_latitude_deg, b.min_longitude_deg);
    let (n, e) = tile_corner(b.max_latitude_deg - 1e-9, b.max_longitude_deg - 1e-9);
    let mut out = Vec::new();
    let mut lat = s;
    while lat <= n {
        let mut lon = w;
        while lon <= e {
            out.push((lat, lon));
            lon += 3;
        }
        lat += 3;
    }
    out
}

/// Teil des Gebiets innerhalb einer Kachel.
fn clip(b: &BBox, lat: i32, lon: i32) -> BBox {
    BBox {
        min_latitude_deg: b.min_latitude_deg.max(f64::from(lat)),
        min_longitude_deg: b.min_longitude_deg.max(f64::from(lon)),
        max_latitude_deg: b.max_latitude_deg.min(f64::from(lat + 3)),
        max_longitude_deg: b.max_longitude_deg.min(f64::from(lon + 3)),
    }
}

/// Paket-ID für ein Gebiet (gleiches Gebiet → Paket wird ersetzt).
pub fn package_id(b: &BBox) -> String {
    let key = format!(
        "{:.4},{:.4},{:.4},{:.4}",
        b.min_latitude_deg, b.min_longitude_deg, b.max_latitude_deg, b.max_longitude_deg
    );
    let h = fetch::hex(&Sha256::digest(key.as_bytes()));
    format!("eth.canopy.{}", &h[..12])
}

/// Prüft die Gebietsgrösse.
pub fn check_extent(b: &BBox) -> OfflineResult<()> {
    if b.max_latitude_deg - b.min_latitude_deg > MAX_EXTENT_DEG + 1e-9
        || b.max_longitude_deg - b.min_longitude_deg > MAX_EXTENT_DEG + 1e-9
    {
        return Err(OfflineError::new(
            "E_OUT_OF_RANGE",
            format!(
                "Vegetationshöhe: Gebiet höchstens {}° × {}° (10-m-Raster). Bitte ein kleineres Gebiet wählen.",
                fmt(MAX_EXTENT_DEG),
                fmt(MAX_EXTENT_DEG)
            ),
        ));
    }
    Ok(())
}

fn fmt(v: f64) -> String {
    format!("{v}").replace('.', ",")
}

/// Grösse des Pakets auf der Platte [Byte] (eine Zelle = 1 Byte).
pub fn disk_bytes(b: &BBox) -> u64 {
    let rows = ((b.max_latitude_deg - b.min_latitude_deg) / STEP_DEG).ceil() as u64 + 1;
    let cols = ((b.max_longitude_deg - b.min_longitude_deg) / STEP_DEG).ceil() as u64 + 1;
    rows * cols + 4096
}

/// Prognose: zu ladende Bytes (Kopf + Teilkacheln) je Kachel. Liest nur den Kopf der Dateien.
pub fn plan_bytes(sources: Vec<(String, Box<dyn RangeSource>, u64)>, b: &BBox) -> OfflineResult<u64> {
    let mut total = 0u64;
    for (name, source, size) in sources {
        let (lat, lon) = parse_corner(&name).ok_or_else(|| OfflineError::package(format!("Kachelname {name}")))?;
        let part = clip(b, lat, lon);
        let reader = RangeReader::new(source, size);
        let fetched = reader.fetched();
        let bytes = pp_geo::window_bytes(
            reader,
            part.min_latitude_deg,
            part.min_longitude_deg,
            part.max_latitude_deg,
            part.max_longitude_deg,
        )?;
        // Kopf (bereits gelesen) + Teilkacheln, auf ganze Blöcke gerundet
        // (Blöcke von 256 KiB lesen über die Teilkachelgrenzen hinaus: Zuschlag ⅛ und ein Block)
        total += fetched.load(std::sync::atomic::Ordering::Relaxed)
            + bytes
            + bytes / 8
            + RangeReader::<Box<dyn RangeSource>>::BLOCK;
    }
    Ok(total)
}

fn parse_corner(name: &str) -> Option<(i32, i32)> {
    let key = name.strip_prefix("ETH_GlobalCanopyHeight_10m_2020_")?.get(..7)?;
    let lat: i32 = key[1..3].parse().ok()?;
    let lon: i32 = key[4..7].parse().ok()?;
    Some((
        if &key[..1] == "S" { -lat } else { lat },
        if &key[3..4] == "W" { -lon } else { lon },
    ))
}

/// Liest das Gebiet aus den Kacheln und setzt es zu einem Raster zusammen.
/// `sources`: (Dateiname, Quelle, Dateigrösse) je Kachel aus [`tiles_for`].
pub fn extract(
    sources: Vec<(String, Box<dyn RangeSource>, u64)>,
    b: &BBox,
    progress: std::sync::Arc<dyn Fn(u64) -> bool + Send + Sync>,
) -> OfflineResult<CanopyGrid> {
    let idx_min_lat = (b.min_latitude_deg / STEP_DEG - 0.5).ceil() as i64;
    let idx_max_lat = (b.max_latitude_deg / STEP_DEG - 0.5).floor() as i64;
    let idx_min_lon = (b.min_longitude_deg / STEP_DEG - 0.5).ceil() as i64;
    let idx_max_lon = (b.max_longitude_deg / STEP_DEG - 0.5).floor() as i64;
    if idx_max_lat < idx_min_lat || idx_max_lon < idx_min_lon {
        return Err(OfflineError::new(
            "E_OUT_OF_RANGE",
            "Gebiet kleiner als eine Rasterzelle",
        ));
    }
    let rows = (idx_max_lat - idx_min_lat + 1) as usize;
    let cols = (idx_max_lon - idx_min_lon + 1) as usize;
    let mut heights = vec![CANOPY_NO_DATA; rows * cols];
    let done = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    for (name, source, size) in sources {
        let (lat, lon) = parse_corner(&name).ok_or_else(|| OfflineError::package(format!("Kachelname {name}")))?;
        let part = clip(b, lat, lon);
        if part.min_latitude_deg >= part.max_latitude_deg || part.min_longitude_deg >= part.max_longitude_deg {
            continue;
        }
        let before = done.load(std::sync::atomic::Ordering::Relaxed);
        let reader = RangeReader::new(source, size);
        let counter = reader.fetched();
        let cb = progress.clone();
        let reader = reader.with_progress(move |n| cb(before + n));
        let w: GridWindow = match pp_geo::read_geotiff_window(
            reader,
            part.min_latitude_deg,
            part.min_longitude_deg,
            part.max_latitude_deg,
            part.max_longitude_deg,
        ) {
            Ok(w) => w,
            Err(e) if e.to_string().contains("abgebrochen") => return Err(OfflineError::cancelled()),
            Err(e) => return Err(e.into()),
        };
        done.fetch_add(
            counter.load(std::sync::atomic::Ordering::Relaxed),
            std::sync::atomic::Ordering::Relaxed,
        );
        for step in [w.step_lat_deg, w.step_lon_deg] {
            if (step - STEP_DEG).abs() > STEP_DEG * 1e-6 {
                return Err(OfflineError::package(format!(
                    "{name}: Zellgrösse {:.3}″ statt 0,3″ – keine ETH-Vegetationskachel",
                    step * 3600.0
                )));
            }
        }
        let r_off = ((w.south_deg / STEP_DEG - 0.5).round() as i64 - idx_min_lat) as usize;
        let c_off = ((w.west_deg / STEP_DEG - 0.5).round() as i64 - idx_min_lon) as usize;
        for r in 0..w.rows {
            for c in 0..w.cols {
                let v = w.values[r * w.cols + c];
                let (rr, cc) = (r + r_off, c + c_off);
                if rr < rows && cc < cols && v.is_finite() && (0.0..254.5).contains(&v) {
                    heights[rr * cols + cc] = v.round() as u8;
                }
            }
        }
    }
    Ok(CanopyGrid {
        south_deg: (idx_min_lat as f64 + 0.5) * STEP_DEG,
        west_deg: (idx_min_lon as f64 + 0.5) * STEP_DEG,
        step_lat_deg: STEP_DEG,
        step_lon_deg: STEP_DEG,
        rows,
        cols,
        heights,
        source: source_ref(),
    })
}

/// Übernimmt ein Raster als Paket.
pub fn install(
    store: &PackageStore,
    grid: &CanopyGrid,
    bbox: BBox,
    region_name: String,
    label: String,
    data_date: String,
    source_url: String,
) -> OfflineResult<Installed> {
    let id = package_id(&bbox);
    let work = store.work_dir(&id)?;
    let staging = work.join("pkg");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;
    std::fs::write(staging.join(PACKAGE_FILE), grid.to_bytes())?;
    let mut m = crate::jobs::base_manifest(&id, label, bbox, region_name);
    m.layers = vec![LAYER.into()];
    m.licence_register_id = REGISTER_ID.into();
    m.resolution_m = Some(10.0);
    m.data_date = data_date;
    m.source_url = Some(source_url);
    let installed = store.install(&staging, m)?;
    let _ = std::fs::remove_dir_all(&work);
    Ok(installed)
}

/// Lädt das Raster eines installierten Pakets.
pub fn load(p: &Installed) -> OfflineResult<CanopyGrid> {
    let bytes = std::fs::read(p.dir.join(PACKAGE_FILE))?;
    Ok(CanopyGrid::from_bytes(&bytes, source_ref())?)
}

/// Pakete mit Vegetationshöhe, deren Gebiet den Ort enthält (kleinstes Gebiet zuerst).
pub fn covering(store: &PackageStore, lat: f64, lon: f64) -> Vec<Installed> {
    let snapshot = store.snapshot();
    let mut out: Vec<Installed> = snapshot
        .installed
        .iter()
        .filter(|p| p.manifest.layers.iter().any(|l| l == LAYER))
        .filter(|p| {
            let b = &p.manifest.region.bbox;
            (b.min_latitude_deg..=b.max_latitude_deg).contains(&lat)
                && (b.min_longitude_deg..=b.max_longitude_deg).contains(&lon)
        })
        .cloned()
        .collect();
    let area = |p: &Installed| {
        let b = &p.manifest.region.bbox;
        (b.max_latitude_deg - b.min_latitude_deg) * (b.max_longitude_deg - b.min_longitude_deg)
    };
    out.sort_by(|a, b| area(a).total_cmp(&area(b)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_names_and_corners() {
        assert_eq!(tile_corner(46.6, 7.9), (45, 6));
        assert_eq!(tile_name(45, 6), "ETH_GlobalCanopyHeight_10m_2020_N45E006_Map.tif");
        assert_eq!(tile_name(-3, -60), "ETH_GlobalCanopyHeight_10m_2020_S03W060_Map.tif");
        assert_eq!(parse_corner(&tile_name(-3, -60)), Some((-3, -60)));
        let b = BBox {
            min_latitude_deg: 47.8,
            min_longitude_deg: 8.8,
            max_latitude_deg: 48.2,
            max_longitude_deg: 9.1,
        };
        assert_eq!(tiles_for(&b), vec![(45, 6), (45, 9), (48, 6), (48, 9)]);
        assert!(check_extent(&b).is_ok());
        let big = BBox {
            max_latitude_deg: 48.4,
            ..b
        };
        assert!(check_extent(&big).is_err());
    }
}
