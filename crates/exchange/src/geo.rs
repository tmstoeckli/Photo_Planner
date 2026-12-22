//! Gemeinsame Geodaten für GPX und KML: Punkte, Sichtlinien, Bildwinkel-Fächer und importierte Punkte.

use crate::{check_lat_lon, ExchangeError, ExchangeResult};
use pp_core::coords::ecef::{ecef_to_geodetic, geodetic_to_ecef};
use pp_core::coords::ellipsoid::WGS84;
use pp_core::coords::enu::{enu_to_ecef_delta, Enu};
use pp_core::coords::{Height, VerticalReference};
use serde::{Deserialize, Serialize};

/// Art eines Punkts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PointKind {
    /// Kamerastandort.
    Observer,
    /// Ziel (Motiv).
    Target,
}

impl PointKind {
    /// Deutsche Bezeichnung (GPX `<type>`, KML-Ordner).
    pub fn label(self) -> &'static str {
        match self {
            PointKind::Observer => "Standort",
            PointKind::Target => "Ziel",
        }
    }
}

/// Punkt für den Export.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeoPoint {
    /// Art.
    pub kind: PointKind,
    /// Name.
    pub label: String,
    /// Breite WGS84 [°].
    pub latitude_deg: f64,
    /// Länge WGS84 [°].
    pub longitude_deg: f64,
    /// Geländehöhe mit Bezug, falls bekannt.
    #[serde(default)]
    pub height: Option<Height>,
    /// Zusatztext.
    #[serde(default)]
    pub description: Option<String>,
}

/// Sichtlinie zwischen zwei Punkten.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SightLine {
    /// Name, z. B. «Gurten → Eiger».
    pub label: String,
    /// Anfang [Breite, Länge] WGS84 [°].
    pub from: [f64; 2],
    /// Ende [Breite, Länge] WGS84 [°].
    pub to: [f64; 2],
    /// Zusatztext (z. B. «frei», «verdeckt ab 3,2 km»).
    #[serde(default)]
    pub description: Option<String>,
}

/// Bildwinkel als Fächer am Boden.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ViewFan {
    /// Name.
    pub label: String,
    /// Kamerastandort, Breite WGS84 [°].
    pub latitude_deg: f64,
    /// Kamerastandort, Länge WGS84 [°].
    pub longitude_deg: f64,
    /// Blickrichtung (Azimut der Bildmitte) [°], von Norden über Osten.
    pub azimuth_deg: f64,
    /// Horizontaler Bildwinkel [°], 0 < x < 360.
    pub horizontal_fov_deg: f64,
    /// Länge des Fächers [m], 10 m … 200 km.
    pub radius_m: f64,
}

/// Eigene Linie oder Fläche (GEO-002).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportShape {
    /// Name.
    pub label: String,
    /// Fläche (Ring wird geschlossen) statt Linie.
    pub closed: bool,
    /// Punkte [Breite, Länge] WGS84 [°], ohne Wiederholung des ersten Punkts.
    pub points: Vec<[f64; 2]>,
    /// Zusatztext (z. B. Länge oder Fläche).
    #[serde(default)]
    pub description: Option<String>,
}

impl ExportShape {
    /// Punkte in Zeichenreihenfolge; bei Flächen mit dem ersten Punkt am Ende.
    pub(crate) fn path(&self) -> Vec<(f64, f64)> {
        let first = self.points.first().filter(|_| self.closed);
        self.points.iter().chain(first).map(|p| (p[0], p[1])).collect()
    }
}

/// Inhalt eines GPX- oder KML-Exports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeoExport {
    /// Titel (Projekt).
    pub title: String,
    /// Beschreibung.
    #[serde(default)]
    pub description: Option<String>,
    /// Zeitpunkt des Exports (UTC, ISO 8601).
    pub exported_utc: String,
    /// Punkte.
    pub points: Vec<GeoPoint>,
    /// Sichtlinien (nur KML).
    #[serde(default)]
    pub lines: Vec<SightLine>,
    /// Bildwinkel (nur KML).
    #[serde(default)]
    pub fans: Vec<ViewFan>,
    /// Eigene Linien und Flächen.
    #[serde(default)]
    pub shapes: Vec<ExportShape>,
}

impl GeoExport {
    /// Prüft alle Koordinaten und Werte.
    pub fn validate(&self) -> ExchangeResult<()> {
        crate::parse_utc(&self.exported_utc, "Exportzeit")?;
        for p in &self.points {
            check_lat_lon(p.latitude_deg, p.longitude_deg, &p.label)?;
            if let Some(h) = p.height {
                if !h.meters.is_finite() {
                    return Err(ExchangeError::InvalidInput(format!("{}: Höhe ungültig", p.label)));
                }
            }
        }
        for l in &self.lines {
            check_lat_lon(l.from[0], l.from[1], &l.label)?;
            check_lat_lon(l.to[0], l.to[1], &l.label)?;
        }
        for f in &self.fans {
            check_lat_lon(f.latitude_deg, f.longitude_deg, &f.label)?;
            if !(f.horizontal_fov_deg > 0.0 && f.horizontal_fov_deg < 360.0) {
                return Err(ExchangeError::InvalidInput(format!(
                    "{}: Bildwinkel ausserhalb 0…360°",
                    f.label
                )));
            }
            if !(10.0..=200_000.0).contains(&f.radius_m) || !f.azimuth_deg.is_finite() {
                return Err(ExchangeError::InvalidInput(format!(
                    "{}: Länge oder Richtung ungültig",
                    f.label
                )));
            }
        }
        for s in &self.shapes {
            if s.points.len() < if s.closed { 3 } else { 2 } {
                return Err(ExchangeError::InvalidInput(format!("{}: zu wenige Punkte", s.label)));
            }
            for p in &s.points {
                check_lat_lon(p[0], p[1], &s.label)?;
            }
        }
        Ok(())
    }
}

/// Text zum Höhenbezug, z. B. «LN02 (Gebrauchshöhe, m ü. M.)».
pub fn reference_text(r: VerticalReference) -> &'static str {
    match r {
        VerticalReference::EllipsoidWgs84 => "ellipsoidisch WGS84",
        VerticalReference::EllipsoidBessel1841 => "ellipsoidisch Bessel 1841",
        VerticalReference::Lhn95 => "LHN95 (orthometrisch, m ü. M.)",
        VerticalReference::Ln02 => "LN02 (Gebrauchshöhe, m ü. M.)",
        VerticalReference::Egm2008 => "EGM2008 (orthometrisch, m ü. M.)",
        VerticalReference::Unknown => "Bezug unbekannt",
    }
}

/// `true`, wenn die Höhe eine Höhe über Meer ist (orthometrisch bzw. Gebrauchshöhe).
pub fn is_above_sea_level(r: VerticalReference) -> bool {
    matches!(
        r,
        VerticalReference::Lhn95 | VerticalReference::Ln02 | VerticalReference::Egm2008
    )
}

/// Zielpunkt in Richtung `azimuth_deg` im Abstand `distance_m` (Bogenlänge) für die Darstellung des Fächers.
///
/// Rechnung in der Tangentialebene des Standorts mit der Länge `R·tan(d/R)` (R = mittlerer Krümmungsradius am
/// Standort), dann senkrecht zurück auf das WGS84-Ellipsoid. Distanz und Azimut werden im Test mit der Geodäte aus
/// `pp_geo` nachgerechnet.
pub fn offset_point(lat_deg: f64, lon_deg: f64, azimuth_deg: f64, distance_m: f64) -> ExchangeResult<(f64, f64)> {
    let (lat, lon) = (lat_deg.to_radians(), lon_deg.to_radians());
    let az = azimuth_deg.to_radians();
    let e2 = WGS84.e2();
    let w = (1.0 - e2 * lat.sin().powi(2)).sqrt();
    let n = WGS84.a / w;
    let m = WGS84.a * (1.0 - e2) / w.powi(3);
    let r = (m * n).sqrt();
    let t = r * (distance_m / r).tan();
    let enu = Enu {
        east: t * az.sin(),
        north: t * az.cos(),
        up: 0.0,
    };
    let p = geodetic_to_ecef(lat, lon, 0.0, &WGS84) + enu_to_ecef_delta(enu, lat, lon);
    let (la, lo, _) = ecef_to_geodetic(p, &WGS84).map_err(|e| ExchangeError::InvalidInput(e.to_string()))?;
    Ok((la.to_degrees(), lo.to_degrees()))
}

/// Umriss des Fächers [Breite, Länge]: Standort, Bogen in Schritten von höchstens 2°, zurück zum Standort.
pub fn fan_outline(f: &ViewFan) -> ExchangeResult<Vec<(f64, f64)>> {
    let steps = (f.horizontal_fov_deg / 2.0).ceil().max(1.0) as usize;
    let start = f.azimuth_deg - f.horizontal_fov_deg / 2.0;
    let mut pts = vec![(f.latitude_deg, f.longitude_deg)];
    for i in 0..=steps {
        let az = start + f.horizontal_fov_deg * i as f64 / steps as f64;
        pts.push(offset_point(f.latitude_deg, f.longitude_deg, az, f.radius_m)?);
    }
    pts.push((f.latitude_deg, f.longitude_deg));
    Ok(pts)
}

/// Importierter Punkt (aus GPX oder KML).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedPoint {
    /// Name (oder «Punkt n», wenn die Datei keinen nennt).
    pub label: String,
    /// Breite WGS84 [°].
    pub latitude_deg: f64,
    /// Länge WGS84 [°].
    pub longitude_deg: f64,
    /// Höhe über Meer [m] aus GPX `<ele>`; KML-Höhen werden nicht übernommen.
    pub elevation_m: Option<f64>,
    /// Beschreibung aus der Datei.
    pub description: Option<String>,
    /// Art laut Datei (GPX `<type>`, KML-Ordner), wenn es «Standort» oder «Ziel» ist.
    pub kind: Option<PointKind>,
}

/// Importierte Linie oder Fläche (GPX-Spur oder -Route, KML-LineString oder -Polygon).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedShape {
    /// Name (oder «Linie n» / «Fläche n»).
    pub label: String,
    /// Fläche (geschlossener Ring, ohne Wiederholung des ersten Punkts) statt Linie.
    pub closed: bool,
    /// Punkte [Breite, Länge] WGS84 [°]; höchstens `MAX_IMPORTED_SHAPE_POINTS`.
    pub points: Vec<[f64; 2]>,
    /// Punkte in der Datei, bevor sie ausgedünnt wurden.
    pub original_points: usize,
}

/// Höchstzahl importierter Linien und Flächen.
pub const MAX_IMPORTED_SHAPES: usize = 200;
/// Höchstzahl Punkte je Form (wie beim Zeichnen).
pub const MAX_IMPORTED_SHAPE_POINTS: usize = 500;

/// Dünnt einen Zug gleichmässig auf höchstens `max` Punkte aus; erster und letzter Punkt bleiben.
pub(crate) fn thin(points: Vec<[f64; 2]>, max: usize) -> Vec<[f64; 2]> {
    if points.len() <= max || max < 2 {
        return points;
    }
    let last = points.len() - 1;
    (0..max)
        .map(|i| points[(i * last + (max - 1) / 2) / (max - 1)])
        .collect()
}

/// Baut eine Form aus rohen Punkten; `None`, wenn zu wenige. Bei Flächen entfällt ein wiederholter erster Punkt.
pub(crate) fn make_shape(label: String, closed: bool, mut points: Vec<[f64; 2]>) -> Option<ImportedShape> {
    if closed && points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    if points.len() < if closed { 3 } else { 2 } {
        return None;
    }
    let original_points = points.len();
    Some(ImportedShape {
        label,
        closed,
        points: thin(points, MAX_IMPORTED_SHAPE_POINTS),
        original_points,
    })
}

/// Ergebnis eines Imports von Punkten.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedPoints {
    /// Format («GPX 1.1», «GPX 1.0», «KML»).
    pub format: String,
    /// Gelesene Punkte.
    pub points: Vec<ImportedPoint>,
    /// Gelesene Linien und Flächen (seit P9).
    #[serde(default)]
    pub shapes: Vec<ImportedShape>,
    /// Hinweise (übersprungene Inhalte, Höhenbezug).
    pub notes: Vec<String>,
}

/// Höchstzahl importierter Punkte.
pub const MAX_IMPORTED_POINTS: usize = 1000;

/// Liest GPX oder KML (Erkennung am Wurzelelement).
pub fn import_points(text: &str) -> ExchangeResult<ImportedPoints> {
    let root = crate::xml::parse(text)?;
    let mut out = match root.name.as_str() {
        "gpx" => crate::gpx::read(&root)?,
        "kml" => crate::kml::read(&root)?,
        other => {
            return Err(ExchangeError::Format(format!(
                "weder GPX noch KML (Wurzelelement <{other}>)"
            )))
        }
    };
    if out.points.len() > MAX_IMPORTED_POINTS {
        out.notes.push(format!(
            "{} Punkte in der Datei; übernommen werden die ersten {MAX_IMPORTED_POINTS}.",
            out.points.len()
        ));
        out.points.truncate(MAX_IMPORTED_POINTS);
    }
    if out.shapes.len() > MAX_IMPORTED_SHAPES {
        out.notes.push(format!(
            "{} Linien und Flächen in der Datei; übernommen werden die ersten {MAX_IMPORTED_SHAPES}.",
            out.shapes.len()
        ));
        out.shapes.truncate(MAX_IMPORTED_SHAPES);
    }
    let thinned = out.shapes.iter().filter(|s| s.original_points > s.points.len()).count();
    if thinned > 0 {
        out.notes.push(format!(
            "{thinned} Form(en) hatten mehr als {MAX_IMPORTED_SHAPE_POINTS} Punkte und wurden gleichmässig ausgedünnt."
        ));
    }
    if out.points.is_empty() && out.shapes.is_empty() {
        out.notes
            .push("Die Datei enthält weder Punkte noch Linien oder Flächen.".into());
    }
    Ok(out)
}

pub(crate) fn kind_from_text(s: &str) -> Option<PointKind> {
    match s.trim() {
        "Standort" | "Standorte" => Some(PointKind::Observer),
        "Ziel" | "Ziele" => Some(PointKind::Target),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offset_point_matches_the_geodesic() {
        let (lat, lon) = (46.948, 7.4474);
        for az in [0.0, 45.0, 135.0, 250.0, 359.0] {
            for d in [1_000.0, 20_000.0, 100_000.0] {
                let p = offset_point(lat, lon, az, d).expect("ok");
                let g = pp_geo::geodesic::geodesic_inverse(lat, lon, p.0, p.1).expect("ok");
                // Näherung: relativ < 1e-5 in der Länge, < 0,01° in der Richtung.
                assert!(
                    (g.distance_m - d).abs() < d * 1e-5 + 0.01,
                    "az {az}, d {d}: {}",
                    g.distance_m
                );
                let daz = ((g.azimuth_deg - az + 540.0) % 360.0 - 180.0).abs();
                assert!(daz < 0.01, "az {az}, d {d}: {}", g.azimuth_deg);
            }
        }
    }

    #[test]
    fn fan_outline_is_closed() {
        let f = ViewFan {
            label: "x".into(),
            latitude_deg: 46.9,
            longitude_deg: 7.4,
            azimuth_deg: 120.0,
            horizontal_fov_deg: 39.6,
            radius_m: 5000.0,
        };
        let o = fan_outline(&f).expect("ok");
        assert_eq!(o.first(), o.last());
        assert_eq!(o.len(), 20 + 1 + 2);
    }
}
