//! Einlesen von GeoTIFF-Höhenkacheln in geografischen Koordinaten (WGS84, Grad) und, mit [`read_geotiff_lv95`],
//! in Schweizer Landeskoordinaten (LV95, swissALTI3D, ADR-0056).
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
/// GeoKey `ProjectedCSTypeGeoKey`; 2056 = CH1903+ / LV95.
const KEY_PROJECTED_TYPE: u16 = 3072;

fn invalid(reason: impl Into<String>) -> CoreError {
    CoreError::InvalidContract {
        contract: "GeoTIFF",
        reason: reason.into(),
    }
}

/// Koordinatensystem des Rasters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Crs {
    /// WGS 84, Grad.
    Geographic,
    /// CH1903+ / LV95 (EPSG:2056), Meter.
    Lv95,
}

/// Georeferenz eines Rasters (Zellmitten, Zeile 0 = Norden). Bei LV95 sind `west`/`step_lon` Ost- und
/// `north`/`step_lat` Nordwerte bzw. Zellgrössen in Metern.
struct Header {
    crs: Crs,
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

/// Liest einen Block. Fehlt einem LZW-Block nur das Endzeichen (so liefert swisstopo einzelne Randblöcke von swissALTI3D,
/// ADR-0056), die Daten sind aber vollständig, wird er selbst entpackt; ein zu kurzer Strom bleibt ein Fehler.
fn read_chunk_tolerant<R: Read + Seek>(dec: &mut Decoder<R>, index: u32) -> CoreResult<tiff::decoder::DecodingResult> {
    let first = match dec.read_chunk(index) {
        Ok(data) => return Ok(data),
        Err(e) => e,
    };
    let fail = |reason: &str| invalid(format!("Rasterdaten nicht lesbar: {first} ({reason})"));
    if !first.to_string().contains("lzw end code") {
        return Err(invalid(format!("Rasterdaten nicht lesbar: {first}")));
    }
    // Nur das bekannte Format: 32 Bit Fliesskomma, LZW ohne Prädiktor.
    let short = |dec: &mut Decoder<R>, tag: Tag| dec.find_tag(tag).ok().flatten().and_then(|v| v.into_u16().ok());
    if short(dec, Tag::Compression) != Some(5)
        || short(dec, Tag::Predictor).unwrap_or(1) != 1
        || short(dec, Tag::BitsPerSample) != Some(32)
        || short(dec, Tag::SampleFormat) != Some(3)
    {
        return Err(fail("Format nicht unterstützt"));
    }
    let list = |dec: &mut Decoder<R>, tiles: Tag, strips: Tag| -> Option<Vec<u64>> {
        let v = match dec.find_tag(tiles).ok().flatten() {
            Some(v) => v,
            None => dec.find_tag(strips).ok().flatten()?,
        };
        v.into_u64_vec().ok()
    };
    let tiled = dec.find_tag(Tag::TileOffsets).ok().flatten().is_some();
    let offsets = list(dec, Tag::TileOffsets, Tag::StripOffsets).ok_or_else(|| fail("Blockadressen fehlen"))?;
    let counts = list(dec, Tag::TileByteCounts, Tag::StripByteCounts).ok_or_else(|| fail("Blockgrössen fehlen"))?;
    let (offset, count) = match (offsets.get(index as usize), counts.get(index as usize)) {
        (Some(&o), Some(&n)) if n <= 64 << 20 => (o, n as usize),
        _ => return Err(fail("Blockadresse ungültig")),
    };
    // Wie sonst gelieferte Randblöcke: volle Blockbreite, aber nur die Zeilen mit Daten.
    let (cw, _) = dec.chunk_dimensions();
    let (dw, dh) = dec.chunk_data_dimensions(index);
    let cells = if tiled {
        cw as usize * dh as usize
    } else {
        dw as usize * dh as usize
    };
    let little = matches!(dec.byte_order(), tiff::tags::ByteOrder::LittleEndian);
    let reader = dec.inner();
    let mut raw = vec![0u8; count];
    reader
        .seek(std::io::SeekFrom::Start(offset))
        .and_then(|_| reader.read_exact(&mut raw))
        .map_err(|e| fail(&e.to_string()))?;
    decode_lzw_f32(&raw, cells, little)
        .map(tiff::decoder::DecodingResult::F32)
        .ok_or_else(|| fail("Block unvollständig"))
}

/// Entpackt einen LZW-Strom zu `cells` 32-Bit-Fliesskommawerten. `None`, wenn der Strom weniger Daten liefert
/// (dann wird nichts erfunden); ein fehlendes Endzeichen allein ist kein Grund zur Ablehnung.
fn decode_lzw_f32(raw: &[u8], cells: usize, little_endian: bool) -> Option<Vec<f32>> {
    let mut bytes = Vec::with_capacity(cells * 4);
    let result = weezl::decode::Decoder::with_tiff_size_switch(weezl::BitOrder::Msb, 8)
        .into_stream(&mut bytes)
        .decode_all(raw);
    if result.status.is_err() || bytes.len() < cells * 4 {
        return None;
    }
    Some(
        bytes[..cells * 4]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| {
                if little_endian {
                    f32::from_le_bytes(*b)
                } else {
                    f32::from_be_bytes(*b)
                }
            })
            .collect(),
    )
}

/// Ganzes Raster; bei fehlenden LZW-Endzeichen block für block (siehe [`read_chunk_tolerant`]).
fn read_image_tolerant<R: Read + Seek>(dec: &mut Decoder<R>, h: &Header) -> CoreResult<Vec<f32>> {
    let first = match dec.read_image() {
        Ok(data) => return to_f32(data),
        Err(e) => e,
    };
    if !first.to_string().contains("lzw end code") {
        return Err(invalid(format!("Rasterdaten nicht lesbar: {first}")));
    }
    let (cw, ch) = dec.chunk_dimensions();
    let (cw, ch) = (cw as usize, ch as usize);
    if cw == 0 || ch == 0 {
        return Err(invalid("ungültige Streifen-/Kachelgrösse"));
    }
    let across = h.cols.div_ceil(cw);
    let down = h.rows.div_ceil(ch);
    let mut out = vec![f32::NAN; h.rows * h.cols];
    for band in 0..down {
        for col_chunk in 0..across {
            let index = band * across + col_chunk;
            let data = to_f32(read_chunk_tolerant(dec, index as u32)?)?;
            let (dw, dh) = dec.chunk_data_dimensions(index as u32);
            let (dw, dh) = (dw as usize, dh as usize);
            if dh == 0 || data.len() < dw * dh {
                return Err(invalid("mehrkanalige Raster werden nicht unterstützt"));
            }
            let stride = data.len() / dh;
            for local_r in 0..dh {
                let r = band * ch + local_r;
                for local_c in 0..dw {
                    out[r * h.cols + col_chunk * cw + local_c] = data[local_r * stride + local_c];
                }
            }
        }
    }
    Ok(out)
}

fn read_header<R: Read + Seek>(dec: &mut Decoder<R>, allow_lv95: bool, allow_etrs89: bool) -> CoreResult<Header> {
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
    let crs = match (geokey(KEY_GEOGRAPHIC_TYPE), geokey(KEY_PROJECTED_TYPE)) {
        (Some(4326), _) => Crs::Geographic,
        // ETRS89 und WGS 84 liegen auf Zentimeter bis Dezimeter übereinander (nur für Gitter, die so wenig Lagegenauigkeit brauchen).
        (Some(4258 | 4937), _) if allow_etrs89 => Crs::Geographic,
        (_, Some(2056)) if allow_lv95 => Crs::Lv95,
        (geo, proj) => {
            return Err(invalid(format!(
                "nur WGS 84 (EPSG:4326){}{} unterstützt, gefunden: {geo:?}/{proj:?}",
                if allow_etrs89 { ", ETRS89 (EPSG:4258)" } else { "" },
                if allow_lv95 { " oder LV95 (EPSG:2056)" } else { "" }
            )))
        }
    };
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
        crs,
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
    let h = read_header(&mut dec, false, false)?;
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

/// Abstand der Stützpunkte der Koordinatenumrechnung [Zellen des Ausgabegitters]. Die Projektion ist glatt: über
/// 64 Zellen zu 2 m (128 m) weicht die lineare Näherung um weniger als 0,001 m ab.
const LV95_CONTROL_STRIDE: usize = 64;
/// Meter je Grad Breite (mittlerer Erdradius).
const M_PER_DEG_LAT: f64 = 111_194.93;
/// Obergrenze der Zellen des Ausgabegitters (Schutz vor falschen Eingaben).
const MAX_LV95_CELLS: usize = 40_000_000;

/// Rahmen (Süd, West, Nord, Ost) eines LV95-Rasters in Breite/Länge aus den vier Eckzellen.
fn lv95_frame(h: &Header) -> CoreResult<(f64, f64, f64, f64)> {
    use pp_core::coords::lv95::{lv95_to_wgs84, Lv95Coordinate};
    use pp_core::coords::Height;
    let e0 = h.west;
    let n0 = h.north;
    let e1 = e0 + (h.cols as f64 - 1.0) * h.step_lon;
    let n1 = n0 - (h.rows as f64 - 1.0) * h.step_lat;
    let to_geo = |e: f64, n: f64| -> CoreResult<(f64, f64)> {
        let c = Lv95Coordinate::new(e, n, Height::new(0.0, VerticalReference::EllipsoidBessel1841)?)?;
        let p = lv95_to_wgs84(&c)?.value;
        Ok((p.latitude().degrees(), p.longitude().degrees()))
    };
    let mut frame = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for (e, n) in [(e0, n0), (e1, n0), (e0, n1), (e1, n1)] {
        let (la, lo) = to_geo(e, n)?;
        frame = (frame.0.min(la), frame.1.min(lo), frame.2.max(la), frame.3.max(lo));
    }
    Ok(frame)
}

/// Ausdehnung (Süd, West, Nord, Ost) einer LV95-Kachel in Breite/Länge, nur aus dem Kopf der Datei (ohne die
/// Rasterdaten zu lesen). Grundlage des Kachelindex für das Laden nach Bedarf.
pub fn lv95_bounds<R: Read + Seek>(reader: R) -> CoreResult<(f64, f64, f64, f64)> {
    let mut dec = Decoder::new(reader)
        .map_err(|e| invalid(format!("keine lesbare TIFF-Datei: {e}")))?
        .with_limits(Limits::unlimited());
    let h = read_header(&mut dec, true, false)?;
    if h.crs != Crs::Lv95 {
        return Err(invalid("erwartet wird ein Raster in LV95 (EPSG:2056)"));
    }
    lv95_frame(&h)
}

/// Liest eine GeoTIFF-Höhenkachel in LV95 (EPSG:2056, z. B. swissALTI3D) und rechnet sie auf ein
/// Breiten-/Längengitter mit Zellgrösse `step_m` (Meter, mindestens die Zellgrösse der Quelle sinnvoll) um.
///
/// Die Koordinaten werden mit den strengen swisstopo-Formeln umgerechnet (ADR-0004; Unsicherheit der Lage
/// rund 1 m, weil WGS84 und CHTRS95 gleichgesetzt werden). Die Höhenwerte werden nicht verändert; `reference`
/// nennt ihren Bezug (swissALTI3D: LN02). Zwischenwerte sind bilinear; Zellen ausserhalb des Rasters oder
/// neben fehlenden Werten bleiben leer (`NaN`).
pub fn read_geotiff_lv95<R: Read + Seek>(
    reader: R,
    reference: VerticalReference,
    source: DataSourceRef,
    step_m: f64,
) -> CoreResult<GridDem> {
    use pp_core::coords::lv95::wgs84_to_lv95;
    use pp_core::coords::{GeodeticPosition, Height};
    if !(step_m.is_finite() && step_m > 0.0) {
        return Err(invalid("Zellgrösse des Ausgabegitters muss positiv sein"));
    }
    let mut dec = Decoder::new(reader)
        .map_err(|e| invalid(format!("keine lesbare TIFF-Datei: {e}")))?
        .with_limits(Limits::unlimited());
    let h = read_header(&mut dec, true, false)?;
    if h.crs != Crs::Lv95 {
        return Err(invalid("erwartet wird ein Raster in LV95 (EPSG:2056)"));
    }
    let (rows_in, cols_in) = (h.rows, h.cols);
    let data = read_image_tolerant(&mut dec, &h)?;
    if data.len() != rows_in * cols_in {
        return Err(invalid("mehrkanalige Raster werden nicht unterstützt"));
    }
    let nodata = |v: f32| match h.nodata {
        Some(nd) if v == nd => f32::NAN,
        _ => v,
    };
    let (e0, n0) = (h.west, h.north);
    let (lat_min, lon_min, lat_max, lon_max) = lv95_frame(&h)?;
    let step_lat = step_m / M_PER_DEG_LAT;
    let step_lon = step_m / (M_PER_DEG_LAT * (0.5 * (lat_min + lat_max)).to_radians().cos());
    let rows = ((lat_max - lat_min) / step_lat).ceil() as usize + 1;
    let cols = ((lon_max - lon_min) / step_lon).ceil() as usize + 1;
    if rows.saturating_mul(cols) > MAX_LV95_CELLS {
        return Err(invalid("Ausgabegitter zu gross (Zellgrösse oder Raster prüfen)"));
    }

    // Stützpunkte: LV95-Koordinaten an einem groben Netz des Ausgabegitters.
    let stops = |n: usize| (n - 1).div_ceil(LV95_CONTROL_STRIDE).max(1) + 1;
    let (cr, cc) = (stops(rows), stops(cols));
    let mut ctrl = Vec::with_capacity(cr * cc);
    for i in 0..cr {
        let r = i as f64 * (rows - 1) as f64 / (cr - 1) as f64;
        for j in 0..cc {
            let c = j as f64 * (cols - 1) as f64 / (cc - 1) as f64;
            let pos = GeodeticPosition::from_degrees(
                lat_min + r * step_lat,
                lon_min + c * step_lon,
                Height::new(0.0, VerticalReference::EllipsoidWgs84)?,
            )?;
            let l = wgs84_to_lv95(&pos)?.value;
            ctrl.push((l.east, l.north));
        }
    }
    let at = |i: usize, j: usize| ctrl[i * cc + j];
    let frac = |idx: usize, n: usize, stops: usize| -> (usize, f64) {
        if n < 2 {
            return (0, 0.0);
        }
        let u = idx as f64 * (stops - 1) as f64 / (n - 1) as f64;
        let i = (u.floor() as usize).min(stops - 2);
        (i, u - i as f64)
    };

    let tol = 1e-6;
    let mut heights = vec![f32::NAN; rows * cols];
    for r in 0..rows {
        let (i, fr) = frac(r, rows, cr);
        for c in 0..cols {
            let (j, fc) = frac(c, cols, cc);
            let (a, b, d, f) = (at(i, j), at(i, j + 1), at(i + 1, j), at(i + 1, j + 1));
            let mix = |p: fn(&(f64, f64)) -> f64| {
                (1.0 - fr) * ((1.0 - fc) * p(&a) + fc * p(&b)) + fr * ((1.0 - fc) * p(&d) + fc * p(&f))
            };
            let (e, n) = (mix(|x| x.0), mix(|x| x.1));
            // Zell-Koordinaten im Quellraster (Zeile 0 = Norden).
            let (x, y) = ((e - e0) / h.step_lon, (n0 - n) / h.step_lat);
            if x < -tol || y < -tol || x > cols_in as f64 - 1.0 + tol || y > rows_in as f64 - 1.0 + tol {
                continue;
            }
            let (x, y) = (x.clamp(0.0, cols_in as f64 - 1.0), y.clamp(0.0, rows_in as f64 - 1.0));
            let (xi, yi) = (
                (x.floor() as usize).min(cols_in.saturating_sub(2)),
                (y.floor() as usize).min(rows_in.saturating_sub(2)),
            );
            let (tx, ty) = (x - xi as f64, y - yi as f64);
            let (xj, yj) = ((xi + 1).min(cols_in - 1), (yi + 1).min(rows_in - 1));
            let v = |rr: usize, cc2: usize| f64::from(nodata(data[rr * cols_in + cc2]));
            let val =
                (1.0 - ty) * ((1.0 - tx) * v(yi, xi) + tx * v(yi, xj)) + ty * ((1.0 - tx) * v(yj, xi) + tx * v(yj, xj));
            // Ein fehlender Nachbar macht die Zelle leer (NaN steckt an).
            heights[r * cols + c] = val as f32;
        }
    }
    GridDem::new(
        lat_min, lon_min, step_lat, step_lon, rows, cols, heights, reference, source,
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
    window(reader, min_lat, min_lon, max_lat, max_lon, false)
}

/// Wie [`read_geotiff_window`], nimmt aber auch Gitter in ETRS89 (EPSG:4258) an und behandelt sie als WGS 84. Der Unterschied liegt unter
/// einem Meter und ist für Geoidgitter (Werte ändern sich um Zentimeter je Kilometer) unerheblich; für Höhenmodelle gilt das nicht.
pub fn read_geotiff_window_etrs89<R: Read + Seek>(
    reader: R,
    min_lat: f64,
    min_lon: f64,
    max_lat: f64,
    max_lon: f64,
) -> CoreResult<GridWindow> {
    window(reader, min_lat, min_lon, max_lat, max_lon, true)
}

fn window<R: Read + Seek>(
    reader: R,
    min_lat: f64,
    min_lon: f64,
    max_lat: f64,
    max_lon: f64,
    allow_etrs89: bool,
) -> CoreResult<GridWindow> {
    if !(min_lat < max_lat && min_lon < max_lon) {
        return Err(invalid("Ausschnitt leer (Süd < Nord und West < Ost nötig)"));
    }
    let mut dec = Decoder::new(reader)
        .map_err(|e| invalid(format!("keine lesbare TIFF-Datei: {e}")))?
        .with_limits(Limits::unlimited());
    let h = read_header(&mut dec, false, allow_etrs89)?;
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
            let data = to_f32(read_chunk_tolerant(&mut dec, index as u32)?)?;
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
    let h = read_header(&mut dec, false, false)?;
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

    /// LV95-Raster: 100 × 100 Zellen zu 2 m, Mitte der NW-Zelle bei E 2 600 000 / N 1 200 000 (Bern, Nullpunkt), Höhe = Ebene
    /// 500 + 0,1·(E − E0) + 0,2·(N − N0) [m]; eine Zelle ist NoData (−9999).
    fn lv95_tiff(with_geo_key: bool) -> Vec<u8> {
        let (w, hgt) = (100_u32, 100_u32);
        let mut buf = Cursor::new(Vec::new());
        {
            let mut enc = TiffEncoder::new(&mut buf).expect("Encoder");
            let mut img = enc.new_image::<colortype::Gray32Float>(w, hgt).expect("Bild");
            img.encoder()
                .write_tag(Tag::Unknown(MODEL_PIXEL_SCALE), &[2.0_f64, 2.0, 0.0][..])
                .expect("Tag");
            // PixelIsPoint: Passpunkt = Mitte der Zelle (0, 0).
            img.encoder()
                .write_tag(
                    Tag::Unknown(MODEL_TIEPOINT),
                    &[0.0_f64, 0.0, 0.0, 2_600_000.0, 1_200_000.0, 0.0][..],
                )
                .expect("Tag");
            let keys: Vec<u16> = if with_geo_key {
                vec![1, 1, 0, 3, 1024, 0, 1, 1, 1025, 0, 1, 2, 3072, 0, 1, 2056]
            } else {
                vec![1, 1, 0, 2, 1025, 0, 1, 2, 2048, 0, 1, 4326]
            };
            img.encoder()
                .write_tag(Tag::Unknown(GEO_KEY_DIRECTORY), &keys[..])
                .expect("Tag");
            img.encoder()
                .write_tag(Tag::Unknown(GDAL_NODATA), "-9999")
                .expect("Tag");
            let data: Vec<f32> = (0..hgt)
                .flat_map(|r| {
                    (0..w).map(move |c| {
                        if r == 40 && c == 60 {
                            -9999.0
                        } else {
                            (500.0 + 0.1 * (2.0 * f64::from(c)) + 0.2 * (-2.0 * f64::from(r))) as f32
                        }
                    })
                })
                .collect();
            img.write_data(&data).expect("Daten");
        }
        buf.into_inner()
    }

    fn plane(e: f64, n: f64) -> f64 {
        500.0 + 0.1 * (e - 2_600_000.0) + 0.2 * (n - 1_200_000.0)
    }

    fn lzw(bytes: &[u8], finish: bool) -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = weezl::encode::Encoder::with_tiff_size_switch(weezl::BitOrder::Msb, 8);
        if finish {
            enc.into_stream(&mut out).encode_all(bytes).status.expect("LZW");
        } else {
            enc.into_stream(&mut out).encode(bytes).status.expect("LZW");
        }
        out
    }

    #[test]
    fn lzw_blocks_are_unpacked_in_both_byte_orders_and_cut_to_the_cells_wanted() {
        let values: Vec<f32> = (0..300).map(|i| 500.0 + i as f32 * 0.37).collect();
        let little: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        let big: Vec<u8> = values.iter().flat_map(|v| v.to_be_bytes()).collect();
        assert_eq!(
            decode_lzw_f32(&lzw(&little, true), 300, true).as_deref(),
            Some(&values[..])
        );
        assert_eq!(
            decode_lzw_f32(&lzw(&big, true), 300, false).as_deref(),
            Some(&values[..])
        );
        // Ein Block mit Auffüllung hinter den gewollten Zellen (nur die ersten 200 zählen).
        assert_eq!(
            decode_lzw_f32(&lzw(&little, true), 200, true).as_deref(),
            Some(&values[..200])
        );
    }

    #[test]
    fn lzw_blocks_with_too_little_data_or_garbage_are_refused_instead_of_invented() {
        let values: Vec<f32> = (0..300).map(|i| 500.0 + i as f32 * 0.37).collect();
        let little: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        let full = lzw(&little, true);
        // Strom endet vor den gewollten Zellen (abgeschnitten): nichts wird ergänzt.
        assert_eq!(decode_lzw_f32(&full[..full.len() / 2], 300, true), None);
        // Mehr Zellen verlangt als der Strom enthält.
        assert_eq!(decode_lzw_f32(&full, 301, true), None);
        // Ohne Abschluss des Kodierers fehlen die letzten Bytes: ebenfalls abgelehnt.
        assert_eq!(decode_lzw_f32(&lzw(&little, false), 300, true), None);
        assert_eq!(decode_lzw_f32(&[0xff; 64], 10, true), None);
    }

    #[test]
    fn lv95_raster_is_resampled_to_geographic_coordinates() {
        use crate::dem::ElevationModel;
        use pp_core::coords::lv95::{lv95_to_wgs84, Lv95Coordinate};
        use pp_core::coords::Height;
        let g = read_geotiff_lv95(Cursor::new(lv95_tiff(true)), VerticalReference::Ln02, src(), 2.0).expect("lesbar");
        let (s, w, n, e) = g.bounds();
        // Nullpunkt Bern: swisstopo-Referenz 46,95108° N / 7,43864° O (WGS84), Lage auf etwa 1 m genau (ADR-0004).
        assert!(
            s < 46.95108 && n > 46.95108 - 0.0001 && w < 7.43864 && e > 7.43864,
            "{:?}",
            g.bounds()
        );
        // Ausdehnung rund 200 m: Zellen zu 2 m, rund 100 Zeilen.
        assert!((n - s - 198.0 / M_PER_DEG_LAT).abs() < 0.0004, "{s} {n}");
        // Stichproben: Punkte im Raster über die Umrechnung LV95 → WGS84 erzeugen; Wert muss die Ebene sein.
        for (de, dn) in [(1.0, -1.0), (50.5, -80.25), (120.0, -150.0), (196.0, -196.0)] {
            let (e, n) = (2_600_000.0 + de, 1_200_000.0 + dn);
            let c = Lv95Coordinate::new(
                e,
                n,
                Height::new(0.0, VerticalReference::EllipsoidBessel1841).expect("h"),
            )
            .expect("c");
            let p = lv95_to_wgs84(&c).expect("wgs").value;
            let h = g
                .elevation_m(p.latitude().degrees(), p.longitude().degrees())
                .expect("ok")
                .expect("Wert");
            // Fehler: Bilinearität der Ebene exakt; Gitter-Nachbarschaftssuche und Umrechnung < 0,3 m · Steigung 0,22.
            assert!((h - plane(e, n)).abs() < 0.12, "E {e} N {n}: {h} statt {}", plane(e, n));
        }
        // NoData-Zelle (Zeile 40, Spalte 60 → E 2 600 120, N 1 199 920) ist leer; Nachbarn ausserhalb des Einflusses nicht.
        let c = Lv95Coordinate::new(
            2_600_120.0,
            1_199_920.0,
            Height::new(0.0, VerticalReference::EllipsoidBessel1841).expect("h"),
        )
        .expect("c");
        let p = lv95_to_wgs84(&c).expect("wgs").value;
        assert_eq!(
            g.elevation_m(p.latitude().degrees(), p.longitude().degrees())
                .expect("ok"),
            None
        );
        // Ausserhalb des Rasters nichts.
        assert_eq!(g.elevation_m(46.96, 7.44).expect("ok"), None);
        assert_eq!(g.vertical_reference(), VerticalReference::Ln02);
    }

    #[test]
    fn lv95_reader_rejects_wgs84_and_wgs84_reader_rejects_lv95() {
        assert!(read_geotiff_lv95(Cursor::new(lv95_tiff(false)), VerticalReference::Ln02, src(), 2.0).is_err());
        let e = read_geotiff(Cursor::new(lv95_tiff(true)), VerticalReference::Egm2008, src()).expect_err("LV95");
        assert!(format!("{e}").contains("WGS 84"), "{e}");
        assert!(read_geotiff_lv95(Cursor::new(lv95_tiff(true)), VerticalReference::Ln02, src(), 0.0).is_err());
        // Ein Raster, das über die Landesgrenze hinausreicht, ist kein Fall: zu grosses Ausgabegitter wird abgelehnt.
        assert!(read_geotiff_lv95(Cursor::new(lv95_tiff(true)), VerticalReference::Ln02, src(), 1e-4).is_err());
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
