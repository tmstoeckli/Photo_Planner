//! GPX 1.1 (TopoGrafix, <https://www.topografix.com/GPX/1/1/>): Standorte und Ziele als Wegpunkte, eigene Linien und
//! Flächen als Spuren.
//!
//! Koordinaten in WGS84 (EPSG:4326) mit 7 Nachkommastellen (≈ 1 cm). `<ele>` wird nur für Höhen über Meer
//! geschrieben (LHN95, LN02, EGM2008), wie es Navigationsgeräte erwarten; der Höhenbezug steht in `<cmt>`.
//! Ellipsoidische oder unbekannte Höhen stehen nur im Kommentar. Geprüft gegen das offizielle Schema
//! (`tests/reference/schemas/p4-exchange/gpx.xsd`).

use crate::geo::{
    is_above_sea_level, kind_from_text, make_shape, reference_text, GeoExport, ImportedPoint, ImportedPoints,
};
use crate::xml::{escape, Element};
use crate::{fixed, parse_utc, ExchangeError, ExchangeResult};

/// Name des Programms im Attribut `creator`.
pub const CREATOR: &str = "PhotoPlanner Pro";

/// Schreibt GPX 1.1 mit den Punkten und Formen des Exports (Sichtlinien und Fächer gibt es in GPX nicht).
pub fn write(doc: &GeoExport) -> ExchangeResult<String> {
    doc.validate()?;
    let time = parse_utc(&doc.exported_utc, "Exportzeit")?.format("%Y-%m-%dT%H:%M:%SZ");
    let mut s = String::new();
    s.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    s.push_str(&format!(
        "<gpx version=\"1.1\" creator=\"{}\" xmlns=\"http://www.topografix.com/GPX/1/1\" \
         xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" \
         xsi:schemaLocation=\"http://www.topografix.com/GPX/1/1 http://www.topografix.com/GPX/1/1/gpx.xsd\">\n",
        escape(CREATOR)
    ));
    s.push_str("  <metadata>\n");
    s.push_str(&format!("    <name>{}</name>\n", escape(&doc.title)));
    let mut desc =
        String::from("Koordinaten WGS84 (EPSG:4326), Grad. ele = Höhe über Meer; Höhenbezug je Punkt im Kommentar.");
    if let Some(d) = doc.description.as_deref().filter(|d| !d.trim().is_empty()) {
        desc = format!("{d}\n{desc}");
    }
    s.push_str(&format!("    <desc>{}</desc>\n", escape(&desc)));
    s.push_str(&format!("    <time>{time}</time>\n"));
    s.push_str("  </metadata>\n");
    for p in &doc.points {
        s.push_str(&format!(
            "  <wpt lat=\"{}\" lon=\"{}\">\n",
            fixed(p.latitude_deg, 7),
            fixed(p.longitude_deg, 7)
        ));
        // Reihenfolge laut Schema: ele, time, …, name, cmt, desc, src, link, sym, type.
        let cmt = match p.height {
            Some(h) if is_above_sea_level(h.reference) => {
                s.push_str(&format!("    <ele>{}</ele>\n", fixed(h.meters, 1)));
                format!("Höhe {} m, {}", fixed(h.meters, 1), reference_text(h.reference))
            }
            Some(h) => format!(
                "Höhe {} m, {} (nicht als ele geschrieben)",
                fixed(h.meters, 1),
                reference_text(h.reference)
            ),
            None => "Höhe unbekannt".to_string(),
        };
        s.push_str(&format!("    <name>{}</name>\n", escape(&p.label)));
        s.push_str(&format!("    <cmt>{}</cmt>\n", escape(&cmt)));
        if let Some(d) = p.description.as_deref().filter(|d| !d.trim().is_empty()) {
            s.push_str(&format!("    <desc>{}</desc>\n", escape(d)));
        }
        s.push_str(&format!("    <sym>{}</sym>\n", p.kind.label()));
        s.push_str(&format!("    <type>{}</type>\n", p.kind.label()));
        s.push_str("  </wpt>\n");
    }
    // GPX kennt keine Flächen: sie stehen als geschlossene Spur, die Art in <type>.
    for f in &doc.shapes {
        s.push_str(&format!("  <trk>\n    <name>{}</name>\n", escape(&f.label)));
        if let Some(d) = f.description.as_deref().filter(|d| !d.trim().is_empty()) {
            s.push_str(&format!("    <desc>{}</desc>\n", escape(d)));
        }
        let kind = if f.closed { "Fläche" } else { "Linie" };
        s.push_str(&format!("    <type>{kind}</type>\n    <trkseg>\n"));
        for (lat, lon) in f.path() {
            s.push_str(&format!(
                "      <trkpt lat=\"{}\" lon=\"{}\"/>\n",
                fixed(lat, 7),
                fixed(lon, 7)
            ));
        }
        s.push_str("    </trkseg>\n  </trk>\n");
    }
    s.push_str("</gpx>\n");
    Ok(s)
}

fn number(s: Option<&str>, what: &str) -> ExchangeResult<f64> {
    s.and_then(|v| v.trim().parse::<f64>().ok())
        .ok_or_else(|| ExchangeError::Format(format!("GPX: {what} fehlt oder ist keine Zahl")))
}

/// Liest Wegpunkte aus einem GPX-Wurzelelement (1.0 oder 1.1).
pub(crate) fn read(root: &Element) -> ExchangeResult<ImportedPoints> {
    let version = root.attr("version").unwrap_or("?").to_string();
    let mut points = Vec::new();
    let mut notes = Vec::new();
    for (i, w) in root.children.iter().filter(|c| c.name == "wpt").enumerate() {
        let lat = number(w.attr("lat"), "Breite (lat)")?;
        let lon = number(w.attr("lon"), "Länge (lon)")?;
        crate::check_lat_lon(lat, lon, &format!("Wegpunkt {}", i + 1))
            .map_err(|e| ExchangeError::Format(e.to_string()))?;
        let elevation_m = w
            .child_text("ele")
            .and_then(|e| e.parse::<f64>().ok())
            .filter(|e| e.is_finite());
        points.push(ImportedPoint {
            label: w.child_text("name").unwrap_or_else(|| format!("Punkt {}", i + 1)),
            latitude_deg: lat,
            longitude_deg: lon,
            elevation_m,
            description: w.child_text("desc").or_else(|| w.child_text("cmt")),
            kind: w.child_text("type").as_deref().and_then(kind_from_text),
        });
    }
    // Spuren (alle Segmente zusammen) und Routen werden zu Linien. Ungültige Koordinaten sind ein Fehler wie bei Wegpunkten.
    let mut shapes = Vec::new();
    let mut too_short = 0;
    for (i, t) in root
        .children
        .iter()
        .filter(|c| c.name == "trk" || c.name == "rte")
        .enumerate()
    {
        let mut path = Vec::new();
        let mut pts = Vec::new();
        if t.name == "trk" {
            for seg in t.children.iter().filter(|c| c.name == "trkseg") {
                pts.extend(seg.children.iter().filter(|c| c.name == "trkpt"));
            }
        } else {
            pts.extend(t.children.iter().filter(|c| c.name == "rtept"));
        }
        for p in pts {
            let lat = number(p.attr("lat"), "Breite (lat)")?;
            let lon = number(p.attr("lon"), "Länge (lon)")?;
            crate::check_lat_lon(lat, lon, &format!("Punkt der Spur {}", i + 1))
                .map_err(|e| ExchangeError::Format(e.to_string()))?;
            path.push([lat, lon]);
        }
        let label = t
            .child_text("name")
            .unwrap_or_else(|| format!("Linie {}", shapes.len() + 1));
        match make_shape(label, false, path) {
            Some(s) => shapes.push(s),
            None => too_short += 1,
        }
    }
    if too_short > 0 {
        notes.push(format!(
            "{too_short} Spur(en) oder Route(n) mit weniger als 2 Punkten nicht übernommen."
        ));
    }
    if points.iter().any(|p| p.elevation_m.is_some()) {
        notes.push(
            "Höhen (ele) gelten als Höhe über Meer; die Geländehöhe am Punkt rechnet die App aus dem Höhenmodell."
                .into(),
        );
    }
    Ok(ImportedPoints {
        format: format!("GPX {version}"),
        points,
        shapes,
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::{GeoPoint, PointKind};
    use pp_core::coords::{Height, VerticalReference};

    fn sample() -> GeoExport {
        GeoExport {
            shapes: vec![],
            title: "Mond & Eiger".into(),
            description: None,
            exported_utc: "2027-02-19T22:00:00Z".into(),
            points: vec![
                GeoPoint {
                    kind: PointKind::Observer,
                    label: "Gurten <Kulm>".into(),
                    latitude_deg: 46.9188,
                    longitude_deg: 7.4396,
                    height: Some(Height {
                        meters: 858.2,
                        reference: VerticalReference::Ln02,
                    }),
                    description: Some("Ost-Ende".into()),
                },
                GeoPoint {
                    kind: PointKind::Target,
                    label: "Eiger".into(),
                    latitude_deg: 46.5776,
                    longitude_deg: 8.0053,
                    height: Some(Height {
                        meters: 3970.0,
                        reference: VerticalReference::EllipsoidWgs84,
                    }),
                    description: None,
                },
            ],
            lines: vec![],
            fans: vec![],
        }
    }

    #[test]
    fn writes_and_reads_back() {
        let text = write(&sample()).expect("ok");
        assert!(text.contains("<ele>858.2</ele>"));
        assert!(!text.contains("<ele>3970.0</ele>"), "ellipsoidische Höhe nicht als ele");
        assert!(text.contains("Gurten &lt;Kulm&gt;"));
        let back = crate::geo::import_points(&text).expect("lesbar");
        assert_eq!(back.format, "GPX 1.1");
        assert_eq!(back.points.len(), 2);
        let p = &back.points[0];
        assert_eq!(p.label, "Gurten <Kulm>");
        assert!((p.latitude_deg - 46.9188).abs() < 1e-9 && (p.longitude_deg - 7.4396).abs() < 1e-9);
        assert_eq!(p.elevation_m, Some(858.2));
        assert_eq!(p.kind, Some(PointKind::Observer));
        assert_eq!(back.points[1].elevation_m, None);
        assert_eq!(back.points[1].kind, Some(PointKind::Target));
    }

    #[test]
    fn reads_foreign_gpx_and_rejects_bad_coordinates() {
        let foreign = r#"<?xml version="1.0"?>
<gpx version="1.0" creator="x" xmlns="http://www.topografix.com/GPX/1/0">
 <wpt lat="46.5" lon="8.1"><ele>2000</ele></wpt>
 <trk><trkseg><trkpt lat="1" lon="2"/></trkseg></trk>
</gpx>"#;
        let r = crate::geo::import_points(foreign).expect("lesbar");
        assert_eq!(r.format, "GPX 1.0");
        assert_eq!(r.points[0].label, "Punkt 1");
        assert_eq!(r.points[0].kind, None);
        assert!(r.notes.iter().any(|n| n.contains("weniger als 2 Punkten")));
        assert!(r.shapes.is_empty());
        assert!(crate::geo::import_points(r#"<gpx version="1.1"><wpt lat="95" lon="8"/></gpx>"#).is_err());
        assert!(crate::geo::import_points(r#"<gpx version="1.1"><wpt lon="8"/></gpx>"#).is_err());
    }
}
