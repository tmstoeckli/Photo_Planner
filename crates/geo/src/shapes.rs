//! Masse gezeichneter Linien und Flächen (GEO-002).
//!
//! * **Längen und Richtungen** je Abschnitt: Geodäte auf WGS84 (`geodesic_inverse`).
//! * **Fläche:** die Breiten werden auf die flächentreue (authalische) Kugel abgebildet und das Vieleck dort
//!   mit Grosskreisseiten gerechnet. Für Flächen bis einige Dutzend Kilometer liegt die Abweichung zur Fläche
//!   mit geodätischen Seiten weit unter 0,1 %.

use pp_core::coords::ellipsoid::WGS84;
use pp_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

use crate::geodesic::geodesic_inverse;

/// Höchstzahl Punkte je Form.
pub const MAX_SHAPE_POINTS: usize = 500;

/// Stützpunkt.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShapePoint {
    /// Breite [°], WGS84.
    pub latitude_deg: f64,
    /// Länge [°], WGS84.
    pub longitude_deg: f64,
}

/// Abschnitt zwischen zwei Stützpunkten.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Segment {
    /// Länge [m].
    pub distance_m: f64,
    /// Richtung am Anfang [°], ab Nord im Uhrzeigersinn.
    pub azimuth_deg: f64,
}

/// Masse einer Linie oder Fläche.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShapeMeasure {
    /// Länge der Linie bzw. Umfang der Fläche [m].
    pub length_m: f64,
    /// Abschnitte; bei einer Fläche schliesst der letzte zum ersten Punkt.
    pub segments: Vec<Segment>,
    /// Flächeninhalt [m²]; `None` bei Linien, unter drei Punkten oder wenn sich die Seiten kreuzen.
    pub area_m2: Option<f64>,
    /// Die Seiten der Fläche kreuzen sich; ein Inhalt wäre nicht eindeutig.
    pub self_intersecting: bool,
}

/// Misst eine Linie (`closed = false`) oder eine Fläche (`closed = true`).
pub fn measure(points: &[ShapePoint], closed: bool) -> CoreResult<ShapeMeasure> {
    if points.len() > MAX_SHAPE_POINTS {
        return Err(CoreError::InvalidContract {
            contract: "Shape",
            reason: format!("höchstens {MAX_SHAPE_POINTS} Punkte"),
        });
    }
    for p in points {
        if !(-90.0..=90.0).contains(&p.latitude_deg) || !(-180.0..=180.0).contains(&p.longitude_deg) {
            return Err(CoreError::InvalidContract {
                contract: "Shape",
                reason: "Koordinate ausserhalb des gültigen Bereichs".to_owned(),
            });
        }
    }
    let is_area = closed && points.len() >= 3;
    let count = if is_area {
        points.len()
    } else {
        points.len().saturating_sub(1)
    };
    let mut segments = Vec::with_capacity(count);
    for i in 0..count {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        let g = geodesic_inverse(a.latitude_deg, a.longitude_deg, b.latitude_deg, b.longitude_deg)?;
        segments.push(Segment {
            distance_m: g.distance_m,
            azimuth_deg: g.azimuth_deg,
        });
    }
    let self_intersecting = is_area && crosses_itself(points);
    Ok(ShapeMeasure {
        length_m: segments.iter().map(|s| s.distance_m).sum(),
        segments,
        area_m2: (is_area && !self_intersecting).then(|| area_m2(points)),
        self_intersecting,
    })
}

/// Längenunterschied im Bereich −180…180° (Formen über die Datumsgrenze).
fn delta_lon(from: f64, to: f64) -> f64 {
    (to - from + 540.0).rem_euclid(360.0) - 180.0
}

fn area_m2(points: &[ShapePoint]) -> f64 {
    let e2 = WGS84.flattening() * (2.0 - WGS84.flattening());
    let e = e2.sqrt();
    let q = |sin: f64| (1.0 - e2) * (sin / (1.0 - e2 * sin * sin) + ((e * sin).atanh()) / e);
    let q_pole = q(1.0);
    let radius2 = WGS84.a * WGS84.a * q_pole / 2.0;
    let beta = |lat: f64| (q(lat.to_radians().sin()) / q_pole).clamp(-1.0, 1.0).asin();
    let mut excess = 0.0;
    for (i, a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        let (t1, t2) = ((beta(a.latitude_deg) / 2.0).tan(), (beta(b.latitude_deg) / 2.0).tan());
        let half = delta_lon(a.longitude_deg, b.longitude_deg).to_radians() / 2.0;
        excess += 2.0 * (half.tan() * (t1 + t2)).atan2(1.0 + t1 * t2);
    }
    excess.abs() * radius2
}

/// Ob sich zwei nicht benachbarte Seiten schneiden (in Länge/Breite, um den ersten Punkt abgewickelt).
fn crosses_itself(points: &[ShapePoint]) -> bool {
    let origin = points[0].longitude_deg;
    let xy: Vec<(f64, f64)> = points
        .iter()
        .map(|p| (delta_lon(origin, p.longitude_deg), p.latitude_deg))
        .collect();
    let side = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let n = xy.len();
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let (a, b, c, d) = (xy[i], xy[(i + 1) % n], xy[j], xy[(j + 1) % n]);
            if side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0 {
                return true;
            }
        }
    }
    false
}
