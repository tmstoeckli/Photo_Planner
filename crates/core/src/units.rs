//! Einheiten (Masterprompt §8.3): intern Meter, Sekunden, Radiant.
//!
//! Grad und DMS existieren nur an Schnittstellen (Ein-/Ausgabe) und werden über die
//! hier definierten Funktionen umgerechnet.

use crate::error::{ensure_finite, CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

/// Ein Winkel. Interne Darstellung immer in Radiant.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Angle(f64);

impl Angle {
    /// Erzeugt einen Winkel aus Radiant.
    pub const fn from_radians(radians: f64) -> Self {
        Angle(radians)
    }

    /// Erzeugt einen Winkel aus Grad.
    pub fn from_degrees(degrees: f64) -> Self {
        Angle(degrees.to_radians())
    }

    /// Erzeugt einen Winkel aus Bogensekunden.
    pub fn from_arcseconds(arcseconds: f64) -> Self {
        Angle::from_degrees(arcseconds / 3600.0)
    }

    /// Wert in Radiant.
    pub const fn radians(self) -> f64 {
        self.0
    }

    /// Wert in Grad.
    pub fn degrees(self) -> f64 {
        self.0.to_degrees()
    }

    /// Normalisiert auf [0, 2π).
    pub fn normalized_positive(self) -> Self {
        let r = self.0.rem_euclid(TAU);
        // rem_euclid kann bei Rundung exakt TAU liefern
        Angle(if r >= TAU { 0.0 } else { r })
    }

    /// Normalisiert auf (−π, π].
    pub fn normalized_signed(self) -> Self {
        let r = self.normalized_positive().0;
        Angle(if r > PI { r - TAU } else { r })
    }
}

/// Vorzeichen einer DMS-Angabe (N/E positiv, S/W negativ).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    /// Positiv (Nord bzw. Ost).
    Positive,
    /// Negativ (Süd bzw. West).
    Negative,
}

/// Winkel in Grad, Minuten, Sekunden (nur für Ein-/Ausgabe).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dms {
    /// Vorzeichen.
    pub sign: Sign,
    /// Ganze Grad (≥ 0).
    pub degrees: u32,
    /// Ganze Minuten (0–59).
    pub minutes: u32,
    /// Sekunden [0, 60).
    pub seconds: f64,
}

impl Dms {
    /// Validiert und wandelt in einen [`Angle`] um.
    pub fn to_angle(self) -> CoreResult<Angle> {
        ensure_finite(self.seconds, "seconds")?;
        if self.minutes >= 60 {
            return Err(CoreError::InvalidDms {
                reason: "Minuten müssen < 60 sein",
            });
        }
        if !(0.0..60.0).contains(&self.seconds) {
            return Err(CoreError::InvalidDms {
                reason: "Sekunden müssen in [0, 60) liegen",
            });
        }
        let deg = f64::from(self.degrees) + f64::from(self.minutes) / 60.0 + self.seconds / 3600.0;
        Ok(Angle::from_degrees(match self.sign {
            Sign::Positive => deg,
            Sign::Negative => -deg,
        }))
    }

    /// Zerlegt einen Winkel in DMS. Sekunden werden nicht gerundet.
    pub fn from_angle(angle: Angle) -> Self {
        let deg = angle.degrees();
        let sign = if deg < 0.0 { Sign::Negative } else { Sign::Positive };
        let abs = deg.abs();
        let mut d = abs.trunc();
        let rem_min = (abs - d) * 60.0;
        let mut m = rem_min.trunc();
        let mut s = (rem_min - m) * 60.0;
        // Rundungsartefakte (z. B. 59.9999999999 → 60) korrigieren
        if s >= 60.0 - 1e-9 {
            s = 0.0;
            m += 1.0;
        }
        if m >= 60.0 {
            m = 0.0;
            d += 1.0;
        }
        Dms {
            sign,
            degrees: d as u32,
            minutes: m as u32,
            seconds: s,
        }
    }
}

/// Eine Länge. Interne Darstellung immer in Meter.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Length(f64);

impl Length {
    /// Erzeugt eine Länge aus Metern.
    pub const fn from_meters(meters: f64) -> Self {
        Length(meters)
    }

    /// Erzeugt eine Länge aus Millimetern (z. B. Sensorabmessungen, Brennweiten).
    pub fn from_millimeters(mm: f64) -> Self {
        Length(mm / 1000.0)
    }

    /// Wert in Meter.
    pub const fn meters(self) -> f64 {
        self.0
    }

    /// Wert in Millimeter.
    pub fn millimeters(self) -> f64 {
        self.0 * 1000.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn degree_radian_roundtrip() {
        let a = Angle::from_degrees(123.456);
        assert!((a.degrees() - 123.456).abs() < 1e-12);
    }

    #[test]
    fn normalization() {
        assert!((Angle::from_degrees(370.0).normalized_positive().degrees() - 10.0).abs() < 1e-9);
        assert!((Angle::from_degrees(-10.0).normalized_positive().degrees() - 350.0).abs() < 1e-9);
        assert!((Angle::from_degrees(190.0).normalized_signed().degrees() + 170.0).abs() < 1e-9);
        assert!((Angle::from_degrees(180.0).normalized_signed().degrees() - 180.0).abs() < 1e-9);
    }

    #[test]
    fn dms_roundtrip() {
        let dms = Dms {
            sign: Sign::Positive,
            degrees: 46,
            minutes: 57,
            seconds: 8.66,
        };
        let a = dms.to_angle().expect("gültig");
        assert!((a.degrees() - 46.952_405_555_555_56).abs() < 1e-12);
        let back = Dms::from_angle(a);
        assert_eq!(back.degrees, 46);
        assert_eq!(back.minutes, 57);
        assert!((back.seconds - 8.66).abs() < 1e-8);
    }

    #[test]
    fn dms_negative_and_invalid() {
        let a = Dms {
            sign: Sign::Negative,
            degrees: 0,
            minutes: 30,
            seconds: 0.0,
        }
        .to_angle();
        assert!((a.expect("gültig").degrees() + 0.5).abs() < 1e-12);
        let bad = Dms {
            sign: Sign::Positive,
            degrees: 1,
            minutes: 60,
            seconds: 0.0,
        }
        .to_angle();
        assert_eq!(bad.unwrap_err().code(), "E_INVALID_DMS");
        let bad = Dms {
            sign: Sign::Positive,
            degrees: 1,
            minutes: 0,
            seconds: f64::NAN,
        }
        .to_angle();
        assert_eq!(bad.unwrap_err().code(), "E_NON_FINITE");
    }

    #[test]
    fn length_units() {
        assert!((Length::from_millimeters(600.0).meters() - 0.6).abs() < 1e-15);
    }
}
