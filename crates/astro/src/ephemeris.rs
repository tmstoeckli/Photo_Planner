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
    /// Merkur (seit P4 Etappe 1, AST-003).
    Mercury,
    /// Venus.
    Venus,
    /// Mars.
    Mars,
    /// Jupiter.
    Jupiter,
    /// Saturn.
    Saturn,
    /// Uranus.
    Uranus,
    /// Neptun.
    Neptune,
}

impl Body {
    /// Stabiler Bezeichner.
    pub fn as_str(self) -> &'static str {
        match self {
            Body::Sun => "sun",
            Body::Moon => "moon",
            Body::Mercury => "mercury",
            Body::Venus => "venus",
            Body::Mars => "mars",
            Body::Jupiter => "jupiter",
            Body::Saturn => "saturn",
            Body::Uranus => "uranus",
            Body::Neptune => "neptune",
        }
    }

    /// Deutscher Name.
    pub fn name_de(self) -> &'static str {
        match self {
            Body::Sun => "Sonne",
            Body::Moon => "Mond",
            Body::Mercury => "Merkur",
            Body::Venus => "Venus",
            Body::Mars => "Mars",
            Body::Jupiter => "Jupiter",
            Body::Saturn => "Saturn",
            Body::Uranus => "Uranus",
            Body::Neptune => "Neptun",
        }
    }

    /// Körper aus dem stabilen Bezeichner.
    pub fn parse(id: &str) -> Option<Body> {
        Body::ALL.into_iter().find(|b| b.as_str() == id)
    }

    /// Alle Körper.
    pub const ALL: [Body; 9] = [
        Body::Sun,
        Body::Moon,
        Body::Mercury,
        Body::Venus,
        Body::Mars,
        Body::Jupiter,
        Body::Saturn,
        Body::Uranus,
        Body::Neptune,
    ];

    /// Die sieben Planeten (ohne Erde) in der Reihenfolge des Sonnenabstands.
    pub const PLANETS: [Body; 7] = [
        Body::Mercury,
        Body::Venus,
        Body::Mars,
        Body::Jupiter,
        Body::Saturn,
        Body::Uranus,
        Body::Neptune,
    ];

    /// `true` für Merkur bis Neptun.
    pub fn is_planet(self) -> bool {
        !matches!(self, Body::Sun | Body::Moon)
    }

    /// Planetennummer in SOFA `plan94` (1 = Merkur … 8 = Neptun; 3 = Erde-Mond-Schwerpunkt wird nicht benutzt).
    fn plan94_index(self) -> Option<i32> {
        match self {
            Body::Sun | Body::Moon => None,
            Body::Mercury => Some(1),
            Body::Venus => Some(2),
            Body::Mars => Some(4),
            Body::Jupiter => Some(5),
            Body::Saturn => Some(6),
            Body::Uranus => Some(7),
            Body::Neptune => Some(8),
        }
    }

    /// Radius [m] für den scheinbaren Durchmesser.
    /// Sonne: IAU 2015 B3 nominal 695 700 km; Mond: IAU-WGCCRE-Mittelradius 1737,4 km.
    /// Planeten: Äquatorradius nach IAU WGCCRE 2015 (Archinal u. a. 2018), wie JPL Horizons «Ang-diam»
    /// (bei Jupiter und Saturn 1-bar-Niveau).
    pub fn mean_radius_m(self) -> f64 {
        match self {
            Body::Sun => 695_700_000.0,
            Body::Moon => 1_737_400.0,
            Body::Mercury => 2_440_530.0,
            Body::Venus => 6_051_800.0,
            Body::Mars => 3_396_190.0,
            Body::Jupiter => 71_492_000.0,
            Body::Saturn => 60_268_000.0,
            Body::Uranus => 25_559_000.0,
            Body::Neptune => 24_764_000.0,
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

/// Ephemeride aus den IAU-SOFA-Routinen `moon98` (Mond, Meeus/ELP-basiert), `epv00`
/// (Erde, vereinfachte VSOP2000-Lösung) und `plan94` (Planeten Merkur bis Neptun, Simon u. a. 1994; seit P4
/// Etappe 1). Gültig 1900–2100 (Grenze von `epv00`; `plan94` ist für 1000–3000 ausgelegt).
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
        "sofars 0.6.3 (IAU SOFA moon98/epv00/plan94)"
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
            planet => {
                let sun = crate::vector::sub(earth.barycentric_position_au, earth.heliocentric_position_au);
                add(sun, plan94_heliocentric_au(planet, tt)?)
            }
        })
    }
}

/// Heliozentrische Position eines Planeten [au] aus SOFA `plan94`, gedreht von mittlerem Äquator und
/// Äquinoktium J2000.0 in die Achsen des GCRS/BCRS (Rahmenversatz IAU 2006, `bp06`; ≈ 0,02″).
pub fn plan94_heliocentric_au(planet: Body, tt: (f64, f64)) -> CoreResult<V3> {
    let np = planet.plan94_index().ok_or(CoreError::EphemerisUnavailable {
        body: "planet",
        reason: "kein Planet",
    })?;
    let (pv, status) = sofars::eph::plan94(tt.0, tt.1, np).map_err(|_| CoreError::EphemerisUnavailable {
        body: "planet",
        reason: "plan94: ungültige Planetennummer",
    })?;
    if status == 2 {
        return Err(CoreError::EphemerisUnavailable {
            body: "planet",
            reason: "plan94: Kepler-Gleichung nicht konvergiert",
        });
    }
    Ok(crate::vector::mul_t(frame_bias(), pv[0]))
}

/// Rahmenversatz GCRS → mittleres J2000 (konstant).
fn frame_bias() -> &'static crate::vector::M3 {
    static RB: std::sync::OnceLock<crate::vector::M3> = std::sync::OnceLock::new();
    RB.get_or_init(|| sofars::pnp::bp06(2_451_545.0, 0.0).0)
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
