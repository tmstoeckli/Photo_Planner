//! Einlesen von GeoTIFF-Höhenkacheln in geografischen Koordinaten (WGS84, Grad).
//!
//! Unterstützt, was Copernicus DEM GLO-30 liefert (ADR-0010): ein Kanal Float32, gekachelt,
//! DEFLATE mit Fliesskomma-Prädiktor, `ModelPixelScale` + `ModelTiepoint`, Rastertyp
//! «PixelIsPoint» oder «PixelIsArea». Rotierte oder projizierte Raster werden abgewiesen.
//! [`read_geotiff_window`] liest aus grossen Rastern (Lichtverschmutzungsatlas, AST-008; Vegetationshöhe, TER-004)
//! nur einen Ausschnitt; [`window_bytes`] schätzt vorher, wie viele Bytes dafür gelesen werden.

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

/// Georeferenz eines Rasters (Zellmitten, Zeile 0 = Norden).
struct Header {
    cols: usize,
    rows: usize,
    /// Länge der Mitte der westlichsten Spalte [°].
    west: f64,
    /// Breite der Mitte der nördlichsten Zeile [°].
    north: f64,
    step_lon: f64,
    step_lat: f64,
    nodata: Option<f32>,
}

fn read_header<R: Read + Seek>(dec: &mut Decoder<R>) -> CoreResult<Header> {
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
    if !(step_lon > 0.0 && step_lat > 0.0) {
        return Err(invalid("Zellgrösse muss positiv sein"));
    }
    // Passpunkt: Rasterposition (i, j) ↔ Weltkoordinate (x = Länge, y = Breite).
    let (i, j, lon_tie, lat_tie) = (tie[0], tie[1], tie[3], tie[4]);
    let center_offset = if pixel_is_point { 0.0 } else { 0.5 };
    Ok(Header {
        cols,
        rows,
        west: lon_tie + (center_offset - i) * step_lon,
        north: lat_tie - (center_offset - j) * step_lat,
        step_lon,
        step_lat,
        nodata,
    })
}

fn to_f32(data: DecodingResult) -> CoreResult<Vec<f32>> {
    match data {
        DecodingResult::F32(v) => Ok(v),
        DecodingResult::I16(v) => Ok(v.into_iter().map(f32::from).collect()),
        DecodingResult::U16(v) => Ok(v.into_iter().map(f32::from).collect()),
        DecodingResult::U8(v) => Ok(v.into_iter().map(f32::from).collect()),
        _ => Err(invalid(
            "Datentyp nicht unterstützt (erwartet Float32, Int16, UInt16 oder UInt8)",
        )),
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
    let h = read_header(&mut dec)?;
    let (rows, cols) = (h.rows, h.cols);
    let south = h.north - (rows as f64 - 1.0) * h.step_lat;

    let data = to_f32(
        dec.read_image()
            .map_err(|e| invalid(format!("Rasterdaten nicht lesbar: {e}")))?,
    )?;
    if data.len() != rows * cols {
        return Err(invalid("mehrkanalige Raster werden nicht unterstützt"));
    }
    // TIFF-Zeilen laufen von Nord nach Süd, GridDem von Süd nach Nord.
    let mut heights = Vec::with_capacity(data.len());
    for r in (0..rows).rev() {
        heights.extend(data[r * cols..(r + 1) * cols].iter().map(|&v| match h.nodata {
            Some(nd) if v == nd => f32::NAN,
            _ => v,
        }));
    }
    GridDem::new(
        south, h.west, h.step_lat, h.step_lon, rows, cols, heights, reference, source,
    )
}

/// Ausschnitt eines Rasters in geografischen Koordinaten (Zellmitten; Zeile 0 = Süden).
#[derive(Debug, Clone, PartialEq)]
pub struct GridWindow {
    /// Breite der südlichsten Zellmitte [°].
    pub south_deg: f64,
    /// Länge der westlichsten Zellmitte [°].
    pub west_deg: f64,
    /// Zellgrösse in Breite [°].
    pub step_lat_deg: f64,
    /// Zellgrösse in Länge [°].
    pub step_lon_deg: f64,
    /// Zeilen.
    pub rows: usize,
    /// Spalten.
    pub cols: usize,
    /// Werte, zeilenweise von Süd nach Nord; fehlende Werte (NoData) als NaN.
    pub values: Vec<f32>,
}

/// Liest aus einem grossen GeoTIFF (z. B. 2,9 GB, ein Kanal) nur die Zellen, deren Mitte im Rechteck liegt.
/// Gelesen werden nur die betroffenen Streifen bzw. Kacheln; der Rest der Datei bleibt unberührt.
pub fn read_geotiff_window<R: Read + Seek>(
    reader: R,
    min_lat: f64,
    min_lon: f64,
    max_lat: f64,
    max_lon: f64,
) -> CoreResult<GridWindow> {
    if !(min_lat < max_lat && min_lon < max_lon) {
        return Err(invalid("Ausschnitt leer (Süd < Nord und West < Ost nötig)"));
    }
    let mut dec = Decoder::new(reader)
        .map_err(|e| invalid(format!("keine lesbare TIFF-Datei: {e}")))?
        .with_limits(Limits::unlimited());
    let h = read_header(&mut dec)?;
    // Zeilen (Nord → Süd) und Spalten, deren Zellmitte im Rechteck liegt.
    let r0 = ((h.north - max_lat) / h.step_lat).ceil().max(0.0) as usize;
    let r1 = (((h.north - min_lat) / h.step_lat).floor() as i64).min(h.rows as i64 - 1);
    let c0 = ((min_lon - h.west) / h.step_lon).ceil().max(0.0) as usize;
    let c1 = (((max_lon - h.west) / h.step_lon).floor() as i64).min(h.cols as i64 - 1);
    if r1 < r0 as i64 || c1 < c0 as i64 {
        return Err(invalid("Ausschnitt liegt ausserhalb des Rasters"));
    }
    let (r1, c1) = (r1 as usize, c1 as usize);
    let (rows, cols) = (r1 - r0 + 1, c1 - c0 + 1);
    let mut out = vec![f32::NAN; rows * cols];
    let (cw, ch) = dec.chunk_dimensions();
    let (cw, ch) = (cw as usize, ch as usize);
    if cw == 0 || ch == 0 {
        return Err(invalid("ungültige Streifen-/Kachelgrösse"));
    }
    let across = h.cols.div_ceil(cw);
    for band in r0 / ch..=r1 / ch {
        for col_chunk in c0 / cw..=c1 / cw {
            let index = band * across + col_chunk;
            let data = to_f32(
                dec.read_chunk(index as u32)
                    .map_err(|e| invalid(format!("Rasterdaten nicht lesbar: {e}")))?,
            )?;
            let (dw, dh) = dec.chunk_data_dimensions(index as u32);
            let (dw, dh) = (dw as usize, dh as usize);
            if data.len() < dw * dh {
                return Err(invalid("mehrkanalige Raster werden nicht unterstützt"));
            }
            // Zeilenlänge im gelieferten Puffer (Kacheln am Rand können aufgefüllt sein).
            let stride = data.len() / dh;
            for local_r in 0..dh {
                let r = band * ch + local_r;
                if r < r0 || r > r1 {
                    continue;
                }
                for local_c in 0..dw {
                    let c = col_chunk * cw + local_c;
                    if c < c0 || c > c1 {
                        continue;
                    }
                    let v = data[local_r * stride + local_c];
                    let v = match h.nodata {
                        Some(nd) if v == nd => f32::NAN,
                        _ => v,
                    };
                    // Ausgabe von Süd nach Nord
                    out[(r1 - r) * cols + (c - c0)] = v;
                }
            }
        }
    }
    Ok(GridWindow {
        south_deg: h.north - r1 as f64 * h.step_lat,
        west_deg: h.west + c0 as f64 * h.step_lon,
        step_lat_deg: h.step_lat,
        step_lon_deg: h.step_lon,
        rows,
        cols,
        values: out,
    })
}

/// Bytes der Streifen bzw. Kacheln, die [`read_geotiff_window`] für das Rechteck liest (ohne Kopf).
/// Grundlage der Download-Prognose, wenn die Datei per Range-Anfragen gelesen wird.
pub fn window_bytes<R: Read + Seek>(
    reader: R,
    min_lat: f64,
    min_lon: f64,
    max_lat: f64,
    max_lon: f64,
) -> CoreResult<u64> {
    let mut dec = Decoder::new(reader)
        .map_err(|e| invalid(format!("keine lesbare TIFF-Datei: {e}")))?
        .with_limits(Limits::unlimited());
    let h = read_header(&mut dec)?;
    let r0 = ((h.north - max_lat) / h.step_lat).ceil().max(0.0) as usize;
    let r1 = (((h.north - min_lat) / h.step_lat).floor() as i64).min(h.rows as i64 - 1);
    let c0 = ((min_lon - h.west) / h.step_lon).ceil().max(0.0) as usize;
    let c1 = (((max_lon - h.west) / h.step_lon).floor() as i64).min(h.cols as i64 - 1);
    if r1 < r0 as i64 || c1 < c0 as i64 {
        return Err(invalid("Ausschnitt liegt ausserhalb des Rasters"));
    }
    let (r1, c1) = (r1 as usize, c1 as usize);
    let (cw, ch) = dec.chunk_dimensions();
    let (cw, ch) = (cw as usize, ch as usize);
    if cw == 0 || ch == 0 {
        return Err(invalid("ungültige Streifen-/Kachelgrösse"));
    }
    let counts = dec
        .get_tag_u64_vec(Tag::TileByteCounts)
        .or_else(|_| dec.get_tag_u64_vec(Tag::StripByteCounts))
        .map_err(|_| invalid("Kachel- bzw. Streifenlängen fehlen"))?;
    let across = h.cols.div_ceil(cw);
    let mut total = 0u64;
    for band in r0 / ch..=r1 / ch {
        for col_chunk in c0 / cw..=c1 / cw {
            total += counts.get(band * across + col_chunk).copied().unwrap_or(0);
        }
    }
    Ok(total)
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

    /// Grösseres Raster in mehreren Streifen (2 Zeilen je Streifen): 0,1°-Zellen ab 50° N / 5° O, Wert = 100·Zeile + Spalte.
    fn striped_tiff() -> Vec<u8> {
        let (w, hgt) = (30_u32, 20_u32);
        let mut buf = Cursor::new(Vec::new());
        {
            let mut enc = TiffEncoder::new(&mut buf).expect("Encoder");
            let mut img = enc.new_image::<colortype::Gray32Float>(w, hgt).expect("Bild");
            img.rows_per_strip(2).expect("Streifen");
            img.encoder()
                .write_tag(Tag::Unknown(MODEL_PIXEL_SCALE), &[0.1_f64, 0.1, 0.0][..])
                .expect("Tag");
            img.encoder()
                .write_tag(Tag::Unknown(MODEL_TIEPOINT), &[0.0_f64, 0.0, 0.0, 5.0, 50.0, 0.0][..])
                .expect("Tag");
            img.encoder()
                .write_tag(
                    Tag::Unknown(GEO_KEY_DIRECTORY),
                    &[1_u16, 1, 0, 2, 1025, 0, 1, 1, 2048, 0, 1, 4326][..],
                )
                .expect("Tag");
            img.encoder().write_tag(Tag::Unknown(GDAL_NODATA), "-1").expect("Tag");
            let data: Vec<f32> = (0..hgt)
                .flat_map(|r| (0..w).map(move |c| if r == 7 && c == 12 { -1.0 } else { (100 * r + c) as f32 }))
                .collect();
            img.write_data(&data).expect("Daten");
        }
        buf.into_inner()
    }

    #[test]
    fn window_reads_only_the_requested_cells() {
        // PixelIsArea: Zellmitten bei 49,95° N (Zeile 0) und 5,05° O (Spalte 0).
        let g = read_geotiff_window(Cursor::new(striped_tiff()), 49.0, 6.0, 49.5, 6.5).expect("Ausschnitt");
        // Zeilen 5 … 9 (49,45 … 49,05° N), Spalten 10 … 14 (6,05 … 6,45° O)
        assert_eq!((g.rows, g.cols), (5, 5));
        assert!(
            (g.south_deg - 49.05).abs() < 1e-9 && (g.west_deg - 6.05).abs() < 1e-9,
            "{g:?}"
        );
        // Südwestecke = Zeile 9, Spalte 10
        assert_eq!(g.values[0], 910.0);
        // Nordostecke = Zeile 5, Spalte 14
        assert_eq!(g.values[4 * 5 + 4], 514.0);
        // NoData (Zeile 7, Spalte 12) → NaN: Ausgabezeile 9 − 7 = 2, Spalte 2
        assert!(g.values[2 * 5 + 2].is_nan());
        // Gleiche Werte wie beim Lesen des ganzen Bildes
        let full = read_geotiff(Cursor::new(striped_tiff()), VerticalReference::Egm2008, src()).expect("ganz");
        use crate::dem::ElevationModel;
        assert_eq!(full.elevation_m(49.25, 6.25).expect("ok"), None);
        assert!((full.elevation_m(49.75, 5.35).expect("ok").expect("Wert") - 203.0).abs() < 1e-6);
        assert_eq!(g.values[3 * 5 + 1], 611.0);
    }

    #[test]
    fn window_outside_or_empty_is_rejected() {
        assert!(read_geotiff_window(Cursor::new(striped_tiff()), 10.0, 10.0, 11.0, 11.0).is_err());
        assert!(read_geotiff_window(Cursor::new(striped_tiff()), 49.5, 6.0, 49.0, 6.5).is_err());
        // Teilweise ausserhalb: wird auf das Raster beschnitten
        let g = read_geotiff_window(Cursor::new(striped_tiff()), 40.0, 0.0, 48.2, 5.2).expect("Rand");
        assert_eq!((g.rows, g.cols), (2, 2));
        assert_eq!(g.values[0], 1900.0);
    }

    #[test]
    fn not_a_tiff_is_rejected() {
        let e =
            read_geotiff(Cursor::new(b"kein tiff".to_vec()), VerticalReference::Egm2008, src()).expect_err("Fehler");
        assert_eq!(e.code(), "E_INVALID_CONTRACT");
    }
}
