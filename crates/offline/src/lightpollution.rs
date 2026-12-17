//! Lichtverschmutzung (AST-008, ADR-0020): regionaler Ausschnitt aus dem Falchi-Atlas
//! (Falchi et al. 2016, «New World Atlas of Artificial Night Sky Brightness», GFZ, CC BY-NC 4.0).
//!
//! Der Atlas (GeoTIFF, 2,9 GB, 30″) gibt die GFZ nur auf Anfrage frei; der Benutzer lädt ihn selbst und importiert
//! hier ein Gebiet. Aus der Datei werden nur die Streifen des Gebiets gelesen und als `lightpollution.bin`
//! gespeichert. Die grosse Datei wird nicht kopiert.

use crate::fetch;
use crate::store::{Installed, PackageStore};
use crate::{BBox, OfflineError, OfflineResult};
use pp_skyquality::light::{LightGrid, PACKAGE_FILE};
use sha2::{Digest, Sha256};
use std::path::Path;

/// Registereintrag.
pub const REGISTER_ID: &str = "falchi-atlas";
/// Ebene im Manifest.
pub const LAYER: &str = "lightpollution";
/// DOI des Datensatzes (Herkunft im Manifest).
pub const SOURCE_URL: &str = "https://doi.org/10.5880/GFZ.1.4.2016.001";

/// Paket-ID für ein Gebiet (gleiches Gebiet → Paket wird ersetzt).
pub fn package_id(b: &BBox) -> String {
    let key = format!(
        "{:.4},{:.4},{:.4},{:.4}",
        b.min_latitude_deg, b.min_longitude_deg, b.max_latitude_deg, b.max_longitude_deg
    );
    let h = fetch::hex(&Sha256::digest(key.as_bytes()));
    format!("falchi.lightpollution.{}", &h[..12])
}

/// Schneidet das Gebiet aus dem Atlas aus und übernimmt es als Paket.
pub fn import(
    store: &PackageStore,
    atlas: &Path,
    bbox: BBox,
    region_name: String,
    data_date: String,
) -> OfflineResult<(Installed, LightGrid)> {
    let file = std::fs::File::open(atlas)
        .map_err(|e| OfflineError::new("E_IO", format!("Atlas nicht lesbar ({}): {e}", atlas.display())))?;
    let window = pp_geo::read_geotiff_window(
        std::io::BufReader::new(file),
        bbox.min_latitude_deg,
        bbox.min_longitude_deg,
        bbox.max_latitude_deg,
        bbox.max_longitude_deg,
    )?;
    // Der Atlas hat 30″-Zellen; andere Raster (z. B. Höhenkacheln mit 1″) sind nicht der Atlas.
    let expected = 1.0 / 120.0;
    for step in [window.step_lat_deg, window.step_lon_deg] {
        if (step - expected).abs() > expected * 0.01 {
            return Err(OfflineError::package(format!(
                "Zellgrösse {:.2}″ – der Falchi-Atlas hat 30″-Zellen. Ist das die Atlasdatei?",
                step * 3600.0
            )));
        }
    }
    let grid = LightGrid::from_window(window)?;
    let id = package_id(&bbox);
    let work = store.work_dir(&id)?;
    let staging = work.join("pkg");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;
    std::fs::write(staging.join(PACKAGE_FILE), grid.to_bytes())?;
    let mut m = crate::jobs::base_manifest(
        &id,
        format!("Lichtverschmutzung Falchi-Atlas ({}, NC)", region_name),
        bbox,
        region_name,
    );
    m.layers = vec![LAYER.into()];
    m.licence_register_id = REGISTER_ID.into();
    // 30″-Raster: Zellgrösse in Nord-Süd-Richtung [m]
    m.resolution_m = Some((grid.step_lat_deg * 111_320.0).round());
    m.data_date = data_date;
    m.source_url = Some(SOURCE_URL.into());
    let installed = store.install(&staging, m)?;
    let _ = std::fs::remove_dir_all(&work);
    Ok((installed, grid))
}

/// Lädt das Raster eines installierten Pakets.
pub fn load(p: &Installed) -> OfflineResult<LightGrid> {
    let bytes = std::fs::read(p.dir.join(PACKAGE_FILE))?;
    Ok(LightGrid::from_bytes(&bytes)?)
}

/// Pakete mit Lichtverschmutzung, deren Gebiet den Ort enthält (kleinstes Gebiet zuerst).
pub fn covering(store: &PackageStore, lat: f64, lon: f64) -> Vec<Installed> {
    let mut out: Vec<Installed> = store
        .list()
        .0
        .into_iter()
        .filter(|p| p.manifest.layers.iter().any(|l| l == LAYER))
        .filter(|p| {
            let b = &p.manifest.region.bbox;
            (b.min_latitude_deg..=b.max_latitude_deg).contains(&lat)
                && (b.min_longitude_deg..=b.max_longitude_deg).contains(&lon)
        })
        .collect();
    let area = |p: &Installed| {
        let b = &p.manifest.region.bbox;
        (b.max_latitude_deg - b.min_latitude_deg) * (b.max_longitude_deg - b.min_longitude_deg)
    };
    out.sort_by(|a, b| area(a).total_cmp(&area(b)));
    out
}
