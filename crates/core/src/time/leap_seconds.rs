//! Schaltsekundentabelle TAI−UTC (Quelle: IERS Bulletin C, siehe Datenregister `iers-leap-seconds`).

use crate::error::{CoreError, CoreResult};
use chrono::NaiveDate;

/// Stand der Tabelle (Datenregister-Version).
pub const TABLE_VERSION: &str = "IERS Bulletin C 70 (2025-07)";

/// Letztes Datum (UTC, Tagesbeginn), bis zu dem die Tabelle durch IERS bestätigt ist.
/// Spätere Zeitpunkte werden berechnet, aber mit Warnung versehen.
pub const VALID_UNTIL: (i32, u32, u32) = (2026, 6, 28);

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
    let mut result = None;
    for &(y, m, d, value) in TABLE {
        if unix_seconds >= unix_seconds_of(y, m, d) {
            result = Some(value);
        } else {
            break;
        }
    }
    let seconds = result.ok_or(CoreError::UtcBeforeLeapSecondTable)?;
    let (vy, vm, vd) = VALID_UNTIL;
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
        assert!(!tai_minus_utc(unix_seconds_of(2026, 1, 1)).expect("ok").beyond_validity);
        assert!(tai_minus_utc(unix_seconds_of(2027, 1, 1)).expect("ok").beyond_validity);
    }
}
