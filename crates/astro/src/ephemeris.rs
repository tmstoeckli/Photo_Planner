//! Ephemeriden-Port und SOFA-Adapter (ADR-0007).
//!
//! Der Port trennt die Fachlogik von der konkreten Ephemeride. Ein späterer Adapter
//! (z. B. JPL DE440 über SPICE-Kernel) kann [`SofaEphemeris`] ersetzen, ohne dass sich
//! [`crate::topocentric`] ändert.

use crate::vector::{add, V3};
use pp_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

/// Unterstützte Himmelskörper.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Body {
    /// Sonne.
    Sun,
    /// Mond.
    Moon,
}

impl Body {
    /// Stabiler Bezeichner.
    pub fn as_str(self) -> &'static str {
        match self {
            Body::Sun => "sun",
            Body::Moon => "moon",
        }
    }

    /// Mittlerer Radius [m] für den scheinbaren Durchmesser.
    /// Sonne: IAU 2015 B3 nominal 695 700 km; Mond: IAU-WGCCRE-Mittelradius 1737,4 km.
    pub fn mean_radius_m(self) -> f64 {
        match self {
            Body::Sun => 695_700_000.0,
            Body::Moon => 1_737_400.0,
        }
    }
}

/// Baryzentrischer Zustand der Erde (BCRS-Achsen).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EarthState {
    /// Baryzentrische Position [au].
    pub barycentric_position_au: V3,
    /// Baryzentrische Geschwindigkeit [au/d].
    pub barycentric_velocity_au_per_day: V3,
    /// Heliozentrische Position [au].
    pub heliocentric_position_au: V3,
}

/// Port für Ephemeriden. Zeitargument: TT als zweiteiliges Julianisches Datum
/// (Unterschied TT/TDB ≤ 1,7 ms, für Sonne/Mond vernachlässigbar).
pub trait Ephemeris {
    /// Registereintrag (Daten- und Lizenzregister).
    fn source_id(&self) -> &'static str;
    /// Version der Ephemeride.
    fn version(&self) -> &'static str;
    /// Erdzustand zur Zeit `tt`.
    fn earth(&self, tt: (f64, f64)) -> CoreResult<EarthState>;
    /// Baryzentrische Position des Körpers [au] zur Zeit `tt`.
    fn barycentric_position_au(&self, body: Body, tt: (f64, f64)) -> CoreResult<V3>;
}

/// Ephemeride aus den IAU-SOFA-Routinen `moon98` (Mond, Meeus/ELP-basiert) und `epv00`
/// (Erde, vereinfachte VSOP2000-Lösung). Gültig 1900–2100 (Grenze von `epv00`).
#[derive(Debug, Clone, Copy, Default)]
pub struct SofaEphemeris;

impl SofaEphemeris {
    /// Gültigkeitsbereich als Julianisches Datum (1900-01-01 bis 2100-12-31).
    pub const VALID_JD: (f64, f64) = (2_415_020.5, 2_488_069.5);
}

impl Ephemeris for SofaEphemeris {
    fn source_id(&self) -> &'static str {
        "sofa-ephemerides"
    }

    fn version(&self) -> &'static str {
        "sofars 0.6.3 (IAU SOFA moon98/epv00)"
    }

    fn earth(&self, tt: (f64, f64)) -> CoreResult<EarthState> {
        let jd = tt.0 + tt.1;
        if !(Self::VALID_JD.0..=Self::VALID_JD.1).contains(&jd) {
            return Err(CoreError::EphemerisUnavailable {
                body: "earth",
                reason: "ausserhalb 1900–2100 (epv00)",
            });
        }
        let (pvh, pvb) = sofars::eph::epv00(tt.0, tt.1).ok_or(CoreError::EphemerisUnavailable {
            body: "earth",
            reason: "epv00 meldet ungültiges Datum",
        })?;
        Ok(EarthState {
            barycentric_position_au: pvb[0],
            barycentric_velocity_au_per_day: pvb[1],
            heliocentric_position_au: pvh[0],
        })
    }

    fn barycentric_position_au(&self, body: Body, tt: (f64, f64)) -> CoreResult<V3> {
        let earth = self.earth(tt)?;
        Ok(match body {
            // Sonne baryzentrisch = Erde baryzentrisch − Erde heliozentrisch
            Body::Sun => crate::vector::sub(earth.barycentric_position_au, earth.heliocentric_position_au),
            // moon98 liefert geozentrisch im GCRS (Achsen wie BCRS)
            Body::Moon => add(earth.barycentric_position_au, sofars::eph::moon98(tt.0, tt.1)[0]),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_dates_outside_validity() {
        let e = SofaEphemeris;
        assert_eq!(
            e.earth((2_400_000.5, 0.0)).unwrap_err().code(),
            "E_EPHEMERIS_UNAVAILABLE"
        );
        assert_eq!(
            e.barycentric_position_au(Body::Moon, (2_500_000.5, 0.0))
                .unwrap_err()
                .code(),
            "E_EPHEMERIS_UNAVAILABLE"
        );
    }

    #[test]
    fn sun_earth_distance_plausible() {
        let e = SofaEphemeris.earth((2_451_545.0, 0.0)).expect("gültig");
        let r = crate::vector::norm(e.heliocentric_position_au);
        assert!((0.983..1.017).contains(&r), "Abstand {r} au");
    }
}
