//! Schweizer Landeskoordinaten LV95 (Referenzrahmen CH1903+, Bessel-Ellipsoid,
//! schiefachsige, winkeltreue Zylinderprojektion).
//!
//! Umsetzung der *strengen* Formeln aus swisstopo, «Formeln und Konstanten für die
//! Berechnung der Schweizerischen schiefachsigen Zylinderprojektion und der
//! Transformation zwischen Koordinatensystemen» (Datenregister `swisstopo-formulas`):
//!
//! 1. WGS84 (φ, λ, h) → ECEF auf GRS80/WGS84.
//! 2. Datumsübergang CHTRS95 → CH1903+ durch reine Translation
//!    ΔX = −674,374 m, ΔY = −15,056 m, ΔZ = −405,346 m.
//! 3. ECEF → (φ, λ, h) auf Bessel 1841.
//! 4. Bessel-Ellipsoid → Projektionskugel → schiefachsiges System → Zylinderprojektion.
//!
//! **Annahme (ADR-0004):** WGS84 wird mit CHTRS95/ETRS89 gleichgesetzt. Die tatsächliche
//! Differenz aktueller WGS84-Realisierungen zu ETRS89 liegt durch die Kontinentaldrift im
//! Bereich unter einem Meter; deshalb lautet die ausgewiesene Unsicherheit 1 m, obwohl die
//! Projektionsformeln selbst im Millimeterbereich exakt sind.
//!
//! Höhen: Nur *ellipsoidische* Höhen werden transformiert. Orthometrische Höhen (LHN95)
//! und Gebrauchshöhen (LN02) werden hier unverändert durchgereicht und mit Warnung versehen
//! (der Lageeinfluss der Höhe liegt unter 1 cm); für die Geometrie rechnet
//! [`crate::geoid`] sie mit dem Geoidmodell CHGeo2004 in Höhen über dem Ellipsoid um.

use super::ecef::{ecef_to_geodetic, geodetic_to_ecef, Ecef};
use super::ellipsoid::{BESSEL_1841, WGS84};
use super::geodetic::{GeodeticPosition, Height, VerticalReference};
use crate::error::{ensure_finite, CoreError, CoreResult};
use crate::provenance::{
    method, units_map, CalculationResult, DataSourceRef, Uncertainty, Warning, WarningCode,
    CALCULATION_RESULT_SCHEMA_VERSION,
};
use serde::{Deserialize, Serialize};
use std::f64::consts::FRAC_PI_4;

/// Translation CHTRS95 → CH1903+ [m] (swisstopo).
const SHIFT_TO_CH1903PLUS: Ecef = Ecef {
    x: -674.374,
    y: -15.056,
    z: -405.346,
};

/// Projektionszentrum Bern (alte Sternwarte), Bessel: φ0 = 46°57'08,66".
const PHI0_ARCSEC: f64 = 46.0 * 3600.0 + 57.0 * 60.0 + 8.66;
/// Projektionszentrum Bern, Bessel: λ0 = 7°26'22,50".
const LAMBDA0_ARCSEC: f64 = 7.0 * 3600.0 + 26.0 * 60.0 + 22.50;

/// Falsches Ostwert-Offset LV95 [m].
pub const FALSE_EASTING: f64 = 2_600_000.0;
/// Falsches Nordwert-Offset LV95 [m].
pub const FALSE_NORTHING: f64 = 1_200_000.0;

/// Datenstand der verwendeten Konstanten (Datenregister).
const SOURCE_VERSION: &str = "swisstopo Formeln und Konstanten, CH1903+/LV95";

/// Erlaubter Bereich (Randzone inkl.) für Projektionen in WGS84-Grad.
/// Ausserhalb wird ein Fehler gemeldet (technische Festlegung, ADR-0004).
const WGS84_DOMAIN: ((f64, f64), (f64, f64)) = ((45.3, 48.3), (5.4, 11.1));
/// Kernbereich Schweiz/Liechtenstein (Begrenzungsrechteck), ausserhalb → Warnung.
const WGS84_CORE: ((f64, f64), (f64, f64)) = ((45.8, 47.85), (5.9, 10.55));
/// Erlaubter LV95-Bereich (E, N) für die Umkehrtransformation.
const LV95_DOMAIN: ((f64, f64), (f64, f64)) = ((2_420_000.0, 2_900_000.0), (1_030_000.0, 1_350_000.0));
/// Kernbereich LV95 (E, N), ausserhalb → Warnung.
const LV95_CORE: ((f64, f64), (f64, f64)) = ((2_480_000.0, 2_840_000.0), (1_070_000.0, 1_300_000.0));

/// LV95-Koordinate.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lv95Coordinate {
    /// Ostwert E [m].
    pub east: f64,
    /// Nordwert N [m].
    pub north: f64,
    /// Höhe mit Bezug.
    pub height: Height,
}

impl Lv95Coordinate {
    /// Validierte LV95-Koordinate.
    pub fn new(east: f64, north: f64, height: Height) -> CoreResult<Self> {
        ensure_finite(east, "east")?;
        ensure_finite(north, "north")?;
        if !in_box(east, north, LV95_DOMAIN) {
            return Err(CoreError::OutsideLv95Domain);
        }
        Ok(Lv95Coordinate { east, north, height })
    }
}

/// Abgeleitete Projektionskonstanten.
struct Projection {
    e: f64,
    lambda0: f64,
    r: f64,
    alpha: f64,
    b0: f64,
    k: f64,
}

impl Projection {
    fn new() -> Self {
        let a = BESSEL_1841.a;
        let e2 = BESSEL_1841.e2();
        let e = e2.sqrt();
        let phi0 = (PHI0_ARCSEC / 3600.0).to_radians();
        let lambda0 = (LAMBDA0_ARCSEC / 3600.0).to_radians();
        let sin_phi0 = phi0.sin();
        let r = a * (1.0 - e2).sqrt() / (1.0 - e2 * sin_phi0 * sin_phi0);
        let alpha = (1.0 + e2 / (1.0 - e2) * phi0.cos().powi(4)).sqrt();
        let b0 = (sin_phi0 / alpha).asin();
        let k = (FRAC_PI_4 + b0 / 2.0).tan().ln() - alpha * (FRAC_PI_4 + phi0 / 2.0).tan().ln()
            + alpha * e / 2.0 * ((1.0 + e * sin_phi0) / (1.0 - e * sin_phi0)).ln();
        Projection {
            e,
            lambda0,
            r,
            alpha,
            b0,
            k,
        }
    }

    /// Bessel (φ, λ) → (E, N).
    fn forward(&self, phi: f64, lambda: f64) -> (f64, f64) {
        let e = self.e;
        let s = self.alpha * (FRAC_PI_4 + phi / 2.0).tan().ln()
            - self.alpha * e / 2.0 * ((1.0 + e * phi.sin()) / (1.0 - e * phi.sin())).ln()
            + self.k;
        let b = 2.0 * (s.exp().atan() - FRAC_PI_4);
        let l = self.alpha * (lambda - self.lambda0);
        let l_bar = l.sin().atan2(self.b0.sin() * b.tan() + self.b0.cos() * l.cos());
        let b_bar = (self.b0.cos() * b.sin() - self.b0.sin() * b.cos() * l.cos()).asin();
        let y = self.r * l_bar;
        let x = self.r / 2.0 * ((1.0 + b_bar.sin()) / (1.0 - b_bar.sin())).ln();
        (y + FALSE_EASTING, x + FALSE_NORTHING)
    }

    /// (E, N) → Bessel (φ, λ).
    fn inverse(&self, east: f64, north: f64) -> CoreResult<(f64, f64)> {
        let e = self.e;
        let y = east - FALSE_EASTING;
        let x = north - FALSE_NORTHING;
        let l_bar = y / self.r;
        let b_bar = 2.0 * ((x / self.r).exp().atan() - FRAC_PI_4);
        let b = (self.b0.cos() * b_bar.sin() + self.b0.sin() * b_bar.cos() * l_bar.cos()).asin();
        let l = l_bar
            .sin()
            .atan2(self.b0.cos() * l_bar.cos() - self.b0.sin() * b_bar.tan());
        let lambda = self.lambda0 + l / self.alpha;
        let mut phi = b;
        for _ in 0..30 {
            let s = ((FRAC_PI_4 + b / 2.0).tan().ln() - self.k) / self.alpha
                + e * (FRAC_PI_4 + (e * phi.sin()).asin() / 2.0).tan().ln();
            let next = 2.0 * s.exp().atan() - std::f64::consts::FRAC_PI_2;
            if (next - phi).abs() < 1e-15 {
                return Ok((next, lambda));
            }
            phi = next;
        }
        Err(CoreError::ConvergenceFailure {
            method: "lv95_inverse_latitude",
        })
    }
}

fn in_box(a: f64, b: f64, ((a0, a1), (b0, b1)): ((f64, f64), (f64, f64))) -> bool {
    (a0..=a1).contains(&a) && (b0..=b1).contains(&b)
}

/// Prüft den Höhenbezug und liefert die für den Datumsübergang verwendete Höhe
/// samt Warnungen.
fn height_handling(height: Height, expected_ellipsoidal: VerticalReference) -> CoreResult<(f64, bool, Vec<Warning>)> {
    let mut warnings = Vec::new();
    match height.reference {
        r if r == expected_ellipsoidal => Ok((height.meters, true, warnings)),
        VerticalReference::EllipsoidWgs84 | VerticalReference::EllipsoidBessel1841 => {
            Err(CoreError::HeightReferenceMismatch {
                reference: height.reference.as_str(),
                reason: "ellipsoidische Höhe passt nicht zum Lagebezug der Eingabe",
            })
        }
        other => {
            if other == VerticalReference::Unknown {
                warnings.push(Warning::new(
                    WarningCode::UnknownHeightReference,
                    "Höhenbezug unbekannt.",
                ));
            }
            warnings.push(Warning::new(
                WarningCode::HeightNotTransformed,
                "Höhe nicht transformiert (Geoidmodell CHGeo2004 nicht geladen). Lage wurde mit der \
                 Höhe als Näherung der ellipsoidischen Höhe berechnet; der Einfluss auf die Lage ist \
                 im Referenztest `lv95_height_influence_on_position` quantifiziert.",
            ));
            Ok((height.meters, false, warnings))
        }
    }
}

fn result<T>(
    value: T,
    units: &[(&str, &str)],
    method_id: &str,
    description: &str,
    warnings: Vec<Warning>,
) -> CalculationResult<T> {
    CalculationResult {
        schema_version: CALCULATION_RESULT_SCHEMA_VERSION,
        value,
        units: units_map(units),
        method: method(method_id, description),
        sources: vec![
            DataSourceRef {
                id: "swisstopo-formulas".into(),
                version: SOURCE_VERSION.into(),
            },
            DataSourceRef {
                id: "geodetic-constants".into(),
                version: "WGS84 TR8350.2; Bessel 1841".into(),
            },
        ],
        uncertainty: Uncertainty::bounded(
            1.0,
            "m",
            "Projektionsformeln mm-genau; dominierend ist die Gleichsetzung WGS84 ≈ CHTRS95/ETRS89 \
             (Differenz < 1 m). Für cm-Genauigkeit ist swisstopo REFRAME/NTv2 erforderlich.",
        ),
        warnings,
        calculated_at: None,
    }
}

/// WGS84 → LV95.
pub fn wgs84_to_lv95(pos: &GeodeticPosition) -> CoreResult<CalculationResult<Lv95Coordinate>> {
    let (lat_deg, lon_deg) = (pos.latitude().degrees(), pos.longitude().degrees());
    if !in_box(lat_deg, lon_deg, WGS84_DOMAIN) {
        return Err(CoreError::OutsideLv95Domain);
    }
    let (h_in, ellipsoidal, mut warnings) = height_handling(pos.height, VerticalReference::EllipsoidWgs84)?;
    if !in_box(lat_deg, lon_deg, WGS84_CORE) {
        warnings.push(outside_core_warning());
    }

    let ecef = geodetic_to_ecef(pos.latitude().radians(), pos.longitude().radians(), h_in, &WGS84);
    let (phi, lambda, h_bessel) = ecef_to_geodetic(ecef + SHIFT_TO_CH1903PLUS, &BESSEL_1841)?;
    let (east, north) = Projection::new().forward(phi, lambda);

    let height = if ellipsoidal {
        Height {
            meters: h_bessel,
            reference: VerticalReference::EllipsoidBessel1841,
        }
    } else {
        pos.height
    };
    Ok(result(
        Lv95Coordinate { east, north, height },
        &[("east", "m"), ("north", "m"), ("height.meters", "m")],
        "lv95.rigorous.swisstopo.v1",
        "WGS84 → CH1903+ (Translation) → strenge schiefachsige Zylinderprojektion",
        warnings,
    ))
}

/// LV95 → WGS84.
pub fn lv95_to_wgs84(c: &Lv95Coordinate) -> CoreResult<CalculationResult<GeodeticPosition>> {
    if !in_box(c.east, c.north, LV95_DOMAIN) {
        return Err(CoreError::OutsideLv95Domain);
    }
    let (h_in, ellipsoidal, mut warnings) = height_handling(c.height, VerticalReference::EllipsoidBessel1841)?;
    if !in_box(c.east, c.north, LV95_CORE) {
        warnings.push(outside_core_warning());
    }

    let (phi, lambda) = Projection::new().inverse(c.east, c.north)?;
    let ecef = geodetic_to_ecef(phi, lambda, h_in, &BESSEL_1841);
    let (lat, lon, h_wgs) = ecef_to_geodetic(ecef - SHIFT_TO_CH1903PLUS, &WGS84)?;

    let height = if ellipsoidal {
        Height {
            meters: h_wgs,
            reference: VerticalReference::EllipsoidWgs84,
        }
    } else {
        c.height
    };
    let pos = GeodeticPosition::from_radians(lat, lon, height)?;
    Ok(result(
        pos,
        &[("latitude", "rad"), ("longitude", "rad"), ("height.meters", "m")],
        "lv95.rigorous.swisstopo.v1",
        "strenge Umkehrprojektion → CH1903+ → WGS84 (Translation)",
        warnings,
    ))
}

fn outside_core_warning() -> Warning {
    Warning::new(
        WarningCode::OutsidePrimaryDomain,
        "Koordinate liegt ausserhalb der Schweiz/Liechtenstein; LV95 ist dort nicht das amtliche System.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_center_maps_to_false_origin() {
        let p = Projection::new();
        let phi0 = (PHI0_ARCSEC / 3600.0).to_radians();
        let (e, n) = p.forward(phi0, p.lambda0);
        assert!((e - FALSE_EASTING).abs() < 1e-6, "E = {e}");
        assert!((n - FALSE_NORTHING).abs() < 1e-6, "N = {n}");
        let (phi, lambda) = p.inverse(FALSE_EASTING, FALSE_NORTHING).expect("konvergiert");
        assert!((phi - phi0).abs() < 1e-14);
        assert!((lambda - p.lambda0).abs() < 1e-14);
    }

    #[test]
    fn rejects_far_outside() {
        let h = Height::new(0.0, VerticalReference::EllipsoidWgs84).expect("gültig");
        let paris = GeodeticPosition::from_degrees(48.85, 2.35, h).expect("gültig");
        assert_eq!(wgs84_to_lv95(&paris).unwrap_err().code(), "E_OUTSIDE_LV95_DOMAIN");
        assert_eq!(
            Lv95Coordinate::new(2_000_000.0, 1_200_000.0, h).unwrap_err().code(),
            "E_OUTSIDE_LV95_DOMAIN"
        );
    }

    #[test]
    fn rejects_mismatched_ellipsoidal_height() {
        let h = Height::new(500.0, VerticalReference::EllipsoidBessel1841).expect("gültig");
        let p = GeodeticPosition::from_degrees(46.9, 7.4, h).expect("gültig");
        assert_eq!(wgs84_to_lv95(&p).unwrap_err().code(), "E_HEIGHT_REFERENCE_MISMATCH");
    }
}
