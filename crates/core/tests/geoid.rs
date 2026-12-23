#![allow(missing_docs, clippy::unwrap_used)]

use pp_core::coords::VerticalReference::{Egm2008, EllipsoidWgs84, Lhn95, Ln02, Unknown};
use pp_core::geoid::{
    geoid_offset_m, is_transformed, swiss_undulation_m, undulation_m, CH_COLS, CH_EAST_DEG, CH_NORTH_DEG, CH_ROWS,
    CH_SOUTH_DEG, CH_WEST_DEG,
};

#[test]
fn known_places_have_the_expected_undulation() {
    // Plausibilität: in der Schweiz liegt das Geoid rund 45–52 m über dem Ellipsoid, bei Island um 65 m,
    // im östlichen Mittelmeer deutlich tiefer.
    let bern = undulation_m(46.951, 7.439).unwrap();
    assert!((45.0..52.0).contains(&bern), "{bern}");
    let iceland = undulation_m(64.15, -21.94).unwrap();
    assert!((60.0..72.0).contains(&iceland), "{iceland}");
    assert!(undulation_m(34.0, 28.0).unwrap() < 25.0);
}

#[test]
fn grid_points_and_interpolation_agree() {
    let (a, b) = (
        undulation_m(46.0, 8.0).unwrap(),
        undulation_m(46.0, 8.0 + 1.0 / 24.0).unwrap(),
    );
    let mid = undulation_m(46.0, 8.0 + 1.0 / 48.0).unwrap();
    assert!((mid - (a + b) / 2.0).abs() < 1e-9);
    assert!(undulation_m(72.0, 45.0).is_some() && undulation_m(34.0, -25.0).is_some());
    assert!(undulation_m(33.99, 8.0).is_none() && undulation_m(46.0, 45.01).is_none());
}

#[test]
fn only_geoid_based_heights_are_converted() {
    let n = undulation_m(46.6, 8.0).unwrap();
    assert_eq!(geoid_offset_m(Egm2008, 46.6, 8.0), n);
    assert_eq!(geoid_offset_m(EllipsoidWgs84, 46.6, 8.0), 0.0);
    assert_eq!(geoid_offset_m(Unknown, 46.6, 8.0), 0.0);
    assert!(is_transformed(Egm2008, 46.6, 8.0) && is_transformed(EllipsoidWgs84, 0.0, 0.0));
    assert!(!is_transformed(Unknown, 46.6, 8.0) && !is_transformed(Egm2008, 0.0, 0.0));
    // Kurz hinter dem Rand gilt der Randwert weiter, weit weg nichts.
    assert!((geoid_offset_m(Egm2008, 33.5, 8.0) - undulation_m(34.0, 8.0).unwrap()).abs() < 1e-9);
    assert_eq!(geoid_offset_m(Egm2008, 0.0, 0.0), 0.0);
}

/// Werte aus den Gittern `ch_swisstopo_chgeo2004_ETRS89_LN02.tif` und `…_LHN95.tif` (PROJ-CDN, 23.12.2026) an Gitterpunkten,
/// auf Zentimeter gerundet.
#[test]
fn chgeo2004_matches_the_source_grids_at_nodes() {
    // (Breite, Länge, LN02, LHN95): 0,5′-Knoten.
    let nodes = [
        (46.0, 8.0, 54.11, 53.70),
        (46.5, 7.5, 52.07, 51.77),
        (47.5, 9.0, 46.84, 46.95),
        (CH_SOUTH_DEG, CH_WEST_DEG, 49.46, 49.34),
        (CH_NORTH_DEG, CH_EAST_DEG, 46.56, 46.67),
    ];
    for (lat, lon, ln02, lhn95) in nodes {
        assert!(
            (swiss_undulation_m(Ln02, lat, lon).unwrap() - ln02).abs() < 1e-9,
            "LN02 {lat} {lon}"
        );
        assert!(
            (swiss_undulation_m(Lhn95, lat, lon).unwrap() - lhn95).abs() < 1e-9,
            "LHN95 {lat} {lon}"
        );
    }
    // Nächste Knoten bei Bern und Eiger (aus der Quelldatei gelesen): 48,946 → 48,95 und 52,782 → 52,78.
    let near = |lat: f64, lon: f64| {
        (
            swiss_undulation_m(Ln02, lat, lon).unwrap(),
            swiss_undulation_m(Lhn95, lat, lon).unwrap(),
        )
    };
    let bern = near(45.75 + 144.0 / 120.0, 5.85 + 191.0 / 120.0);
    assert!(
        (bern.0 - 48.95).abs() < 1e-9 && (bern.1 - 48.99).abs() < 1e-9,
        "{bern:?}"
    );
}

#[test]
fn swiss_heights_are_converted_inside_the_grid_only() {
    // Zwischen zwei Knoten wird bilinear interpoliert.
    let (a, b) = (
        swiss_undulation_m(Ln02, 46.0, 8.0).unwrap(),
        swiss_undulation_m(Ln02, 46.0, 8.0 + 1.0 / 120.0).unwrap(),
    );
    let mid = swiss_undulation_m(Ln02, 46.0, 8.0 + 1.0 / 240.0).unwrap();
    assert!((mid - (a + b) / 2.0).abs() < 1e-9);
    // Eiger: Höhe über dem Ellipsoid = Gebrauchshöhe + Wert (rund 52,8 m).
    let off = geoid_offset_m(Ln02, 46.577, 8.005);
    assert!((52.0..53.5).contains(&off), "{off}");
    assert_eq!(off, swiss_undulation_m(Ln02, 46.577, 8.005).unwrap());
    assert!(is_transformed(Ln02, 46.577, 8.005) && is_transformed(Lhn95, 46.577, 8.005));
    // Ausserhalb des Gitters: keine Umrechnung (Warnung bleibt), im Randstreifen gilt der Randwert weiter, weit weg nichts.
    assert!(swiss_undulation_m(Ln02, 48.0, 8.0).is_none() && swiss_undulation_m(Ln02, 46.0, 11.0).is_none());
    assert!(!is_transformed(Ln02, 48.0, 8.0) && !is_transformed(Lhn95, 50.0, 8.0));
    assert!((geoid_offset_m(Ln02, 48.0, 8.0) - swiss_undulation_m(Ln02, CH_NORTH_DEG, 8.0).unwrap()).abs() < 1e-9);
    assert_eq!(geoid_offset_m(Ln02, 51.0, 8.0), 0.0);
    assert_eq!(geoid_offset_m(Ln02, 46.0, 14.0), 0.0);
    // Für andere Bezüge gibt es kein Schweizer Gitter.
    assert!(
        swiss_undulation_m(Egm2008, 46.5, 8.0).is_none() && swiss_undulation_m(EllipsoidWgs84, 46.5, 8.0).is_none()
    );
}

/// Messung vom 23.12.2026: Die Näherung «LN02 = EGM2008» (ADR-0056) weicht in der Schweiz um höchstens 0,81 m ab (LHN95: 0,96 m).
#[test]
fn the_egm2008_approximation_for_swiss_heights_is_below_one_metre() {
    let (mut worst_ln02, mut worst_lhn95, mut cells) = (0.0_f64, 0.0_f64, 0_u32);
    for r in 0..CH_ROWS {
        for c in 0..CH_COLS {
            let (lat, lon) = (CH_SOUTH_DEG + r as f64 / 120.0, CH_WEST_DEG + c as f64 / 120.0);
            let n = undulation_m(lat, lon).unwrap();
            worst_ln02 = worst_ln02.max((swiss_undulation_m(Ln02, lat, lon).unwrap() - n).abs());
            worst_lhn95 = worst_lhn95.max((swiss_undulation_m(Lhn95, lat, lon).unwrap() - n).abs());
            cells += 1;
        }
    }
    assert_eq!(cells, 141_427);
    assert!((0.79..0.83).contains(&worst_ln02), "LN02 {worst_ln02}");
    assert!((0.94..0.98).contains(&worst_lhn95), "LHN95 {worst_lhn95}");
}
