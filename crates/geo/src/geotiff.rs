//! Einlesen von GeoTIFF-Höhenkacheln in geografischen Koordinaten (WGS84, Grad).
//!
//! Unterstützt, was Copernicus DEM GLO-30 liefert (ADR-0010): ein Kanal Float32, gekachelt,
//! DEFLATE mit Fliesskomma-Prädiktor, `ModelPixelScale` + `ModelTiepoint`, Rastertyp
//! «PixelIsPoint» oder «PixelIsArea». Rotierte oder projizierte Raster werden abgewiesen.

use crate::dem::GridDem;
use pp_core::coords::VerticalReference;
use pp_core::provenance::DataSourceRef;
use pp_core::{CoreError, CoreResult};
use std::io::{Read, Seek};
use tiff::decoder::{Decoder, DecodingResult, Limits};
use tiff::tags::Tag;

const MODEL_PIXEL_SCALE: u16 = 33550;
const MODEL_TIEPOINT: u16 = 33922;
const GEO_KEY_DIRECTORY: u16 = 34735;
const GDAL_NODATA: u16 = 42113;
/// GeoKey `GTRasterTypeGeoKey`: 1 = PixelIsArea, 2 = PixelIsPoint.
const KEY_RASTER_TYPE: u16 = 1025;
/// GeoKey `GeographicTypeGeoKey`; 4326 = WGS 84.
const KEY_GEOGRAPHIC_TYPE: u16 = 2048;

fn invalid(reason: impl Into<String>) -> CoreError {
    CoreError::InvalidContract {
        contract: "GeoTIFF",
        reason: reason.into(),
    }
}

/// Liest eine GeoTIFF-Höhenkachel. `reference` und `source` beschreiben die Daten (stehen nicht in der Datei).
pub fn read_geotiff<R: Read + Seek>(
    reader: R,
    reference: VerticalReference,
    source: DataSourceRef,
) -> CoreResult<GridDem> {
    let mut dec = Decoder::new(reader)
        .map_err(|e| invalid(format!("keine lesbare TIFF-Datei: {e}")))?
        .with_limits(Limits::unlimited());
    let (width, height) = dec.dimensions().map_err(|e| invalid(e.to_string()))?;
    let (cols, rows) = (width as usize, height as usize);

    let scale = dec
        .get_tag_f64_vec(Tag::Unknown(MODEL_PIXEL_SCALE))
        .map_err(|_| invalid("ModelPixelScale fehlt (kein georeferenziertes Raster)"))?;
    let tie = dec
        .get_tag_f64_vec(Tag::Unknown(MODEL_TIEPOINT))
        .map_err(|_| invalid("ModelTiepoint fehlt (kein georeferenziertes Raster)"))?;
    if scale.len() < 2 || tie.len() < 6 {
        return Err(invalid("ModelPixelScale/ModelTiepoint unvollständig"));
    }
    if tie.len() > 6 {
        return Err(invalid("mehrere Passpunkte werden nicht unterstützt"));
    }
    let keys = dec
        .get_tag_u16_vec(Tag::Unknown(GEO_KEY_DIRECTORY))
        .map_err(|_| invalid("GeoKeyDirectory fehlt"))?;
    let geokey = |id: u16| -> Option<u16> {
        keys.get(4..)?
            .as_chunks::<4>()
            .0
            .iter()
            .find(|k| k[0] == id && k[1] == 0)
            .map(|k| k[3])
    };
    match geokey(KEY_GEOGRAPHIC_TYPE) {
        Some(4326) => {}
        other => {
            return Err(invalid(format!(
                "nur WGS 84 (EPSG:4326) unterstützt, gefunden: {other:?}"
            )))
        }
    }
    let pixel_is_point = geokey(KEY_RASTER_TYPE) == Some(2);

    let nodata: Option<f32> = dec
        .get_tag_ascii_string(Tag::Unknown(GDAL_NODATA))
        .ok()
        .and_then(|s| s.trim_end_matches('\0').trim().parse().ok());

    let (step_lon, step_lat) = (scale[0], scale[1]);
    // Passpunkt: Rasterposition (i, j) ↔ Weltkoordinate (x = Länge, y = Breite).
    let (i, j, lon_tie, lat_tie) = (tie[0], tie[1], tie[3], tie[4]);
    let center_offset = if pixel_is_point { 0.0 } else { 0.5 };
    let west = lon_tie + (center_offset - i) * step_lon;
    let north = lat_tie - (center_offset - j) * step_lat;
    let south = north - (rows as f64 - 1.0) * step_lat;

    let data = match dec
        .read_image()
        .map_err(|e| invalid(format!("Rasterdaten nicht lesbar: {e}")))?
    {
        DecodingResult::F32(v) => v,
        DecodingResult::I16(v) => v.into_iter().map(f32::from).collect(),
        DecodingResult::U16(v) => v.into_iter().map(f32::from).collect(),
        _ => {
            return Err(invalid(
                "Datentyp nicht unterstützt (erwartet Float32, Int16 oder UInt16)",
            ))
        }
    };
    if data.len() != rows * cols {
        return Err(invalid("mehrkanalige Raster werden nicht unterstützt"));
    }
    // TIFF-Zeilen laufen von Nord nach Süd, GridDem von Süd nach Nord.
    let mut heights = Vec::with_capacity(data.len());
    for r in (0..rows).rev() {
        heights.extend(data[r * cols..(r + 1) * cols].iter().map(|&h| match nodata {
            Some(nd) if h == nd => f32::NAN,
            _ => h,
        }));
    }
    GridDem::new(south, west, step_lat, step_lon, rows, cols, heights, reference, source)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use tiff::encoder::{colortype, TiffEncoder};

    fn write_tiff(pixel_is_point: bool, nodata: Option<&str>) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut enc = TiffEncoder::new(&mut buf).expect("Encoder");
            let mut img = enc.new_image::<colortype::Gray32Float>(3, 2).expect("Bild");
            img.encoder()
                .write_tag(Tag::Unknown(MODEL_PIXEL_SCALE), &[0.1_f64, 0.1, 0.0][..])
                .expect("Tag");
            img.encoder()
                .write_tag(Tag::Unknown(MODEL_TIEPOINT), &[0.0_f64, 0.0, 0.0, 8.0, 47.0, 0.0][..])
                .expect("Tag");
            let raster = if pixel_is_point { 2_u16 } else { 1 };
            img.encoder()
                .write_tag(
                    Tag::Unknown(GEO_KEY_DIRECTORY),
                    &[1_u16, 1, 0, 2, 1025, 0, 1, raster, 2048, 0, 1, 4326][..],
                )
                .expect("Tag");
            if let Some(nd) = nodata {
                img.encoder().write_tag(Tag::Unknown(GDAL_NODATA), nd).expect("Tag");
            }
            // Zeile 0 = Norden
            img.write_data(&[1.0_f32, 2.0, 3.0, 4.0, -9999.0, 6.0]).expect("Daten");
        }
        buf.into_inner()
    }

    fn src() -> DataSourceRef {
        DataSourceRef {
            id: "synthetic-test-data".into(),
            version: "test".into(),
        }
    }

    #[test]
    fn pixel_is_point_georeferencing_and_row_order() {
        use crate::dem::ElevationModel;
        let g = read_geotiff(Cursor::new(write_tiff(true, None)), VerticalReference::Egm2008, src()).expect("lesbar");
        let (s, w, n, e) = g.bounds();
        assert!((s - 46.9).abs() < 1e-12 && (w - 8.0).abs() < 1e-12);
        assert!((n - 47.0).abs() < 1e-12 && (e - 8.2).abs() < 1e-12);
        assert!((g.elevation_m(47.0, 8.0).expect("ok").expect("Daten") - 1.0).abs() < 1e-6);
        assert!((g.elevation_m(46.9, 8.0).expect("ok").expect("Daten") - 4.0).abs() < 1e-6);
        assert!((g.elevation_m(46.9, 8.2).expect("ok").expect("Daten") - 6.0).abs() < 1e-6);
    }

    #[test]
    fn pixel_is_area_shifts_to_cell_centres() {
        let g = read_geotiff(Cursor::new(write_tiff(false, None)), VerticalReference::Egm2008, src()).expect("lesbar");
        let (s, w, n, _) = g.bounds();
        assert!((w - 8.05).abs() < 1e-12 && (n - 46.95).abs() < 1e-12 && (s - 46.85).abs() < 1e-12);
    }

    #[test]
    fn nodata_becomes_missing() {
        use crate::dem::ElevationModel;
        let g = read_geotiff(
            Cursor::new(write_tiff(true, Some("-9999"))),
            VerticalReference::Egm2008,
            src(),
        )
        .expect("lesbar");
        assert_eq!(g.elevation_m(46.9, 8.1).expect("ok"), None);
    }

    #[test]
    fn not_a_tiff_is_rejected() {
        let e =
            read_geotiff(Cursor::new(b"kein tiff".to_vec()), VerticalReference::Egm2008, src()).expect_err("Fehler");
        assert_eq!(e.code(), "E_INVALID_CONTRACT");
    }
}
