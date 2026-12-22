//! Echte Umrisse von Nebeln (AST-006): Polygone aus dem Projekt OpenNGC (Ordner `outlines`, Format für Stellarium, CC BY-SA 4.0).
//!
//! Die Umrisse stammen aus von Hand nachgezeichneten Konturen in DSS2-Bildern (Aladin, CDS), bei drei Helligkeitsstufen und mit
//! vereinfachten Punkten (siehe `data/openngc/metodology.txt`). Ein Objekt hat mehrere Umrisse (Helligkeitsstufen, getrennte Teile).
//! Sie sind eine Orientierung für Bildausschnitt und Komposition, keine Messung der Ausdehnung.

use crate::{SkyError, SkyResult};
use std::collections::HashMap;

const OUTLINES_DAT: &str = include_str!("../data/openngc/outlines_stellarium.dat");

/// Ein geschlossener Umriss in J2000-Koordinaten.
#[derive(Debug, Clone, PartialEq)]
pub struct Contour {
    /// Punkte (Rektaszension, Deklination) [rad]; der Umriss ist geschlossen, der erste Punkt wird nicht wiederholt.
    pub points: Vec<(f64, f64)>,
}

/// Umrisse je Objekt, nach dem normierten Schlüssel (`NGC1976`, `M45`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Outlines {
    by_key: HashMap<String, Vec<Contour>>,
    /// Umrisse, die ausgelassen wurden (weniger als drei Punkte).
    pub skipped: usize,
}

fn err(line: usize, what: &str) -> SkyError {
    SkyError::new("E_CATALOG", format!("OpenNGC-Umrisse, Zeile {line}: {what}"))
}

impl Outlines {
    /// Mitgelieferte Umrisse.
    pub fn embedded() -> SkyResult<Outlines> {
        Outlines::parse(OUTLINES_DAT)
    }

    /// Liest Umrisse im Format `RA[h] Dec[°] start|vertex|end [Name]`.
    pub fn parse(text: &str) -> SkyResult<Outlines> {
        let mut out = Outlines::default();
        let mut current: Option<(String, Vec<(f64, f64)>)> = None;
        for (i, line) in text.lines().enumerate() {
            let n = i + 1;
            let mut it = line.split_whitespace();
            let (Some(ra), Some(dec), Some(tag)) = (it.next(), it.next(), it.next()) else {
                if line.trim().is_empty() {
                    continue;
                }
                return Err(err(n, "drei Felder erwartet"));
            };
            let ra_h: f64 = ra.parse().map_err(|_| err(n, "Rektaszension keine Zahl"))?;
            let dec_deg: f64 = dec.parse().map_err(|_| err(n, "Deklination keine Zahl"))?;
            if !(0.0..24.0).contains(&ra_h) || !(-90.0..=90.0).contains(&dec_deg) {
                return Err(err(n, "Koordinate ausserhalb des Bereichs"));
            }
            let point = ((ra_h * 15.0).to_radians(), dec_deg.to_radians());
            match tag {
                "start" => {
                    let name = it.next().ok_or_else(|| err(n, "Name fehlt"))?;
                    current = Some((crate::deepsky::key(name), vec![point]));
                }
                "vertex" => current
                    .as_mut()
                    .ok_or_else(|| err(n, "Punkt ausserhalb eines Umrisses"))?
                    .1
                    .push(point),
                "end" => {
                    let (key, mut points) = current.take().ok_or_else(|| err(n, "Ende ohne Anfang"))?;
                    points.push(point);
                    // Geschlossen: der letzte Punkt wiederholt den ersten.
                    if points.len() > 1 && points.first() == points.last() {
                        points.pop();
                    }
                    if points.len() < 3 {
                        out.skipped += 1;
                    } else {
                        out.by_key.entry(key).or_default().push(Contour { points });
                    }
                }
                other => return Err(err(n, &format!("unbekannte Marke «{other}»"))),
            }
        }
        if current.is_some() {
            return Err(err(text.lines().count(), "Umriss ohne Ende"));
        }
        Ok(out)
    }

    /// Umrisse zu einem normierten Schlüssel (leer, wenn es keine gibt).
    pub fn get(&self, key: &str) -> &[Contour] {
        self.by_key.get(key).map_or(&[], Vec::as_slice)
    }

    /// Anzahl der Objekte mit Umrissen.
    pub fn objects(&self) -> usize {
        self.by_key.len()
    }

    /// Anzahl der Umrisse insgesamt.
    pub fn contours(&self) -> usize {
        self.by_key.values().map(Vec::len).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "1.0 +10.0 start NGC0224\n1.1 +10.0 vertex\n1.1 +10.5 vertex\n1.0 +10.0 end\n\
                          2.0 -5.0 start M045\n2.1 -5.0 vertex\n2.0 -5.0 end\n";

    #[test]
    fn parses_blocks_closes_them_and_skips_degenerate_ones() {
        let o = Outlines::parse(SAMPLE).unwrap();
        let c = o.get("NGC224");
        assert_eq!(c.len(), 1);
        assert_eq!(
            c[0].points.len(),
            3,
            "geschlossen: letzter Punkt gleich erstem entfällt"
        );
        assert!((c[0].points[0].0 - 15.0_f64.to_radians()).abs() < 1e-12, "1 h = 15°");
        assert!((c[0].points[2].1 - 10.5_f64.to_radians()).abs() < 1e-12);
        // M 45 hat nur zwei verschiedene Punkte.
        assert!(o.get("M45").is_empty());
        assert_eq!((o.skipped, o.objects(), o.contours()), (1, 1, 1));
    }

    #[test]
    fn rejects_malformed_files() {
        assert!(Outlines::parse("1.0 +10.0 start\n").is_err(), "Name fehlt");
        assert!(Outlines::parse("1.0 +10.0 vertex\n").is_err(), "Punkt ohne Anfang");
        assert!(
            Outlines::parse("1.0 +10.0 start A\n1.0 +10.0 vertex\n").is_err(),
            "ohne Ende"
        );
        assert!(Outlines::parse("25.0 +10.0 start A\n").is_err(), "RA ausserhalb");
        assert!(Outlines::parse("1.0 +95.0 start A\n").is_err(), "Dec ausserhalb");
        assert!(Outlines::parse("1.0 x start A\n").is_err());
        assert!(Outlines::parse("1.0 +10.0 mitte A\n").is_err());
    }

    #[test]
    fn the_embedded_file_is_read_completely() {
        let o = Outlines::embedded().unwrap();
        // 513 Umrisse in 193 Namen laut Datei; unbrauchbare werden gezählt.
        assert_eq!(o.contours() + o.skipped, 513);
        assert_eq!(o.objects(), 193);
        assert!(!o.get("NGC1976").is_empty(), "Orionnebel");
        assert!(o.get("NGC1976").iter().all(|c| c.points.len() >= 3));
        assert!(!o.get("M45").is_empty(), "M045 → M45");
    }

    #[test]
    fn the_catalogue_finds_outlines_by_id_and_by_messier_number() {
        let cat = crate::DeepSkyCatalog::embedded().unwrap();
        let orion = cat.find("M 42").unwrap();
        assert!(cat.contours(orion).len() >= 3, "Orionnebel: mehrere Helligkeitsstufen");
        // Plejaden: in der Datei als «M045», im Katalog als Messier 45 geführt.
        assert!(!cat.contours(cat.find("M 45").unwrap()).is_empty());
        // Andromedagalaxie: keine Umrisse, dann bleibt die Ellipse.
        assert!(cat.contours(cat.find("M 31").unwrap()).is_empty());
        // 193 Namen in der Datei; 11 (Sternbilder, Grossnebel ohne Katalogeintrag) gehören zu keinem Objekt.
        assert_eq!(cat.outlined_objects(), 182);
        // Ein Katalog ohne die Umrisse (Import) hat keine.
        assert!(crate::DeepSkyCatalog::default().outlined_objects() == 0);
    }
}
