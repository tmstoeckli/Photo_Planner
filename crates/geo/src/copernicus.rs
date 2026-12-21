//! Kachelnamen des Copernicus DEM GLO-30 im öffentlichen AWS-Open-Data-Bucket (Register `copernicus-dem`).
//! Nur Namen und Adressen – hier wird nichts geladen. Desktop (`pp-offline`) und Telefon (`pp-mobile`) nutzen
//! dieselben Regeln.

/// Basisadresse des Buckets.
pub const BASE_URL: &str = "https://copernicus-dem-30m.s3.amazonaws.com";

/// Name einer Kachel mit Südwestecke (lat, lon), z. B. `Copernicus_DSM_COG_10_N46_00_E007_00_DEM`.
pub fn tile_name(lat: i32, lon: i32) -> String {
    format!(
        "Copernicus_DSM_COG_10_{}{:02}_00_{}{:03}_00_DEM",
        if lat >= 0 { 'N' } else { 'S' },
        lat.abs(),
        if lon >= 0 { 'E' } else { 'W' },
        lon.abs()
    )
}

/// Adresse der GeoTIFF-Datei einer Kachel.
pub fn tile_url(name: &str) -> String {
    format!("{BASE_URL}/{name}/{name}.tif")
}
