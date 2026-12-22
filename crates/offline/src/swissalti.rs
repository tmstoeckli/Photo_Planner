//! swissALTI3D (swisstopo): Kachelliste aus dem STAC-Katalog und Namen der Pakete (ADR-0056).
//!
//! Der Katalog `data.geo.admin.ch` nennt je 1-km-Kachel die Adresse und die SHA-256-Prüfsumme (Multihash) der
//! Dateien. Hier wird die 2-m-Datei (Cloud Optimized GeoTIFF, LV95, Höhen LN02) gewählt.

use crate::{OfflineError, OfflineResult};
use serde_json::Value;

/// Server von Katalog und Dateien.
pub const HOST: &str = "data.geo.admin.ch";
/// Katalogabfrage der Kacheln eines Rechtecks (West, Süd, Ost, Nord in Grad).
pub fn items_url(west: f64, south: f64, east: f64, north: f64) -> String {
    format!(
        "https://{HOST}/api/stac/v0.9/collections/ch.swisstopo.swissalti3d/items?bbox={west:.5},{south:.5},{east:.5},{north:.5}&limit=100"
    )
}

/// Geschätzte Dateigrösse einer 2-m-Kachel (die Kataloge nennen keine Grösse; gemessen: 1,11 MB im Hochgebirge).
pub const TILE_BYTES_ESTIMATE: u64 = 1_200_000;

/// Obergrenze der Kacheln je Auftrag (rund 1,1 MB je Kachel → rund 1,7 GB).
pub const MAX_TILES: usize = 1500;

/// Eine Kachel im Katalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwissTile {
    /// Blatt, z. B. `2646-1163` (Ost-/Nordwert der Südwestecke in km, LV95).
    pub name: String,
    /// Ausgabe (Jahr der Befliegung).
    pub year: u32,
    /// Adresse der 2-m-Datei.
    pub url: String,
    /// SHA-256 der Datei laut Katalog (hex, klein).
    pub sha256: String,
}

impl SwissTile {
    /// Paket-ID.
    pub fn package_id(&self) -> String {
        format!("swissalti3d.{}", self.name)
    }
}

fn bad(m: impl Into<String>) -> OfflineError {
    OfflineError::new("E_STAC", m)
}

/// SHA-256 (hex) aus einem Multihash `1220…` (Code 0x12 = SHA-256, Länge 0x20).
fn sha256_of_multihash(m: &str) -> Option<String> {
    let rest = m.strip_prefix("1220")?;
    (rest.len() == 64 && rest.bytes().all(|b| b.is_ascii_hexdigit())).then(|| rest.to_ascii_lowercase())
}

/// Liest eine Seite der Katalogantwort: die Kacheln und die Adresse der nächsten Seite.
pub fn parse_items(json: &[u8]) -> OfflineResult<(Vec<SwissTile>, Option<String>)> {
    let v: Value = serde_json::from_slice(json).map_err(|e| bad(format!("Katalogantwort unlesbar: {e}")))?;
    let features = v
        .get("features")
        .and_then(Value::as_array)
        .ok_or_else(|| bad("Katalogantwort ohne «features»"))?;
    let mut out = Vec::new();
    for f in features {
        let id = f.get("id").and_then(Value::as_str).unwrap_or_default();
        // swissalti3d_<Jahr>_<Blatt>
        let mut parts = id.split('_');
        let (Some("swissalti3d"), Some(year), Some(name), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let Ok(year) = year.parse::<u32>() else { continue };
        let Some(assets) = f.get("assets").and_then(Value::as_object) else {
            continue;
        };
        // Die 2-m-GeoTIFF-Datei: Name `…_2_2056_….tif`.
        let Some(asset) = assets.iter().find_map(|(k, a)| {
            (k.ends_with(".tif")
                && k.contains(&format!("_{name}_2_2056_"))
                && a.get("eo:gsd").and_then(Value::as_f64) == Some(2.0))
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
        // Nur Adressen auf dem Katalogserver.
        if !url.starts_with(&format!("https://{HOST}/")) {
            continue;
        }
        out.push(SwissTile {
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
pub fn newest_per_tile(mut tiles: Vec<SwissTile>) -> Vec<SwissTile> {
    tiles.sort_by(|a, b| a.name.cmp(&b.name).then(b.year.cmp(&a.year)));
    tiles.dedup_by(|b, a| a.name == b.name);
    tiles
}

#[cfg(test)]
mod tests {
    use super::*;

    const ITEM: &str = include_str!("../tests/data_swissalti3d_item.json");

    #[test]
    fn reads_the_two_metre_asset_with_its_checksum_from_a_real_catalog_entry() {
        let (tiles, next) = parse_items(ITEM.as_bytes()).expect("lesbar");
        assert_eq!(next, None);
        assert_eq!(tiles.len(), 1);
        let t = &tiles[0];
        assert_eq!((t.name.as_str(), t.year), ("2646-1163", 2019));
        assert_eq!(
            t.url,
            "https://data.geo.admin.ch/ch.swisstopo.swissalti3d/swissalti3d_2019_2646-1163/swissalti3d_2019_2646-1163_2_2056_5728.tif"
        );
        // Multihash 1220… des 2-m-GeoTIFF (nicht der 0,5-m-Datei, nicht der ZIP).
        assert_eq!(
            t.sha256,
            "1674be8b4d49cecd7ac484d584db180585d5cab73300e8e38caf50e8ca793e67"
        );
        assert_eq!(t.package_id(), "swissalti3d.2646-1163");
    }

    #[test]
    fn follows_pagination_and_ignores_foreign_or_broken_entries() {
        let page = serde_json::json!({
            "features": [
                {"id": "swissalti3d_2019_2645-1163", "assets": {
                    "swissalti3d_2019_2645-1163_2_2056_5728.tif": {"href": "https://evil.example/x.tif", "eo:gsd": 2.0,
                        "checksum:multihash": format!("1220{}", "ab".repeat(32))}}},
                {"id": "swissalti3d_2019_2645-1164", "assets": {
                    "swissalti3d_2019_2645-1164_2_2056_5728.tif": {"href": "https://data.geo.admin.ch/a.tif", "eo:gsd": 2.0,
                        "checksum:multihash": "1220zz"}}},
                {"id": "etwas_anderes", "assets": {}},
                {"id": "swissalti3d_2016_2645-1165", "assets": {
                    "swissalti3d_2016_2645-1165_2_2056_5728.tif": {"href": "https://data.geo.admin.ch/old.tif", "eo:gsd": 2.0,
                        "checksum:multihash": format!("1220{}", "cd".repeat(32))}}},
                {"id": "swissalti3d_2019_2645-1165", "assets": {
                    "swissalti3d_2019_2645-1165_2_2056_5728.tif": {"href": "https://data.geo.admin.ch/new.tif", "eo:gsd": 2.0,
                        "checksum:multihash": format!("1220{}", "ef".repeat(32))}}}
            ],
            "links": [{"rel": "self", "href": "x"}, {"rel": "next", "href": "https://data.geo.admin.ch/api/next"}]
        });
        let (tiles, next) = parse_items(page.to_string().as_bytes()).expect("lesbar");
        assert_eq!(next.as_deref(), Some("https://data.geo.admin.ch/api/next"));
        // Fremder Server, kaputte Prüfsumme und fremde ID fallen weg; zwei Ausgaben desselben Blatts bleiben vorerst beide.
        assert_eq!(tiles.len(), 2);
        let newest = newest_per_tile(tiles);
        assert_eq!(newest.len(), 1);
        assert_eq!((newest[0].name.as_str(), newest[0].year), ("2645-1165", 2019));
        assert!(newest[0].url.ends_with("new.tif"));
        assert!(parse_items(b"kein json").is_err());
    }

    #[test]
    fn items_url_is_a_metadata_query_on_the_catalogue_host() {
        let u = items_url(8.0, 46.5, 8.1, 46.6);
        assert!(u.starts_with("https://data.geo.admin.ch/api/stac/v0.9/collections/ch.swisstopo.swissalti3d/items?bbox=8.00000,46.50000,8.10000,46.60000"));
    }
}
