//! Panorama-Raster am Himmel (CAL-004, UC-02): Anzahl gegen die Formel, Umriss = Bildrand, lückenlose Abdeckung.
#![allow(missing_docs)]

use pp_calc::capture::grid_axis;
use pp_calc::sky_grid::{shooting_s, sky_grid, SkyExtent};
use pp_core::units::Angle;
use pp_photo::{CameraPointing, CameraRig, CameraRigV1};

fn rig(focal: f64, orientation: &str, distortion: &str) -> CameraRig {
    CameraRigV1::from_json(&format!(
        r#"{{"schemaVersion":1,"id":"9e4f0a2b-3c5d-4e6f-8a7b-2c3d4e5f6a01","label":"T","sensorWidthMm":35.7,
        "sensorHeightMm":23.8,"focalLengthMm":{focal},"cropMode":"FULL_SENSOR","orientation":"{orientation}","rollDeg":0,
        "distortionProfileId":null{distortion}}}"#
    ))
    .expect("Rig")
}

fn extent(a: f64, b: f64, lo: f64, hi: f64) -> SkyExtent {
    SkyExtent {
        azimuth_from_deg: a,
        azimuth_to_deg: b,
        elevation_from_deg: lo,
        elevation_to_deg: hi,
    }
}

/// Liegt die Richtung in einem der Bilder?
fn covered(r: &CameraRig, tiles: &[(f64, f64)], az: f64, el: f64) -> bool {
    let frame = r.active_frame();
    tiles.iter().any(|&(ta, te)| {
        let p = CameraPointing {
            azimuth: Angle::from_degrees(ta),
            elevation: Angle::from_degrees(te),
            roll: Angle::from_degrees(0.0),
        };
        p.project(&frame, Angle::from_degrees(az), Angle::from_degrees(el))
            .is_some_and(|q| q.u.abs() <= 1.0 + 1e-9 && q.v.abs() <= 1.0 + 1e-9)
    })
}

/// Waagrechte Zeile: Spalten und Zeilen wie die Formel des Panorama-Rechners (Bildwinkel aus 2·atan).
#[test]
fn horizontal_row_matches_the_calculator_formula() {
    let r = rig(24.0, "PORTRAIT", "");
    let g = sky_grid(&r, 0.3, extent(100.0, 220.0, -10.0, 10.0)).expect("Raster");
    let h = 2.0 * (23.8f64 / 2.0 / 24.0).atan().to_degrees();
    let v = 2.0 * (35.7f64 / 2.0 / 24.0).atan().to_degrees();
    assert!((g.frame_deg.0 - h).abs() < 1e-9 && (g.frame_deg.1 - v).abs() < 1e-9);
    assert_eq!(g.rows.len(), 1);
    assert!((g.rows[0].elevation_deg).abs() < 1e-12);
    assert!(
        (g.rows[0].effective_width_deg - h).abs() < 1e-9,
        "{}",
        g.rows[0].effective_width_deg
    );
    let (n, step) = grid_axis(120.0, h, 0.3, false);
    assert_eq!(g.rows[0].columns, n);
    assert!((g.rows[0].step_deg - step).abs() < 1e-9);
    // erste und letzte Spalte schliessen bündig an die Ränder des Ausschnitts an
    let first = &g.tiles[0];
    let last = g.tiles.last().expect("Bild");
    assert!((first.azimuth_deg - (100.0 + h / 2.0)).abs() < 1e-9);
    assert!((last.azimuth_deg - (220.0 - h / 2.0)).abs() < 1e-9);
    assert_eq!(
        g.tiles.iter().map(|t| t.index).collect::<Vec<_>>(),
        (1..=n).collect::<Vec<_>>()
    );
}

/// Geneigte Zeilen werden unten schmaler: mehr Spalten als in der waagrechten Zeile, Breite = 2·atan(b / (f·cos e + h·sin e)).
#[test]
fn tilted_rows_use_the_narrowest_width() {
    let r = rig(14.0, "PORTRAIT", "");
    let g = sky_grid(&r, 0.25, extent(0.0, 180.0, -5.0, 80.0)).expect("Raster");
    for row in &g.rows {
        assert!(row.effective_width_deg > 0.0 && row.step_deg.is_finite());
        let e = row.elevation_deg.to_radians();
        let expect = 2.0
            * (23.8f64 / 2.0)
                .atan2(14.0 * e.cos() + 35.7 / 2.0 * e.sin().abs())
                .to_degrees();
        assert!(
            (row.effective_width_deg - expect).abs() < 1e-9,
            "Zeile {}: {} / {}",
            row.row,
            row.effective_width_deg,
            expect
        );
        let (n, _) = grid_axis(180.0, expect, 0.25, false);
        assert_eq!(row.columns, n);
    }
    // Reihenfolge: Zeile für Zeile von unten, in der Zeile im Uhrzeigersinn
    for w in g.tiles.windows(2) {
        assert!(w[1].row > w[0].row || (w[1].row == w[0].row && w[1].azimuth_deg > w[0].azimuth_deg));
    }
}

/// Umriss: jeder Punkt liegt auf dem Bildrand (Projektion zurück gibt |u| = 1 oder |v| = 1).
#[test]
fn outline_lies_on_the_frame_edge_also_with_distortion() {
    let d =
        r#","distortion":{"k1":-0.04,"k2":0.006,"k3":0,"lensFocalLengthMm":14,"interpolated":false,"enabled":true}"#;
    let r = rig(14.0, "LANDSCAPE", d);
    let g = sky_grid(&r, 0.3, extent(300.0, 60.0, 0.0, 60.0)).expect("Raster");
    assert!(!g.full_circle);
    let frame = r.active_frame();
    for t in &g.tiles {
        let p = CameraPointing {
            azimuth: Angle::from_degrees(t.azimuth_deg),
            elevation: Angle::from_degrees(t.elevation_deg),
            roll: Angle::from_degrees(0.0),
        };
        assert_eq!(t.outline.len(), 32);
        for o in &t.outline {
            let q = p
                .project(&frame, Angle::from_degrees(o[0]), Angle::from_degrees(o[1]))
                .expect("im Bild");
            let edge = (q.u.abs() - 1.0).abs().min((q.v.abs() - 1.0).abs());
            assert!(
                edge < 1e-9 && q.u.abs() <= 1.0 + 1e-9 && q.v.abs() <= 1.0 + 1e-9,
                "{q:?}"
            );
        }
    }
}

/// Abdeckung: jeder Punkt des Ausschnitts (0,5°-Raster) liegt in mindestens einem Bild – auch über den Nordsprung
/// und für einen Ring über 360°.
#[test]
fn the_extent_is_covered_without_gaps() {
    for (focal, orientation, ext) in [
        (14.0, "PORTRAIT", extent(260.0, 80.0, -3.0, 62.0)),
        (24.0, "PORTRAIT", extent(70.0, 250.0, 0.0, 45.0)),
        (35.0, "LANDSCAPE", extent(0.0, 0.0, -2.0, 20.0)),
        // oberste Zeile reicht über den Zenit
        (35.0, "PORTRAIT", extent(330.0, 190.0, 0.0, 90.0)),
    ] {
        let r = rig(focal, orientation, "");
        let g = sky_grid(&r, 0.2, ext).expect("Raster");
        let tiles: Vec<(f64, f64)> = g.tiles.iter().map(|t| (t.azimuth_deg, t.elevation_deg)).collect();
        let span = ext.azimuth_span_deg();
        let mut missing = 0;
        let mut a = 0.0;
        while a <= span {
            let mut e = ext.elevation_from_deg;
            while e <= ext.elevation_to_deg {
                if !covered(&r, &tiles, ext.azimuth_from_deg + a, e) {
                    missing += 1;
                }
                e += 0.5;
            }
            a += 0.5;
        }
        assert_eq!(
            missing,
            0,
            "{focal} mm {orientation}: {missing} Punkte ohne Bild ({} Aufnahmen)",
            g.tiles.len()
        );
    }
}

#[test]
fn invalid_input_is_rejected() {
    let r = rig(24.0, "PORTRAIT", "");
    assert!(sky_grid(&r, 0.9, extent(0.0, 90.0, 0.0, 10.0)).is_err());
    assert!(sky_grid(&r, 0.3, extent(0.0, 90.0, 10.0, 0.0)).is_err());
    assert!(sky_grid(&rig(600.0, "PORTRAIT", ""), 0.3, extent(0.0, 0.0, 0.0, 90.0)).is_err());
}

#[test]
fn shooting_time_counts_pauses_between_frames() {
    assert_eq!(shooting_s(1, 20.0, 2.0), 20.0);
    assert_eq!(shooting_s(10, 15.0, 3.0), 177.0);
    assert_eq!(shooting_s(0, 15.0, 3.0), 0.0);
}
