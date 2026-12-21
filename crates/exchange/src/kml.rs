//! KML 2.2 (OGC 07-147r2): Standorte, Ziele, Sichtlinien, Bildwinkel-Fächer, eigene Linien und Flächen.
//!
//! Koordinaten in WGS84 (EPSG:4326) als «Länge,Breite» (Reihenfolge laut KML), 7 Nachkommastellen, alle Geometrien
//! am Boden (`clampToGround`, keine Höhenangabe); Höhen stehen in der Beschreibung mit Bezug. Geprüft gegen das
//! offizielle Schema (`tests/reference/schemas/p4-exchange/ogckml22.xsd`).

use crate::geo::{fan_outline, kind_from_text, reference_text, GeoExport, ImportedPoint, ImportedPoints, PointKind};
use crate::xml::{escape, Element};
use crate::{fixed, parse_utc, ExchangeError, ExchangeResult};

fn coords(points: &[(f64, f64)]) -> String {
    points
        .iter()
        .map(|(lat, lon)| format!("{},{}", fixed(*lon, 7), fixed(*lat, 7)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Schreibt KML 2.2.
pub fn write(doc: &GeoExport) -> ExchangeResult<String> {
    doc.validate()?;
    let time = parse_utc(&doc.exported_utc, "Exportzeit")?.format("%Y-%m-%dT%H:%M:%SZ");
    let mut s = String::new();
    s.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    s.push_str("<kml xmlns=\"http://www.opengis.net/kml/2.2\">\n<Document>\n");
    s.push_str(&format!("  <name>{}</name>\n", escape(&doc.title)));
    let mut desc = format!(
        "Exportiert aus PhotoPlanner Pro am {time} (UTC). Koordinaten WGS84 (EPSG:4326); Geometrien am Boden \
         (clampToGround), Höhen in der Beschreibung mit Bezug."
    );
    if let Some(d) = doc.description.as_deref().filter(|d| !d.trim().is_empty()) {
        desc = format!("{d}\n{desc}");
    }
    s.push_str(&format!("  <description>{}</description>\n", escape(&desc)));
    // Farben in KML: aabbggrr.
    s.push_str(
        "  <Style id=\"standort\"><IconStyle><color>ff2f6bd6</color><scale>1.1</scale></IconStyle></Style>\n\
         \x20 <Style id=\"ziel\"><IconStyle><color>ff3b9f2a</color><scale>1.1</scale></IconStyle></Style>\n\
         \x20 <Style id=\"sichtlinie\"><LineStyle><color>ff00a5ff</color><width>2</width></LineStyle></Style>\n\
         \x20 <Style id=\"bildwinkel\"><LineStyle><color>ff00a5ff</color><width>1</width></LineStyle>\
         <PolyStyle><color>4000a5ff</color></PolyStyle></Style>\n",
    );
    for kind in [PointKind::Observer, PointKind::Target] {
        let pts: Vec<_> = doc.points.iter().filter(|p| p.kind == kind).collect();
        if pts.is_empty() {
            continue;
        }
        let (folder, style) = match kind {
            PointKind::Observer => ("Standorte", "standort"),
            PointKind::Target => ("Ziele", "ziel"),
        };
        s.push_str(&format!("  <Folder>\n    <name>{folder}</name>\n"));
        for p in pts {
            let mut d = match p.height {
                Some(h) => format!("Höhe {} m, {}", fixed(h.meters, 1), reference_text(h.reference)),
                None => "Höhe unbekannt".to_string(),
            };
            if let Some(extra) = p.description.as_deref().filter(|x| !x.trim().is_empty()) {
                d = format!("{extra}\n{d}");
            }
            s.push_str(&format!(
                "    <Placemark>\n      <name>{}</name>\n      <description>{}</description>\n      \
                 <styleUrl>#{style}</styleUrl>\n      <Point><altitudeMode>clampToGround</altitudeMode>\
                 <coordinates>{}</coordinates></Point>\n    </Placemark>\n",
                escape(&p.label),
                escape(&d),
                coords(&[(p.latitude_deg, p.longitude_deg)])
            ));
        }
        s.push_str("  </Folder>\n");
    }
    if !doc.lines.is_empty() {
        s.push_str("  <Folder>\n    <name>Sichtlinien</name>\n");
        for l in &doc.lines {
            s.push_str(&format!("    <Placemark>\n      <name>{}</name>\n", escape(&l.label)));
            if let Some(d) = l.description.as_deref().filter(|x| !x.trim().is_empty()) {
                s.push_str(&format!("      <description>{}</description>\n", escape(d)));
            }
            s.push_str(&format!(
                "      <styleUrl>#sichtlinie</styleUrl>\n      <LineString><tessellate>1</tessellate>\
                 <altitudeMode>clampToGround</altitudeMode><coordinates>{}</coordinates></LineString>\n    \
                 </Placemark>\n",
                coords(&[(l.from[0], l.from[1]), (l.to[0], l.to[1])])
            ));
        }
        s.push_str("  </Folder>\n");
    }
    if !doc.fans.is_empty() {
        s.push_str("  <Folder>\n    <name>Bildwinkel</name>\n");
        for f in &doc.fans {
            let d = format!(
                "Blickrichtung {}°, horizontaler Bildwinkel {}°, Länge {} km (Darstellung, kein Sichtbereich)",
                fixed(f.azimuth_deg.rem_euclid(360.0), 1),
                fixed(f.horizontal_fov_deg, 1),
                fixed(f.radius_m / 1000.0, 1)
            );
            s.push_str(&format!(
                "    <Placemark>\n      <name>{}</name>\n      <description>{}</description>\n      \
                 <styleUrl>#bildwinkel</styleUrl>\n      <Polygon><tessellate>1</tessellate>\
                 <altitudeMode>clampToGround</altitudeMode><outerBoundaryIs><LinearRing><coordinates>{}</coordinates>\
                 </LinearRing></outerBoundaryIs></Polygon>\n    </Placemark>\n",
                escape(&f.label),
                escape(&d),
                coords(&fan_outline(f)?)
            ));
        }
        s.push_str("  </Folder>\n");
    }
    if !doc.shapes.is_empty() {
        s.push_str("  <Folder>\n    <name>Linien und Flächen</name>\n");
        for f in &doc.shapes {
            s.push_str(&format!("    <Placemark>\n      <name>{}</name>\n", escape(&f.label)));
            if let Some(d) = f.description.as_deref().filter(|x| !x.trim().is_empty()) {
                s.push_str(&format!("      <description>{}</description>\n", escape(d)));
            }
            s.push_str(
                "      <Style><LineStyle><color>ff9e17b5</color><width>2</width></LineStyle>\
                 <PolyStyle><color>409e17b5</color></PolyStyle></Style>\n",
            );
            let c = coords(&f.path());
            if f.closed {
                s.push_str(&format!(
                    "      <Polygon><tessellate>1</tessellate><altitudeMode>clampToGround</altitudeMode>\
                     <outerBoundaryIs><LinearRing><coordinates>{c}</coordinates></LinearRing></outerBoundaryIs>\
                     </Polygon>\n    </Placemark>\n"
                ));
            } else {
                s.push_str(&format!(
                    "      <LineString><tessellate>1</tessellate><altitudeMode>clampToGround</altitudeMode>\
                     <coordinates>{c}</coordinates></LineString>\n    </Placemark>\n"
                ));
            }
        }
        s.push_str("  </Folder>\n");
    }
    s.push_str("</Document>\n</kml>\n");
    Ok(s)
}

fn collect(el: &Element, folder_kind: Option<PointKind>, out: &mut Vec<ImportedPoint>, skipped: &mut usize) {
    for c in &el.children {
        match c.name.as_str() {
            "Folder" | "Document" => {
                let kind = c.child_text("name").as_deref().and_then(kind_from_text).or(folder_kind);
                collect(c, kind, out, skipped);
            }
            "Placemark" => match c.child("Point").and_then(|p| p.child_text("coordinates")) {
                Some(text) => {
                    let mut parts = text.split(',').map(|x| x.trim().parse::<f64>());
                    match (parts.next(), parts.next()) {
                        (Some(Ok(lon)), Some(Ok(lat))) if crate::check_lat_lon(lat, lon, "").is_ok() => {
                            out.push(ImportedPoint {
                                label: c
                                    .child_text("name")
                                    .unwrap_or_else(|| format!("Punkt {}", out.len() + 1)),
                                latitude_deg: lat,
                                longitude_deg: lon,
                                elevation_m: None,
                                description: c.child_text("description"),
                                kind: folder_kind,
                            })
                        }
                        _ => *skipped += 1,
                    }
                }
                None => *skipped += 1,
            },
            _ => {}
        }
    }
}

/// Liest Punkte (Placemark mit Point) aus einem KML-Wurzelelement.
pub(crate) fn read(root: &Element) -> ExchangeResult<ImportedPoints> {
    if root.child("Document").is_none() && root.child("Folder").is_none() && root.child("Placemark").is_none() {
        return Err(ExchangeError::Format("KML ohne Document, Folder oder Placemark".into()));
    }
    let mut points = Vec::new();
    let mut skipped = 0;
    collect(root, None, &mut points, &mut skipped);
    let mut notes = Vec::new();
    if skipped > 0 {
        notes.push(format!(
            "{skipped} Element(e) ohne einzelnen Punkt (Linien, Flächen, ungültige Koordinaten) nicht übernommen."
        ));
    }
    if !points.is_empty() {
        notes.push(
            "KML-Höhen werden nicht übernommen (Bezug je nach altitudeMode); die Geländehöhe rechnet die App aus dem \
             Höhenmodell."
                .into(),
        );
    }
    Ok(ImportedPoints {
        format: "KML".into(),
        points,
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::{GeoPoint, SightLine, ViewFan};

    fn sample() -> GeoExport {
        GeoExport {
            shapes: vec![],
            title: "Test".into(),
            description: Some("Variante A".into()),
            exported_utc: "2027-02-19T22:00:00Z".into(),
            points: vec![
                GeoPoint {
                    kind: PointKind::Observer,
                    label: "Gurten".into(),
                    latitude_deg: 46.9188,
                    longitude_deg: 7.4396,
                    height: None,
                    description: None,
                },
                GeoPoint {
                    kind: PointKind::Target,
                    label: "Eiger".into(),
                    latitude_deg: 46.5776,
                    longitude_deg: 8.0053,
                    height: None,
                    description: None,
                },
            ],
            lines: vec![SightLine {
                label: "Gurten → Eiger".into(),
                from: [46.9188, 7.4396],
                to: [46.5776, 8.0053],
                description: Some("frei".into()),
            }],
            fans: vec![ViewFan {
                label: "Bildwinkel".into(),
                latitude_deg: 46.9188,
                longitude_deg: 7.4396,
                azimuth_deg: 130.0,
                horizontal_fov_deg: 10.0,
                radius_m: 60_000.0,
            }],
        }
    }

    #[test]
    fn writes_lon_lat_order_and_reads_points_back() {
        let text = write(&sample()).expect("ok");
        assert!(text.contains("<coordinates>7.4396000,46.9188000</coordinates>"));
        assert!(text.contains("<LineString>") && text.contains("<Polygon>"));
        let back = crate::geo::import_points(&text).expect("lesbar");
        assert_eq!(back.points.len(), 2);
        assert_eq!(back.points[0].kind, Some(PointKind::Observer));
        assert_eq!(back.points[1].kind, Some(PointKind::Target));
        assert!((back.points[1].latitude_deg - 46.5776).abs() < 1e-9);
        assert!(back.notes.iter().any(|n| n.contains("2 Element")));
    }

    #[test]
    fn rejects_kml_without_content() {
        assert!(crate::geo::import_points("<kml xmlns=\"http://www.opengis.net/kml/2.2\"/>").is_err());
    }
}
