//! Geodätische Positionen mit explizitem Höhenbezug.

use crate::error::{ensure_finite, CoreError, CoreResult};
use crate::units::Angle;
use serde::{Deserialize, Serialize};

/// Höhenbezug (Masterprompt §8.2: Höhenreferenzsysteme werden nie unmarkiert gemischt).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VerticalReference {
    /// Ellipsoidische Höhe über WGS84 (z. B. GNSS-Rohhöhe).
    EllipsoidWgs84,
    /// Ellipsoidische Höhe über Bessel 1841 im Rahmen CH1903+.
    #[serde(rename = "ELLIPSOID_BESSEL_1841")]
    EllipsoidBessel1841,
    /// Orthometrische Höhe im Schweizer Landeshöhennetz LHN95.
    Lhn95,
    /// Gebrauchshöhe im Landesnivellement LN02 («Meter über Meer» auf Schweizer Karten).
    Ln02,
    /// Orthometrische Höhe über dem Geoid EGM2008 (z. B. Copernicus DEM).
    #[serde(rename = "EGM2008")]
    Egm2008,
    /// Höhenbezug unbekannt.
    Unknown,
}

impl VerticalReference {
    /// Stabiler Bezeichner für Fehlermeldungen.
    pub fn as_str(self) -> &'static str {
        match self {
            VerticalReference::EllipsoidWgs84 => "ELLIPSOID_WGS84",
            VerticalReference::EllipsoidBessel1841 => "ELLIPSOID_BESSEL_1841",
            VerticalReference::Lhn95 => "LHN95",
            VerticalReference::Ln02 => "LN02",
            VerticalReference::Egm2008 => "EGM2008",
            VerticalReference::Unknown => "UNKNOWN",
        }
    }

    /// `true` für ellipsoidische (rein geometrische) Höhen.
    pub fn is_ellipsoidal(self) -> bool {
        matches!(
            self,
            VerticalReference::EllipsoidWgs84 | VerticalReference::EllipsoidBessel1841
        )
    }
}

/// Höhe mit Bezug.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Height {
    /// Höhe [m].
    pub meters: f64,
    /// Bezug.
    pub reference: VerticalReference,
}

impl Height {
    /// Validierte Höhe. Zulässig: −500 m … +9 000 m (Erdoberfläche inkl. Reserve).
    pub fn new(meters: f64, reference: VerticalReference) -> CoreResult<Self> {
        ensure_finite(meters, "height")?;
        if !(-500.0..=9_000.0).contains(&meters) {
            return Err(CoreError::ValueOutOfRange {
                field: "height",
                reason: "zulässig: −500 m bis 9000 m",
            });
        }
        Ok(Height { meters, reference })
    }
}

/// Geodätische Position (Breite, Länge, Höhe) im WGS84-Lagebezug.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeodeticPosition {
    latitude: Angle,
    longitude: Angle,
    /// Höhe mit Bezug.
    pub height: Height,
}

impl GeodeticPosition {
    /// Validiert Breite [−90°, 90°] und Länge [−180°, 180°] (Eingabe in Grad).
    pub fn from_degrees(latitude_deg: f64, longitude_deg: f64, height: Height) -> CoreResult<Self> {
        ensure_finite(latitude_deg, "latitude")?;
        ensure_finite(longitude_deg, "longitude")?;
        if !(-90.0..=90.0).contains(&latitude_deg) {
            return Err(CoreError::InvalidLatitude {
                value_deg: latitude_deg,
            });
        }
        if !(-180.0..=180.0).contains(&longitude_deg) {
            return Err(CoreError::InvalidLongitude {
                value_deg: longitude_deg,
            });
        }
        Ok(GeodeticPosition {
            latitude: Angle::from_degrees(latitude_deg),
            longitude: Angle::from_degrees(longitude_deg),
            height,
        })
    }

    /// Erzeugt aus Radiant (Validierung wie [`Self::from_degrees`]).
    pub fn from_radians(latitude_rad: f64, longitude_rad: f64, height: Height) -> CoreResult<Self> {
        Self::from_degrees(latitude_rad.to_degrees(), longitude_rad.to_degrees(), height)
    }

    /// Geografische Breite.
    pub fn latitude(&self) -> Angle {
        self.latitude
    }

    /// Geografische Länge.
    pub fn longitude(&self) -> Angle {
        self.longitude
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h() -> Height {
        Height::new(500.0, VerticalReference::Ln02).expect("gültig")
    }

    #[test]
    fn rejects_invalid_coordinates() {
        assert_eq!(
            GeodeticPosition::from_degrees(91.0, 0.0, h()).unwrap_err().code(),
            "E_INVALID_LATITUDE"
        );
        assert_eq!(
            GeodeticPosition::from_degrees(0.0, 180.5, h()).unwrap_err().code(),
            "E_INVALID_LONGITUDE"
        );
        assert_eq!(
            GeodeticPosition::from_degrees(f64::NAN, 0.0, h()).unwrap_err().code(),
            "E_NON_FINITE"
        );
    }

    #[test]
    fn rejects_invalid_height() {
        assert_eq!(
            Height::new(10_000.0, VerticalReference::Ln02).unwrap_err().code(),
            "E_OUT_OF_RANGE"
        );
        assert_eq!(
            Height::new(f64::INFINITY, VerticalReference::Ln02).unwrap_err().code(),
            "E_NON_FINITE"
        );
    }

    #[test]
    fn accepts_poles_and_antimeridian() {
        assert!(GeodeticPosition::from_degrees(90.0, 180.0, h()).is_ok());
        assert!(GeodeticPosition::from_degrees(-90.0, -180.0, h()).is_ok());
    }
}
