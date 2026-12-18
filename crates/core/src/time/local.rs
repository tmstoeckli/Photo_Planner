//! Lokale Zeit mit IANA-Zeitzonen (FR-002, Referenzfall T-02/GC-02).
//!
//! Lokale Zeiten sind bei Zeitumstellungen nicht immer eindeutig:
//! * **Lücke** (Frühjahr, Europe/Zurich: 02:00–03:00 existiert nicht),
//! * **Doppelung** (Herbst, 02:00–03:00 kommt zweimal vor).
//!
//! [`resolve_local_time`] meldet diese Fälle ausdrücklich; erst eine bewusste
//! [`AmbiguityPolicy`] macht daraus einen eindeutigen UTC-Zeitpunkt.

use super::instant::UtcInstant;
use crate::error::{CoreError, CoreResult};
use chrono::{Duration, LocalResult, NaiveDateTime, Offset, TimeZone, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};

/// Validierte IANA-Zeitzonen-ID, z. B. `Europe/Zurich`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct TimeZoneId(Tz);

impl TimeZoneId {
    /// Prüft und erzeugt eine Zeitzonen-ID.
    pub fn parse(name: &str) -> CoreResult<Self> {
        name.parse::<Tz>()
            .map(TimeZoneId)
            .map_err(|_| CoreError::UnknownTimeZone(name.to_owned()))
    }

    /// Name der Zeitzone.
    pub fn name(&self) -> &'static str {
        self.0.name()
    }

    /// Version der eingebetteten IANA-Zeitzonendatenbank ist an die chrono-tz-Version
    /// gebunden (siehe Datenregister `iana-tzdb`).
    pub fn tz(&self) -> Tz {
        self.0
    }

    /// UTC-Offset in Sekunden zu einem Zeitpunkt.
    pub fn utc_offset_seconds(&self, instant: UtcInstant) -> i32 {
        self.0
            .offset_from_utc_datetime(&instant.as_datetime().naive_utc())
            .fix()
            .local_minus_utc()
    }

    /// Lokale Zeit (ohne Zone) zu einem UTC-Zeitpunkt – immer eindeutig.
    pub fn to_local(&self, instant: UtcInstant) -> NaiveDateTime {
        instant.as_datetime().with_timezone(&self.0).naive_local()
    }
}

impl TryFrom<String> for TimeZoneId {
    type Error = CoreError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        TimeZoneId::parse(&value)
    }
}

impl From<TimeZoneId> for String {
    fn from(value: TimeZoneId) -> Self {
        value.name().to_owned()
    }
}

/// Ergebnis der Auflösung einer lokalen Zeit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalTimeResolution {
    /// Eindeutig.
    Unique(UtcInstant),
    /// Doppelt vorhanden (Herbst-Umstellung): beide UTC-Kandidaten.
    Ambiguous {
        /// Erstes Auftreten (noch Sommerzeit).
        earlier: UtcInstant,
        /// Zweites Auftreten (bereits Normalzeit).
        later: UtcInstant,
    },
    /// Existiert nicht (Frühjahrs-Umstellung).
    NonExistent {
        /// Vorschlag: lokale Zeit mit dem Offset *vor* der Lücke interpretiert
        /// (entspricht einer Verschiebung um die Lückenlänge nach vorne).
        shifted_forward: UtcInstant,
    },
}

/// Strategie zur Auflösung uneindeutiger lokaler Zeiten.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AmbiguityPolicy {
    /// Fehler bei Lücke oder Doppelung (Standard für Benutzereingaben ohne Rückfrage).
    Reject,
    /// Doppelung: erstes Auftreten; Lücke: nach vorne verschieben.
    Earlier,
    /// Doppelung: zweites Auftreten; Lücke: nach vorne verschieben.
    Later,
}

/// Löst eine lokale Zeit in einer Zeitzone auf, ohne eine Entscheidung zu treffen.
pub fn resolve_local_time(local: NaiveDateTime, zone: TimeZoneId) -> LocalTimeResolution {
    match zone.0.from_local_datetime(&local) {
        LocalResult::Single(dt) => LocalTimeResolution::Unique(UtcInstant::from_datetime(dt.with_timezone(&Utc))),
        LocalResult::Ambiguous(a, b) => {
            let (a, b) = (a.with_timezone(&Utc), b.with_timezone(&Utc));
            let (earlier, later) = if a <= b { (a, b) } else { (b, a) };
            LocalTimeResolution::Ambiguous {
                earlier: UtcInstant::from_datetime(earlier),
                later: UtcInstant::from_datetime(later),
            }
        }
        LocalResult::None => {
            // Offset vor der Lücke: an einem UTC-Zeitpunkt deutlich vor der Lücke.
            // Zeitumstellungen liegen weltweit mindestens Wochen auseinander.
            let probe = local - Duration::hours(12);
            let offset_before = zone.0.offset_from_utc_datetime(&probe).fix().local_minus_utc();
            let utc = (local - Duration::seconds(i64::from(offset_before))).and_utc();
            LocalTimeResolution::NonExistent {
                shifted_forward: UtcInstant::from_datetime(utc),
            }
        }
    }
}

/// Löst eine lokale Zeit mit einer expliziten Strategie in einen UTC-Zeitpunkt auf.
pub fn local_to_utc(local: NaiveDateTime, zone: TimeZoneId, policy: AmbiguityPolicy) -> CoreResult<UtcInstant> {
    match (resolve_local_time(local, zone), policy) {
        (LocalTimeResolution::Unique(t), _) => Ok(t),
        (LocalTimeResolution::Ambiguous { .. }, AmbiguityPolicy::Reject) => Err(CoreError::LocalTimeAmbiguous {
            local: local.to_string(),
            zone: zone.name().to_owned(),
        }),
        (LocalTimeResolution::Ambiguous { earlier, .. }, AmbiguityPolicy::Earlier) => Ok(earlier),
        (LocalTimeResolution::Ambiguous { later, .. }, AmbiguityPolicy::Later) => Ok(later),
        (LocalTimeResolution::NonExistent { .. }, AmbiguityPolicy::Reject) => Err(CoreError::LocalTimeNonExistent {
            local: local.to_string(),
            zone: zone.name().to_owned(),
        }),
        (LocalTimeResolution::NonExistent { shifted_forward }, _) => Ok(shifted_forward),
    }
}

/// Version der eingebetteten IANA-Zeitzonendatenbank (z. B. `2025b`; Datenregister `iana-tzdb`).
pub fn tzdb_version() -> &'static str {
    chrono_tz::IANA_TZDB_VERSION
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_zone() {
        assert_eq!(
            TimeZoneId::parse("Europe/Atlantis").unwrap_err().code(),
            "E_UNKNOWN_TIMEZONE"
        );
    }

    #[test]
    fn zone_name_roundtrip() {
        assert_eq!(
            TimeZoneId::parse("Europe/Zurich").expect("gültig").name(),
            "Europe/Zurich"
        );
    }
}
