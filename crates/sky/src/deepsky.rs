//! Deep-Sky-Objekte aus OpenNGC (AST-006, ADR-0021): Messier, NGC, IC und die Ergänzungen von OpenNGC.
//!
//! Quelle: OpenNGC von Mattia Verga (github.com/mattiaverga/OpenNGC, Release v20260501), CC BY-SA 4.0.
//! Mitgeliefert wird ein Auszug (`data/openngc/openngc-extract.csv`) mit den Spalten, die die App braucht, im
//! Originalformat (Semikolon, Kopfzeile mit den OpenNGC-Spaltennamen). Der Leser richtet sich nach den
//! Spaltennamen; er liest den Auszug und die Originaldateien `NGC.csv`/`addendum.csv` gleich.
//!
//! Regeln:
//! * Örter J2000 (ICRS), Grössen in Bogenminuten, Positionswinkel von Nord über Ost.
//! * Helligkeit: V, sonst B (B ist bei den meisten Objekten 0,5–1 mag schwächer; für Galaxien liegt oft nur B vor).
//! * `NonEx` (nicht existierend) entfällt. `Dup`-Einträge werden zu Zweitnamen des Hauptobjekts (Spalten NGC/IC,
//!   sonst M), z. B. M 102 → M 101 (NGC 5457).
//! * Querverweise (Spalten NGC/IC eines Hauptobjekts) sind ebenfalls Zweitnamen.

use crate::{SkyError, SkyResult};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Mitgelieferter Auszug (CC BY-SA 4.0, Mattia Verga).
const EXTRACT_CSV: &str = include_str!("../data/openngc/openngc-extract.csv");

/// Version der Quelle (für Herkunftsangaben).
pub const OPENNGC_VERSION: &str = "OpenNGC v20260501 (Mattia Verga, CC BY-SA 4.0)";

/// Spalten des Auszugs (Reihenfolge wie im Original).
pub const EXTRACT_COLUMNS: &[&str] = &[
    "Name",
    "Type",
    "RA",
    "Dec",
    "Const",
    "MajAx",
    "MinAx",
    "PosAng",
    "B-Mag",
    "V-Mag",
    "SurfBr",
    "Pm-RA",
    "Pm-Dec",
    "M",
    "NGC",
    "IC",
    "Common names",
];

/// Deep-Sky-Objekt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeepSkyObject {
    /// Name in OpenNGC (`NGC0224`, `IC0434`, `Mel022`) – stabile Kennung.
    pub id: String,
    /// Lesbare Bezeichnung (`NGC 224`).
    pub designation: String,
    /// Typ-Code von OpenNGC (`G`, `OCl`, `GCl`, `PN`, …).
    pub kind: String,
    /// Rektaszension J2000 [°].
    pub ra_deg: f64,
    /// Deklination J2000 [°].
    pub dec_deg: f64,
    /// Eigenbewegung μα·cos δ [mas/Jahr] (0 = unbekannt).
    pub pm_ra_mas: f64,
    /// Eigenbewegung μδ [mas/Jahr] (0 = unbekannt).
    pub pm_dec_mas: f64,
    /// Sternbild (IAU-Abkürzung; Schlange als `Ser`).
    pub constellation: String,
    /// Grosse Achse [′].
    pub major_arcmin: Option<f64>,
    /// Kleine Achse [′].
    pub minor_arcmin: Option<f64>,
    /// Positionswinkel der grossen Achse, von Nord über Ost [°].
    pub position_angle_deg: Option<f64>,
    /// Helligkeit V [mag].
    pub vmag: Option<f64>,
    /// Helligkeit B [mag].
    pub bmag: Option<f64>,
    /// Mittlere Flächenhelligkeit (nur Galaxien) [mag/″²].
    pub surface_brightness: Option<f64>,
    /// Messier-Nummer.
    pub messier: Option<u16>,
    /// Gebräuchliche Namen (englisch, aus OpenNGC).
    pub common_names: Vec<String>,
    /// Deutscher Name (eigene Liste, siehe [`GERMAN_NAMES`]).
    pub name_de: Option<String>,
    /// Weitere Bezeichnungen (Querverweise und Duplikate), lesbar.
    pub aliases: Vec<String>,
}

impl DeepSkyObject {
    /// Helligkeit für Anzeige und Filter: V, sonst B.
    pub fn mag(&self) -> Option<f64> {
        self.vmag.or(self.bmag)
    }

    /// Hauptbezeichnung: `M 31` bei Messier-Objekten, sonst die Katalogbezeichnung.
    pub fn primary(&self) -> String {
        match self.messier {
            Some(m) => format!("M {m}"),
            None => self.designation.clone(),
        }
    }

    /// Name für die Anzeige: deutscher Name, sonst der erste gebräuchliche.
    pub fn display_name(&self) -> Option<&str> {
        self.name_de
            .as_deref()
            .or_else(|| self.common_names.first().map(String::as_str))
    }

    /// Anzeigetext, z. B. «M 31 · Andromedagalaxie (NGC 224)».
    pub fn label(&self) -> String {
        let mut s = self.primary();
        if let Some(n) = self.display_name() {
            s.push_str(" · ");
            s.push_str(n);
        }
        if self.messier.is_some() && !self.designation.starts_with("M ") {
            s.push_str(&format!(" ({})", self.designation));
        }
        s
    }

    /// Typ auf Deutsch.
    pub fn kind_de(&self) -> &'static str {
        kind_de(&self.kind)
    }

    /// Objekt ist ein Stern oder Doppelstern (im NGC/IC als Fehlidentifikation geführt) oder eine Nova.
    pub fn is_star_like(&self) -> bool {
        matches!(self.kind.as_str(), "*" | "**" | "Nova")
    }
}

/// Typ-Code → deutscher Text.
pub fn kind_de(code: &str) -> &'static str {
    match code {
        "*" => "Stern",
        "**" => "Doppelstern",
        "*Ass" => "Sternassoziation",
        "OCl" => "Offener Sternhaufen",
        "GCl" => "Kugelsternhaufen",
        "Cl+N" => "Sternhaufen mit Nebel",
        "G" => "Galaxie",
        "GPair" => "Galaxienpaar",
        "GTrpl" => "Galaxientripel",
        "GGroup" => "Galaxiengruppe",
        "PN" => "Planetarischer Nebel",
        "HII" => "HII-Gebiet",
        "DrkN" => "Dunkelnebel",
        "EmN" => "Emissionsnebel",
        "Neb" => "Nebel",
        "RfN" => "Reflexionsnebel",
        "SNR" => "Supernova-Überrest",
        "Nova" => "Nova",
        _ => "Sonstiges",
    }
}

/// Deutsche Namen bekannter Objekte (eigene Zusammenstellung; Schlüssel = OpenNGC-Name).
pub const GERMAN_NAMES: &[(&str, &str)] = &[
    ("NGC1952", "Krebsnebel"),
    ("NGC6523", "Lagunennebel"),
    ("NGC6205", "Herkules-Kugelsternhaufen"),
    ("NGC6611", "Adlernebel"),
    ("NGC6618", "Omeganebel"),
    ("NGC6514", "Trifidnebel"),
    ("NGC6853", "Hantelnebel"),
    ("NGC0224", "Andromedagalaxie"),
    ("NGC0598", "Dreiecksgalaxie"),
    ("NGC1976", "Orionnebel"),
    ("NGC2632", "Praesepe, Krippe"),
    ("Mel022", "Plejaden, Siebengestirn"),
    ("NGC5194", "Whirlpool-Galaxie"),
    ("NGC6720", "Ringnebel"),
    ("NGC4826", "Galaxie mit dem schwarzen Auge"),
    ("NGC3031", "Bodes Galaxie"),
    ("NGC3034", "Zigarrengalaxie"),
    ("NGC3587", "Eulennebel"),
    ("NGC5457", "Feuerradgalaxie"),
    ("NGC4594", "Sombrerogalaxie"),
    ("NGC7000", "Nordamerikanebel"),
    ("NGC6960", "Cirrusnebel West"),
    ("NGC6992", "Cirrusnebel Ost"),
    ("NGC2237", "Rosettennebel"),
    ("NGC2239", "Rosetten-Sternhaufen"),
    ("B033", "Pferdekopfnebel"),
    ("NGC0869", "h Persei, Doppelhaufen"),
    ("NGC0884", "χ Persei, Doppelhaufen"),
    ("NGC7293", "Helixnebel"),
    ("IC1805", "Herznebel"),
    ("IC1848", "Seelennebel"),
    ("NGC0253", "Sculptor-Galaxie"),
    ("NGC5139", "Omega Centauri"),
    ("NGC0104", "47 Tucanae"),
    ("NGC1499", "Kaliforniennebel"),
    ("IC5070", "Pelikannebel"),
    ("NGC6888", "Mondsichelnebel"),
    ("NGC2024", "Flammennebel"),
    ("NGC6543", "Katzenaugennebel"),
    ("NGC7635", "Blasennebel"),
    ("NGC1432", "Maia-Nebel"),
    ("NGC5128", "Centaurus A"),
];

/// Katalog der Deep-Sky-Objekte mit Suchschlüsseln.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DeepSkyCatalog {
    /// Objekte (Reihenfolge der Quelle).
    pub objects: Vec<DeepSkyObject>,
    /// Normierter Schlüssel (`NGC224`, `M31`, `MEL22`) → Index.
    keys: HashMap<String, usize>,
    /// Anzahl übernommener Duplikate (als Zweitnamen).
    pub duplicates: usize,
    /// Anzahl ausgelassener nicht existierender Objekte.
    pub nonexistent: usize,
    /// Echte Umrisse einzelner Nebel (OpenNGC `outlines`); leer bei einem Katalog ohne sie.
    outlines: crate::Outlines,
}

/// Normiert eine Bezeichnung zum Suchschlüssel: Grossbuchstaben, ohne Leerzeichen, führende Nullen der ersten
/// Zahl entfernt (`ngc 0224` → `NGC224`, `Messier 31` → `M31`).
pub fn key(s: &str) -> String {
    let up: String = s
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_uppercase)
        .collect();
    let up = match up.strip_prefix("MESSIER") {
        Some(rest) if rest.starts_with(|c: char| c.is_ascii_digit()) => format!("M{rest}"),
        _ => up,
    };
    let prefix: String = up.chars().take_while(|c| !c.is_ascii_digit()).collect();
    let rest = &up[prefix.len()..];
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let tail = &rest[digits.len()..];
    let trimmed = digits.trim_start_matches('0');
    let number = if trimmed.is_empty() && !digits.is_empty() {
        "0"
    } else {
        trimmed
    };
    format!("{prefix}{number}{tail}")
}

/// Lesbare Bezeichnung aus dem OpenNGC-Namen (`NGC0224` → `NGC 224`, `IC0080 NED01` → `IC 80 NED01`).
pub fn designation(name: &str) -> String {
    let prefix: String = name.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    let rest = &name[prefix.len()..];
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if prefix.is_empty() || digits.is_empty() {
        return name.to_string();
    }
    let tail = &rest[digits.len()..];
    let trimmed = digits.trim_start_matches('0');
    let number = if trimmed.is_empty() { "0" } else { trimmed };
    format!("{prefix} {number}{tail}")
}

/// `HH:MM:SS.ss` → Grad.
fn parse_ra(s: &str) -> Option<f64> {
    let p: Vec<f64> = s.split(':').map(|x| x.trim().parse().ok()).collect::<Option<_>>()?;
    let [h, m, sec] = p.as_slice() else { return None };
    let v = (h + m / 60.0 + sec / 3600.0) * 15.0;
    (0.0..360.0).contains(&v).then_some(v)
}

/// `±DD:MM:SS.s` → Grad.
fn parse_dec(s: &str) -> Option<f64> {
    let s = s.trim();
    let (sign, body) = match s.strip_prefix('-') {
        Some(b) => (-1.0, b),
        None => (1.0, s.strip_prefix('+').unwrap_or(s)),
    };
    let p: Vec<f64> = body.split(':').map(|x| x.trim().parse().ok()).collect::<Option<_>>()?;
    let [d, m, sec] = p.as_slice() else { return None };
    let v = sign * (d + m / 60.0 + sec / 3600.0);
    (-90.0..=90.0).contains(&v).then_some(v)
}

fn opt_num(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    s.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Rohzeile mit Spaltenzugriff nach Namen.
struct Row<'a> {
    cols: &'a HashMap<&'a str, usize>,
    fields: Vec<&'a str>,
}

impl<'a> Row<'a> {
    fn get(&self, name: &str) -> &'a str {
        self.cols
            .get(name)
            .and_then(|&i| self.fields.get(i))
            .copied()
            .unwrap_or("")
            .trim()
    }
}

/// Liest OpenNGC-CSV-Texte (Original oder Auszug; mehrere Dateien, z. B. `NGC.csv` und `addendum.csv`).
/// Zeilen mit `#` am Anfang sind Kommentare (Lizenzkopf des Auszugs).
pub fn parse(texts: &[&str]) -> SkyResult<DeepSkyCatalog> {
    let mut objects: Vec<DeepSkyObject> = Vec::new();
    // (eigener Name, Typ Dup, M, NGC, IC) für die zweite Runde
    let mut refs: Vec<(String, bool, Option<u16>, String, String)> = Vec::new();
    let mut nonexistent = 0;
    for text in texts {
        let mut lines = text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty());
        let header = lines
            .next()
            .ok_or_else(|| SkyError::new("E_CATALOG", "OpenNGC: Kopfzeile fehlt"))?;
        let names: Vec<&str> = header.split(';').map(str::trim).collect();
        let cols: HashMap<&str, usize> = names.iter().enumerate().map(|(i, n)| (*n, i)).collect();
        for need in ["Name", "Type", "RA", "Dec"] {
            if !cols.contains_key(need) {
                return Err(SkyError::new("E_CATALOG", format!("OpenNGC: Spalte «{need}» fehlt")));
            }
        }
        for (n, line) in lines.enumerate() {
            let row = Row {
                cols: &cols,
                fields: line.split(';').collect(),
            };
            let name = row.get("Name");
            let kind = row.get("Type");
            if name.is_empty() {
                continue;
            }
            if kind == "NonEx" {
                nonexistent += 1;
                continue;
            }
            let messier = row.get("M").parse::<u16>().ok().filter(|m| (1..=110).contains(m));
            if kind == "Dup" {
                refs.push((
                    name.to_string(),
                    true,
                    messier,
                    row.get("NGC").into(),
                    row.get("IC").into(),
                ));
                continue;
            }
            let bad = || {
                SkyError::new(
                    "E_CATALOG",
                    format!("OpenNGC: Ort von {name} (Zeile {}) nicht lesbar", n + 2),
                )
            };
            let ra_deg = parse_ra(row.get("RA")).ok_or_else(bad)?;
            let dec_deg = parse_dec(row.get("Dec")).ok_or_else(bad)?;
            let common_names: Vec<String> = row
                .get("Common names")
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect();
            let constellation = match row.get("Const") {
                "Se1" | "Se2" => "Ser".to_string(),
                c => c.to_string(),
            };
            refs.push((
                name.to_string(),
                false,
                messier,
                row.get("NGC").into(),
                row.get("IC").into(),
            ));
            objects.push(DeepSkyObject {
                id: name.to_string(),
                designation: designation(name),
                kind: kind.to_string(),
                ra_deg,
                dec_deg,
                pm_ra_mas: opt_num(row.get("Pm-RA")).unwrap_or(0.0),
                pm_dec_mas: opt_num(row.get("Pm-Dec")).unwrap_or(0.0),
                constellation,
                major_arcmin: opt_num(row.get("MajAx")).filter(|v| *v > 0.0),
                minor_arcmin: opt_num(row.get("MinAx")).filter(|v| *v > 0.0),
                position_angle_deg: opt_num(row.get("PosAng")),
                vmag: opt_num(row.get("V-Mag")),
                bmag: opt_num(row.get("B-Mag")),
                surface_brightness: opt_num(row.get("SurfBr")),
                messier,
                common_names,
                name_de: GERMAN_NAMES
                    .iter()
                    .find(|(id, _)| *id == name)
                    .map(|(_, n)| (*n).to_string()),
                aliases: Vec::new(),
            });
        }
    }
    if objects.is_empty() {
        return Err(SkyError::new("E_CATALOG", "OpenNGC: keine Objekte gelesen"));
    }

    let mut keys: HashMap<String, usize> = HashMap::new();
    for (i, o) in objects.iter().enumerate() {
        keys.insert(key(&o.id), i);
    }
    for (i, o) in objects.iter().enumerate() {
        if let Some(m) = o.messier {
            keys.entry(format!("M{m}")).or_insert(i);
        }
    }
    // Querverweise und Duplikate
    let list = |s: &str, prefix: &str| -> Vec<String> {
        s.split(',')
            .map(str::trim)
            .filter(|x| !x.is_empty())
            .map(|x| format!("{prefix}{x}"))
            .collect()
    };
    let mut duplicates = 0;
    let mut aliases: Vec<(usize, String)> = Vec::new();
    for (name, dup, messier, ngc, ic) in &refs {
        let others: Vec<String> = list(ngc, "NGC").into_iter().chain(list(ic, "IC")).collect();
        if *dup {
            let master = others
                .iter()
                .find_map(|o| keys.get(&key(o)).copied())
                .or_else(|| messier.and_then(|m| keys.get(&format!("M{m}")).copied()));
            if let Some(i) = master {
                duplicates += 1;
                aliases.push((i, name.clone()));
            }
        } else if let Some(&i) = keys.get(&key(name)) {
            for o in others {
                aliases.push((i, o));
            }
        }
    }
    for (i, alias) in aliases {
        let k = key(&alias);
        keys.entry(k).or_insert(i);
        let d = designation(&alias);
        if d != objects[i].designation && !objects[i].aliases.contains(&d) {
            objects[i].aliases.push(d);
        }
    }
    Ok(DeepSkyCatalog {
        objects,
        keys,
        duplicates,
        nonexistent,
        outlines: crate::Outlines::default(),
    })
}

impl DeepSkyCatalog {
    /// Mitgelieferter Auszug.
    pub fn embedded() -> SkyResult<DeepSkyCatalog> {
        let mut catalog = parse(&[EXTRACT_CSV])?;
        catalog.outlines = crate::Outlines::embedded()?;
        Ok(catalog)
    }

    /// Echte Umrisse eines Objekts (leer, wenn es keine gibt; dann bleibt die Ellipse aus den Achsen).
    pub fn contours(&self, o: &DeepSkyObject) -> &[crate::Contour] {
        let own = self.outlines.get(&key(&o.id));
        match (own.is_empty(), o.messier) {
            (true, Some(m)) => self.outlines.get(&format!("M{m}")),
            _ => own,
        }
    }

    /// Derselbe Katalog ohne die echten Umrisse (nur Ellipsen); für Vergleiche und Messungen.
    pub fn without_outlines(&self) -> DeepSkyCatalog {
        DeepSkyCatalog {
            outlines: crate::Outlines::default(),
            ..self.clone()
        }
    }

    /// Anzahl der Objekte mit echten Umrissen.
    pub fn outlined_objects(&self) -> usize {
        self.objects.iter().filter(|o| !self.contours(o).is_empty()).count()
    }

    /// Anzahl Objekte.
    pub fn len(&self) -> usize {
        self.objects.len()
    }

    /// Leer?
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    /// Objekt zu einer Bezeichnung (`M 31`, `NGC 224`, `ngc0224`, `IC 434`, `Messier 45`, OpenNGC-Name).
    pub fn find(&self, designation: &str) -> Option<&DeepSkyObject> {
        self.keys.get(&key(designation)).map(|&i| &self.objects[i])
    }

    /// Objekt zur OpenNGC-Kennung.
    pub fn by_id(&self, id: &str) -> Option<&DeepSkyObject> {
        self.find(id).filter(|o| o.id == id)
    }

    /// Suche: Bezeichnung (genau, dann Varianten mit Zusatzbuchstaben wie `NGC 5866B`) und Namen (Teilwort).
    pub fn search(&self, query: &str, folded: &str, limit: usize) -> Vec<&DeepSkyObject> {
        let mut out: Vec<&DeepSkyObject> = Vec::new();
        let k = key(query);
        let looks_like_designation =
            k.chars().any(|c| c.is_ascii_digit()) && k.chars().next().is_some_and(|c| c.is_ascii_alphabetic());
        if looks_like_designation {
            if let Some(&i) = self.keys.get(&k) {
                out.push(&self.objects[i]);
            }
            let mut variants: Vec<(&String, usize)> = self
                .keys
                .iter()
                .filter(|(kk, _)| {
                    kk.len() > k.len() && kk.starts_with(&k) && kk[k.len()..].starts_with(|c: char| !c.is_ascii_digit())
                })
                .map(|(kk, &i)| (kk, i))
                .collect();
            variants.sort();
            for (_, i) in variants {
                let o = &self.objects[i];
                if !out.iter().any(|x| x.id == o.id) {
                    out.push(o);
                }
            }
            out.truncate(limit);
            return out;
        }
        if folded.chars().count() < 3 {
            return out;
        }
        let mut hits: Vec<&DeepSkyObject> = self
            .objects
            .iter()
            .filter(|o| {
                o.name_de
                    .iter()
                    .chain(o.common_names.iter())
                    .any(|n| crate::search::fold(n).contains(folded))
            })
            .collect();
        hits.sort_by(|a, b| {
            b.messier
                .is_some()
                .cmp(&a.messier.is_some())
                .then(a.mag().unwrap_or(99.0).total_cmp(&b.mag().unwrap_or(99.0)))
        });
        hits.truncate(limit);
        hits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_and_designations() {
        assert_eq!(key("NGC 0224"), "NGC224");
        assert_eq!(key("ngc224"), "NGC224");
        assert_eq!(key("Messier 31"), "M31");
        assert_eq!(key("m 045"), "M45");
        assert_eq!(key("NGC5866B"), "NGC5866B");
        assert_eq!(key("Mel022"), "MEL22");
        assert_eq!(designation("NGC0224"), "NGC 224");
        assert_eq!(designation("IC0080 NED01"), "IC 80 NED01");
        assert_eq!(designation("ESO056-115"), "ESO 56-115");
        assert_eq!(designation("M040"), "M 40");
        assert!((parse_ra("00:42:44.35").expect("RA") - 10.684_791_666).abs() < 1e-6);
        assert!((parse_dec("-05:23:22.8").expect("Dec") + 5.389_666_666).abs() < 1e-6);
        assert!((parse_dec("+41:16:08.6").expect("Dec") - 41.269_055_555).abs() < 1e-6);
        assert_eq!(parse_dec("-00:30:00"), Some(-0.5));
        assert_eq!(parse_ra("24:00:00"), None);
    }

    #[test]
    fn parses_rows_duplicates_and_cross_references() {
        let csv = "Name;Type;RA;Dec;Const;MajAx;MinAx;PosAng;B-Mag;V-Mag;M;NGC;IC;Common names\n\
                   NGC5457;G;14:03:12.58;+54:20:55.5;UMa;23.99;23.07;28;8.46;7.86;101;;;Pinwheel Galaxy\n\
                   NGC1976;Cl+N;05:35:16.48;-05:23:22.8;Ori;90.00;60.00;;4.00;4.00;042;;;Great Orion Nebula,Orion Nebula\n\
                   NGC0001;NonEx;00:00:00;+00:00:00;Peg;;;;;;;;;\n\
                   IC0011;Dup;00:52:59.35;+56:37:18.8;Cas;;;;;;;0281;;\n\
                   NGC0281;Neb;00:52:59.35;+56:37:18.8;Cas;35.00;30.00;;;7.40;;;0011;Pacman Nebula\n";
        let add = "# Kommentar\nName;Type;RA;Dec;Const;MajAx;MinAx;PosAng;B-Mag;V-Mag;M;NGC;IC;Common names\n\
                   M102;Dup;14:03:12.54;+54:20:56.2;UMa;;;;;;101;;;\n";
        let c = parse(&[csv, add]).expect("Katalog");
        assert_eq!(c.len(), 3);
        assert_eq!(c.nonexistent, 1);
        assert_eq!(c.duplicates, 2);
        assert_eq!(c.find("M 101").expect("M101").id, "NGC5457");
        assert_eq!(c.find("m102").expect("M102").id, "NGC5457", "Duplikat → Hauptobjekt");
        assert_eq!(c.find("IC 11").expect("IC11").id, "NGC0281");
        let orion = c.find("Messier 42").expect("M42");
        assert_eq!(orion.common_names, vec!["Great Orion Nebula", "Orion Nebula"]);
        assert_eq!(orion.name_de.as_deref(), Some("Orionnebel"));
        assert_eq!(orion.label(), "M 42 · Orionnebel (NGC 1976)");
        assert_eq!(orion.mag(), Some(4.0));
        assert!(c.find("NGC 1").is_none());
        let pac = c.find("NGC 281").expect("NGC 281");
        assert_eq!(pac.aliases, vec!["IC 11"]);
        assert_eq!(pac.label(), "NGC 281 · Pacman Nebula");
        assert_eq!(c.search("orion", "orion", 5).len(), 1);
        assert_eq!(c.search("pac", "pac", 5)[0].id, "NGC0281");
    }

    #[test]
    fn missing_columns_are_rejected() {
        assert!(parse(&["Name;Type;RA\nNGC1;G;00:00:00\n"]).is_err());
        assert!(parse(&["Name;Type;RA;Dec\nNGC1;G;xx;+00:00:00\n"]).is_err());
    }
}
