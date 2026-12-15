//! Koordinateneingabe (GEO-002): erkennt WGS84 dezimal, WGS84 Grad/Minuten/Sekunden und Schweizer
//! Landeskoordinaten LV95 (und LV03) und rechnet nach WGS84. Ohne Netz.
//!
//! Beispiele: `46.5776, 8.0053` · `46,5776 8,0053` · `46°34'39"N 8°0'19"E` · `N 46° 34.65' O 8° 0.32'`
//! · `2'641'480 / 1'158'580` (LV95) · `641480 158580` (LV03).

use pp_core::coords::lv95::lv95_to_wgs84;
use pp_core::coords::{Height, Lv95Coordinate, VerticalReference};
use serde::Serialize;

/// Erkanntes Format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CoordinateFormat {
    /// WGS84 in Dezimalgrad.
    Wgs84Decimal,
    /// WGS84 in Grad, Minuten, Sekunden (oder Grad, Dezimalminuten).
    Wgs84Dms,
    /// Schweizer Landeskoordinaten LV95 (E 2 xxx xxx / N 1 xxx xxx).
    Lv95,
    /// Alte Schweizer Landeskoordinaten LV03 (E 6xx xxx / N 2xx xxx), genähert als LV95 − 2 000 000 / 1 000 000.
    Lv03,
}

/// Ergebnis der Erkennung.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedCoordinate {
    /// Breite WGS84 [°].
    pub latitude_deg: f64,
    /// Länge WGS84 [°].
    pub longitude_deg: f64,
    /// Erkanntes Format.
    pub format: CoordinateFormat,
    /// Hinweis (z. B. Genauigkeit von LV03).
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Unit {
    None,
    Deg,
    Min,
    Sec,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Tok {
    Num(f64, Unit),
    Hemi(char),
    Sep,
}

fn tokenize(text: &str) -> Option<Vec<Tok>> {
    let c: Vec<char> = text.trim().chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        if ch.is_ascii_digit()
            || ((ch == '-' || ch == '−' || ch == '+') && c.get(i + 1).is_some_and(char::is_ascii_digit))
        {
            let mut s = String::new();
            if ch == '-' || ch == '−' {
                s.push('-');
                i += 1;
            } else if ch == '+' {
                i += 1;
            }
            while i < c.len() {
                let d = c[i];
                if d.is_ascii_digit() {
                    s.push(d);
                } else if (d == '.' || d == ',') && c.get(i + 1).is_some_and(char::is_ascii_digit) && !s.contains('.') {
                    // Dezimaltrennzeichen nur direkt zwischen Ziffern; «, » ist ein Trenner.
                    s.push('.');
                } else if (d == '.' || d == ',') && c.get(i + 1).is_some_and(char::is_ascii_digit) {
                    // «46,5,8,0»: Komma als Dezimal- und als Trennzeichen – mehrdeutig.
                    return None;
                } else {
                    break;
                }
                i += 1;
            }
            let v: f64 = s.parse().ok()?;
            // Einheit direkt dahinter (Leerzeichen erlaubt).
            let mut j = i;
            while j < c.len() && c[j] == ' ' {
                j += 1;
            }
            let unit = match c.get(j) {
                Some('°' | 'º') => Unit::Deg,
                Some('\'' | '′' | '’') => {
                    // '' als Sekunden
                    if c.get(j + 1).is_some_and(|n| *n == '\'' || *n == '′' || *n == '’') {
                        j += 1;
                        Unit::Sec
                    } else {
                        Unit::Min
                    }
                }
                Some('"' | '″' | '”') => Unit::Sec,
                _ => Unit::None,
            };
            if unit != Unit::None {
                i = j + 1;
            }
            out.push(Tok::Num(v, unit));
            continue;
        }
        match ch.to_ascii_uppercase() {
            'N' | 'S' | 'E' | 'O' | 'W' => {
                // Nur einzelne Buchstaben (nicht Teil eines Wortes).
                let alone = !c.get(i + 1).is_some_and(|n| n.is_alphabetic()) && !(i > 0 && c[i - 1].is_alphabetic());
                if !alone {
                    return None;
                }
                out.push(Tok::Hemi(ch.to_ascii_uppercase()));
            }
            ';' | '/' | ',' | '|' => out.push(Tok::Sep),
            ' ' | '\t' | '\u{a0}' | '\u{202f}' => {}
            _ => return None,
        }
        i += 1;
    }
    Some(out)
}

/// Wert einer Gruppe (Grad, Minuten, Sekunden) und Halbkugel.
struct Group {
    nums: Vec<(f64, Unit)>,
    hemi: Option<char>,
}

impl Group {
    fn value(&self) -> Option<f64> {
        let (mut deg, mut min, mut sec) = (None, None, None);
        for (k, (v, u)) in self.nums.iter().enumerate() {
            let slot = match (u, k) {
                (Unit::Deg, _) | (Unit::None, 0) => &mut deg,
                (Unit::Min, _) | (Unit::None, 1) => &mut min,
                (Unit::Sec, _) | (Unit::None, 2) => &mut sec,
                _ => return None,
            };
            if slot.is_some() {
                return None;
            }
            *slot = Some(*v);
        }
        let d: f64 = deg?;
        let (m, s) = (min.unwrap_or(0.0), sec.unwrap_or(0.0));
        if !(0.0..60.0).contains(&m) || !(0.0..60.0).contains(&s) || (self.nums.len() > 1 && d.fract() != 0.0) {
            return None;
        }
        let neg = d < 0.0 || d.to_bits() == (-0.0f64).to_bits();
        let v = d.abs() + m / 60.0 + s / 3600.0;
        let neg = neg ^ matches!(self.hemi, Some('S' | 'W'));
        Some(if neg { -v } else { v })
    }
}

fn degrees(tokens: &[Tok]) -> Option<ParsedCoordinate> {
    let mut groups: Vec<Group> = Vec::new();
    let mut cur = Group {
        nums: Vec::new(),
        hemi: None,
    };
    let mut pending: Option<char> = None;
    let close = |cur: &mut Group, groups: &mut Vec<Group>| {
        if !cur.nums.is_empty() {
            groups.push(std::mem::replace(
                cur,
                Group {
                    nums: Vec::new(),
                    hemi: None,
                },
            ));
        }
    };
    let hemis = tokens.iter().filter(|t| matches!(t, Tok::Hemi(_))).count();
    // Steht die Halbkugel vor den Zahlen («N 46 …»), gehört sie zur folgenden Gruppe.
    let leading = matches!(tokens.first(), Some(Tok::Hemi(_)));
    for t in tokens {
        match *t {
            Tok::Num(v, u) => {
                let new_group = !cur.nums.is_empty()
                    && (u == Unit::Deg
                        || cur.nums.iter().any(|(_, cu)| *cu as u8 >= u as u8 && u != Unit::None)
                        || (hemis == 0
                            && u == Unit::None
                            && cur.nums.len() == 1
                            && cur.nums[0].1 == Unit::None
                            && !leading));
                if new_group {
                    close(&mut cur, &mut groups);
                }
                if cur.nums.is_empty() {
                    cur.hemi = pending.take();
                }
                cur.nums.push((v, u));
            }
            Tok::Hemi(h) => {
                if leading {
                    close(&mut cur, &mut groups);
                    pending = Some(h);
                } else {
                    if cur.nums.is_empty() || cur.hemi.is_some() {
                        return None;
                    }
                    cur.hemi = Some(h);
                    close(&mut cur, &mut groups);
                }
            }
            Tok::Sep => close(&mut cur, &mut groups),
        }
    }
    close(&mut cur, &mut groups);
    if groups.len() != 2 {
        return None;
    }
    let is_lat = |g: &Group| matches!(g.hemi, Some('N' | 'S'));
    let is_lon = |g: &Group| matches!(g.hemi, Some('E' | 'O' | 'W'));
    let (lat_g, lon_g) = if is_lon(&groups[0]) || is_lat(&groups[1]) {
        (&groups[1], &groups[0])
    } else {
        (&groups[0], &groups[1])
    };
    if is_lon(lat_g) || is_lat(lon_g) {
        return None;
    }
    let (lat, lon) = (lat_g.value()?, lon_g.value()?);
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return None;
    }
    let dms = groups
        .iter()
        .any(|g| g.nums.len() > 1 || g.nums.iter().any(|(_, u)| matches!(u, Unit::Min | Unit::Sec)));
    Some(ParsedCoordinate {
        latitude_deg: lat,
        longitude_deg: lon,
        format: if dms {
            CoordinateFormat::Wgs84Dms
        } else {
            CoordinateFormat::Wgs84Decimal
        },
        note: None,
    })
}

fn swiss(text: &str) -> Option<ParsedCoordinate> {
    // Tausendertrennzeichen (Apostroph, schmale Leerzeichen) entfernen, Rest in Zahlen zerlegen.
    let cleaned: String = text
        .chars()
        .filter(|c| !matches!(c, '\'' | '’' | '\u{202f}'))
        .map(|c| {
            if matches!(c, ';' | '/' | ',' | '|' | '\u{a0}' | '\t') {
                ' '
            } else {
                c
            }
        })
        .collect();
    let lower = cleaned.to_ascii_lowercase();
    let cleaned = lower
        .replace("e:", " ")
        .replace("n:", " ")
        .replace(['e', 'n'], " ")
        .replace("lv95", " ")
        .replace("lv03", " ");
    let nums: Vec<f64> = cleaned
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let [a, b] = nums[..] else { return None };
    let (e, n) = if a > b { (a, b) } else { (b, a) };
    let (east, north, format, note) =
        if (2_420_000.0..=2_900_000.0).contains(&e) && (1_030_000.0..=1_350_000.0).contains(&n) {
            (e, n, CoordinateFormat::Lv95, None)
        } else if (420_000.0..=900_000.0).contains(&e) && (30_000.0..=350_000.0).contains(&n) {
            (
                e + 2_000_000.0,
                n + 1_000_000.0,
                CoordinateFormat::Lv03,
                Some("LV03 genähert über LV95 (Abweichung bis ≈ 1,5 m)".to_string()),
            )
        } else {
            return None;
        };
    let height = Height::new(0.0, VerticalReference::Ln02).ok()?;
    let p = lv95_to_wgs84(&Lv95Coordinate::new(east, north, height).ok()?)
        .ok()?
        .value;
    Some(ParsedCoordinate {
        latitude_deg: p.latitude().degrees(),
        longitude_deg: p.longitude().degrees(),
        format,
        note,
    })
}

/// Erkennt eine Koordinate; `None`, wenn der Text keine (eindeutige) Koordinate ist.
pub fn parse_coordinate(text: &str) -> Option<ParsedCoordinate> {
    let t = text.trim();
    if t.is_empty() || t.len() > 80 {
        return None;
    }
    let has_degree_marks = t.contains(['°', 'º', '"', '″']);
    // Schweizer Koordinaten: zwei grosse Zahlen (≥ 30 000), ohne Gradzeichen.
    if !has_degree_marks {
        if let Some(p) = swiss(t) {
            return Some(p);
        }
    }
    degrees(&tokenize(t)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(text: &str) -> ParsedCoordinate {
        parse_coordinate(text).unwrap_or_else(|| panic!("nicht erkannt: {text}"))
    }
    fn close(p: &ParsedCoordinate, lat: f64, lon: f64, tol: f64) {
        assert!(
            (p.latitude_deg - lat).abs() < tol && (p.longitude_deg - lon).abs() < tol,
            "{p:?} statt {lat}/{lon}"
        );
    }

    #[test]
    fn decimal_degrees_with_point_or_comma() {
        for t in [
            "46.5776, 8.0053",
            "46.5776 8.0053",
            "46,5776 8,0053",
            "46,5776; 8,0053",
            "46.5776/8.0053",
            "46.5776N 8.0053E",
            "N46.5776 E8.0053",
            "8.0053 E, 46.5776 N",
            "46.5776° N, 8.0053° O",
        ] {
            let p = ok(t);
            close(&p, 46.5776, 8.0053, 1e-9);
            assert_eq!(p.format, CoordinateFormat::Wgs84Decimal, "{t}");
        }
        close(&ok("-33.8568, 151.2153"), -33.8568, 151.2153, 1e-9);
        close(&ok("33.8568 S 151.2153 E"), -33.8568, 151.2153, 1e-9);
        close(&ok("40.7 N 74.0 W"), 40.7, -74.0, 1e-9);
    }

    #[test]
    fn degrees_minutes_seconds() {
        let lat = 46.0 + 34.0 / 60.0 + 39.4 / 3600.0;
        let lon = 8.0 + 0.0 / 60.0 + 19.1 / 3600.0;
        for t in [
            "46°34'39.4\"N 8°0'19.1\"E",
            "46° 34′ 39,4″ N, 8° 0′ 19,1″ O",
            "N 46°34'39.4\" E 8°0'19.1\"",
            "46°34'39.4\" 8°0'19.1\"",
        ] {
            let p = ok(t);
            close(&p, lat, lon, 1e-9);
            assert_eq!(p.format, CoordinateFormat::Wgs84Dms, "{t}");
        }
        close(
            &ok("N 46° 34.6567' E 8° 0.3184'"),
            46.0 + 34.6567 / 60.0,
            8.0 + 0.3184 / 60.0,
            1e-9,
        );
    }

    #[test]
    fn swiss_grid_lv95_and_lv03() {
        // Kontrollpunkt Zimmerwald (swisstopo): E 2 602 030,74 / N 1 191 775,03 ↔ 46,877 09° N / 7,465 28° O (≈).
        let p = ok("2'602'031 / 1'191'775");
        assert_eq!(p.format, CoordinateFormat::Lv95);
        close(&p, 46.87709, 7.46528, 2e-4);
        close(&ok("2602031 1191775"), 46.87709, 7.46528, 2e-4);
        close(&ok("E 2602031, N 1191775"), 46.87709, 7.46528, 2e-4);
        close(&ok("1191775 2602031"), 46.87709, 7.46528, 2e-4);
        let p = ok("602031 191775");
        assert_eq!(p.format, CoordinateFormat::Lv03);
        close(&p, 46.87709, 7.46528, 2e-4);
        assert!(p.note.is_some());
    }

    #[test]
    fn rejects_non_coordinates() {
        for t in [
            "",
            "Eiger",
            "46.5",
            "46.5 8.0 9.1",
            "95.0 8.0",
            "46°70' 8°0'",
            "46,5,8,0",
            "Mönch 4107",
            "1234567 7654321",
            "46.5 Nord 8.0 Ost",
        ] {
            assert!(
                parse_coordinate(t).is_none(),
                "fälschlich erkannt: {t} → {:?}",
                parse_coordinate(t)
            );
        }
    }
}
