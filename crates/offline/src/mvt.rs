//! Mapbox Vector Tiles (Spezifikation 2.1) lesen: nur das, was die Wegerreichbarkeit braucht (Ebenen, Merkmale mit
//! Eigenschaften, Linien und Ringe in Kachelkoordinaten). Eigener Leser ohne Bibliothek.

use crate::{OfflineError, OfflineResult};

fn bad(m: impl Into<String>) -> OfflineError {
    OfflineError::new("E_MVT", m)
}

/// Wert einer Eigenschaft.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// Text.
    Str(String),
    /// Zahl (Ganzzahlen und Kommazahlen).
    Num(f64),
    /// Wahrheitswert.
    Bool(bool),
}

/// Art der Geometrie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeomType {
    /// Punkte.
    Point,
    /// Linien.
    Line,
    /// Flächen (Ringe).
    Polygon,
    /// Unbekannt.
    Unknown,
}

/// Merkmal: Eigenschaften und Geometrie in Kachelkoordinaten (`0..extent`, y nach unten).
#[derive(Debug, Clone, PartialEq)]
pub struct Feature {
    /// Eigenschaften (Schlüssel, Wert).
    pub props: Vec<(String, Value)>,
    /// Art.
    pub kind: GeomType,
    /// Linienzüge (bei Punkten je ein Punkt, bei Flächen die Ringe).
    pub parts: Vec<Vec<(i32, i32)>>,
}

impl Feature {
    /// Text einer Eigenschaft.
    pub fn str(&self, key: &str) -> Option<&str> {
        self.props.iter().find(|(k, _)| k == key).and_then(|(_, v)| match v {
            Value::Str(s) => Some(s.as_str()),
            _ => None,
        })
    }
}

/// Ebene einer Kachel.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    /// Name, z. B. `roads`.
    pub name: String,
    /// Kantenlänge des Koordinatenrasters (üblich 4096).
    pub extent: u32,
    /// Merkmale.
    pub features: Vec<Feature>,
}

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Reader<'a> {
    fn new(b: &'a [u8]) -> Self {
        Reader { b, i: 0 }
    }
    fn done(&self) -> bool {
        self.i >= self.b.len()
    }
    fn varint(&mut self) -> OfflineResult<u64> {
        let mut v = 0u64;
        for shift in (0..70).step_by(7) {
            let byte = *self.b.get(self.i).ok_or_else(|| bad("Datenende im Zahlenwert"))?;
            self.i += 1;
            v |= u64::from(byte & 0x7f) << shift.min(63);
            if byte & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err(bad("Zahlenwert zu lang"))
    }
    fn bytes(&mut self) -> OfflineResult<&'a [u8]> {
        let n = usize::try_from(self.varint()?).map_err(|_| bad("Länge ungültig"))?;
        let end = self
            .i
            .checked_add(n)
            .filter(|e| *e <= self.b.len())
            .ok_or_else(|| bad("Länge über das Datenende"))?;
        let s = &self.b[self.i..end];
        self.i = end;
        Ok(s)
    }
    /// Nächstes Feld: (Nummer, Wire-Typ).
    fn tag(&mut self) -> OfflineResult<(u64, u64)> {
        let t = self.varint()?;
        Ok((t >> 3, t & 7))
    }
    fn skip(&mut self, wire: u64) -> OfflineResult<()> {
        match wire {
            0 => {
                self.varint()?;
            }
            1 => self.i += 8,
            2 => {
                self.bytes()?;
            }
            5 => self.i += 4,
            _ => return Err(bad("unbekannter Feldtyp")),
        }
        if self.i > self.b.len() {
            return Err(bad("Datenende"));
        }
        Ok(())
    }
}

fn zigzag(v: u64) -> i32 {
    ((v >> 1) as i64 ^ -((v & 1) as i64)) as i32
}

fn value(b: &[u8]) -> OfflineResult<Value> {
    let mut r = Reader::new(b);
    let mut out = Value::Bool(false);
    while !r.done() {
        let (field, wire) = r.tag()?;
        out = match (field, wire) {
            (1, 2) => Value::Str(String::from_utf8_lossy(r.bytes()?).into_owned()),
            (2, 5) => {
                let s = r.b.get(r.i..r.i + 4).ok_or_else(|| bad("Datenende"))?;
                r.i += 4;
                Value::Num(f64::from(f32::from_le_bytes([s[0], s[1], s[2], s[3]])))
            }
            (3, 1) => {
                let s = r.b.get(r.i..r.i + 8).ok_or_else(|| bad("Datenende"))?;
                r.i += 8;
                Value::Num(f64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]))
            }
            (4 | 5, 0) => Value::Num(r.varint()? as f64),
            (6, 0) => Value::Num(f64::from(zigzag(r.varint()?))),
            (7, 0) => Value::Bool(r.varint()? != 0),
            _ => {
                r.skip(wire)?;
                continue;
            }
        };
    }
    Ok(out)
}

fn geometry(codes: &[u32]) -> OfflineResult<Vec<Vec<(i32, i32)>>> {
    let (mut x, mut y) = (0i32, 0i32);
    let mut parts: Vec<Vec<(i32, i32)>> = Vec::new();
    let mut i = 0;
    while i < codes.len() {
        let cmd = codes[i] & 7;
        let count = (codes[i] >> 3) as usize;
        i += 1;
        match cmd {
            1 | 2 => {
                for _ in 0..count {
                    let (dx, dy) = (
                        zigzag(u64::from(*codes.get(i).ok_or_else(|| bad("Geometrie unvollständig"))?)),
                        zigzag(u64::from(
                            *codes.get(i + 1).ok_or_else(|| bad("Geometrie unvollständig"))?,
                        )),
                    );
                    i += 2;
                    x = x.saturating_add(dx);
                    y = y.saturating_add(dy);
                    if cmd == 1 {
                        parts.push(vec![(x, y)]);
                    } else {
                        parts.last_mut().ok_or_else(|| bad("LineTo ohne MoveTo"))?.push((x, y));
                    }
                }
            }
            7 => {
                if let Some(p) = parts.last_mut() {
                    if let Some(first) = p.first().copied() {
                        p.push(first);
                    }
                }
            }
            _ => return Err(bad("unbekannter Geometriebefehl")),
        }
    }
    Ok(parts)
}

fn feature(b: &[u8], keys: &[String], values: &[Value]) -> OfflineResult<Feature> {
    let mut r = Reader::new(b);
    let (mut tags, mut codes, mut kind) = (Vec::new(), Vec::new(), GeomType::Unknown);
    while !r.done() {
        let (field, wire) = r.tag()?;
        match (field, wire) {
            (2, 2) => {
                let mut p = Reader::new(r.bytes()?);
                while !p.done() {
                    tags.push(p.varint()? as usize);
                }
            }
            (3, 0) => {
                kind = match r.varint()? {
                    1 => GeomType::Point,
                    2 => GeomType::Line,
                    3 => GeomType::Polygon,
                    _ => GeomType::Unknown,
                }
            }
            (4, 2) => {
                let mut p = Reader::new(r.bytes()?);
                while !p.done() {
                    codes.push(p.varint()? as u32);
                }
            }
            _ => r.skip(wire)?,
        }
    }
    let props = tags
        .iter()
        .zip(tags.iter().skip(1))
        .step_by(2)
        .filter_map(|(k, v)| Some((keys.get(*k)?.clone(), values.get(*v)?.clone())))
        .collect();
    Ok(Feature {
        props,
        kind,
        parts: geometry(&codes)?,
    })
}

fn layer(b: &[u8]) -> OfflineResult<Layer> {
    let mut r = Reader::new(b);
    let (mut name, mut extent) = (String::new(), 4096u32);
    let (mut keys, mut values, mut raw) = (Vec::new(), Vec::new(), Vec::new());
    while !r.done() {
        let (field, wire) = r.tag()?;
        match (field, wire) {
            (1, 2) => name = String::from_utf8_lossy(r.bytes()?).into_owned(),
            (2, 2) => raw.push(r.bytes()?),
            (3, 2) => keys.push(String::from_utf8_lossy(r.bytes()?).into_owned()),
            (4, 2) => values.push(value(r.bytes()?)?),
            (5, 0) => extent = u32::try_from(r.varint()?).map_err(|_| bad("Rasterweite ungültig"))?,
            _ => r.skip(wire)?,
        }
    }
    let features = raw
        .into_iter()
        .map(|f| feature(f, &keys, &values))
        .collect::<OfflineResult<_>>()?;
    Ok(Layer { name, extent, features })
}

/// Liest die Ebenen einer (entpackten) Kachel.
pub fn decode(tile: &[u8]) -> OfflineResult<Vec<Layer>> {
    let mut r = Reader::new(tile);
    let mut layers = Vec::new();
    while !r.done() {
        let (field, wire) = r.tag()?;
        if (field, wire) == (3, 2) {
            layers.push(layer(r.bytes()?)?);
        } else {
            r.skip(wire)?;
        }
    }
    Ok(layers)
}

/// Kachelkoordinate → (Länge, Breite) in Grad (Web-Mercator).
pub fn to_lon_lat(z: u8, x: u32, y: u32, extent: u32, px: f64, py: f64) -> (f64, f64) {
    let n = f64::from(1u32 << z);
    let fx = (f64::from(x) + px / f64::from(extent)) / n;
    let fy = (f64::from(y) + py / f64::from(extent)) / n;
    let lon = fx * 360.0 - 180.0;
    let lat = (std::f64::consts::PI * (1.0 - 2.0 * fy)).sinh().atan().to_degrees();
    (lon, lat)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn varint(mut v: u64) -> Vec<u8> {
        let mut out = Vec::new();
        loop {
            let b = (v & 0x7f) as u8;
            v >>= 7;
            if v == 0 {
                out.push(b);
                return out;
            }
            out.push(b | 0x80);
        }
    }
    fn field(num: u64, wire: u64, payload: &[u8]) -> Vec<u8> {
        let mut o = varint(num << 3 | wire);
        if wire == 2 {
            o.extend(varint(payload.len() as u64));
        }
        o.extend_from_slice(payload);
        o
    }
    fn enc(v: i32) -> u64 {
        ((v << 1) ^ (v >> 31)) as u32 as u64
    }

    #[test]
    fn reads_a_layer_with_a_line_and_properties() {
        // Linie (10,20) → (13,16) → (13,25): MoveTo 1, LineTo 2.
        let codes: Vec<u8> = [9u64, enc(10), enc(20), 18, enc(3), enc(-4), enc(0), enc(9)]
            .iter()
            .flat_map(|v| varint(*v))
            .collect();
        let tags: Vec<u8> = [0u64, 0].iter().flat_map(|v| varint(*v)).collect();
        let mut f = field(2, 2, &tags);
        f.extend(field(3, 0, &varint(2)));
        f.extend(field(4, 2, &codes));
        let mut l = field(1, 2, b"roads");
        l.extend(field(2, 2, &f));
        l.extend(field(3, 2, b"kind"));
        l.extend(field(4, 2, &field(1, 2, b"path")));
        l.extend(field(5, 0, &varint(4096)));
        let tile = field(3, 2, &l);
        let layers = decode(&tile).expect("Kachel");
        assert_eq!(layers.len(), 1);
        assert_eq!(layers[0].name, "roads");
        let f = &layers[0].features[0];
        assert_eq!(f.str("kind"), Some("path"));
        assert_eq!(f.kind, GeomType::Line);
        assert_eq!(f.parts, vec![vec![(10, 20), (13, 16), (13, 25)]]);
    }

    #[test]
    fn rejects_truncated_data() {
        assert!(decode(&[0x1a, 0x7f, 0x01]).is_err());
    }

    #[test]
    fn tile_corner_maps_to_mercator_corner() {
        let (lon, lat) = to_lon_lat(1, 0, 0, 4096, 0.0, 0.0);
        assert!((lon + 180.0).abs() < 1e-9 && (lat - 85.0511287798).abs() < 1e-6);
        let (lon, lat) = to_lon_lat(1, 1, 1, 4096, 0.0, 0.0);
        assert!(lon.abs() < 1e-9 && lat.abs() < 1e-9);
    }
}
