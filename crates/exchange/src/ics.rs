//! iCalendar (RFC 5545): Fotoeinsätze und Ereignisse als Termine.
//!
//! Alle Zeiten in UTC (`DTSTART:20270219T220000Z`), damit kein Kalender eine Zeitzone raten muss; der Kalender
//! zeigt sie in seiner eigenen Zeitzone an. Ort als Text (`LOCATION`) und als WGS84-Koordinate (`GEO`).
//! Zeilen werden nach 75 Byte gefaltet (ohne UTF-8-Zeichen zu teilen), Zeilenende CRLF.

use crate::{check_lat_lon, fixed, parse_utc, ExchangeError, ExchangeResult};
use serde::{Deserialize, Serialize};

/// Termin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CalendarEvent {
    /// Eindeutige, stabile Kennung (ohne «@…»; der Bereich wird angehängt). Gleiche Kennung = gleicher Termin
    /// beim erneuten Import.
    pub uid: String,
    /// Titel.
    pub summary: String,
    /// Beschreibung.
    #[serde(default)]
    pub description: Option<String>,
    /// Ortsangabe als Text.
    #[serde(default)]
    pub location: Option<String>,
    /// Ort [Breite, Länge] WGS84.
    #[serde(default)]
    pub geo: Option<[f64; 2]>,
    /// Beginn (UTC, ISO 8601).
    pub start_utc: String,
    /// Ende (UTC); fehlt es, ist der Termin ein Zeitpunkt (RFC 5545 §3.6.1: Ende = Beginn).
    #[serde(default)]
    pub end_utc: Option<String>,
    /// Kategorien.
    #[serde(default)]
    pub categories: Vec<String>,
    /// Erinnerungen als Alarm (VALARM, RFC 5545 §3.6.6): Minuten vor Beginn, je 0 bis 40 320 (4 Wochen),
    /// höchstens 5 (SRCH-004).
    #[serde(default)]
    pub alarms_minutes_before: Vec<u32>,
}

/// Längster Vorlauf eines Alarms [min] (4 Wochen).
pub const MAX_ALARM_MINUTES: u32 = 40_320;

/// Kalender.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Calendar {
    /// Name (`X-WR-CALNAME`).
    pub name: String,
    /// Zeitpunkt des Exports (UTC) für `DTSTAMP`.
    pub stamp_utc: String,
    /// Termine.
    pub events: Vec<CalendarEvent>,
}

/// Bereich, der an jede Kennung angehängt wird.
pub const UID_DOMAIN: &str = "photoplanner-pro.local";

/// Maskiert TEXT-Werte (RFC 5545 §3.3.11).
pub fn escape_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            c if (c as u32) < 0x20 && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

/// Faltet eine Inhaltszeile nach höchstens 75 Byte (RFC 5545 §3.1), Fortsetzung mit einem Leerzeichen.
pub fn fold(line: &str) -> String {
    let mut out = String::with_capacity(line.len() + line.len() / 70 * 3);
    let mut used = 0;
    for c in line.chars() {
        let n = c.len_utf8();
        if used + n > 75 {
            out.push_str("\r\n ");
            used = 1;
        }
        out.push(c);
        used += n;
    }
    out.push_str("\r\n");
    out
}

fn stamp(s: &str, what: &str) -> ExchangeResult<String> {
    Ok(parse_utc(s, what)?.format("%Y%m%dT%H%M%SZ").to_string())
}

/// Schreibt den Kalender.
pub fn write(cal: &Calendar) -> ExchangeResult<String> {
    let dtstamp = stamp(&cal.stamp_utc, "Exportzeit")?;
    let mut s = String::new();
    for l in [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        "PRODID:-//PhotoPlanner Pro//Export//DE",
        "CALSCALE:GREGORIAN",
        "METHOD:PUBLISH",
    ] {
        s.push_str(&fold(l));
    }
    s.push_str(&fold(&format!("X-WR-CALNAME:{}", escape_text(&cal.name))));
    let mut seen = std::collections::HashSet::new();
    for e in &cal.events {
        let uid = e.uid.trim();
        if uid.is_empty() || uid.chars().any(|c| c.is_control()) {
            return Err(ExchangeError::InvalidInput(format!(
                "«{}»: Kennung fehlt oder ungültig",
                e.summary
            )));
        }
        if !seen.insert(uid.to_string()) {
            return Err(ExchangeError::InvalidInput(format!("Kennung {uid} doppelt")));
        }
        let start = stamp(&e.start_utc, &e.summary)?;
        s.push_str(&fold("BEGIN:VEVENT"));
        s.push_str(&fold(&format!("UID:{uid}@{UID_DOMAIN}")));
        s.push_str(&fold(&format!("DTSTAMP:{dtstamp}")));
        s.push_str(&fold(&format!("DTSTART:{start}")));
        if let Some(end) = &e.end_utc {
            if parse_utc(end, &e.summary)? < parse_utc(&e.start_utc, &e.summary)? {
                return Err(ExchangeError::InvalidInput(format!("«{}»: Ende vor Beginn", e.summary)));
            }
            s.push_str(&fold(&format!("DTEND:{}", stamp(end, &e.summary)?)));
        }
        s.push_str(&fold(&format!("SUMMARY:{}", escape_text(&e.summary))));
        if let Some(d) = e.description.as_deref().filter(|d| !d.is_empty()) {
            s.push_str(&fold(&format!("DESCRIPTION:{}", escape_text(d))));
        }
        if let Some(l) = e.location.as_deref().filter(|l| !l.is_empty()) {
            s.push_str(&fold(&format!("LOCATION:{}", escape_text(l))));
        }
        if let Some([lat, lon]) = e.geo {
            check_lat_lon(lat, lon, &e.summary)?;
            s.push_str(&fold(&format!("GEO:{};{}", fixed(lat, 6), fixed(lon, 6))));
        }
        if !e.categories.is_empty() {
            let cats: Vec<String> = e.categories.iter().map(|c| escape_text(c)).collect();
            s.push_str(&fold(&format!("CATEGORIES:{}", cats.join(","))));
        }
        s.push_str(&fold("TRANSP:TRANSPARENT"));
        if e.alarms_minutes_before.len() > 5 {
            return Err(ExchangeError::InvalidInput(format!(
                "«{}»: höchstens 5 Alarme",
                e.summary
            )));
        }
        for m in &e.alarms_minutes_before {
            if *m > MAX_ALARM_MINUTES {
                return Err(ExchangeError::InvalidInput(format!(
                    "«{}»: Alarm höchstens 4 Wochen vorher",
                    e.summary
                )));
            }
            s.push_str(&fold("BEGIN:VALARM"));
            s.push_str(&fold("ACTION:DISPLAY"));
            s.push_str(&fold(&format!("DESCRIPTION:{}", escape_text(&e.summary))));
            s.push_str(&fold(&format!("TRIGGER:-PT{m}M")));
            s.push_str(&fold("END:VALARM"));
        }
        s.push_str(&fold("END:VEVENT"));
    }
    s.push_str(&fold("END:VCALENDAR"));
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_keeps_utf8_and_limits_octets() {
        let line = format!("DESCRIPTION:{}", "ä".repeat(100));
        let folded = fold(&line);
        for l in folded.split("\r\n").filter(|l| !l.is_empty()) {
            assert!(l.len() <= 75, "{} Byte", l.len());
        }
        let unfolded = folded.trim_end_matches("\r\n").replace("\r\n ", "");
        assert_eq!(unfolded, line);
    }

    #[test]
    fn escapes_text() {
        assert_eq!(escape_text("a;b,c\\d\ne"), "a\\;b\\,c\\\\d\\ne");
    }

    #[test]
    fn writes_events_in_utc() {
        let cal = Calendar {
            name: "Test".into(),
            stamp_utc: "2026-12-18T10:00:00Z".into(),
            events: vec![CalendarEvent {
                uid: "abc".into(),
                summary: "Mars, Opposition".into(),
                description: None,
                location: Some("Bern".into()),
                geo: Some([46.948, 7.4474]),
                start_utc: "2027-02-19T16:49:31Z".into(),
                end_utc: None,
                categories: vec!["Planeten".into()],
                alarms_minutes_before: vec![],
            }],
        };
        let s = write(&cal).expect("ok");
        assert!(s.contains("DTSTART:20270219T164931Z\r\n"));
        assert!(s.contains("SUMMARY:Mars\\, Opposition\r\n"));
        assert!(s.contains("GEO:46.948000;7.447400\r\n"));
        assert!(s.contains("UID:abc@photoplanner-pro.local\r\n"));
        assert!(s.ends_with("END:VCALENDAR\r\n"));
        let mut bad = cal.clone();
        bad.events.push(bad.events[0].clone());
        assert!(write(&bad).is_err(), "doppelte Kennung");
        let mut bad = cal;
        bad.events[0].end_utc = Some("2027-02-19T10:00:00Z".into());
        assert!(write(&bad).is_err(), "Ende vor Beginn");
    }
}
