//! UTC-Zeitpunkt.

use crate::error::{CoreError, CoreResult};
use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};

/// Ein Zeitpunkt in UTC mit Nanosekunden-Auflösung.
///
/// Einschränkung: Zeitpunkte *innerhalb* einer Schaltsekunde (23:59:60) werden nicht
/// unterstützt; das Parsen weist sie ab (siehe `docs/zeitbasis.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct UtcInstant(DateTime<Utc>);

impl UtcInstant {
    /// Liest einen ISO-8601/RFC-3339-Zeitstempel. Es muss `Z` als Zeitzone angegeben sein,
    /// damit keine stille Umrechnung lokaler Offsets erfolgt.
    pub fn parse_iso8601(input: &str) -> CoreResult<Self> {
        if !input.ends_with('Z') {
            return Err(CoreError::InvalidTimestamp {
                input: input.to_owned(),
                reason: "UTC-Zeitstempel müssen mit 'Z' enden".to_owned(),
            });
        }
        let dt = DateTime::parse_from_rfc3339(input).map_err(|e| CoreError::InvalidTimestamp {
            input: input.to_owned(),
            reason: e.to_string(),
        })?;
        let utc = dt.with_timezone(&Utc);
        if utc.timestamp_subsec_nanos() >= 1_000_000_000 {
            return Err(CoreError::InvalidTimestamp {
                input: input.to_owned(),
                reason: "Zeitpunkte innerhalb einer Schaltsekunde werden nicht unterstützt".to_owned(),
            });
        }
        Ok(UtcInstant(utc))
    }

    /// Erzeugt einen Zeitpunkt aus einem chrono-Wert.
    pub fn from_datetime(dt: DateTime<Utc>) -> Self {
        UtcInstant(dt)
    }

    /// Zugrunde liegender chrono-Wert.
    pub fn as_datetime(&self) -> DateTime<Utc> {
        self.0
    }

    /// ISO-8601-Darstellung mit `Z`, Sekundenbruchteile nur falls vorhanden.
    pub fn to_iso8601(&self) -> String {
        self.0.to_rfc3339_opts(SecondsFormat::AutoSi, true)
    }

    /// Ganze Unix-Sekunden und Nanosekundenrest (Unix-Zeit ignoriert Schaltsekunden).
    pub fn unix_parts(&self) -> (i64, u32) {
        (self.0.timestamp(), self.0.timestamp_subsec_nanos())
    }

    /// Unix-Zeit als Gleitkommazahl [s] (für Ereignissuchen; Auflösung ≈ 1 µs um 2030).
    pub fn unix_seconds(&self) -> f64 {
        let (s, n) = self.unix_parts();
        s as f64 + f64::from(n) * 1e-9
    }

    /// Zeitpunkt aus Unix-Sekunden (Gleitkomma), auf Millisekunden gerundet.
    pub fn from_unix_seconds(seconds: f64) -> CoreResult<Self> {
        if !seconds.is_finite() {
            return Err(CoreError::NonFiniteValue { field: "unixSeconds" });
        }
        let ms = (seconds * 1000.0).round() as i64;
        DateTime::<Utc>::from_timestamp_millis(ms)
            .map(UtcInstant)
            .ok_or_else(|| CoreError::InvalidTimestamp {
                input: format!("{seconds} s"),
                reason: "ausserhalb des darstellbaren Bereichs".to_owned(),
            })
    }

    /// Verschiebt den Zeitpunkt um `seconds` (Unix-Zeit, ohne Schaltsekunden).
    pub fn plus_seconds(&self, seconds: f64) -> CoreResult<Self> {
        Self::from_unix_seconds(self.unix_seconds() + seconds)
    }
}

impl TryFrom<String> for UtcInstant {
    type Error = CoreError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        UtcInstant::parse_iso8601(&value)
    }
}

impl From<UtcInstant> for String {
    fn from(value: UtcInstant) -> Self {
        value.to_iso8601()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_format() {
        let t = UtcInstant::parse_iso8601("2026-10-25T01:30:00Z").expect("gültig");
        assert_eq!(t.to_iso8601(), "2026-10-25T01:30:00Z");
        let t = UtcInstant::parse_iso8601("2026-10-25T01:30:00.125Z").expect("gültig");
        assert_eq!(t.to_iso8601(), "2026-10-25T01:30:00.125Z");
    }

    #[test]
    fn rejects_offsets_and_garbage() {
        assert_eq!(
            UtcInstant::parse_iso8601("2026-10-25T01:30:00+02:00")
                .unwrap_err()
                .code(),
            "E_INVALID_TIMESTAMP"
        );
        assert_eq!(
            UtcInstant::parse_iso8601("gestern Z").unwrap_err().code(),
            "E_INVALID_TIMESTAMP"
        );
    }

    #[test]
    fn rejects_leap_second_instant() {
        assert!(UtcInstant::parse_iso8601("2016-12-31T23:59:60Z").is_err());
    }
}
