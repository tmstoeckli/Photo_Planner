//! Referenzellipsoide. Konstanten mit Quellenangabe im Datenregister (`geodetic-constants`).

/// Rotationsellipsoid, definiert durch grosse Halbachse und inverse Abplattung.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ellipsoid {
    /// Bezeichnung.
    pub name: &'static str,
    /// Grosse Halbachse a [m].
    pub a: f64,
    /// Inverse Abplattung 1/f.
    pub inverse_flattening: f64,
}

impl Ellipsoid {
    /// Abplattung f.
    pub fn flattening(&self) -> f64 {
        1.0 / self.inverse_flattening
    }

    /// Kleine Halbachse b [m].
    pub fn b(&self) -> f64 {
        self.a * (1.0 - self.flattening())
    }

    /// Erste numerische Exzentrizität im Quadrat e² = 2f − f².
    pub fn e2(&self) -> f64 {
        let f = self.flattening();
        2.0 * f - f * f
    }

    /// Querkrümmungsradius N(φ) [m].
    pub fn prime_vertical_radius(&self, latitude_rad: f64) -> f64 {
        let s = latitude_rad.sin();
        self.a / (1.0 - self.e2() * s * s).sqrt()
    }
}

/// WGS84 (NIMA TR8350.2): a = 6 378 137 m, 1/f = 298,257223563.
pub const WGS84: Ellipsoid = Ellipsoid {
    name: "WGS84",
    a: 6_378_137.0,
    inverse_flattening: 298.257_223_563,
};

/// GRS80 (Moritz 1980), Basis von ETRS89/CHTRS95: a = 6 378 137 m, 1/f = 298,257222101.
pub const GRS80: Ellipsoid = Ellipsoid {
    name: "GRS80",
    a: 6_378_137.0,
    inverse_flattening: 298.257_222_101,
};

/// Bessel 1841, Ellipsoid von CH1903/CH1903+: a = 6 377 397,155 m, 1/f = 299,1528128.
pub const BESSEL_1841: Ellipsoid = Ellipsoid {
    name: "Bessel 1841",
    a: 6_377_397.155,
    inverse_flattening: 299.152_812_8,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wgs84_semi_minor_axis() {
        // b(WGS84) = 6 356 752,314245 m (NIMA TR8350.2)
        assert!((WGS84.b() - 6_356_752.314_245).abs() < 1e-5);
    }

    #[test]
    fn bessel_eccentricity() {
        // e²(Bessel) = 0,006674372230614 (swisstopo)
        assert!((BESSEL_1841.e2() - 0.006_674_372_230_614).abs() < 1e-11);
    }
}
