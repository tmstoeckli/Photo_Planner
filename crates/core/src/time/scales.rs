//! Astronomische Zeitskalen (Masterprompt §8.1): UTC → TAI → TT → TDB, optional UT1.
//!
//! * TAI = UTC + (TAI−UTC) aus der Schaltsekundentabelle.
//! * TT  = TAI + 32,184 s (Definition, IAU).
//! * TDB ≈ TT + 0,001657 s · sin g + 0,000014 s · sin 2g mit
//!   g = 357,53° + 0,98560028° · (JD − 2451545,0)
//!   (Näherung nach USNO Circular 179 / Astronomical Almanac; Abweichung
//!   zur strengen Reihe im Bereich weniger zehn Mikrosekunden).
//! * UT1 = UTC + (UT1−UTC); der Wert stammt aus IERS-Bulletins und wird *nicht* geschätzt.

use super::{instant::UtcInstant, julian::JulianDate, leap_seconds};
use crate::error::{ensure_finite, CoreError, CoreResult};
use crate::provenance::{
    method, units_map, CalculationResult, DataSourceRef, Uncertainty, Warning, WarningCode,
    CALCULATION_RESULT_SCHEMA_VERSION,
};
use serde::{Deserialize, Serialize};

/// TT − TAI in Sekunden (exakt, per Definition).
pub const TT_MINUS_TAI_S: f64 = 32.184;

/// Maximal zulässiger Betrag für UT1−UTC (IERS hält |UT1−UTC| < 0,9 s).
pub const MAX_ABS_DUT1_S: f64 = 0.9;

/// Zeitpunkte in den verschiedenen Zeitskalen.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeScales {
    /// Julianisches Datum in UTC.
    pub jd_utc: f64,
    /// Julianisches Datum in TT.
    pub jd_tt: f64,
    /// Julianisches Datum in TDB.
    pub jd_tdb: f64,
    /// Julianisches Datum in UT1 (nur mit übergebenem UT1−UTC).
    pub jd_ut1: Option<f64>,
    /// TAI − UTC [s].
    pub tai_minus_utc: f64,
    /// TT − UTC [s].
    pub tt_minus_utc: f64,
    /// TDB − TT [s] (Näherung).
    pub tdb_minus_tt: f64,
}

/// Näherung TDB − TT in Sekunden für ein Julianisches Datum (TT).
pub fn tdb_minus_tt_seconds(jd_tt: JulianDate) -> f64 {
    let g = (357.53 + 0.985_600_28 * jd_tt.days_since_j2000()).to_radians();
    0.001_657 * g.sin() + 0.000_014 * (2.0 * g).sin()
}

/// Berechnet alle Zeitskalen zu einem UTC-Zeitpunkt.
///
/// `ut1_minus_utc_s`: optionaler Wert aus IERS Bulletin A/B. Ohne diesen Wert ist
/// `jd_ut1 = None`; es wird nichts geschätzt.
pub fn time_scales(instant: UtcInstant, ut1_minus_utc_s: Option<f64>) -> CoreResult<CalculationResult<TimeScales>> {
    let (secs, nanos) = instant.unix_parts();
    let leap = leap_seconds::tai_minus_utc(secs)?;
    let jd_utc = JulianDate::from_unix(secs, nanos);
    let tai_minus_utc = f64::from(leap.seconds);
    let tt_minus_utc = tai_minus_utc + TT_MINUS_TAI_S;
    let jd_tt = jd_utc.add_seconds(tt_minus_utc);
    let tdb_minus_tt = tdb_minus_tt_seconds(jd_tt);
    let jd_tdb = jd_tt.add_seconds(tdb_minus_tt);

    let jd_ut1 = match ut1_minus_utc_s {
        Some(dut1) => {
            ensure_finite(dut1, "ut1MinusUtc")?;
            if dut1.abs() > MAX_ABS_DUT1_S {
                return Err(CoreError::ValueOutOfRange {
                    field: "ut1MinusUtc",
                    reason: "|UT1−UTC| muss ≤ 0,9 s sein",
                });
            }
            Some(jd_utc.add_seconds(dut1).value())
        }
        None => None,
    };

    let mut warnings = Vec::new();
    if leap.beyond_validity {
        warnings.push(Warning::new(
            WarningCode::LeapSecondTableExpired,
            format!(
                "Die Schaltsekundentabelle ({}) ist nur bis {} bestätigt. \
                 Eine später angekündigte Schaltsekunde würde TT um 1 s verschieben. \
                 Aktualisieren unter Einstellungen › Daten.",
                leap_seconds::table_version(),
                leap_seconds::current().valid_until_iso()
            ),
        ));
    }
    let mut sources = vec![DataSourceRef {
        id: "iers-leap-seconds".into(),
        version: leap_seconds::table_version(),
    }];
    if ut1_minus_utc_s.is_some() {
        sources.push(DataSourceRef {
            id: "iers-eop-user-supplied".into(),
            version: "vom Aufrufer übergeben".into(),
        });
    }

    Ok(CalculationResult {
        schema_version: CALCULATION_RESULT_SCHEMA_VERSION,
        value: TimeScales {
            jd_utc: jd_utc.value(),
            jd_tt: jd_tt.value(),
            jd_tdb: jd_tdb.value(),
            jd_ut1,
            tai_minus_utc,
            tt_minus_utc,
            tdb_minus_tt,
        },
        units: units_map(&[
            ("jdUtc", "d (Julianisches Datum)"),
            ("jdTt", "d (Julianisches Datum)"),
            ("jdTdb", "d (Julianisches Datum)"),
            ("jdUt1", "d (Julianisches Datum)"),
            ("taiMinusUtc", "s"),
            ("ttMinusUtc", "s"),
            ("tdbMinusTt", "s"),
        ]),
        method: method(
            "time.scales.v1",
            "UTC→TAI über IERS-Schaltsekundentabelle; TT = TAI + 32,184 s; TDB−TT nach USNO-Circular-179-Näherung",
        ),
        sources,
        uncertainty: Uncertainty::bounded(
            1e-4,
            "s",
            "TDB−TT-Näherung (wenige 10 µs) und Darstellung des JD als f64 (ca. 20 µs). \
             TAI/TT exakt, solange die Schaltsekundentabelle aktuell ist.",
        ),
        warnings,
        calculated_at: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tt_minus_utc_2020() {
        let t = UtcInstant::parse_iso8601("2020-06-01T00:00:00Z").expect("gültig");
        let r = time_scales(t, None).expect("ok");
        assert_eq!(r.value.tai_minus_utc, 37.0);
        assert!((r.value.tt_minus_utc - 69.184).abs() < 1e-12);
        assert!(r.value.jd_ut1.is_none());
        assert!(r.warnings.is_empty());
    }

    #[test]
    fn tdb_minus_tt_amplitude() {
        // Über ein Jahr hinweg bleibt |TDB−TT| unter 1,7 ms.
        for day in 0..366 {
            let jd = JulianDate {
                jd1: 2_460_000.5,
                jd2: f64::from(day),
            };
            assert!(tdb_minus_tt_seconds(jd).abs() < 0.0017);
        }
    }

    #[test]
    fn ut1_requires_data_and_is_validated() {
        let t = UtcInstant::parse_iso8601("2020-06-01T00:00:00Z").expect("gültig");
        let r = time_scales(t, Some(-0.2)).expect("ok");
        let ut1 = r.value.jd_ut1.expect("vorhanden");
        assert!(((ut1 - r.value.jd_utc) * 86_400.0 + 0.2).abs() < 1e-4);
        assert!(time_scales(t, Some(1.5)).is_err());
        assert!(time_scales(t, Some(f64::NAN)).is_err());
    }

    #[test]
    fn warns_beyond_table_validity() {
        let t = UtcInstant::parse_iso8601("2027-06-28T00:00:00Z").expect("gültig");
        let r = time_scales(t, None).expect("ok");
        assert_eq!(r.warnings[0].code, WarningCode::LeapSecondTableExpired);
        assert!(r.warnings[0].message.contains("2027-06-28"));
        let before = UtcInstant::parse_iso8601("2027-06-27T23:59:59Z").expect("gültig");
        assert!(time_scales(before, None).expect("ok").warnings.is_empty());
    }
}
