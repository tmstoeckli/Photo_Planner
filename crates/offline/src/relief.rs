//! Schummerung und Höhenlinien als 256-px-PNG-Kacheln (Web-Mercator) aus dem lokalen Höhenmodell –
//! offline, ohne weiteren Anbieter (TER-001-Backlog, GEO-001 «Reliefkarte»).

use crate::{OfflineError, OfflineResult};
use pp_geo::ElevationModel;

/// Kachelgrösse [px].
pub const TILE: usize = 256;
const R: f64 = 6_378_137.0;

/// Ebene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    /// Schummerung (Licht von Nordwest, 45°).
    Hillshade,
    /// Höhenlinien (Abstand nach Zoomstufe).
    Contours,
}

/// Abstand und Zählkurven-Abstand der Höhenlinien [m] je Zoomstufe; `None` = keine Linien.
pub fn contour_interval(z: u8) -> Option<(f64, f64)> {
    // Gröber als in Wanderkarten: im Hochgebirge liegen sonst die Linien Pixel an Pixel.
    match z {
        15.. => Some((20.0, 100.0)),
        14 => Some((50.0, 250.0)),
        13 => Some((100.0, 500.0)),
        12 => Some((200.0, 1000.0)),
        11 => Some((500.0, 1000.0)),
        _ => None,
    }
}

fn lon_of(x: f64, n: f64) -> f64 {
    x / n * 360.0 - 180.0
}
fn lat_of(y: f64, n: f64) -> f64 {
    (std::f64::consts::PI * (1.0 - 2.0 * y / n)).sinh().atan().to_degrees()
}

/// Höhen an den Pixelmitten inkl. 1 px Rand: (TILE+2)², zeilenweise von Nord nach Süd.
fn sample(dem: &dyn ElevationModel, z: u8, x: u32, y: u32) -> OfflineResult<(Vec<f32>, usize)> {
    let n = f64::from(1u32 << z) * TILE as f64;
    let w = TILE + 2;
    let mut out = vec![f32::NAN; w * w];
    let mut found = 0;
    for j in 0..w {
        let py = f64::from(y) * TILE as f64 + j as f64 - 0.5;
        let lat = lat_of(py, n);
        for i in 0..w {
            let px = f64::from(x) * TILE as f64 + i as f64 - 0.5;
            if let Some(h) = dem.elevation_m(lat, lon_of(px, n))? {
                out[j * w + i] = h as f32;
                found += 1;
            }
        }
    }
    Ok((out, found))
}

fn encode(rgba: &[u8]) -> OfflineResult<Vec<u8>> {
    let mut buf = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut buf, TILE as u32, TILE as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut w = enc
            .write_header()
            .map_err(|e| OfflineError::new("E_RELIEF", e.to_string()))?;
        w.write_image_data(rgba)
            .map_err(|e| OfflineError::new("E_RELIEF", e.to_string()))?;
    }
    Ok(buf)
}

/// Durchsichtige Kachel (für Gebiete ohne Höhendaten).
pub fn empty_png() -> Vec<u8> {
    encode(&vec![0u8; TILE * TILE * 4]).unwrap_or_default()
}

/// Rendert eine Kachel. `None`, wenn das Höhenmodell die Kachel nicht berührt.
pub fn render(dem: &dyn ElevationModel, layer: Layer, z: u8, x: u32, y: u32) -> OfflineResult<Option<Vec<u8>>> {
    if z > 18 || x >= 1 << z || y >= 1 << z {
        return Err(OfflineError::new("E_OUT_OF_RANGE", "Kachel ausserhalb der Welt"));
    }
    let interval = match layer {
        Layer::Contours => match contour_interval(z) {
            Some(i) => Some(i),
            None => return Ok(None),
        },
        Layer::Hillshade => None,
    };
    let (h, found) = sample(dem, z, x, y)?;
    if found == 0 {
        return Ok(None);
    }
    let w = TILE + 2;
    let at = |i: usize, j: usize| h[j * w + i];
    let mut rgba = vec![0u8; TILE * TILE * 4];
    let n = f64::from(1u32 << z) * TILE as f64;
    for j in 0..TILE {
        let lat = lat_of(f64::from(y) * TILE as f64 + j as f64 + 0.5, n);
        // Bodenauflösung je Pixel (Mercator ist winkeltreu: in x und y gleich).
        let res = 2.0 * std::f64::consts::PI * R * lat.to_radians().cos() / n;
        for i in 0..TILE {
            let (ci, cj) = (i + 1, j + 1);
            let c = at(ci, cj);
            if c.is_nan() {
                continue;
            }
            let px = &mut rgba[(j * TILE + i) * 4..(j * TILE + i) * 4 + 4];
            match (layer, interval) {
                (Layer::Hillshade, _) => {
                    let (e, wv, nv, sv) = (at(ci + 1, cj), at(ci - 1, cj), at(ci, cj - 1), at(ci, cj + 1));
                    if [e, wv, nv, sv].iter().any(|v| v.is_nan()) {
                        continue;
                    }
                    let exag = 1.0 + f64::from(12u8.saturating_sub(z)) * 0.4;
                    let dzdx = f64::from(e - wv) / (2.0 * res) * exag;
                    let dzdy = f64::from(nv - sv) / (2.0 * res) * exag;
                    let len = (dzdx * dzdx + dzdy * dzdy + 1.0).sqrt();
                    let (nx, ny, nz) = (-dzdx / len, -dzdy / len, 1.0 / len);
                    let (az, alt) = (315f64.to_radians(), 45f64.to_radians());
                    let shade = (nx * az.sin() * alt.cos() + ny * az.cos() * alt.cos() + nz * alt.sin()).max(0.0);
                    let flat = alt.sin();
                    if shade < flat {
                        px.copy_from_slice(&[20, 20, 40, ((flat - shade) / flat * 170.0) as u8]);
                    } else {
                        px.copy_from_slice(&[255, 255, 240, ((shade - flat) / (1.0 - flat) * 90.0) as u8]);
                    }
                }
                (Layer::Contours, Some((step, index))) => {
                    let band = (f64::from(c) / step).floor();
                    for (ni, nj) in [(ci + 1, cj), (ci - 1, cj), (ci, cj + 1), (ci, cj - 1)] {
                        let v = at(ni, nj);
                        if v.is_nan() {
                            continue;
                        }
                        let nb = (f64::from(v) / step).floor();
                        if band > nb {
                            let level = band * step;
                            let major = (level / index).fract().abs() < 1e-9;
                            px.copy_from_slice(&[130, 80, 30, if major { 235 } else { 150 }]);
                            break;
                        }
                    }
                }
                (Layer::Contours, None) => {}
            }
        }
    }
    Ok(Some(encode(&rgba)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pp_core::coords::VerticalReference;
    use pp_core::provenance::DataSourceRef;
    use pp_core::CoreResult;

    /// Ebene, die nach Osten ansteigt (1 m je 10 m), nur 46–47° N, 7–8° O.
    struct Ramp;
    impl ElevationModel for Ramp {
        fn elevation_m(&self, lat: f64, lon: f64) -> CoreResult<Option<f64>> {
            if !(46.0..=47.0).contains(&lat) || !(7.0..=8.0).contains(&lon) {
                return Ok(None);
            }
            Ok(Some(1000.0 + (lon - 7.0) * 76_000.0 / 10.0))
        }
        fn vertical_reference(&self) -> VerticalReference {
            VerticalReference::EllipsoidWgs84
        }
        fn ground_spacing_m(&self) -> f64 {
            30.0
        }
        fn source(&self) -> DataSourceRef {
            DataSourceRef {
                id: "synthetic-test-data".into(),
                version: "ramp".into(),
            }
        }
    }

    fn decode(png_bytes: &[u8]) -> Vec<u8> {
        let dec = png::Decoder::new(png_bytes);
        let mut r = dec.read_info().expect("png");
        let mut buf = vec![0; r.output_buffer_size()];
        r.next_frame(&mut buf).expect("frame");
        buf
    }

    #[test]
    fn tiles_outside_the_data_are_empty_and_inside_are_drawn() {
        // z12-Kachel bei 46,6° N / 7,9° O.
        let (z, x, y) = (12u8, 2137u32, 1446u32);
        assert!(render(&Ramp, Layer::Hillshade, z, 0, 0).expect("ok").is_none());
        let hs = decode(&render(&Ramp, Layer::Hillshade, z, x, y).expect("ok").expect("Daten"));
        // Hang nach Osten ansteigend = Fläche schaut nach Westen → Licht aus Nordwest: heller als flach.
        let mid = (128 * TILE + 128) * 4;
        assert_eq!(&hs[mid..mid + 3], &[255, 255, 240]);
        let ct = decode(&render(&Ramp, Layer::Contours, z, x, y).expect("ok").expect("Daten"));
        let drawn = ct.chunks(4).filter(|p| p[3] > 0).count();
        // 200-m-Linien bei z12: je Zeile einige Pixel; nicht leer, nicht flächig.
        assert!(drawn > 256 && drawn < TILE * TILE / 4, "{drawn}");
        assert!(
            render(&Ramp, Layer::Contours, 8, 133, 90).expect("ok").is_none(),
            "unter z10 keine Linien"
        );
    }
}
