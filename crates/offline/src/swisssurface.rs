//! swissSURFACE3D Raster (swisstopo): Kachelliste aus dem STAC-Katalog, Paketnamen und Laden der Pakete.
//!
//! Das Oberflächenmodell (0,5 m, Gebäude, Bäume, Brücken) ist je Kachel rund 14,6 MB gross. Die App übernimmt es nicht
//! als Datei, sondern rechnet es beim Laden auf das 2-m-Gitter von swissALTI3D um und speichert nur die Höhe über Grund
//! (ganze Meter, ein Byte je Zelle, rund 0,25 MB je Kachel) als `surface.bin` ([`pp_geo::obstacles::CanopyGrid`]).

use crate::store::{Installed, PackageStore};
use crate::{OfflineError, OfflineResult};
use pp_core::provenance::DataSourceRef;
use pp_geo::obstacles::CanopyGrid;
use serde_json::Value;

/// Server von Katalog und Dateien (derselbe wie swissALTI3D).
pub const HOST: &str = crate::swissalti::HOST;
/// Registereintrag (wie swissALTI3D: swisstopo Geodaten).
pub const REGISTER_ID: &str = "swisstopo-geodata";
/// Ebene im Manifest.
pub const LAYER: &str = "surface";
/// Datei im Paket.
pub const PACKAGE_FILE: &str = "surface.bin";
/// Version für Provenienz und Manifest.
pub const VERSION: &str = "swissSURFACE3D Raster minus swissALTI3D (2 m)";
/// Geschätzte Dateigrösse einer 0,5-m-Kachel (gemessen: 14 641 275 Byte bei Grindelwald; im Flachland ähnlich).
pub const TILE_BYTES_ESTIMATE: u64 = 14_700_000;
/// Platz je Paket auf der Platte (eine Zelle = 1 Byte, rund 505 × 504 Zellen).
pub const DISK_BYTES_ESTIMATE: u64 = 300_000;
/// Obergrenze der Kacheln je Auftrag (rund 600 · 14,7 MB ≈ 8,8 GB Download).
pub const MAX_TILES: usize = 600;

/// Katalogabfrage der Kacheln eines Rechtecks (West, Süd, Ost, Nord in Grad).
pub fn items_url(west: f64, south: f64, east: f64, north: f64) -> String {
    format!(
        "https://{HOST}/api/stac/v0.9/collections/ch.swisstopo.swisssurface3d-raster/items?bbox={west:.5},{south:.5},{east:.5},{north:.5}&limit=100"
    )
}

/// Datenquelle für die Provenienz.
pub fn source_ref() -> DataSourceRef {
    DataSourceRef {
        id: REGISTER_ID.into(),
        version: VERSION.into(),
    }
}

/// Eine Kachel im Katalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceTile {
    /// Blatt, z. B. `2646-1163` (wie bei swissALTI3D).
    pub name: String,
    /// Ausgabe (Jahr der Befliegung).
    pub year: u32,
    /// Adresse der 0,5-m-Datei.
    pub url: String,
    /// SHA-256 der Datei laut Katalog (hex, klein).
    pub sha256: String,
}

impl SurfaceTile {
    /// Paket-ID.
    pub fn package_id(&self) -> String {
        format!("swisssurface.{}", self.name)
    }
    /// ID der zugehörigen swissALTI3D-Kachel (Gelände).
    pub fn ground_id(&self) -> String {
        format!("swissalti3d.{}", self.name)
    }
}

fn bad(m: impl Into<String>) -> OfflineError {
    OfflineError::new("E_STAC", m)
}

fn sha256_of_multihash(m: &str) -> Option<String> {
    let rest = m.strip_prefix("1220")?;
    (rest.len() == 64 && rest.bytes().all(|b| b.is_ascii_hexdigit())).then(|| rest.to_ascii_lowercase())
}

/// Liest eine Seite der Katalogantwort: die Kacheln und die Adresse der nächsten Seite.
pub fn parse_items(json: &[u8]) -> OfflineResult<(Vec<SurfaceTile>, Option<String>)> {
    let v: Value = serde_json::from_slice(json).map_err(|e| bad(format!("Katalogantwort unlesbar: {e}")))?;
    let features = v
        .get("features")
        .and_then(Value::as_array)
        .ok_or_else(|| bad("Katalogantwort ohne «features»"))?;
    let mut out = Vec::new();
    for f in features {
        let id = f.get("id").and_then(Value::as_str).unwrap_or_default();
        // swisssurface3d-raster_<Jahr>_<Blatt>
        let mut parts = id.split('_');
        let (Some("swisssurface3d-raster"), Some(year), Some(name), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let Ok(year) = year.parse::<u32>() else { continue };
        let Some(assets) = f.get("assets").and_then(Value::as_object) else {
            continue;
        };
        // Die 0,5-m-GeoTIFF-Datei: Name `…_0.5_2056_….tif`.
        let Some(asset) = assets.iter().find_map(|(k, a)| {
            (k.ends_with(".tif")
                && k.contains(&format!("_{name}_0.5_2056_"))
                && a.get("eo:gsd").and_then(Value::as_f64) == Some(0.5))
            .then_some(a)
        }) else {
            continue;
        };
        let (Some(url), Some(sha)) = (
            asset.get("href").and_then(Value::as_str),
            asset
                .get("checksum:multihash")
                .and_then(Value::as_str)
                .and_then(sha256_of_multihash),
        ) else {
            continue;
        };
        if !url.starts_with(&format!("https://{HOST}/")) {
            continue;
        }
        out.push(SurfaceTile {
            name: name.to_string(),
            year,
            url: url.to_string(),
            sha256: sha,
        });
    }
    let next = v
        .get("links")
        .and_then(Value::as_array)
        .and_then(|l| l.iter().find(|x| x.get("rel").and_then(Value::as_str) == Some("next")))
        .and_then(|x| x.get("href").and_then(Value::as_str))
        .map(str::to_string);
    Ok((out, next))
}

/// Je Blatt nur die neueste Ausgabe, nach Blatt sortiert.
pub fn newest_per_tile(mut tiles: Vec<SurfaceTile>) -> Vec<SurfaceTile> {
    tiles.sort_by(|a, b| a.name.cmp(&b.name).then(b.year.cmp(&a.year)));
    tiles.dedup_by(|b, a| a.name == b.name);
    tiles
}

/// Lädt das Raster eines installierten Pakets.
pub fn load(p: &Installed) -> OfflineResult<CanopyGrid> {
    let bytes = std::fs::read(p.dir.join(PACKAGE_FILE))?;
    Ok(CanopyGrid::from_bytes(&bytes, source_ref())?)
}

/// Pakete der Oberfläche, deren Gebiet einen Ort im Umkreis `radius_m` berührt (nach Nähe sortiert).
pub fn near(store: &PackageStore, lat: f64, lon: f64, radius_m: f64) -> Vec<Installed> {
    let dlat = radius_m / 111_000.0;
    let dlon = radius_m / (111_320.0 * lat.to_radians().cos().max(0.01));
    let snapshot = store.snapshot();
    let mut out: Vec<(f64, Installed)> = snapshot
        .installed
        .iter()
        .filter(|p| p.manifest.layers.iter().any(|l| l == LAYER))
        .filter_map(|p| {
            let b = p.manifest.region.bbox;
            let overlaps = b.max_latitude_deg >= lat - dlat
                && b.min_latitude_deg <= lat + dlat
                && b.max_longitude_deg >= lon - dlon
                && b.min_longitude_deg <= lon + dlon;
            let d = ((b.min_latitude_deg + b.max_latitude_deg) / 2.0 - lat)
                .hypot(((b.min_longitude_deg + b.max_longitude_deg) / 2.0 - lon) * lat.to_radians().cos());
            overlaps.then(|| (d, p.clone()))
        })
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().map(|(_, p)| p).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_half_metre_asset_with_checksum_and_ignores_foreign_entries() {
        let sha = "ea821596f831".repeat(5) + "abcd";
        let page = serde_json::json!({
            "features": [
                {"id": "swisssurface3d-raster_2022_2646-1163", "assets": {
                    "swisssurface3d-raster_2022_2646-1163_0.5_2056_5728.tif": {
                        "href": "https://data.geo.admin.ch/ch.swisstopo.swisssurface3d-raster/swisssurface3d-raster_2022_2646-1163/swisssurface3d-raster_2022_2646-1163_0.5_2056_5728.tif",
                        "eo:gsd": 0.5, "checksum:multihash": format!("1220{sha}")},
                    "swisssurface3d-raster_2022_2646-1163_0.5_2056_5728.xyz.zip": {
                        "href": "https://data.geo.admin.ch/x.zip", "eo:gsd": 0.5, "checksum:multihash": format!("1220{sha}")}}},
                {"id": "swisssurface3d-raster_2022_2646-1164", "assets": {
                    "swisssurface3d-raster_2022_2646-1164_0.5_2056_5728.tif": {
                        "href": "https://evil.example/a.tif", "eo:gsd": 0.5, "checksum:multihash": format!("1220{sha}")}}},
                {"id": "swissalti3d_2019_2646-1165", "assets": {}},
                {"id": "swisssurface3d-raster_2019_2646-1163", "assets": {
                    "swisssurface3d-raster_2019_2646-1163_0.5_2056_5728.tif": {
                        "href": "https://data.geo.admin.ch/old.tif", "eo:gsd": 0.5, "checksum:multihash": format!("1220{sha}")}}}
            ],
            "links": [{"rel": "next", "href": "https://data.geo.admin.ch/api/next"}]
        });
        let (tiles, next) = parse_items(page.to_string().as_bytes()).expect("lesbar");
        assert_eq!(next.as_deref(), Some("https://data.geo.admin.ch/api/next"));
        assert_eq!(tiles.len(), 2, "fremder Server und fremde ID fallen weg");
        let newest = newest_per_tile(tiles);
        assert_eq!(newest.len(), 1);
        let t = &newest[0];
        assert_eq!((t.name.as_str(), t.year), ("2646-1163", 2022));
        assert!(t.url.ends_with("_0.5_2056_5728.tif"));
        assert_eq!(
            (t.package_id().as_str(), t.ground_id().as_str()),
            ("swisssurface.2646-1163", "swissalti3d.2646-1163")
        );
        assert!(parse_items(b"kein json").is_err());
    }

    #[test]
    fn items_url_queries_the_surface_collection() {
        assert!(items_url(8.0, 46.5, 8.1, 46.6).starts_with(
            "https://data.geo.admin.ch/api/stac/v0.9/collections/ch.swisstopo.swisssurface3d-raster/items?bbox=8.00000,46.50000"
        ));
    }
}
