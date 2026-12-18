//! Schaltsekundentabelle TAI−UTC (Quelle: IERS Bulletin C, siehe Datenregister `iers-leap-seconds`).
//!
//! Eingebaut ist der Stand [`TABLE_VERSION`]. Seit P4 Etappe 3 (OFF-003) kann zur Laufzeit eine neuere Tabelle aus
//! der IERS-Datei `Leap_Second.dat` übernommen werden ([`parse_iers`], [`install`]); sie muss die eingebaute
//! Tabelle unverändert fortsetzen und darf nicht früher ablaufen.

use crate::error::{CoreError, CoreResult};
use chrono::NaiveDate;
use std::sync::{Arc, RwLock};

/// Stand der eingebauten Tabelle (Datenregister-Version).
pub const TABLE_VERSION: &str = "IERS Bulletin C 72 (2026-07)";

/// Letztes Datum (UTC, Tagesbeginn), bis zu dem die eingebaute Tabelle durch IERS bestätigt ist
/// («File expires on 28 June 2027»). Spätere Zeitpunkte werden berechnet, aber mit Warnung versehen.
pub const VALID_UNTIL: (i32, u32, u32) = (2027, 6, 28);

/// (Gültig ab Jahr, Monat, Tag 00:00 UTC, TAI−UTC in Sekunden)
const TABLE: &[(i32, u32, u32, i32)] = &[
    (1972, 1, 1, 10),
    (1972, 7, 1, 11),
    (1973, 1, 1, 12),
    (1974, 1, 1, 13),
    (1975, 1, 1, 14),
    (1976, 1, 1, 15),
    (1977, 1, 1, 16),
    (1978, 1, 1, 17),
    (1979, 1, 1, 18),
    (1980, 1, 1, 19),
    (1981, 7, 1, 20),
    (1982, 7, 1, 21),
    (1983, 7, 1, 22),
    (1985, 7, 1, 23),
    (1988, 1, 1, 24),
    (1990, 1, 1, 25),
    (1991, 1, 1, 26),
    (1992, 7, 1, 27),
    (1993, 7, 1, 28),
    (1994, 7, 1, 29),
    (1996, 1, 1, 30),
    (1997, 7, 1, 31),
    (1999, 1, 1, 32),
    (2006, 1, 1, 33),
    (2009, 1, 1, 34),
    (2012, 7, 1, 35),
    (2015, 7, 1, 36),
    (2017, 1, 1, 37),
];

/// Schaltsekundentabelle (eingebaut oder aus einer IERS-Datei).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeapTable {
    /// Stand, z. B. `IERS Bulletin C 72 (2026-07)`.
    pub version: String,
    /// Bestätigt bis (Jahr, Monat, Tag; Tagesbeginn UTC).
    pub valid_until: (i32, u32, u32),
    /// Einträge (gültig ab Jahr, Monat, Tag; TAI−UTC [s]).
    pub entries: Vec<(i32, u32, u32, i32)>,
}

impl LeapTable {
    /// Bestätigt bis, als `JJJJ-MM-TT`.
    pub fn valid_until_iso(&self) -> String {
        let (y, m, d) = self.valid_until;
        format!("{y:04}-{m:02}-{d:02}")
    }
}

/// Die eingebaute Tabelle.
pub fn builtin() -> LeapTable {
    LeapTable {
        version: TABLE_VERSION.into(),
        valid_until: VALID_UNTIL,
        entries: TABLE.to_vec(),
    }
}

static INSTALLED: RwLock<Option<Arc<LeapTable>>> = RwLock::new(None);

/// Die verwendete Tabelle: eine übernommene, sonst die eingebaute.
pub fn current() -> Arc<LeapTable> {
    INSTALLED
        .read()
        .ok()
        .and_then(|g| g.clone())
        .unwrap_or_else(|| Arc::new(builtin()))
}

/// `true`, wenn eine Tabelle aus einer Datei übernommen ist.
pub fn is_installed() -> bool {
    INSTALLED.read().map(|g| g.is_some()).unwrap_or(false)
}

/// Stand der verwendeten Tabelle (für Provenienz und Warnungen).
pub fn table_version() -> String {
    current().version.clone()
}

fn table_error(reason: impl Into<String>) -> CoreError {
    CoreError::InvalidContract {
        contract: "Leap_Second.dat",
        reason: reason.into(),
    }
}

/// Prüft eine Tabelle gegen die eingebaute: gleiche Einträge am Anfang, nur angehängte Schaltsekunden
/// (je +1 s, zeitlich aufsteigend), gültig mindestens so lange wie die eingebaute.
pub fn check(t: &LeapTable) -> CoreResult<()> {
    let b = builtin();
    if t.entries.len() < b.entries.len() || t.entries[..b.entries.len()] != b.entries[..] {
        return Err(table_error("Einträge widersprechen der eingebauten Tabelle"));
    }
    for w in t.entries.windows(2) {
        if unix_seconds_of(w[0].0, w[0].1, w[0].2) >= unix_seconds_of(w[1].0, w[1].1, w[1].2) || w[1].3 - w[0].3 != 1 {
            return Err(table_error("Einträge nicht aufsteigend oder Sprung ≠ 1 s"));
        }
    }
    if unix_seconds_of(t.valid_until.0, t.valid_until.1, t.valid_until.2) == i64::MIN {
        return Err(table_error("ungültiges Ablaufdatum"));
    }
    let last = t
        .entries
        .last()
        .map(|e| unix_seconds_of(e.0, e.1, e.2))
        .unwrap_or(i64::MIN);
    if unix_seconds_of(t.valid_until.0, t.valid_until.1, t.valid_until.2) <= last {
        return Err(table_error("Ablaufdatum vor der letzten Schaltsekunde"));
    }
    Ok(())
}

/// Übernimmt eine geprüfte Tabelle für alle folgenden Rechnungen, wenn sie nicht früher abläuft als die
/// verwendete. Liefert `true`, wenn sie übernommen wurde.
pub fn install(t: LeapTable) -> CoreResult<bool> {
    check(&t)?;
    let cur = current();
    let key = |v: (i32, u32, u32)| unix_seconds_of(v.0, v.1, v.2);
    if key(t.valid_until) < key(cur.valid_until) || t.entries.len() < cur.entries.len() {
        return Ok(false);
    }
    if let Ok(mut g) = INSTALLED.write() {
        *g = Some(Arc::new(t));
        return Ok(true);
    }
    Ok(false)
}

const MONTHS_EN: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

fn month_en(s: &str) -> Option<u32> {
    MONTHS_EN
        .iter()
        .position(|m| *m == s.to_ascii_lowercase())
        .map(|i| i as u32 + 1)
}

/// Liest die IERS-Datei `Leap_Second.dat` (Kopf mit «Updated through IERS Bulletin N issued in Monat Jahr» und
/// «File expires on T Monat Jahr», danach Zeilen «MJD Tag Monat Jahr TAI−UTC»).
pub fn parse_iers(text: &str) -> CoreResult<LeapTable> {
    let mut bulletin: Option<(u32, i32, u32)> = None;
    let mut expires: Option<(i32, u32, u32)> = None;
    let mut entries = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        if let Some(c) = l.strip_prefix('#') {
            let w: Vec<&str> = c.split_whitespace().collect();
            if let Some(i) = w.iter().position(|x| *x == "Bulletin") {
                if let (Some(n), Some(m), Some(y)) = (w.get(i + 1), w.get(i + 4), w.get(i + 5)) {
                    if let (Ok(n), Some(m), Ok(y)) = (n.parse::<u32>(), month_en(m), y.parse::<i32>()) {
                        bulletin = Some((n, y, m));
                    }
                }
            }
            if let Some(i) = w.iter().position(|x| *x == "expires") {
                if let (Some(d), Some(m), Some(y)) = (w.get(i + 2), w.get(i + 3), w.get(i + 4)) {
                    if let (Ok(d), Some(m), Ok(y)) = (d.parse::<u32>(), month_en(m), y.parse::<i32>()) {
                        expires = Some((y, m, d));
                    }
                }
            }
            continue;
        }
        if l.is_empty() {
            continue;
        }
        let w: Vec<&str> = l.split_whitespace().collect();
        if w.len() != 5 {
            return Err(table_error(format!("Zeile nicht lesbar: «{l}»")));
        }
        let num = |s: &str| {
            s.parse::<i64>()
                .map_err(|_| table_error(format!("Zahl erwartet: «{l}»")))
        };
        let (d, m, y, v) = (num(w[1])?, num(w[2])?, num(w[3])?, num(w[4])?);
        let mjd: f64 = w[0].parse().map_err(|_| table_error(format!("MJD erwartet: «{l}»")))?;
        let (y, m, d) = (y as i32, m as u32, d as u32);
        // Plausibilität: MJD passt zum Datum.
        let unix = unix_seconds_of(y, m, d);
        if unix == i64::MIN || ((unix as f64) / 86_400.0 + 40_587.0 - mjd).abs() > 0.5 {
            return Err(table_error(format!("Datum und MJD passen nicht zusammen: «{l}»")));
        }
        entries.push((y, m, d, v as i32));
    }
    let (n, by, bm) = bulletin.ok_or_else(|| table_error("Kopfzeile «Updated through IERS Bulletin …» fehlt"))?;
    let valid_until = expires.ok_or_else(|| table_error("Kopfzeile «File expires on …» fehlt"))?;
    if entries.is_empty() {
        return Err(table_error("keine Einträge"));
    }
    let t = LeapTable {
        version: format!("IERS Bulletin C {n} ({by:04}-{bm:02})"),
        valid_until,
        entries,
    };
    check(&t)?;
    Ok(t)
}

fn unix_seconds_of(y: i32, m: u32, d: u32) -> i64 {
    // Die Tabellenwerte sind statisch gültige Kalenderdaten.
    NaiveDate::from_ymd_opt(y, m, d)
        .and_then(|date| date.and_hms_opt(0, 0, 0))
        .map(|dt| dt.and_utc().timestamp())
        .unwrap_or(i64::MIN)
}

/// Ergebnis der Tabellenabfrage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaiMinusUtc {
    /// TAI−UTC in ganzen Sekunden.
    pub seconds: i32,
    /// `true`, wenn der Zeitpunkt nach dem bestätigten Tabellenende liegt.
    pub beyond_validity: bool,
}

/// Liefert TAI−UTC für einen Zeitpunkt (Unix-Sekunden).
pub fn tai_minus_utc(unix_seconds: i64) -> CoreResult<TaiMinusUtc> {
    let table = current();
    let mut result = None;
    for &(y, m, d, value) in &table.entries {
        if unix_seconds >= unix_seconds_of(y, m, d) {
            result = Some(value);
        } else {
            break;
        }
    }
    let seconds = result.ok_or(CoreError::UtcBeforeLeapSecondTable)?;
    let (vy, vm, vd) = table.valid_until;
    Ok(TaiMinusUtc {
        seconds,
        beyond_validity: unix_seconds >= unix_seconds_of(vy, vm, vd),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_monotonic() {
        for w in TABLE.windows(2) {
            assert!(unix_seconds_of(w[0].0, w[0].1, w[0].2) < unix_seconds_of(w[1].0, w[1].1, w[1].2));
            assert_eq!(w[1].3 - w[0].3, 1);
        }
    }

    #[test]
    fn values_around_2017_leap_second() {
        let before = unix_seconds_of(2017, 1, 1) - 1;
        assert_eq!(tai_minus_utc(before).expect("ok").seconds, 36);
        assert_eq!(tai_minus_utc(before + 1).expect("ok").seconds, 37);
    }

    #[test]
    fn before_1972_is_error() {
        assert_eq!(tai_minus_utc(0).unwrap_err().code(), "E_UTC_BEFORE_1972");
    }

    #[test]
    fn validity_flag() {
        let t = builtin();
        let (vy, vm, vd) = t.valid_until;
        assert!(
            !tai_minus_utc(unix_seconds_of(vy, vm, vd) - 1)
                .expect("ok")
                .beyond_validity
        );
        assert!(tai_minus_utc(unix_seconds_of(vy, vm, vd)).expect("ok").beyond_validity);
    }

    const SAMPLE: &str =
        "#  Updated through IERS Bulletin 72 issued in July 2026\n#\n#  File expires on 28 June 2027\n#\n";

    fn sample(extra: &str, expires: &str) -> String {
        let mut s = SAMPLE.replace("28 June 2027", expires);
        for &(y, m, d, v) in TABLE {
            let mjd = unix_seconds_of(y, m, d) / 86_400 + 40_587;
            s.push_str(&format!("    {mjd}.0    {d}  {m} {y}       {v}\n"));
        }
        s.push_str(extra);
        s
    }

    #[test]
    fn parses_the_iers_file_and_rejects_contradictions() {
        let t = parse_iers(&sample("", "28 June 2027")).expect("lesbar");
        assert_eq!(t.version, "IERS Bulletin C 72 (2026-07)");
        assert_eq!(t.valid_until, (2027, 6, 28));
        assert_eq!(t.entries, TABLE.to_vec());
        // Eine angekündigte Schaltsekunde wird angehängt.
        let mjd = unix_seconds_of(2028, 1, 1) / 86_400 + 40_587;
        let more =
            parse_iers(&sample(&format!("    {mjd}.0    1  1 2028       38\n"), "28 June 2028")).expect("lesbar");
        assert_eq!(more.entries.last(), Some(&(2028, 1, 1, 38)));
        // Falscher Wert, falscher MJD, fehlender Kopf.
        assert!(parse_iers(&sample(&format!("    {mjd}.0    1  1 2028       39\n"), "28 June 2028")).is_err());
        assert!(parse_iers(&sample("    60000.0    1  1 2028       38\n", "28 June 2028")).is_err());
        assert!(parse_iers(&sample("", "28 June 2027").replace("File expires", "Gilt")).is_err());
        // Ablaufdatum vor der letzten Schaltsekunde.
        assert!(parse_iers(&sample("", "1 June 2016")).is_err());
    }
}
