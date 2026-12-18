//! CSV (RFC 4180) mit eindeutigen Zeit- und Ortsspalten.
//!
//! - Zeitspalten werden doppelt ausgegeben: UTC (`2027-02-19T22:00:00Z`) und Ortszeit mit Zeitversatz
//!   (`2027-02-19T23:00:00+01:00`); die Zeitzone steht im Spaltentitel.
//! - Ortsspalten werden zu Breite/Länge WGS84 (EPSG:4326, 7 Nachkommastellen) und, wo definiert, Ost/Nord LV95
//!   (EPSG:2056, auf 0,1 m; ohne Höhe gerechnet, siehe [`lv95`]).
//! - Zahlen mit Dezimalpunkt; Trennzeichen Komma (RFC 4180) oder Semikolon (Excel mit Schweizer Einstellungen).
//! - UTF-8 mit Byte-Order-Mark (damit Excel Umlaute erkennt), Zeilenende CRLF.

use crate::{check_lat_lon, fixed, parse_utc, ExchangeError, ExchangeResult};
use pp_core::coords::lv95::wgs84_to_lv95;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::time::{TimeZoneId, UtcInstant};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Art einer Spalte.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", rename_all_fields = "camelCase")]
pub enum ColumnKind {
    /// Text.
    Text,
    /// Zahl mit Einheit und fester Zahl Nachkommastellen.
    Number {
        /// Einheit für den Titel, z. B. «°», «km».
        #[serde(default)]
        unit: Option<String>,
        /// Nachkommastellen (0…9).
        decimals: u8,
    },
    /// Zeitpunkt (Wert: UTC, ISO 8601) → zwei Spalten.
    Time,
    /// Ort (Wert: [Breite, Länge] WGS84) → vier Spalten.
    Position,
}

/// Spalte.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    /// Titel.
    pub title: String,
    /// Art.
    #[serde(flatten)]
    pub kind: ColumnKind,
}

/// Trennzeichen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Separator {
    /// Komma (RFC 4180).
    Comma,
    /// Semikolon (Excel mit Schweizer Einstellungen).
    Semicolon,
}

/// Tabelle für den Export. Werte je Zeile in der Reihenfolge der Spalten: Text als Zeichenkette, Zahl als Zahl,
/// Zeit als UTC-Zeichenkette, Ort als `[Breite, Länge]`; `null` = leer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Table {
    /// Spalten.
    pub columns: Vec<Column>,
    /// Zeilen.
    pub rows: Vec<Vec<Value>>,
}

/// Einstellungen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CsvOptions {
    /// Trennzeichen.
    pub separator: Separator,
    /// Zeitzone der Ortszeit-Spalten, z. B. «Europe/Zurich».
    pub time_zone: String,
}

fn quote(field: &str, sep: char) -> String {
    if field.contains(sep) || field.contains('"') || field.contains('\n') || field.contains('\r') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

fn local_iso(utc: &str, zone: TimeZoneId) -> ExchangeResult<String> {
    let dt = parse_utc(utc, "Zeit")?;
    let inst = UtcInstant::from_datetime(dt);
    let off = zone.utc_offset_seconds(inst);
    let local = zone.to_local(inst);
    let sign = if off < 0 { '-' } else { '+' };
    let a = off.unsigned_abs();
    Ok(format!(
        "{}{sign}{:02}:{:02}",
        local.format("%Y-%m-%dT%H:%M:%S"),
        a / 3600,
        (a % 3600) / 60
    ))
}

/// LV95 (Ost, Nord) oder `None` ausserhalb des Gültigkeitsbereichs. Die Lage wird mit Höhe 0 über dem
/// WGS84-Ellipsoid gerechnet; das verschiebt die Lage um höchstens 0,12 m (4600 m Höhe, Test
/// `lv95_without_height_is_within_fifteen_centimetres`).
pub fn lv95(lat: f64, lon: f64) -> Option<(f64, f64)> {
    let h = Height::new(0.0, VerticalReference::EllipsoidWgs84).ok()?;
    let pos = GeodeticPosition::from_degrees(lat, lon, h).ok()?;
    wgs84_to_lv95(&pos).ok().map(|r| (r.value.east, r.value.north))
}

/// Schreibt die Tabelle als CSV.
pub fn write(table: &Table, options: &CsvOptions) -> ExchangeResult<String> {
    let zone = TimeZoneId::parse(&options.time_zone).map_err(|e| ExchangeError::InvalidInput(e.to_string()))?;
    let sep = match options.separator {
        Separator::Comma => ',',
        Separator::Semicolon => ';',
    };
    let mut header = Vec::new();
    for c in &table.columns {
        match &c.kind {
            ColumnKind::Text => header.push(c.title.clone()),
            ColumnKind::Number { unit, decimals } => {
                if *decimals > 9 {
                    return Err(ExchangeError::InvalidInput(format!(
                        "{}: zu viele Nachkommastellen",
                        c.title
                    )));
                }
                header.push(match unit.as_deref().filter(|u| !u.is_empty()) {
                    Some(u) => format!("{} [{u}]", c.title),
                    None => c.title.clone(),
                })
            }
            ColumnKind::Time => {
                header.push(format!("{} UTC", c.title));
                header.push(format!("{} Ortszeit ({})", c.title, zone.name()));
            }
            ColumnKind::Position => {
                header.push(format!("{} Breite WGS84 [°]", c.title));
                header.push(format!("{} Länge WGS84 [°]", c.title));
                header.push(format!("{} Ost LV95 [m]", c.title));
                header.push(format!("{} Nord LV95 [m]", c.title));
            }
        }
    }
    let mut out = String::from("\u{feff}");
    out.push_str(
        &header
            .iter()
            .map(|h| quote(h, sep))
            .collect::<Vec<_>>()
            .join(&sep.to_string()),
    );
    out.push_str("\r\n");
    for (r, row) in table.rows.iter().enumerate() {
        if row.len() != table.columns.len() {
            return Err(ExchangeError::InvalidInput(format!(
                "Zeile {}: {} Werte für {} Spalten",
                r + 1,
                row.len(),
                table.columns.len()
            )));
        }
        let mut fields = Vec::new();
        for (c, v) in table.columns.iter().zip(row) {
            let bad =
                || ExchangeError::InvalidInput(format!("Zeile {}, Spalte «{}»: Wert {v} passt nicht", r + 1, c.title));
            match (&c.kind, v) {
                (ColumnKind::Time, Value::Null) => fields.extend([String::new(), String::new()]),
                (ColumnKind::Position, Value::Null) => fields.extend(std::iter::repeat_n(String::new(), 4)),
                (_, Value::Null) => fields.push(String::new()),
                (ColumnKind::Text, Value::String(s)) => fields.push(s.clone()),
                (ColumnKind::Text, Value::Number(n)) => fields.push(n.to_string()),
                (ColumnKind::Number { decimals, .. }, Value::Number(n)) => {
                    let x = n.as_f64().filter(|x| x.is_finite()).ok_or_else(bad)?;
                    fields.push(fixed(x, *decimals as usize));
                }
                (ColumnKind::Time, Value::String(s)) => {
                    let dt = parse_utc(s, &c.title)?;
                    fields.push(dt.format("%Y-%m-%dT%H:%M:%SZ").to_string());
                    fields.push(local_iso(s, zone)?);
                }
                (ColumnKind::Position, Value::Array(a)) if a.len() == 2 => {
                    let lat = a[0].as_f64().ok_or_else(bad)?;
                    let lon = a[1].as_f64().ok_or_else(bad)?;
                    check_lat_lon(lat, lon, &c.title)?;
                    fields.push(fixed(lat, 7));
                    fields.push(fixed(lon, 7));
                    match lv95(lat, lon) {
                        Some((e, n)) => {
                            fields.push(fixed(e, 1));
                            fields.push(fixed(n, 1));
                        }
                        None => fields.extend([String::new(), String::new()]),
                    }
                }
                _ => return Err(bad()),
            }
        }
        out.push_str(
            &fields
                .iter()
                .map(|f| quote(f, sep))
                .collect::<Vec<_>>()
                .join(&sep.to_string()),
        );
        out.push_str("\r\n");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn table() -> Table {
        serde_json::from_value(json!({
            "columns": [
                {"title": "Ereignis", "kind": "TEXT"},
                {"title": "Zeit", "kind": "TIME"},
                {"title": "Abstand", "kind": "NUMBER", "unit": "°", "decimals": 2},
                {"title": "Standort", "kind": "POSITION"}
            ],
            "rows": [
                ["Opposition; \"Mars\"", "2027-02-19T15:49:31Z", 0.123, [46.948, 7.4474]],
                ["Sommer", "2027-07-01T12:00:00Z", null, [-33.9, 151.2]],
                ["leer", null, -0.0001, null]
            ]
        }))
        .expect("Tabelle")
    }

    #[test]
    fn writes_times_positions_and_quotes() {
        let csv = write(
            &table(),
            &CsvOptions {
                separator: Separator::Semicolon,
                time_zone: "Europe/Zurich".into(),
            },
        )
        .expect("ok");
        let lines: Vec<&str> = csv.trim_start_matches('\u{feff}').split("\r\n").collect();
        assert_eq!(
            lines[0],
            "Ereignis;Zeit UTC;Zeit Ortszeit (Europe/Zurich);Abstand [°];Standort Breite WGS84 [°];\
             Standort Länge WGS84 [°];Standort Ost LV95 [m];Standort Nord LV95 [m]"
        );
        assert!(
            lines[1].starts_with("\"Opposition; \"\"Mars\"\"\";2027-02-19T15:49:31Z;2027-02-19T16:49:31+01:00;0.12;")
        );
        assert!(
            lines[2].contains("2027-07-01T14:00:00+02:00"),
            "Sommerzeit: {}",
            lines[2]
        );
        assert!(
            lines[2].ends_with(";-33.9000000;151.2000000;;"),
            "ausserhalb LV95 leer: {}",
            lines[2]
        );
        assert_eq!(lines[3], "leer;;;0.00;;;;");
        assert_eq!(lines.len(), 5, "letzte Zeile endet mit CRLF");
    }

    #[test]
    fn rejects_mismatched_rows() {
        let mut t = table();
        t.rows[0].pop();
        let o = CsvOptions {
            separator: Separator::Comma,
            time_zone: "Europe/Zurich".into(),
        };
        assert!(write(&t, &o).is_err());
        let mut t = table();
        t.rows[0][2] = json!("x");
        assert!(write(&t, &o).is_err());
        let o2 = CsvOptions {
            separator: Separator::Comma,
            time_zone: "Mars/Olympus".into(),
        };
        assert!(write(&table(), &o2).is_err());
    }
}
