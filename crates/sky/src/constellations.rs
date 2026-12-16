//! Sternbilder aus d3-celestial (Olaf Frohn, BSD-3-Clause): Namen, Linienfiguren, Grenzen (J2000).
//! Längen in den Dateien sind Rektaszensionen in Grad im Bereich −180…180 (RA = Länge mod 360).

use crate::{SkyError, SkyResult};
use serde_json::Value;

const NAMES_JSON: &str = include_str!("../data/d3-celestial/constellations.json");
const LINES_JSON: &str = include_str!("../data/d3-celestial/constellations.lines.json");
const BORDERS_JSON: &str = include_str!("../data/d3-celestial/constellations.borders.json");

/// Punkt am Himmel (J2000): (Rektaszension °, Deklination °).
pub type RaDec = [f64; 2];

/// Sternbild.
#[derive(Debug, Clone, PartialEq)]
pub struct Constellation {
    /// IAU-Abkürzung, z. B. `Ori`.
    pub id: String,
    /// Lateinischer Name.
    pub name: String,
    /// Deutscher Name.
    pub name_de: String,
    /// Genitiv (für Bayer-Bezeichnungen).
    pub genitive: String,
    /// Rang 1–3 (1 = auffällig); bestimmt, ab welchem Bildwinkel die Beschriftung erscheint.
    pub rank: u8,
    /// Ort der Beschriftung (J2000).
    pub label: RaDec,
    /// Linienfigur: Polylinien (J2000).
    pub lines: Vec<Vec<RaDec>>,
}

/// Sternbilder und Grenzen.
#[derive(Debug, Clone, PartialEq)]
pub struct Constellations {
    /// Alle Sternbilder.
    pub list: Vec<Constellation>,
    /// Grenzlinien (J2000), Polylinien.
    pub borders: Vec<Vec<RaDec>>,
}

fn ra(lon: f64) -> f64 {
    lon.rem_euclid(360.0)
}

fn point(v: &Value) -> SkyResult<RaDec> {
    let a = v.as_array().ok_or_else(|| bad("Punkt"))?;
    match (a.first().and_then(Value::as_f64), a.get(1).and_then(Value::as_f64)) {
        (Some(lon), Some(lat)) if (-90.0..=90.0).contains(&lat) => Ok([ra(lon), lat]),
        _ => Err(bad("Punkt")),
    }
}

fn multiline(geometry: &Value) -> SkyResult<Vec<Vec<RaDec>>> {
    geometry["coordinates"]
        .as_array()
        .ok_or_else(|| bad("Koordinaten"))?
        .iter()
        .map(|l| l.as_array().ok_or_else(|| bad("Linie"))?.iter().map(point).collect())
        .collect()
}

fn bad(what: &str) -> SkyError {
    SkyError::new("E_CATALOG", format!("Sternbilddaten unlesbar ({what})"))
}

fn features(json: &str) -> SkyResult<Vec<Value>> {
    let v: Value = serde_json::from_str(json).map_err(|e| SkyError::new("E_CATALOG", e.to_string()))?;
    v["features"].as_array().cloned().ok_or_else(|| bad("features"))
}

impl Constellations {
    /// Liest die mitgelieferten Dateien.
    pub fn embedded() -> SkyResult<Self> {
        let lines = features(LINES_JSON)?;
        let mut list = Vec::new();
        for f in features(NAMES_JSON)? {
            let id = f["id"].as_str().ok_or_else(|| bad("id"))?.to_string();
            let p = &f["properties"];
            let s = |k: &str| p[k].as_str().unwrap_or("").to_string();
            let figure = lines
                .iter()
                .find(|l| l["id"].as_str() == Some(id.as_str()))
                .map(|l| multiline(&l["geometry"]))
                .transpose()?
                .unwrap_or_default();
            list.push(Constellation {
                name: s("name"),
                name_de: if s("de").is_empty() { s("name") } else { s("de") },
                genitive: s("gen"),
                rank: s("rank").parse().unwrap_or(3),
                label: point(&f["geometry"]["coordinates"])?,
                lines: figure,
                id,
            });
        }
        let mut borders = Vec::new();
        for f in features(BORDERS_JSON)? {
            borders.extend(multiline(&f["geometry"])?);
        }
        Ok(Constellations { list, borders })
    }

    /// Sternbild nach Abkürzung (Gross-/Kleinschreibung egal).
    pub fn by_id(&self, id: &str) -> Option<&Constellation> {
        self.list.iter().find(|c| c.id.eq_ignore_ascii_case(id))
    }
}
