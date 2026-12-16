//! IAU-Sternnamen (IAU Catalog of Star Names, WGSN; CC BY, Quelle «IAU WGSN»), Stand 2022-04-04.
//!
//! Zeilenaufbau: Name (ASCII, 18 Zeichen), Name mit diakritischen Zeichen (18 Zeichen), danach durch
//! Leerraum getrennt von rechts gelesen: [Notiz «*»], Datum, Dec, RA (J2000, °), HD, HIP, Band, Helligkeit,
//! WDS, Komponente, Sternbild, Bayer griechisch, Bayer ASCII; der Rest ist die Bezeichnung (z. B. «HR 2491»).

use crate::{SkyError, SkyResult};

const CSN: &str = include_str!("../data/iau/IAU-CSN.txt");

/// Sternname der IAU.
#[derive(Debug, Clone, PartialEq)]
pub struct StarName {
    /// Name (mit diakritischen Zeichen).
    pub name: String,
    /// Name in ASCII.
    pub name_ascii: String,
    /// Katalogbezeichnung, z. B. `HR 2491`.
    pub designation: String,
    /// Bayer/Flamsteed-Kürzel ASCII (`alf`, `tet01`) oder `None`.
    pub bayer_ascii: Option<String>,
    /// Bayer griechisch (`α`, `θ1`) oder `None`.
    pub bayer_greek: Option<String>,
    /// Sternbild (Abkürzung).
    pub constellation: String,
    /// Helligkeit [mag] (Band laut Liste).
    pub mag: Option<f64>,
    /// Hipparcos-Nummer, falls vorhanden.
    pub hip: Option<u32>,
    /// Rektaszension J2000 [°].
    pub ra_deg: f64,
    /// Deklination J2000 [°].
    pub dec_deg: f64,
}

fn opt(s: &str) -> Option<String> {
    (s != "_" && !s.is_empty()).then(|| s.to_string())
}

/// Liest die mitgelieferte Liste.
pub fn embedded() -> SkyResult<Vec<StarName>> {
    parse(CSN)
}

/// Liest eine Liste im Format der IAU-CSN-Textdatei.
pub fn parse(text: &str) -> SkyResult<Vec<StarName>> {
    let mut out = Vec::new();
    for line in text.lines() {
        if line.starts_with(['#', '$']) || line.trim().is_empty() {
            continue;
        }
        let bad = || SkyError::new("E_CATALOG", format!("IAU-Namenszeile unlesbar: {line}"));
        let chars: Vec<char> = line.chars().collect();
        if chars.len() < 40 {
            return Err(bad());
        }
        let name_ascii: String = chars[..18].iter().collect::<String>().trim().to_string();
        let name: String = chars[18..36].iter().collect::<String>().trim().to_string();
        let rest: String = chars[36..].iter().collect();
        let mut t: Vec<&str> = rest.split_whitespace().collect();
        if t.last() == Some(&"*") {
            t.pop();
        }
        if t.len() < 13 {
            return Err(bad());
        }
        let n = t.len();
        let field = |k: usize| t[n - k];
        let dec_deg: f64 = field(2).parse().map_err(|_| bad())?;
        let ra_deg: f64 = field(3).parse().map_err(|_| bad())?;
        let hip = field(5).parse().ok();
        let mag = field(7).parse().ok();
        out.push(StarName {
            name,
            name_ascii,
            designation: t[..n - 12].join(" "),
            bayer_ascii: opt(t[n - 12]),
            bayer_greek: opt(t[n - 11]),
            constellation: field(10).to_string(),
            mag,
            hip,
            ra_deg,
            dec_deg,
        });
    }
    if out.is_empty() {
        return Err(SkyError::new("E_CATALOG", "IAU-Namensliste leer"));
    }
    Ok(out)
}
