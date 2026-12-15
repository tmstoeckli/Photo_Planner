//! Copernicus DEM GLO-30 aus dem öffentlichen AWS-Open-Data-Bucket (gleiche Daten und Lizenz wie
//! beim manuellen Import, Register `copernicus-dem`). Eine Kachel deckt 1° × 1° ab.

use crate::BBox;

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

/// Südwestecken aller Kacheln, die das Gebiet berühren.
pub fn tiles_for(b: &BBox) -> Vec<(i32, i32)> {
    let lat0 = b.min_latitude_deg.floor() as i32;
    let lat1 = (b.max_latitude_deg.ceil() as i32 - 1).max(lat0);
    let lon0 = b.min_longitude_deg.floor() as i32;
    let lon1 = (b.max_longitude_deg.ceil() as i32 - 1).max(lon0);
    let mut out = Vec::new();
    for lat in lat0..=lat1 {
        for lon in lon0..=lon1 {
            out.push((lat, lon));
        }
    }
    out
}

/// Paket-ID einer Kachel, z. B. `copernicus.dem.n46e007`.
pub fn package_id(lat: i32, lon: i32) -> String {
    format!(
        "copernicus.dem.{}{:02}{}{:03}",
        if lat >= 0 { 'n' } else { 's' },
        lat.abs(),
        if lon >= 0 { 'e' } else { 'w' },
        lon.abs()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_coverage() {
        assert_eq!(tile_name(46, 7), "Copernicus_DSM_COG_10_N46_00_E007_00_DEM");
        assert_eq!(tile_name(-1, -70), "Copernicus_DSM_COG_10_S01_00_W070_00_DEM");
        assert_eq!(
            tile_url(&tile_name(46, 8)),
            "https://copernicus-dem-30m.s3.amazonaws.com/Copernicus_DSM_COG_10_N46_00_E008_00_DEM/Copernicus_DSM_COG_10_N46_00_E008_00_DEM.tif"
        );
        let b = BBox {
            min_latitude_deg: 46.4,
            min_longitude_deg: 7.8,
            max_latitude_deg: 46.8,
            max_longitude_deg: 8.2,
        };
        assert_eq!(tiles_for(&b), vec![(46, 7), (46, 8)]);
        let exact = BBox {
            min_latitude_deg: 46.0,
            min_longitude_deg: 7.0,
            max_latitude_deg: 47.0,
            max_longitude_deg: 8.0,
        };
        assert_eq!(tiles_for(&exact), vec![(46, 7)]);
        assert_eq!(package_id(46, 7), "copernicus.dem.n46e007");
    }
}
