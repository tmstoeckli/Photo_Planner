//! Planeten Merkur bis Neptun (AST-003, P4 Etappe 1, ADR-0029).
//!
//! Örter aus SOFA `plan94` über den Ephemeriden-Port ([`crate::ephemeris`]) mit derselben topozentrischen Kette
//! wie Sonne und Mond (Lichtlaufzeit, Aberration, IAU 2006/2000A, Erdrotation; [`crate::topocentric`]).
//! Dazu Helligkeit nach Mallama & Hilton (2018), Winkeldurchmesser aus dem Äquatorradius (IAU WGCCRE 2015),
//! Phasenwinkel, beleuchteter Anteil, Elongation und bei Saturn die Ringneigung.
//!
//! Quelle der Helligkeitsformeln: A. Mallama, J. L. Hilton, «Computing apparent planetary magnitudes for The
//! Astronomical Almanac», Astronomy and Computing 25 (2018) 10–24, Gleichungen für Merkur, Venus, Mars, Jupiter,
//! Saturn (Globus und Ringe), Uranus und Neptun. Geprüft gegen JPL Horizons «APmag» (Referenz P4-01).

use crate::ephemeris::{plan94_heliocentric_au, Body, Ephemeris};
use crate::topocentric::{EarthOrientation, ObserverFrame, AU_M, C_AU_PER_DAY};
use crate::vector::{dot, norm, scale, unit, V3};
use pp_core::coords::GeodeticPosition;
use pp_core::provenance::{
    units_map, CalculationResult, DataSourceRef, MethodInfo, Uncertainty, UncertaintyStatus, Warning, WarningCode,
    CALCULATION_RESULT_SCHEMA_VERSION,
};
use pp_core::time::UtcInstant;
use pp_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

const IMPLEMENTATION_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Zeitraum (JD TT), in dem die Planetenörter durch den Referenztest P4-01 belegt sind: 1972-01-01 (Beginn der
/// UTC mit Schaltsekunden) bis 2100-12-31 (Grenze von `epv00`); 13 Zeitpunkte 1979–2097 an zwei Orten gegen
/// JPL Horizons DE441.
pub const VALIDATED_JD_TT: (f64, f64) = (2_441_317.5, 2_488_069.5);

/// Nachgewiesene Schranke des Richtungsfehlers (scheinbarer Ort, topozentrisch) gegen JPL Horizons DE441 [″],
/// je Planet; ohne Anteil aus unbekanntem UT1−UTC (nur Azimut/Höhe).
///
/// Massgebend ist die Theorie `plan94` (Simon u. a. 1994). Herleitung im Test P4-03: grösster Bahnfehler 1972–2100
/// (Abtastung 61 d gegen Horizons) plus Fehler der Erde (`epv00`, 13,4 km), geteilt durch den kleinsten Abstand
/// Erde–Planet ([`MIN_EARTH_DISTANCE_AU`]), aufgerundet. Das ist die ungünstigste Lage (untere Konjunktion bzw.
/// Opposition); die Stichproben in P4-01 bleiben deutlich darunter (Merkur 0,5″, Venus 2,2″, Mars 12″, Jupiter
/// 44″, Saturn 64″, Uranus 70″, Neptun 10″).
pub fn direction_bound_arcsec(body: Body) -> f64 {
    match body {
        Body::Sun => crate::topocentric::DIRECTION_BOUND_ARCSEC_SUN,
        Body::Moon => crate::topocentric::DIRECTION_BOUND_ARCSEC_MOON,
        Body::Mercury => 4.0,
        Body::Venus => 16.0,
        Body::Mars => 100.0,
        Body::Jupiter => 65.0,
        Body::Saturn => 95.0,
        Body::Uranus => 80.0,
        Body::Neptune => 13.0,
    }
}

/// Kleinster Abstand Erde–Planet 1972–2100 [au], abgerundet (Merkur bis Neptun, Reihenfolge wie [`Body::PLANETS`]):
/// untere Konjunktion bzw. Opposition im Perihel.
pub const MIN_EARTH_DISTANCE_AU: [f64; 7] = [0.54, 0.26, 0.37, 3.9, 7.9, 17.2, 28.7];

/// Nachgewiesene Schranke der Helligkeit gegen JPL Horizons im Test P4-01 [mag]. Mars ohne die Korrekturtabellen
/// für Drehung und Jahreszeit aus Mallama & Hilton (2018), die Horizons offenbar anwendet (im Test bis 0,08 mag).
pub fn magnitude_bound_mag(body: Body) -> f64 {
    match body {
        Body::Mars => 0.1,
        _ => 0.03,
    }
}

/// Pol des Saturn (ICRF, J2000; IAU WGCCRE 2015): Rektaszension und Deklination [°] und Änderung je Jahrhundert.
const SATURN_POLE: (f64, f64, f64, f64) = (40.589, -0.036, 83.537, -0.004);
/// Pol des Uranus (ICRF, J2000; IAU WGCCRE 2015).
const URANUS_POLE: (f64, f64, f64, f64) = (257.311, 0.0, -15.175, 0.0);

/// Ort und Erscheinung eines Planeten zu einem Zeitpunkt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanetPosition {
    /// Planet.
    pub body: Body,
    /// Azimut (von Nord über Ost) [°].
    pub azimuth_deg: f64,
    /// Höhe ohne Refraktion [°].
    pub elevation_airless_deg: f64,
    /// Rektaszension bezüglich wahrem Äquinoktium des Datums [°].
    pub ra_of_date_deg: f64,
    /// Deklination bezüglich wahrem Äquator des Datums [°].
    pub dec_of_date_deg: f64,
    /// Topozentrische Entfernung (lichtzeitkorrigiert) [au].
    pub distance_au: f64,
    /// Abstand von der Sonne zur Zeit der Lichtaussendung [au].
    pub heliocentric_distance_au: f64,
    /// Lichtlaufzeit [min].
    pub light_time_min: f64,
    /// Scheinbarer Äquatordurchmesser [″].
    pub angular_diameter_arcsec: f64,
    /// Scheinbare Helligkeit V [mag] nach Mallama & Hilton (2018); `None` ausserhalb des Gültigkeitsbereichs der
    /// Formel (Merkur bei Phasenwinkel über 173°, Venus über 179°).
    pub magnitude: Option<f64>,
    /// Phasenwinkel Sonne–Planet–Beobachter [°].
    pub phase_angle_deg: f64,
    /// Beleuchteter Anteil der Scheibe (0 … 1).
    pub illuminated_fraction: f64,
    /// Winkelabstand von der Sonne (Elongation) [°].
    pub elongation_deg: f64,
    /// `true`, wenn der Planet östlich der Sonne steht (Abendhimmel), sonst westlich (Morgenhimmel).
    pub east_of_sun: bool,
    /// Saturn: Neigung der Ringebene gegen die Sichtlinie (planetozentrische Breite der Erde) [°].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ring_tilt_deg: Option<f64>,
}

/// Geometrie für die Helligkeit.
#[derive(Debug, Clone, Copy)]
pub struct MagnitudeGeometry {
    /// Abstand Sonne–Planet [au].
    pub r_au: f64,
    /// Abstand Beobachter–Planet [au].
    pub delta_au: f64,
    /// Phasenwinkel [°].
    pub phase_angle_deg: f64,
    /// Planetographische Breite des Beobachters [°] (Saturn: Ringneigung; Uranus).
    pub sub_observer_latitude_deg: f64,
    /// Planetographische Breite der Sonne [°] (Saturn, Uranus).
    pub sub_solar_latitude_deg: f64,
    /// Jahr (Neptun: Helligkeitsänderung 1980–2000).
    pub year: f64,
}

/// Scheinbare Helligkeit V nach Mallama & Hilton (2018) [mag]. `None` für die Sonne, den Mond und ausserhalb des
/// Gültigkeitsbereichs der Formel.
pub fn magnitude(body: Body, g: MagnitudeGeometry) -> Option<f64> {
    let a = g.phase_angle_deg;
    let d = 5.0 * (g.r_au * g.delta_au).log10();
    let v = match body {
        Body::Sun | Body::Moon => return None,
        Body::Mercury => {
            if a > 173.0 {
                return None;
            }
            -0.613 + 6.3280e-2 * a - 1.6336e-3 * a.powi(2) + 3.3644e-5 * a.powi(3) - 3.4265e-7 * a.powi(4)
                + 1.6893e-9 * a.powi(5)
                - 3.0334e-12 * a.powi(6)
        }
        Body::Venus => {
            if a > 179.0 {
                return None;
            }
            if a <= 163.7 {
                -4.384 - 1.044e-3 * a + 3.687e-4 * a.powi(2) - 2.814e-6 * a.powi(3) + 8.938e-9 * a.powi(4)
            } else {
                236.05828 - 2.81914 * a + 8.39034e-3 * a.powi(2)
            }
        }
        Body::Mars => {
            if a <= 50.0 {
                -1.601 + 2.267e-2 * a - 1.302e-4 * a.powi(2)
            } else {
                -0.367 - 2.573e-2 * a + 3.445e-4 * a.powi(2)
            }
        }
        Body::Jupiter => {
            if a <= 12.0 {
                -9.395 - 3.7e-4 * a + 6.16e-4 * a.powi(2)
            } else {
                let x = a / 180.0;
                -9.428
                    - 2.5
                        * (1.0 - 1.507 * x - 0.363 * x.powi(2) - 0.062 * x.powi(3) + 2.809 * x.powi(4)
                            - 1.876 * x.powi(5))
                        .log10()
            }
        }
        Body::Saturn => {
            // Wirksame Ringneigung: geometrisches Mittel der Breiten von Erde und Sonne über der Ringebene; liegen
            // sie auf verschiedenen Seiten, sieht der Beobachter die unbeleuchtete Seite (Neigung 0). So rechnet
            // auch JPL Horizons (Abweichung im Test P4-01 ≤ 0,005 mag; nur mit der Breite der Erde bis 0,05 mag).
            let product = g.sub_observer_latitude_deg * g.sub_solar_latitude_deg;
            let beta = if product > 0.0 { product.sqrt() } else { 0.0 };
            if a <= 6.5 && beta <= 27.0 {
                let sb = beta.to_radians().sin();
                -8.914 - 1.825 * sb + 0.026 * a - 0.378 * sb * (-2.25 * a).exp()
            } else if a <= 6.0 {
                // Globus ohne Ringe (Ringneigung ausserhalb des Formelbereichs)
                -8.95 - 3.7e-4 * a + 6.16e-4 * a.powi(2)
            } else {
                -8.94 + 2.446e-4 * a + 2.672e-4 * a.powi(2) - 1.505e-6 * a.powi(3) + 4.767e-9 * a.powi(4)
            }
        }
        Body::Uranus => {
            let phi = 0.5 * (g.sub_observer_latitude_deg.abs() + g.sub_solar_latitude_deg.abs());
            -7.110 - 8.4e-4 * phi + 6.587e-3 * a + 1.045e-4 * a.powi(2)
        }
        Body::Neptune => {
            let v10 = if g.year < 1980.0 {
                -6.89
            } else if g.year < 2000.0 {
                -6.89 - 0.0055 * (g.year - 1980.0)
            } else {
                -7.00
            };
            if g.year > 2000.0 {
                v10 + 7.944e-3 * a + 9.617e-5 * a.powi(2)
            } else {
                v10
            }
        }
    };
    Some(d + v)
}

/// Breite des Punkts `toward` (Einheitsvektor vom Planeten weg) bezüglich des Pols [°].
fn planetographic_latitude_deg(pole: (f64, f64, f64, f64), jd_tt: f64, toward: V3) -> f64 {
    let t = (jd_tt - 2_451_545.0) / 36_525.0;
    let (ra, dec) = ((pole.0 + pole.1 * t).to_radians(), (pole.2 + pole.3 * t).to_radians());
    let p = [dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin()];
    dot(p, toward).clamp(-1.0, 1.0).asin().to_degrees()
}

/// Ort und Erscheinung eines Planeten im Beobachtungsrahmen.
pub(crate) fn planet_in_frame(
    ephemeris: &impl Ephemeris,
    frame: &ObserverFrame,
    body: Body,
    year: f64,
) -> CoreResult<PlanetPosition> {
    if !body.is_planet() {
        return Err(CoreError::ValueOutOfRange {
            field: "body",
            reason: "nur Merkur bis Neptun",
        });
    }
    let sight = frame.sight(ephemeris, body)?;
    let sun = frame.sight(ephemeris, Body::Sun)?;
    let (az, el) = frame.horizontal(sight.apparent);
    let (ra, dec) = frame.of_date(sight.apparent);
    let tau = sight.distance_au / C_AU_PER_DAY;
    // Planet zur Zeit der Lichtaussendung, heliozentrisch; Beobachter → Planet aus der Lichtzeitlösung.
    let helio = plan94_heliocentric_au(body, (frame.tt.0, frame.tt.1 - tau))?;
    let r = norm(helio);
    let to_sun = unit(scale(helio, -1.0));
    let to_observer = scale(sight.astrometric, -1.0);
    let phase = dot(to_sun, to_observer).clamp(-1.0, 1.0).acos().to_degrees();
    let elong = dot(sight.apparent, sun.apparent).clamp(-1.0, 1.0).acos().to_degrees();
    let (lp, _) = frame.ecliptic(sight.apparent);
    let (ls, _) = frame.ecliptic(sun.apparent);
    let east = (lp.degrees() - ls.degrees()).rem_euclid(360.0) < 180.0;
    let (sub_obs, sub_sun) = match body {
        Body::Saturn => (
            planetographic_latitude_deg(SATURN_POLE, frame.jd_tt, to_observer),
            planetographic_latitude_deg(SATURN_POLE, frame.jd_tt, to_sun),
        ),
        Body::Uranus => (
            planetographic_latitude_deg(URANUS_POLE, frame.jd_tt, to_observer),
            planetographic_latitude_deg(URANUS_POLE, frame.jd_tt, to_sun),
        ),
        _ => (0.0, 0.0),
    };
    let geometry = MagnitudeGeometry {
        r_au: r,
        delta_au: sight.distance_au,
        phase_angle_deg: phase,
        sub_observer_latitude_deg: sub_obs,
        sub_solar_latitude_deg: sub_sun,
        year,
    };
    Ok(PlanetPosition {
        body,
        azimuth_deg: az.degrees(),
        elevation_airless_deg: el.degrees(),
        ra_of_date_deg: ra.degrees(),
        dec_of_date_deg: dec.degrees(),
        distance_au: sight.distance_au,
        heliocentric_distance_au: r,
        light_time_min: tau * 1440.0,
        angular_diameter_arcsec: 2.0 * (body.mean_radius_m() / (sight.distance_au * AU_M)).asin().to_degrees() * 3600.0,
        magnitude: magnitude(body, geometry),
        phase_angle_deg: phase,
        illuminated_fraction: 0.5 * (1.0 + phase.to_radians().cos()),
        elongation_deg: elong,
        east_of_sun: east,
        ring_tilt_deg: (body == Body::Saturn).then_some(sub_obs),
    })
}

/// Bürgerliches Jahr (Bruchteil) eines Zeitpunkts.
fn decimal_year(instant: UtcInstant) -> f64 {
    2000.0 + (instant.unix_seconds() - 946_728_000.0) / (365.25 * 86_400.0)
}

/// Ort und Erscheinung aller sieben Planeten am Standort.
pub fn planet_positions(
    ephemeris: &impl Ephemeris,
    observer: &GeodeticPosition,
    instant: UtcInstant,
    eop: EarthOrientation,
) -> CoreResult<CalculationResult<Vec<PlanetPosition>>> {
    let mut warnings = Vec::new();
    let frame = ObserverFrame::topocentric(ephemeris, observer, instant, eop, &mut warnings)?;
    let year = decimal_year(instant);
    let value = Body::PLANETS
        .into_iter()
        .map(|b| planet_in_frame(ephemeris, &frame, b, year))
        .collect::<CoreResult<Vec<_>>>()?;
    warnings.push(Warning::new(
        WarningCode::NoRefraction,
        "Höhe ohne atmosphärische Refraktion («airless»).",
    ));
    let validated = (VALIDATED_JD_TT.0..VALIDATED_JD_TT.1).contains(&frame.jd_tt);
    let worst = Body::PLANETS
        .into_iter()
        .map(direction_bound_arcsec)
        .fold(0.0, f64::max);
    let note = format!(
        "Richtungsfehler gegen JPL Horizons DE441 (Tests P4-01/P4-03, Theorie plan94) je Planet ≤ 4″ (Merkur), \
         16″ (Venus), 100″ (Mars), 65″ (Jupiter), 95″ (Saturn), 80″ (Uranus), 13″ (Neptun), höchstens {worst}″; \
         Helligkeit ≤ 0,03 mag (Mars 0,1 mag). Refraktion nicht enthalten."
    );
    let uncertainty = if validated {
        Uncertainty::bounded(worst, "arcsec", &note)
    } else {
        Uncertainty {
            status: UncertaintyStatus::Estimated,
            magnitude: Some(worst),
            unit: Some("arcsec".into()),
            note: format!("Nicht belegt (ausserhalb 1972–2100). {note}"),
        }
    };
    Ok(CalculationResult {
        schema_version: CALCULATION_RESULT_SCHEMA_VERSION,
        value,
        units: units_map(&[
            ("azimuthDeg", "deg"),
            ("elevationAirlessDeg", "deg"),
            ("raOfDateDeg", "deg"),
            ("decOfDateDeg", "deg"),
            ("distanceAu", "au"),
            ("heliocentricDistanceAu", "au"),
            ("lightTimeMin", "min"),
            ("angularDiameterArcsec", "arcsec"),
            ("magnitude", "mag"),
            ("phaseAngleDeg", "deg"),
            ("illuminatedFraction", "1"),
            ("elongationDeg", "deg"),
            ("ringTiltDeg", "deg"),
        ]),
        method: MethodInfo {
            id: "astro.planets.plan94.v1".into(),
            description:
                "SOFA plan94 + epv00, Lichtlaufzeit, Aberration, IAU 2006/2000A, Erdrotation; Helligkeit nach \
                          Mallama & Hilton (2018); ohne Refraktion"
                    .into(),
            implementation_version: IMPLEMENTATION_VERSION.into(),
        },
        sources: vec![
            DataSourceRef {
                id: ephemeris.source_id().into(),
                version: ephemeris.version().into(),
            },
            DataSourceRef {
                id: "iers-leap-seconds".into(),
                version: pp_core::time::leap_seconds::TABLE_VERSION.into(),
            },
        ],
        uncertainty,
        warnings,
        calculated_at: None,
    })
}

/// Ein Planet allein (für Bahnen und Tabellen).
pub fn planet_position(
    ephemeris: &impl Ephemeris,
    body: Body,
    observer: &GeodeticPosition,
    instant: UtcInstant,
    eop: EarthOrientation,
) -> CoreResult<PlanetPosition> {
    let mut warnings = Vec::new();
    let frame = ObserverFrame::topocentric(ephemeris, observer, instant, eop, &mut warnings)?;
    planet_in_frame(ephemeris, &frame, body, decimal_year(instant))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magnitude_formula_spot_values() {
        // Mallama & Hilton (2018): Geometrie r = Δ = 1 au ergibt den Wert V(1, α).
        let g = |a: f64| MagnitudeGeometry {
            r_au: 1.0,
            delta_au: 1.0,
            phase_angle_deg: a,
            sub_observer_latitude_deg: 0.0,
            sub_solar_latitude_deg: 0.0,
            year: 2027.0,
        };
        assert!((magnitude(Body::Venus, g(0.0)).expect("v") + 4.384).abs() < 1e-12);
        assert!((magnitude(Body::Jupiter, g(0.0)).expect("j") + 9.395).abs() < 1e-12);
        assert!((magnitude(Body::Mars, g(0.0)).expect("m") + 1.601).abs() < 1e-12);
        assert!((magnitude(Body::Neptune, g(0.0)).expect("n") + 7.0).abs() < 1e-12);
        assert!(magnitude(Body::Mercury, g(175.0)).is_none());
        assert!(magnitude(Body::Moon, g(0.0)).is_none());
        // Stetigkeit an den Bereichsgrenzen (höchstens einige Hundertstel)
        let venus = |a| magnitude(Body::Venus, g(a)).expect("v");
        assert!((venus(163.69) - venus(163.71)).abs() < 0.1);
        let mars = |a| magnitude(Body::Mars, g(a)).expect("m");
        assert!((mars(49.99) - mars(50.01)).abs() < 0.05);
        let jup = |a| magnitude(Body::Jupiter, g(a)).expect("j");
        assert!((jup(11.99) - jup(12.01)).abs() < 0.05);
    }
}
