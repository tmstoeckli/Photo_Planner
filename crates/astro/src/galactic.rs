//! Galaktische Koordinaten (IAU 1958 in der Hipparcos-Realisierung, SOFA `g2icrs`/`icrs2g`) und das galaktische
//! Zentrum für die schematische Milchstrasse (AST-004, ADR-0020).

/// Sgr A\* (Radioquelle im galaktischen Zentrum), ICRS: 17h45m40,0409s, −29°00′28,118″ (Reid & Brunthaler 2004).
pub const SGR_A_STAR_RA_DEG: f64 = 266.416_837_083;
/// Deklination von Sgr A\* [°], ICRS.
pub const SGR_A_STAR_DEC_DEG: f64 = -29.007_810_556;
/// Halbe Breite des schematischen Milchstrassenbands [°] (galaktische Breite ±10°).
pub const BAND_HALF_WIDTH_DEG: f64 = 10.0;

/// Galaktische Länge/Breite [°] → ICRS Rektaszension/Deklination [rad].
pub fn galactic_to_icrs(l_deg: f64, b_deg: f64) -> (f64, f64) {
    sofars::coords::g2icrs(l_deg.to_radians(), b_deg.to_radians())
}

/// ICRS Rektaszension/Deklination [rad] → galaktische Länge (0…360°) und Breite [°].
pub fn icrs_to_galactic(ra_rad: f64, dec_rad: f64) -> (f64, f64) {
    let (l, b) = sofars::coords::icrs2g(ra_rad, dec_rad);
    (l.to_degrees().rem_euclid(360.0), b.to_degrees())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Referenzwerte: Hipparcos-Katalog Bd. 1, Abschnitt 1.5.3 (Pole und Ursprung der galaktischen Koordinaten, ICRS).
    #[test]
    fn galactic_pole_and_origin_match_hipparcos_definition() {
        let (ra, dec) = galactic_to_icrs(0.0, 90.0);
        assert!((ra.to_degrees() - 192.859_48).abs() < 1e-4, "{}", ra.to_degrees());
        assert!((dec.to_degrees() - 27.128_25).abs() < 1e-4, "{}", dec.to_degrees());
        let (ra, dec) = galactic_to_icrs(0.0, 0.0);
        assert!((ra.to_degrees() - 266.404_99).abs() < 1e-4, "{}", ra.to_degrees());
        assert!((dec.to_degrees() + 28.936_17).abs() < 1e-4, "{}", dec.to_degrees());
        // Nordpol des Himmels liegt bei l = 122,93192°.
        let (l, _) = icrs_to_galactic(0.0, std::f64::consts::FRAC_PI_2);
        assert!((l - 122.931_92).abs() < 1e-4, "{l}");
    }

    #[test]
    fn sgr_a_star_lies_near_the_galactic_centre() {
        let (l, b) = icrs_to_galactic(SGR_A_STAR_RA_DEG.to_radians(), SGR_A_STAR_DEC_DEG.to_radians());
        // Sgr A*: l = 359,9442°, b = −0,0462°.
        assert!((l - 359.944).abs() < 0.002, "{l}");
        assert!((b + 0.046).abs() < 0.002, "{b}");
    }

    #[test]
    fn roundtrip() {
        for (l, b) in [(10.0, 5.0), (200.0, -45.0), (359.0, 80.0)] {
            let (ra, dec) = galactic_to_icrs(l, b);
            let (l2, b2) = icrs_to_galactic(ra, dec);
            assert!((l2 - l).abs() < 1e-9 && (b2 - b).abs() < 1e-9);
        }
    }
}
