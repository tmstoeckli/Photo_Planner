//! Julianisches Datum in zweiteiliger Darstellung (wie IAU SOFA/ERFA),
//! um die f64-Auflösung nicht zu verschenken.

use serde::{Deserialize, Serialize};

/// Julianisches Datum des Unix-Epochenbeginns 1970-01-01T00:00:00.
pub const JD_UNIX_EPOCH: f64 = 2_440_587.5;
/// Julianisches Datum der Epoche J2000.0 (2000-01-01T12:00:00 TT).
pub const JD_J2000: f64 = 2_451_545.0;
/// Sekunden pro Tag (SI-Tag, keine Schaltsekunden).
pub const SECONDS_PER_DAY: f64 = 86_400.0;

/// Zweiteiliges Julianisches Datum: `jd1 + jd2`.
///
/// `jd1` enthält einen ganzen (bzw. halben) Tageswert, `jd2` den Tagesbruchteil.
/// Die Summe ist das Julianische Datum in der jeweiligen Zeitskala.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct JulianDate {
    /// Hauptteil.
    pub jd1: f64,
    /// Bruchteil.
    pub jd2: f64,
}

impl JulianDate {
    /// Aus Unix-Sekunden (+ Nanosekunden) – Ergebnis in der Zeitskala der Eingabe.
    pub fn from_unix(seconds: i64, nanos: u32) -> Self {
        let days = seconds.div_euclid(86_400);
        let sec_of_day = seconds.rem_euclid(86_400) as f64 + f64::from(nanos) * 1e-9;
        JulianDate {
            jd1: JD_UNIX_EPOCH + days as f64,
            jd2: sec_of_day / SECONDS_PER_DAY,
        }
    }

    /// Summe als einzelne Zahl (Auflösung ca. 20 µs).
    pub fn value(self) -> f64 {
        self.jd1 + self.jd2
    }

    /// Verschiebt um eine Anzahl Sekunden (z. B. Zeitskalen-Offset).
    pub fn add_seconds(self, seconds: f64) -> Self {
        JulianDate {
            jd1: self.jd1,
            jd2: self.jd2 + seconds / SECONDS_PER_DAY,
        }
    }

    /// Tage seit J2000.0.
    pub fn days_since_j2000(self) -> f64 {
        (self.jd1 - JD_J2000) + self.jd2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unix_epoch() {
        assert_eq!(JulianDate::from_unix(0, 0).value(), 2_440_587.5);
    }

    #[test]
    fn j2000_noon_utc() {
        // 2000-01-01T12:00:00Z = Unix 946728000 → JD(UTC) 2451545.0 (Definition des JD)
        assert_eq!(JulianDate::from_unix(946_728_000, 0).value(), 2_451_545.0);
    }

    #[test]
    fn negative_unix_seconds() {
        // 1969-12-31T12:00:00Z → JD 2440587.0
        assert_eq!(JulianDate::from_unix(-43_200, 0).value(), 2_440_587.0);
    }
}
