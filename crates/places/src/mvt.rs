//! Minimaler Leser für Mapbox-Vector-Tiles (MVT 2.1): Punktobjekte mit ihren Eigenschaften (Namensindex)
//! und Flächen (äussere Ringe, für die Gebäude-Ebene TER-004). Linien werden übersprungen.

use std::collections::BTreeMap;

/// Wert einer Eigenschaft.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// Text.
    Text(String),
    /// Zahl.
    Number(f64),
    /// Wahrheitswert.
    Bool(bool),
}

impl Value {
    /// Als Text (nur Textwerte).
    pub fn text(&self) -> Option<&str> {
        match self {
            Value::Text(s) => Some(s),
            _ => None,
        }
    }
    /// Als Zahl (nur Zahlenwerte).
    pub fn number(&self) -> Option<f64> {
        match self {
            Value::Number(v) => Some(*v),
            _ => None,
        }
    }
}

/// Punktobjekt: Position in Kachelkoordinaten (0 … extent) und Eigenschaften.
#[derive(Debug, Clone, PartialEq)]
pub struct PointFeature {
    /// Ebene, z. B. `pois`.
    pub layer: String,
    /// x in Kachelkoordinaten.
    pub x: f64,
    /// y in Kachelkoordinaten (nach Süden wachsend).
    pub y: f64,
    /// Kachelauflösung (meist 4096).
    pub extent: f64,
    /// Eigenschaften.
    pub props: BTreeMap<String, Value>,
}

fn varint(b: &[u8], i: &mut usize) -> Option<u64> {
    let (mut v, mut s) = (0u64, 0u32);
    loop {
        let c = *b.get(*i)?;
        *i += 1;
        v |= u64::from(c & 0x7f) << s;
        if c < 0x80 {
            return Some(v);
        }
        s += 7;
        if s > 63 {
            return None;
        }
    }
}

/// Protobuf-Feld: Nummer und Inhalt.
enum Field<'a> {
    Int(u64),
    Bytes(&'a [u8]),
    Fixed32([u8; 4]),
    Fixed64([u8; 8]),
}

fn fields(b: &[u8]) -> Option<Vec<(u64, Field<'_>)>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let key = varint(b, &mut i)?;
        let f = match key & 7 {
            0 => Field::Int(varint(b, &mut i)?),
            1 => {
                let v: [u8; 8] = b.get(i..i + 8)?.try_into().ok()?;
                i += 8;
                Field::Fixed64(v)
            }
            2 => {
                let l = usize::try_from(varint(b, &mut i)?).ok()?;
                let v = b.get(i..i.checked_add(l)?)?;
                i += l;
                Field::Bytes(v)
            }
            5 => {
                let v: [u8; 4] = b.get(i..i + 4)?.try_into().ok()?;
                i += 4;
                Field::Fixed32(v)
            }
            _ => return None,
        };
        out.push((key >> 3, f));
    }
    Some(out)
}

fn zigzag(v: u64) -> i64 {
    ((v >> 1) as i64) ^ -((v & 1) as i64)
}

fn value(b: &[u8]) -> Option<Value> {
    let (n, f) = fields(b)?.into_iter().next()?;
    Some(match (n, f) {
        (1, Field::Bytes(s)) => Value::Text(String::from_utf8_lossy(s).into_owned()),
        (2, Field::Fixed32(v)) => Value::Number(f64::from(f32::from_le_bytes(v))),
        (3, Field::Fixed64(v)) => Value::Number(f64::from_le_bytes(v)),
        (4, Field::Int(v)) => Value::Number(v as i64 as f64),
        (5, Field::Int(v)) => Value::Number(v as f64),
        (6, Field::Int(v)) => Value::Number(zigzag(v) as f64),
        (7, Field::Int(v)) => Value::Bool(v != 0),
        _ => return None,
    })
}

/// Rohobjekt einer Ebene: Geometrietyp, Befehlsfolge, Eigenschaften.
struct RawFeature {
    layer: String,
    geom_type: u64,
    geom: Vec<u64>,
    extent: f64,
    props: BTreeMap<String, Value>,
}

fn packed_varints(s: &[u8]) -> Vec<u64> {
    let mut v = Vec::new();
    let mut i = 0;
    while i < s.len() {
        match varint(s, &mut i) {
            Some(x) => v.push(x),
            None => break,
        }
    }
    v
}

/// Alle Objekte der gewünschten Ebenen. Defekte Kacheln liefern `None`.
fn raw_features(tile: &[u8], layers: &[&str]) -> Option<Vec<RawFeature>> {
    let mut out = Vec::new();
    for (n, layer) in fields(tile)? {
        let (3, Field::Bytes(layer)) = (n, layer) else { continue };
        let lf = fields(layer)?;
        let name = lf.iter().find_map(|(n, f)| match (n, f) {
            (1, Field::Bytes(s)) => Some(String::from_utf8_lossy(s).into_owned()),
            _ => None,
        })?;
        if !layers.contains(&name.as_str()) {
            continue;
        }
        let extent = lf
            .iter()
            .find_map(|(n, f)| match (n, f) {
                (5, Field::Int(v)) => Some(*v as f64),
                _ => None,
            })
            .unwrap_or(4096.0);
        let keys: Vec<String> = lf
            .iter()
            .filter_map(|(n, f)| match (n, f) {
                (3, Field::Bytes(s)) => Some(String::from_utf8_lossy(s).into_owned()),
                _ => None,
            })
            .collect();
        let values: Vec<Option<Value>> = lf
            .iter()
            .filter_map(|(n, f)| match (n, f) {
                (4, Field::Bytes(s)) => Some(value(s)),
                _ => None,
            })
            .collect();
        for (n, feature) in &lf {
            let (2, Field::Bytes(feature)) = (n, feature) else {
                continue;
            };
            let ff = fields(feature)?;
            let geom_type = ff
                .iter()
                .find_map(|(n, f)| match (n, f) {
                    (3, Field::Int(t)) => Some(*t),
                    _ => None,
                })
                .unwrap_or(0);
            let packed = |num: u64| -> Vec<u64> {
                ff.iter()
                    .find_map(|(n, f)| match (n, f) {
                        (m, Field::Bytes(s)) if *m == num => Some(packed_varints(s)),
                        _ => None,
                    })
                    .unwrap_or_default()
            };
            let mut props = BTreeMap::new();
            for kv in packed(2).chunks(2) {
                if let [k, v] = kv {
                    if let (Some(k), Some(Some(v))) = (keys.get(*k as usize), values.get(*v as usize)) {
                        props.insert(k.clone(), v.clone());
                    }
                }
            }
            out.push(RawFeature {
                layer: name.clone(),
                geom_type,
                geom: packed(4),
                extent,
                props,
            });
        }
    }
    Some(out)
}

/// Liest alle Punktobjekte der gewünschten Ebenen. Defekte Kacheln liefern `None`.
pub fn point_features(tile: &[u8], layers: &[&str]) -> Option<Vec<PointFeature>> {
    Some(
        raw_features(tile, layers)?
            .into_iter()
            // Geometrietyp 1 = Punkt; MoveTo (Befehl 1) mit mindestens einem Punkt.
            .filter(|f| f.geom_type == 1 && f.geom.len() >= 3 && f.geom[0] & 7 == 1)
            .map(|f| PointFeature {
                layer: f.layer,
                x: zigzag(f.geom[1]) as f64,
                y: zigzag(f.geom[2]) as f64,
                extent: f.extent,
                props: f.props,
            })
            .collect(),
    )
}

/// Flächenobjekt: äussere Ringe in Kachelkoordinaten (Löcher weggelassen) und Eigenschaften.
#[derive(Debug, Clone, PartialEq)]
pub struct PolygonFeature {
    /// Ebene, z. B. `buildings`.
    pub layer: String,
    /// Äussere Ringe (je Ring die Eckpunkte, ohne Wiederholung des ersten).
    pub rings: Vec<Vec<(f64, f64)>>,
    /// Kachelauflösung (meist 4096).
    pub extent: f64,
    /// Eigenschaften.
    pub props: BTreeMap<String, Value>,
}

/// Zerlegt eine Befehlsfolge in Ringe (MoveTo, LineTo, ClosePath).
fn rings(geom: &[u64]) -> Vec<Vec<(f64, f64)>> {
    let (mut out, mut ring) = (Vec::new(), Vec::new());
    let (mut x, mut y, mut i) = (0i64, 0i64, 0usize);
    while i < geom.len() {
        let (cmd, count) = (geom[i] & 7, (geom[i] >> 3) as usize);
        i += 1;
        match cmd {
            1 | 2 => {
                for _ in 0..count {
                    let (Some(dx), Some(dy)) = (geom.get(i), geom.get(i + 1)) else {
                        return out;
                    };
                    x += zigzag(*dx);
                    y += zigzag(*dy);
                    i += 2;
                    if cmd == 1 && !ring.is_empty() {
                        out.push(std::mem::take(&mut ring));
                    }
                    ring.push((x as f64, y as f64));
                }
            }
            7 => {
                if ring.len() >= 3 {
                    out.push(std::mem::take(&mut ring));
                } else {
                    ring.clear();
                }
            }
            _ => return out,
        }
    }
    out
}

/// Liest alle Flächen der gewünschten Ebenen. Äussere Ringe haben nach MVT 2.1 eine positive
/// Fläche (Shoelace in Kachelkoordinaten, y nach Süden); Ringe mit negativer Fläche sind Löcher.
pub fn polygon_features(tile: &[u8], layers: &[&str]) -> Option<Vec<PolygonFeature>> {
    Some(
        raw_features(tile, layers)?
            .into_iter()
            .filter(|f| f.geom_type == 3)
            .map(|f| {
                let rings = rings(&f.geom)
                    .into_iter()
                    .filter(|r| {
                        let n = r.len();
                        let a: f64 = (0..n)
                            .map(|i| r[i].0 * r[(i + 1) % n].1 - r[(i + 1) % n].0 * r[i].1)
                            .sum();
                        a > 0.0
                    })
                    .collect();
                PolygonFeature {
                    layer: f.layer,
                    rings,
                    extent: f.extent,
                    props: f.props,
                }
            })
            .collect(),
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn put_varint(out: &mut Vec<u8>, mut v: u64) {
        loop {
            let b = (v & 0x7f) as u8;
            v >>= 7;
            if v == 0 {
                out.push(b);
                return;
            }
            out.push(b | 0x80);
        }
    }
    fn put_bytes(out: &mut Vec<u8>, field: u64, b: &[u8]) {
        put_varint(out, field << 3 | 2);
        put_varint(out, b.len() as u64);
        out.extend_from_slice(b);
    }
    fn put_int(out: &mut Vec<u8>, field: u64, v: u64) {
        put_varint(out, field << 3);
        put_varint(out, v);
    }

    /// Kachel mit einer Ebene und Punkten (name, kind, elevation, x, y).
    pub(crate) fn tile(layer: &str, points: &[(&str, &str, i64, u32, u32)]) -> Vec<u8> {
        let mut l = Vec::new();
        put_int(&mut l, 15, 2);
        put_bytes(&mut l, 1, layer.as_bytes());
        for k in ["name", "kind", "elevation"] {
            put_bytes(&mut l, 3, k.as_bytes());
        }
        let mut vals: Vec<Vec<u8>> = Vec::new();
        for (i, (name, kind, ele, x, y)) in points.iter().enumerate() {
            let mut f = Vec::new();
            put_int(&mut f, 1, i as u64);
            let base = vals.len() as u64;
            let mut v = Vec::new();
            put_bytes(&mut v, 1, name.as_bytes());
            vals.push(v);
            let mut v = Vec::new();
            put_bytes(&mut v, 1, kind.as_bytes());
            vals.push(v);
            let mut v = Vec::new();
            put_int(&mut v, 6, ((ele << 1) ^ (ele >> 63)) as u64);
            vals.push(v);
            let mut tags = Vec::new();
            for (k, off) in [(0u64, 0u64), (1, 1), (2, 2)] {
                put_varint(&mut tags, k);
                put_varint(&mut tags, base + off);
            }
            put_bytes(&mut f, 2, &tags);
            put_int(&mut f, 3, 1);
            let mut g = Vec::new();
            put_varint(&mut g, 1 << 3 | 1);
            put_varint(&mut g, u64::from(*x) << 1);
            put_varint(&mut g, u64::from(*y) << 1);
            put_bytes(&mut f, 4, &g);
            put_bytes(&mut l, 2, &f);
        }
        for v in &vals {
            put_bytes(&mut l, 4, v);
        }
        put_int(&mut l, 5, 4096);
        let mut t = Vec::new();
        put_bytes(&mut t, 3, &l);
        t
    }

    #[test]
    fn reads_polygon_rings_and_skips_holes() {
        // Ebene «buildings», ein Objekt mit Höhe 15: Quadrat (aussen, im Uhrzeigersinn bei y nach Süden)
        // und ein Loch (Gegenrichtung).
        let mut l = Vec::new();
        put_int(&mut l, 15, 2);
        put_bytes(&mut l, 1, b"buildings");
        put_bytes(&mut l, 3, b"height");
        let mut v = Vec::new();
        put_int(&mut v, 5, 15);
        let mut f = Vec::new();
        put_int(&mut f, 1, 1);
        let mut tags = Vec::new();
        put_varint(&mut tags, 0);
        put_varint(&mut tags, 0);
        put_bytes(&mut f, 2, &tags);
        put_int(&mut f, 3, 3);
        let z = |d: i64| ((d << 1) ^ (d >> 63)) as u64;
        let mut g = Vec::new();
        // aussen: (10,10) → (20,10) → (20,20) → (10,20)
        put_varint(&mut g, 1 << 3 | 1);
        put_varint(&mut g, z(10));
        put_varint(&mut g, z(10));
        put_varint(&mut g, 3 << 3 | 2);
        for (dx, dy) in [(10, 0), (0, 10), (-10, 0)] {
            put_varint(&mut g, z(dx));
            put_varint(&mut g, z(dy));
        }
        put_varint(&mut g, 7 | 1 << 3);
        // Loch: (12,12) → (12,18) → (18,18) → (18,12), relativ zum letzten Punkt (10,20)
        put_varint(&mut g, 1 << 3 | 1);
        put_varint(&mut g, z(2));
        put_varint(&mut g, z(-8));
        put_varint(&mut g, 3 << 3 | 2);
        for (dx, dy) in [(0, 6), (6, 0), (0, -6)] {
            put_varint(&mut g, z(dx));
            put_varint(&mut g, z(dy));
        }
        put_varint(&mut g, 7 | 1 << 3);
        put_bytes(&mut f, 4, &g);
        put_bytes(&mut l, 2, &f);
        put_bytes(&mut l, 4, &v);
        put_int(&mut l, 5, 4096);
        let mut t = Vec::new();
        put_bytes(&mut t, 3, &l);
        let p = polygon_features(&t, &["buildings"]).expect("lesbar");
        assert_eq!(p.len(), 1);
        assert_eq!(
            p[0].rings,
            vec![vec![(10.0, 10.0), (20.0, 10.0), (20.0, 20.0), (10.0, 20.0)]]
        );
        assert_eq!(p[0].props["height"], Value::Number(15.0));
        assert!(point_features(&t, &["buildings"]).expect("lesbar").is_empty());
    }

    #[test]
    fn reads_named_points() {
        let t = tile(
            "pois",
            &[("Eiger", "peak", 3970, 100, 200), ("Mönch", "peak", 4110, 4000, 10)],
        );
        let f = point_features(&t, &["pois"]).expect("lesbar");
        assert_eq!(f.len(), 2);
        assert_eq!(f[0].props["name"], Value::Text("Eiger".into()));
        assert_eq!(f[0].props["elevation"], Value::Number(3970.0));
        assert_eq!((f[1].x, f[1].y, f[1].extent), (4000.0, 10.0, 4096.0));
        assert!(point_features(&t, &["places"]).expect("lesbar").is_empty());
        assert!(point_features(&[0xff, 0xff], &["pois"]).is_none());
    }
}
