//! Scheinbare topozentrische Örter von Sternen und festen Himmelsrichtungen (AST-005, ADR-0019).
//!
//! Rechenweg je Stern (Vektoren in ICRS/GCRS-Achsen):
//! 1. Katalogort zur Katalogepoche, Eigenbewegung linear in der Tangentialebene bis zum Datum (TT, julianische
//!    Jahre). Der Fehler der linearen Fortschreibung ist für |μ|·Δt < 10″ kleiner als 0,001″.
//! 2. Aberration (`ab`, mit relativistischer Normierung) mit der baryzentrischen Beobachtergeschwindigkeit.
//! 3. Himmel→Erde-Matrix `c2t06a` (Präzession, Nutation, Erdrotation, Polbewegung), lokales ENU.
//!
//! Vernachlässigt (dokumentiert, ADR-0019): jährliche Parallaxe (höchstens 0,77″ bei α Centauri),
//! Lichtablenkung an der Sonne (1,75″ am Sonnenrand, 0,004″ bei 90° Abstand), Radialgeschwindigkeit.
//! Ohne Refraktion («airless»); die Refraktion wendet der Sucher mit dem gewählten Modell an.

use crate::ephemeris::Ephemeris;
use crate::topocentric::{EarthOrientation, ObserverFrame, C_AU_PER_DAY};
use crate::vector::{norm, scale, unit, V3};
use pp_core::coords::GeodeticPosition;
use pp_core::provenance::Warning;
use pp_core::time::UtcInstant;
use pp_core::units::Angle;
use pp_core::CoreResult;

/// Millibogensekunde in Radiant.
pub const MAS_TO_RAD: f64 = std::f64::consts::PI / (180.0 * 3600.0 * 1000.0);
/// Epoche des Hipparcos-Katalogs (J1991.25, TT).
pub const HIPPARCOS_EPOCH_JYEAR: f64 = 1991.25;
/// Nachgewiesene Schranke des Richtungsfehlers gegen SOFA `atco13` (ohne Refraktion), siehe Test
/// `stars_match_sofa_atco13`: Parallaxe und Lichtablenkung sind die grössten vernachlässigten Anteile.
pub const DIRECTION_BOUND_ARCSEC_STARS: f64 = 1.0;

const J2000_JD: f64 = 2_451_545.0;

/// Stern mit Katalogort und Eigenbewegung (ICRS).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CatalogStar {
    /// Rektaszension zur Katalogepoche [rad].
    pub ra_rad: f64,
    /// Deklination zur Katalogepoche [rad].
    pub dec_rad: f64,
    /// Eigenbewegung μ_α·cos δ [rad/Jahr].
    pub pm_ra_cos_dec_rad_per_year: f64,
    /// Eigenbewegung μ_δ [rad/Jahr].
    pub pm_dec_rad_per_year: f64,
    /// Katalogepoche [julianisches Jahr, TT].
    pub epoch_jyear: f64,
}

/// Einheitsvektor zu Rektaszension und Deklination.
pub fn direction(ra_rad: f64, dec_rad: f64) -> V3 {
    let (sa, ca) = ra_rad.sin_cos();
    let (sd, cd) = dec_rad.sin_cos();
    [cd * ca, cd * sa, sd]
}

/// Rektaszension [0, 2π) und Deklination eines Vektors.
pub fn ra_dec(v: V3) -> (f64, f64) {
    let u = unit(v);
    (
        u[1].atan2(u[0]).rem_euclid(std::f64::consts::TAU),
        u[2].clamp(-1.0, 1.0).asin(),
    )
}

impl CatalogStar {
    /// Richtung (ICRS, ohne Aberration) zur Epoche `jyear`.
    pub fn direction_at(&self, jyear: f64) -> V3 {
        let p = direction(self.ra_rad, self.dec_rad);
        let dt = jyear - self.epoch_jyear;
        if dt == 0.0 || (self.pm_ra_cos_dec_rad_per_year == 0.0 && self.pm_dec_rad_per_year == 0.0) {
            return p;
        }
        let (sa, ca) = self.ra_rad.sin_cos();
        let (sd, cd) = self.dec_rad.sin_cos();
        let e_ra = [-sa, ca, 0.0];
        let e_dec = [-sd * ca, -sd * sa, cd];
        let a = self.pm_ra_cos_dec_rad_per_year * dt;
        let d = self.pm_dec_rad_per_year * dt;
        unit([
            p[0] + a * e_ra[0] + d * e_dec[0],
            p[1] + a * e_ra[1] + d * e_dec[1],
            p[2] + a * e_ra[2] + d * e_dec[2],
        ])
    }
}

/// Beobachtungsrahmen für viele Sterne zum selben Zeitpunkt.
pub struct StarFrame {
    frame: ObserverFrame,
    jyear: f64,
    v_c: V3,
    bm1: f64,
    sun_observer_au: f64,
}

impl StarFrame {
    /// Rahmen für einen Beobachter auf der Erde. Liefert die Warnungen zu UT1, Polbewegung und Höhe.
    pub fn topocentric(
        ephemeris: &impl Ephemeris,
        observer: &GeodeticPosition,
        instant: UtcInstant,
        eop: EarthOrientation,
    ) -> CoreResult<(Self, Vec<Warning>)> {
        let mut warnings = Vec::new();
        let frame = ObserverFrame::topocentric(ephemeris, observer, instant, eop, &mut warnings)?;
        let v_c = scale(frame.obs_vel(), 1.0 / C_AU_PER_DAY);
        let bm1 = (1.0 - norm(v_c).powi(2)).sqrt();
        let jyear = 2000.0 + (frame.jd_tt - J2000_JD) / 365.25;
        let sun_observer_au = frame.sun_observer_au();
        Ok((
            StarFrame {
                frame,
                jyear,
                v_c,
                bm1,
                sun_observer_au,
            },
            warnings,
        ))
    }

    /// Datum als julianisches Jahr (TT).
    pub fn jyear(&self) -> f64 {
        self.jyear
    }

    /// Scheinbare Richtung (mit Aberration) einer ICRS-Richtung, GCRS-Achsen.
    fn apparent(&self, icrs: V3) -> V3 {
        sofars::astro::ab(&icrs, &self.v_c, self.sun_observer_au, self.bm1)
    }

    /// Azimut (von Nord über Ost) und Elevation ohne Refraktion eines Sterns.
    pub fn horizontal(&self, star: &CatalogStar) -> (Angle, Angle) {
        self.frame.horizontal(self.apparent(star.direction_at(self.jyear)))
    }

    /// Wie [`StarFrame::horizontal`] für eine feste ICRS/J2000-Richtung (Sternbildlinien, Grenzen).
    pub fn horizontal_fixed(&self, ra_rad: f64, dec_rad: f64) -> (Angle, Angle) {
        self.frame.horizontal(self.apparent(direction(ra_rad, dec_rad)))
    }

    /// Rektaszension/Deklination des Datums (wahrer Äquator und Äquinoktium) eines Sterns, scheinbar.
    pub fn of_date(&self, star: &CatalogStar) -> (Angle, Angle) {
        self.frame.of_date(self.apparent(star.direction_at(self.jyear)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ephemeris::SofaEphemeris;
    use pp_core::coords::{Height, VerticalReference};

    const ARCSEC: f64 = std::f64::consts::PI / (180.0 * 3600.0);

    /// Hellste Sterne mit Hipparcos-Werten (J1991.25), auf J2000 umgerechnet durch die Funktion selbst
    /// (siehe `proper_motion_matches_sofa_starpm`); Werte: RA°, Dec°, μα* mas/a, μδ mas/a, Parallaxe mas.
    const STARS: &[(&str, f64, f64, f64, f64, f64)] = &[
        ("Sirius", 101.287_155_33, -16.716_115_86, -546.01, -1223.08, 379.21),
        ("Arktur", 213.915_300_29, 19.182_409_16, -1093.45, -1999.40, 88.85),
        ("Wega", 279.234_734_79, 38.783_688_96, 201.02, 287.46, 128.93),
        ("Polaris", 37.954_560_67, 89.264_108_97, 44.22, -11.74, 7.56),
        (
            "Rigil Kentaurus",
            219.920_410_83,
            -60.835_147_36,
            -3678.19,
            481.84,
            742.12,
        ),
        ("Beteigeuze", 88.792_939_63, 7.407_063_99, 27.33, 10.86, 7.63),
        ("Achernar", 24.428_522_83, -57.236_752_81, 88.02, -40.08, 22.68),
    ];

    fn star(ra: f64, dec: f64, pmra: f64, pmde: f64) -> CatalogStar {
        CatalogStar {
            ra_rad: ra.to_radians(),
            dec_rad: dec.to_radians(),
            pm_ra_cos_dec_rad_per_year: pmra * MAS_TO_RAD,
            pm_dec_rad_per_year: pmde * MAS_TO_RAD,
            epoch_jyear: HIPPARCOS_EPOCH_JYEAR,
        }
    }

    fn sep(a: (f64, f64), b: (f64, f64)) -> f64 {
        // a, b: (Azimut, Elevation) [rad]
        let va = [a.1.cos() * a.0.cos(), a.1.cos() * a.0.sin(), a.1.sin()];
        let vb = [b.1.cos() * b.0.cos(), b.1.cos() * b.0.sin(), b.1.sin()];
        let c = crate::vector::cross(va, vb);
        norm(c).atan2(va[0] * vb[0] + va[1] * vb[1] + va[2] * vb[2])
    }

    /// Eigenbewegung: lineare Fortschreibung gegen SOFA `starpm` (strenge Raumbewegung mit Parallaxe, ohne
    /// Radialgeschwindigkeit); Abweichung durch Perspektive über ±100 Jahre klein.
    #[test]
    fn proper_motion_matches_sofa_starpm() {
        for &(name, ra, dec, pmra, pmde, plx) in STARS {
            let s = star(ra, dec, pmra, pmde);
            for jyear in [1950.0, 2000.0, 2026.96, 2100.0] {
                let mine = ra_dec(s.direction_at(jyear));
                // starpm erwartet dα/dt (nicht ·cos δ), Epochen als JD (TDB ≈ TT).
                let ep1 = J2000_JD + (HIPPARCOS_EPOCH_JYEAR - 2000.0) * 365.25;
                let ep2 = J2000_JD + (jyear - 2000.0) * 365.25;
                let ([ra2, dec2, ..], _) = sofars::astro::starpm(
                    s.ra_rad,
                    s.dec_rad,
                    s.pm_ra_cos_dec_rad_per_year / s.dec_rad.cos(),
                    s.pm_dec_rad_per_year,
                    plx / 1000.0,
                    0.0,
                    J2000_JD,
                    ep1 - J2000_JD,
                    J2000_JD,
                    ep2 - J2000_JD,
                )
                .expect("starpm");
                let d = sep((mine.0, mine.1), (ra2, dec2));
                assert!(d < 0.05 * ARCSEC, "{name} {jyear}: {:.4}″", d / ARCSEC);
            }
        }
    }

    /// Scheinbarer Ort gegen SOFA `atco13` (ICRS → beobachtet, ohne Refraktion) an drei Orten und Daten.
    #[test]
    fn stars_match_sofa_atco13() {
        let places = [(46.7, 7.9, 1200.0), (-33.9, 18.4, 50.0), (64.1, -21.9, 30.0)];
        let times = ["2026-12-16T22:00:00Z", "2001-03-01T03:30:00Z", "2039-08-15T12:00:00Z"];
        let mut worst: f64 = 0.0;
        for &(lat, lon, h) in &places {
            let obs = GeodeticPosition::from_degrees(
                lat,
                lon,
                Height::new(h, VerticalReference::EllipsoidWgs84).expect("Höhe"),
            )
            .expect("Ort");
            for t in times {
                let instant = UtcInstant::parse_iso8601(t).expect("Zeit");
                let (frame, _) =
                    StarFrame::topocentric(&SofaEphemeris, &obs, instant, EarthOrientation::default()).expect("Rahmen");
                let jd_utc = pp_core::time::time_scales(instant, None)
                    .expect("Zeitskalen")
                    .value
                    .jd_utc;
                for &(name, ra, dec, pmra, pmde, _) in STARS {
                    let s = star(ra, dec, pmra, pmde);
                    let (az, el) = frame.horizontal(&s);
                    // atco13 rechnet ab J2000: Katalogort mit derselben Eigenbewegung auf J2000 bringen.
                    let (ra0, dec0) = ra_dec(s.direction_at(2000.0));
                    let (aob, zob, ..) = sofars::astro::atco13(
                        ra0,
                        dec0,
                        s.pm_ra_cos_dec_rad_per_year / dec0.cos(),
                        s.pm_dec_rad_per_year,
                        0.0,
                        0.0,
                        J2000_JD,
                        jd_utc - J2000_JD,
                        0.0,
                        lon.to_radians(),
                        lat.to_radians(),
                        h,
                        0.0,
                        0.0,
                        0.0,
                        0.0,
                        0.0,
                        0.55,
                    )
                    .expect("atco13");
                    let d = sep((az.radians(), el.radians()), (aob, std::f64::consts::FRAC_PI_2 - zob));
                    worst = worst.max(d);
                    assert!(
                        d < DIRECTION_BOUND_ARCSEC_STARS * ARCSEC,
                        "{name} {t} ({lat},{lon}): {:.3}″",
                        d / ARCSEC
                    );
                }
            }
        }
        // Ohne Parallaxe in beiden Rechnungen bleibt nur Lichtablenkung und Rundung: deutlich unter 1″.
        assert!(worst < 0.1 * ARCSEC, "grösste Abweichung {:.4}″", worst / ARCSEC);
    }
}
