//! Scheinbare topozentrische Positionen von Sonne und Mond (AST-001, T-03).
//!
//! Rechenweg (alle Vektoren in GCRS/BCRS-Achsen, Einheit au):
//! 1. Zeitskalen aus `pp-core`: TT; UT1 = UTC + (UT1−UTC), falls übergeben, sonst UT1 = UTC.
//! 2. Himmel→Erde-Matrix `c2t06a` (IAU 2006/2000A, Erdrotationswinkel, Polbewegung).
//! 3. Beobachter: WGS84 → ITRS (ECEF) → GCRS; Geschwindigkeit = Erde baryzentrisch + Erddrehung.
//! 4. Lichtlaufzeit iterativ: Ziel baryzentrisch zur Zeit t − τ minus Beobachter zur Zeit t.
//! 5. Aberration (`ab`, inkl. relativistischer Normierung) mit der Beobachtergeschwindigkeit.
//! 6. Richtung → ITRS → lokales ENU → Azimut (von Nord über Ost) und Elevation (geodätische Vertikale).
//! 7. Zusätzlich RA/Dec bezüglich wahrem Äquator/Äquinoktium des Datums (`pnm06a`).
//!
//! Nicht enthalten: atmosphärische Refraktion (Elevation «airless»), Lichtablenkung durch die
//! Sonne (für Sonne/Mond < 0,01″ bzw. vernachlässigbar), Lotabweichung.

use crate::ephemeris::{Body, Ephemeris};
use crate::vector::{add, cross, mul, mul_t, norm, scale, sub, unit, V3};
use pp_core::coords::ecef::{geodetic_to_ecef, Ecef};
use pp_core::coords::ellipsoid::WGS84;
use pp_core::coords::enu::ecef_delta_to_enu;
use pp_core::coords::{GeodeticPosition, VerticalReference};
use pp_core::provenance::{
    units_map, CalculationResult, DataSourceRef, MethodInfo, Uncertainty, UncertaintyStatus, Warning, WarningCode,
    CALCULATION_RESULT_SCHEMA_VERSION,
};
use pp_core::time::{time_scales, UtcInstant};
use pp_core::units::Angle;
use pp_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

/// Astronomische Einheit [m] (IAU 2012, exakt).
pub const AU_M: f64 = 149_597_870_700.0;
/// Lichtgeschwindigkeit [m/s] (exakt).
pub const C_M_PER_S: f64 = 299_792_458.0;
/// Lichtgeschwindigkeit [au/d].
pub const C_AU_PER_DAY: f64 = C_M_PER_S * 86_400.0 / AU_M;
/// Nominelle Winkelgeschwindigkeit der Erde [rad/s] (IERS Conventions 2010).
pub const EARTH_ROTATION_RAD_PER_S: f64 = 7.292_115e-5;
const J2000: f64 = 2_451_545.0;

/// Version dieses Crates.
const IMPLEMENTATION_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Nachgewiesene Schranke des Richtungsfehlers (Winkelabstand) gegen JPL DE441, ohne UT1-Anteil.
/// T-03 (2026-12-14): 55 Mondfälle 2001–2035, max. 4,19″, RMS 2,64″ → Schranke 5″.
pub const DIRECTION_BOUND_ARCSEC_MOON: f64 = 5.0;
/// Wie [`DIRECTION_BOUND_ARCSEC_MOON`] für die Sonne: 48 Fälle, max. 0,05″ → Schranke 0,5″.
pub const DIRECTION_BOUND_ARCSEC_SUN: f64 = 0.5;
/// Zeitraum (JD TT), für den die Schranken durch T-03 belegt sind: 2000-01-01 bis 2041-01-01.
/// Ausserhalb wird gerechnet (Ephemeride gültig 1900–2100), aber mit Warnung und
/// Unsicherheitsstatus «geschätzt».
pub const VALIDATED_JD_TT: (f64, f64) = (2_451_544.5, 2_466_520.5);
/// Maximaler Azimutfehler (·cos Elevation) durch unbekanntes UT1−UTC (|UT1−UTC| ≤ 0,9 s):
/// 0,9 s · 15,04″/s ≈ 13,6″.
pub const UT1_UNKNOWN_BOUND_ARCSEC: f64 = 13.6;

/// Erdorientierungsparameter (IERS). Fehlende Werte werden nicht geschätzt, sondern als
/// Warnung und in der Unsicherheit ausgewiesen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EarthOrientation {
    /// UT1 − UTC [s], z. B. aus IERS Bulletin A.
    pub ut1_minus_utc_s: Option<f64>,
    /// Polbewegung (x_p, y_p) [rad].
    pub polar_motion_rad: Option<(f64, f64)>,
}

/// Ergebnis: scheinbare topozentrische Position.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopocentricPosition {
    /// Körper.
    pub body: Body,
    /// Azimut, von Nord über Ost [rad].
    pub azimuth: Angle,
    /// Scheinbare Elevation ohne Refraktion [rad].
    pub elevation_airless: Angle,
    /// Geometrischer Azimut (ohne Lichtlaufzeit und Aberration) [rad].
    pub azimuth_geometric: Angle,
    /// Geometrische Elevation (ohne Lichtlaufzeit, Aberration und Refraktion) [rad].
    pub elevation_geometric: Angle,
    /// Rektaszension bzgl. wahrem Äquinoktium des Datums [rad].
    pub right_ascension_of_date: Angle,
    /// Deklination bzgl. wahrem Äquator des Datums [rad].
    pub declination_of_date: Angle,
    /// Topozentrische Entfernung [m] (lichtzeitkorrigiert).
    pub distance_m: f64,
    /// Scheinbarer Winkeldurchmesser [rad] aus mittlerem Radius.
    pub angular_diameter: Angle,
}

/// Beobachtungsrahmen zu einem Zeitpunkt: Zeit, Erdorientierung und Beobachterzustand.
pub(crate) struct ObserverFrame {
    pub(crate) tt: (f64, f64),
    pub(crate) jd_tt: f64,
    c2t: [[f64; 3]; 3],
    obs_bary: V3,
    obs_vel: V3,
    sun_observer_au: f64,
    lat: f64,
    lon: f64,
}

/// Richtung zu einem Körper im Rahmen (GCRS-Achsen).
pub(crate) struct Sighting {
    /// Scheinbare Richtung (Lichtlaufzeit + Aberration), Einheitsvektor.
    pub(crate) apparent: V3,
    /// Geometrische Richtung (Positionen zur gleichen Zeit, ohne Aberration), Einheitsvektor.
    pub(crate) geometric: V3,
    /// Lichtzeitkorrigierte Entfernung [au].
    pub(crate) distance_au: f64,
    /// Astrometrische Richtung (Lichtlaufzeit, ohne Aberration), Einheitsvektor.
    pub(crate) astrometric: V3,
}

impl ObserverFrame {
    /// Rahmen für einen Beobachter auf der Erde. Hängt Warnungen zu UT1/Polbewegung/Höhe an.
    pub(crate) fn topocentric(
        ephemeris: &impl Ephemeris,
        observer: &GeodeticPosition,
        instant: UtcInstant,
        eop: EarthOrientation,
        warnings: &mut Vec<Warning>,
    ) -> CoreResult<Self> {
        let ts = time_scales(instant, eop.ut1_minus_utc_s)?;
        warnings.extend(ts.warnings.iter().cloned());
        let tt = (J2000, ts.value.jd_tt - J2000);
        let jd_ut1 = match ts.value.jd_ut1 {
            Some(v) => v,
            None => {
                warnings.push(Warning::new(
                    WarningCode::Ut1Assumed,
                    format!("UT1−UTC nicht übergeben; UT1 = UTC angenommen (Azimutfehler bis {UT1_UNKNOWN_BOUND_ARCSEC}″·sec(Elevation))."),
                ));
                ts.value.jd_utc
            }
        };
        let ut1 = (J2000, jd_ut1 - J2000);
        let (xp, yp) = match eop.polar_motion_rad {
            Some(pm) => pm,
            None => {
                warnings.push(Warning::new(
                    WarningCode::PolarMotionIgnored,
                    "Polbewegung nicht berücksichtigt (Einfluss typischerweise < 1″).",
                ));
                (0.0, 0.0)
            }
        };
        let c2t = sofars::pnp::c2t06a(tt.0, tt.1, ut1.0, ut1.1, xp, yp);

        let h = observer_height(observer, warnings)?;
        let (lat, lon) = (observer.latitude().radians(), observer.longitude().radians());
        let itrs = geodetic_to_ecef(lat, lon, h, &WGS84);
        let r_itrs = [itrs.x, itrs.y, itrs.z];
        let obs_gcrs_au = scale(mul_t(&c2t, r_itrs), 1.0 / AU_M);
        let v_rot_itrs = cross([0.0, 0.0, EARTH_ROTATION_RAD_PER_S], r_itrs); // m/s
        let obs_vel_gcrs_au_d = scale(mul_t(&c2t, v_rot_itrs), 86_400.0 / AU_M);

        let earth = ephemeris.earth(tt)?;
        Ok(ObserverFrame {
            tt,
            jd_tt: ts.value.jd_tt,
            c2t,
            obs_bary: add(earth.barycentric_position_au, obs_gcrs_au),
            obs_vel: add(earth.barycentric_velocity_au_per_day, obs_vel_gcrs_au_d),
            sun_observer_au: norm(add(earth.heliocentric_position_au, obs_gcrs_au)),
            lat,
            lon,
        })
    }

    /// Rahmen im Geozentrum (für Mondphasen, Perigäum/Apogäum). UT1 wird nicht benötigt.
    pub(crate) fn geocentric(ephemeris: &impl Ephemeris, instant: UtcInstant) -> CoreResult<Self> {
        let ts = time_scales(instant, None)?;
        let tt = (J2000, ts.value.jd_tt - J2000);
        let earth = ephemeris.earth(tt)?;
        Ok(ObserverFrame {
            tt,
            jd_tt: ts.value.jd_tt,
            c2t: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            obs_bary: earth.barycentric_position_au,
            obs_vel: earth.barycentric_velocity_au_per_day,
            sun_observer_au: norm(earth.heliocentric_position_au),
            lat: 0.0,
            lon: 0.0,
        })
    }

    /// Scheinbare und geometrische Richtung zum Körper.
    pub(crate) fn sight(&self, ephemeris: &impl Ephemeris, body: Body) -> CoreResult<Sighting> {
        self.sight_of(&|tt| ephemeris.barycentric_position_au(body, tt))
    }

    /// Wie [`ObserverFrame::sight`] für einen beliebigen Körper mit baryzentrischem Ort `position(tt)` [au].
    pub(crate) fn sight_of(&self, position: &dyn Fn((f64, f64)) -> CoreResult<V3>) -> CoreResult<Sighting> {
        let geometric = sub(position(self.tt)?, self.obs_bary);
        let mut tau_days = norm(geometric) / C_AU_PER_DAY;
        let mut u = geometric;
        for _ in 0..4 {
            let target = position((self.tt.0, self.tt.1 - tau_days))?;
            u = sub(target, self.obs_bary);
            let next = norm(u) / C_AU_PER_DAY;
            let converged = (next - tau_days).abs() < 1e-11; // < 1 µs Lichtlaufzeit
            tau_days = next;
            if converged {
                break;
            }
        }
        let v_c = scale(self.obs_vel, 1.0 / C_AU_PER_DAY);
        let bm1 = (1.0 - norm(v_c).powi(2)).sqrt();
        let apparent = sofars::astro::ab(&unit(u), &v_c, self.sun_observer_au, bm1);
        Ok(Sighting {
            apparent,
            geometric: unit(geometric),
            distance_au: norm(u),
            astrometric: unit(u),
        })
    }

    /// Himmel→Erde-Matrix (GCRS → ITRS) zum Zeitpunkt des Rahmens.
    pub(crate) fn c2t(&self) -> [[f64; 3]; 3] {
        self.c2t
    }

    /// Baryzentrische Geschwindigkeit des Beobachters [au/d].
    pub(crate) fn obs_vel(&self) -> V3 {
        self.obs_vel
    }

    /// Abstand Sonne–Beobachter [au].
    pub(crate) fn sun_observer_au(&self) -> f64 {
        self.sun_observer_au
    }

    /// Azimut und Elevation einer GCRS-Richtung (nur topozentrischer Rahmen sinnvoll).
    pub(crate) fn horizontal(&self, direction: V3) -> (Angle, Angle) {
        let d = mul(&self.c2t, direction);
        let enu = ecef_delta_to_enu(
            Ecef {
                x: d[0],
                y: d[1],
                z: d[2],
            },
            self.lat,
            self.lon,
        );
        (enu.azimuth(), enu.elevation())
    }

    /// Rektaszension/Deklination bezüglich wahrem Äquator und Äquinoktium des Datums.
    pub(crate) fn of_date(&self, direction: V3) -> (Angle, Angle) {
        let tod = mul(&sofars::pnp::pnm06a(self.tt.0, self.tt.1), direction);
        (
            Angle::from_radians(tod[1].atan2(tod[0])).normalized_positive(),
            Angle::from_radians(tod[2].clamp(-1.0, 1.0).asin()),
        )
    }

    /// Ekliptikale Länge/Breite bezüglich mittlerer Ekliptik und Äquinoktium des Datums (IAU 2006).
    pub(crate) fn ecliptic(&self, direction: V3) -> (Angle, Angle) {
        let e = mul(&sofars::coords::ecm06(self.tt.0, self.tt.1), direction);
        (
            Angle::from_radians(e[1].atan2(e[0])).normalized_positive(),
            Angle::from_radians(e[2].clamp(-1.0, 1.0).asin()),
        )
    }
}

/// Berechnet die scheinbare topozentrische Position von Sonne oder Mond.
pub fn apparent_topocentric(
    ephemeris: &impl Ephemeris,
    body: Body,
    observer: &GeodeticPosition,
    instant: UtcInstant,
    eop: EarthOrientation,
) -> CoreResult<CalculationResult<TopocentricPosition>> {
    let mut warnings = Vec::new();
    let frame = ObserverFrame::topocentric(ephemeris, observer, instant, eop, &mut warnings)?;
    let sight = frame.sight(ephemeris, body)?;
    let (azimuth, elevation_airless) = frame.horizontal(sight.apparent);
    let (azimuth_geometric, elevation_geometric) = frame.horizontal(sight.geometric);
    let (ra, dec) = frame.of_date(sight.apparent);

    let distance_m = sight.distance_au * AU_M;
    warnings.push(Warning::new(
        WarningCode::NoRefraction,
        "Elevation ohne atmosphärische Refraktion («airless»).",
    ));

    let bound = crate::planets::direction_bound_arcsec(body);
    let ut1_known = eop.ut1_minus_utc_s.is_some();
    let (period, period_text, test) = if body.is_planet() {
        (crate::planets::VALIDATED_JD_TT, "1972–2100", "P4-01")
    } else {
        (VALIDATED_JD_TT, "2000–2040", "T-03")
    };
    let validated = (period.0..period.1).contains(&frame.jd_tt);
    if !validated {
        warnings.push(Warning::new(
            WarningCode::ApproximateModel,
            format!("Zeitpunkt ausserhalb des durch Referenztests belegten Zeitraums {period_text}; Genauigkeit nicht nachgewiesen."),
        ));
    }
    let total_bound = if ut1_known {
        bound
    } else {
        bound + UT1_UNKNOWN_BOUND_ARCSEC
    };
    let note = format!(
        "Richtungsfehler gegen JPL DE441 im Test {test} ≤ {bound}″ (Ephemeride, {period_text}){}. \
         Refraktion nicht enthalten: in Horizontnähe Abweichungen von mehreren Bogenminuten möglich.",
        if ut1_known {
            ""
        } else {
            " zuzüglich Azimutanteil aus unbekanntem UT1−UTC"
        }
    );
    let uncertainty = if validated {
        Uncertainty::bounded(total_bound, "arcsec", &note)
    } else {
        Uncertainty {
            status: UncertaintyStatus::Estimated,
            magnitude: Some(total_bound),
            unit: Some("arcsec".into()),
            note: format!("Nicht belegt (ausserhalb {period_text}); Wert aus dem belegten Zeitraum übernommen. {note}"),
        }
    };
    Ok(CalculationResult {
        schema_version: CALCULATION_RESULT_SCHEMA_VERSION,
        value: TopocentricPosition {
            body,
            azimuth,
            elevation_airless,
            azimuth_geometric,
            elevation_geometric,
            right_ascension_of_date: ra,
            declination_of_date: dec,
            distance_m,
            angular_diameter: Angle::from_radians(2.0 * (body.mean_radius_m() / distance_m).asin()),
        },
        units: units_map(&[
            ("azimuth", "rad"),
            ("elevationAirless", "rad"),
            ("azimuthGeometric", "rad"),
            ("elevationGeometric", "rad"),
            ("rightAscensionOfDate", "rad"),
            ("declinationOfDate", "rad"),
            ("distanceM", "m"),
            ("angularDiameter", "rad"),
        ]),
        method: MethodInfo {
            id: "astro.topocentric.sofa.v1".into(),
            description: "Lichtlaufzeit, Aberration, IAU 2006/2000A, Erdrotation (c2t06a); ohne Refraktion".into(),
            implementation_version: IMPLEMENTATION_VERSION.into(),
        },
        sources: vec![
            DataSourceRef {
                id: ephemeris.source_id().into(),
                version: ephemeris.version().into(),
            },
            DataSourceRef {
                id: "iers-leap-seconds".into(),
                version: pp_core::time::leap_seconds::table_version(),
            },
        ],
        uncertainty,
        warnings,
        calculated_at: None,
    })
}

/// Ellipsoidische Höhe des Beobachters; physikalische Höhen werden mit Warnung als Näherung
/// verwendet (Geoidundulation in Europa < 100 m → Parallaxeneinfluss Mond < 0,06″).
pub(crate) fn observer_height(observer: &GeodeticPosition, warnings: &mut Vec<Warning>) -> CoreResult<f64> {
    match observer.height.reference {
        VerticalReference::EllipsoidWgs84 => Ok(observer.height.meters),
        VerticalReference::EllipsoidBessel1841 => Err(CoreError::HeightReferenceMismatch {
            reference: VerticalReference::EllipsoidBessel1841.as_str(),
            reason: "Beobachter muss im WGS84-Bezug angegeben sein",
        }),
        other => {
            let (lat, lon) = (
                observer.latitude().radians().to_degrees(),
                observer.longitude().radians().to_degrees(),
            );
            if pp_core::geoid::is_transformed(other, lat, lon) {
                return Ok(observer.height.meters + pp_core::geoid::geoid_offset_m(other, lat, lon));
            }
            if other == VerticalReference::Unknown {
                warnings.push(Warning::new(
                    WarningCode::UnknownHeightReference,
                    "Höhenbezug unbekannt.",
                ));
            }
            warnings.push(Warning::new(
                WarningCode::HeightNotTransformed,
                "Höhe ohne Geoidmodell als ellipsoidische Höhe verwendet (Einfluss auf die Mondrichtung < 0,06″).",
            ));
            Ok(observer.height.meters)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SofaEphemeris;
    use pp_core::coords::Height;

    fn bern(reference: VerticalReference) -> GeodeticPosition {
        GeodeticPosition::from_degrees(46.948, 7.4474, Height::new(600.0, reference).expect("h")).expect("pos")
    }

    fn at(iso: &str) -> UtcInstant {
        UtcInstant::parse_iso8601(iso).expect("utc")
    }

    #[test]
    fn warnings_and_uncertainty_without_eop() {
        let r = apparent_topocentric(
            &SofaEphemeris,
            Body::Moon,
            &bern(VerticalReference::EllipsoidWgs84),
            at("2024-04-08T18:00:00Z"),
            EarthOrientation::default(),
        )
        .expect("ok");
        let codes: Vec<_> = r.warnings.iter().map(|w| w.code).collect();
        assert!(codes.contains(&WarningCode::Ut1Assumed));
        assert!(codes.contains(&WarningCode::PolarMotionIgnored));
        assert!(codes.contains(&WarningCode::NoRefraction));
        assert_eq!(r.uncertainty.status, UncertaintyStatus::Bounded);
        assert_eq!(
            r.uncertainty.magnitude,
            Some(DIRECTION_BOUND_ARCSEC_MOON + UT1_UNKNOWN_BOUND_ARCSEC)
        );
    }

    #[test]
    fn known_ut1_removes_warning_and_tightens_bound() {
        let eop = EarthOrientation {
            ut1_minus_utc_s: Some(0.0),
            polar_motion_rad: Some((0.0, 0.0)),
        };
        let r = apparent_topocentric(
            &SofaEphemeris,
            Body::Sun,
            &bern(VerticalReference::EllipsoidWgs84),
            at("2024-04-08T18:00:00Z"),
            eop,
        )
        .expect("ok");
        assert!(!r.warnings.iter().any(|w| w.code == WarningCode::Ut1Assumed));
        assert_eq!(r.uncertainty.magnitude, Some(DIRECTION_BOUND_ARCSEC_SUN));
    }

    #[test]
    fn outside_validated_period_is_estimated() {
        let r = apparent_topocentric(
            &SofaEphemeris,
            Body::Moon,
            &bern(VerticalReference::EllipsoidWgs84),
            at("2080-01-01T00:00:00Z"),
            EarthOrientation::default(),
        )
        .expect("ok");
        assert_eq!(r.uncertainty.status, UncertaintyStatus::Estimated);
        assert!(r.warnings.iter().any(|w| w.code == WarningCode::ApproximateModel));
    }

    #[test]
    fn outside_ephemeris_range_is_error() {
        let e = apparent_topocentric(
            &SofaEphemeris,
            Body::Moon,
            &bern(VerticalReference::EllipsoidWgs84),
            at("2150-01-01T00:00:00Z"),
            EarthOrientation::default(),
        )
        .unwrap_err();
        assert_eq!(e.code(), "E_EPHEMERIS_UNAVAILABLE");
    }

    #[test]
    fn height_reference_handling() {
        let t = at("2024-04-08T18:00:00Z");
        let eop = EarthOrientation::default();
        // LN02 wird in der Schweiz mit CHGeo2004 umgerechnet (ADR-0059): keine Warnung. Ausserhalb des Gitters bleibt sie.
        let ln02 =
            apparent_topocentric(&SofaEphemeris, Body::Moon, &bern(VerticalReference::Ln02), t, eop).expect("ok");
        assert!(!ln02
            .warnings
            .iter()
            .any(|w| w.code == WarningCode::HeightNotTransformed));
        let paris =
            GeodeticPosition::from_degrees(48.85, 2.35, Height::new(100.0, VerticalReference::Ln02).expect("h"))
                .expect("pos");
        let outside = apparent_topocentric(&SofaEphemeris, Body::Moon, &paris, t, eop).expect("ok");
        assert!(outside
            .warnings
            .iter()
            .any(|w| w.code == WarningCode::HeightNotTransformed));
        let bessel = apparent_topocentric(
            &SofaEphemeris,
            Body::Moon,
            &bern(VerticalReference::EllipsoidBessel1841),
            t,
            eop,
        );
        assert_eq!(bessel.unwrap_err().code(), "E_HEIGHT_REFERENCE_MISMATCH");
    }

    #[test]
    fn deterministic() {
        let t = at("2027-09-15T20:15:00Z");
        let eop = EarthOrientation::default();
        let a = apparent_topocentric(
            &SofaEphemeris,
            Body::Moon,
            &bern(VerticalReference::EllipsoidWgs84),
            t,
            eop,
        )
        .expect("ok");
        let b = apparent_topocentric(
            &SofaEphemeris,
            Body::Moon,
            &bern(VerticalReference::EllipsoidWgs84),
            t,
            eop,
        )
        .expect("ok");
        assert_eq!(a, b);
    }
}
