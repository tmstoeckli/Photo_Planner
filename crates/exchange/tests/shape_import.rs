//! Import von Linien und Flächen aus GPX und KML (GEO-002, P9): Rückweg des Exports, fremde Dateien, Grenzfälle.

use pp_exchange::geo::{import_points, ExportShape, GeoExport, MAX_IMPORTED_SHAPE_POINTS};
use pp_exchange::{gpx, kml};

fn doc(shapes: Vec<ExportShape>) -> GeoExport {
    GeoExport {
        title: "Formen".into(),
        description: None,
        exported_utc: "2027-02-19T22:00:00Z".into(),
        points: vec![],
        lines: vec![],
        fans: vec![],
        shapes,
    }
}

fn sample() -> Vec<ExportShape> {
    vec![
        ExportShape {
            label: "Weg <Nord>".into(),
            closed: false,
            points: vec![[46.6, 8.0], [46.61, 8.01], [46.62, 8.03]],
            description: Some("1,5 km".into()),
        },
        ExportShape {
            label: "Wiese & Wald".into(),
            closed: true,
            points: vec![[46.5, 8.0], [46.5, 8.01], [46.51, 8.01], [46.51, 8.0]],
            description: None,
        },
    ]
}

#[test]
fn kml_export_comes_back_with_lines_and_areas() {
    let r = import_points(&kml::write(&doc(sample())).expect("Export")).expect("Import");
    assert_eq!(r.shapes.len(), 2);
    assert_eq!((r.shapes[0].label.as_str(), r.shapes[0].closed), ("Weg <Nord>", false));
    assert_eq!(r.shapes[0].points, [[46.6, 8.0], [46.61, 8.01], [46.62, 8.03]]);
    // Der geschlossene Ring wird ohne Wiederholung des ersten Punkts übernommen.
    assert_eq!((r.shapes[1].label.as_str(), r.shapes[1].closed), ("Wiese & Wald", true));
    assert_eq!(r.shapes[1].points.len(), 4);
    assert_eq!(r.shapes[1].points[0], [46.5, 8.0]);
    assert!(r.points.is_empty());
}

#[test]
fn gpx_export_comes_back_as_lines_only() {
    // GPX kennt keine Flächen: Sie stehen als Spur, der geschlossene Ring kommt als Linie zurück (mit dem Anfangspunkt am Ende).
    let r = import_points(&gpx::write(&doc(sample())).expect("Export")).expect("Import");
    assert_eq!(r.shapes.len(), 2);
    assert!(r.shapes.iter().all(|s| !s.closed));
    assert_eq!(r.shapes[0].points, [[46.6, 8.0], [46.61, 8.01], [46.62, 8.03]]);
    assert_eq!(r.shapes[1].points.len(), 5);
    assert_eq!(r.shapes[1].points.first(), r.shapes[1].points.last());
}

#[test]
fn foreign_gpx_tracks_routes_and_segments() {
    let foreign = r#"<?xml version="1.0"?>
<gpx version="1.1" creator="x" xmlns="http://www.topografix.com/GPX/1/1">
 <trk><name>Wanderung</name>
  <trkseg><trkpt lat="46.5" lon="8.1"><ele>1000</ele></trkpt><trkpt lat="46.51" lon="8.11"/></trkseg>
  <trkseg><trkpt lat="46.52" lon="8.12"/></trkseg>
 </trk>
 <rte><rtept lat="46.0" lon="7.0"/><rtept lat="46.1" lon="7.1"/></rte>
 <trk><trkseg><trkpt lat="46.0" lon="7.0"/></trkseg></trk>
</gpx>"#;
    let r = import_points(foreign).expect("lesbar");
    assert_eq!(r.shapes.len(), 2);
    assert_eq!(r.shapes[0].label, "Wanderung");
    assert_eq!(r.shapes[0].points.len(), 3, "beide Segmente zusammen");
    assert_eq!(r.shapes[1].label, "Linie 2");
    assert!(
        r.notes.iter().any(|n| n.contains("weniger als 2 Punkten")),
        "{:?}",
        r.notes
    );
    assert!(
        import_points(r#"<gpx version="1.1"><trk><trkseg><trkpt lat="95" lon="8"/></trkseg></trk></gpx>"#).is_err()
    );
}

#[test]
fn foreign_kml_multigeometry_polygon_with_hole_and_bad_rings() {
    let foreign = r#"<?xml version="1.0"?>
<kml xmlns="http://www.opengis.net/kml/2.2"><Document>
 <Placemark><name>Gebiet</name><Polygon>
  <outerBoundaryIs><LinearRing><coordinates>8,46,100 8.1,46,100 8.1,46.1,100 8,46,100</coordinates></LinearRing></outerBoundaryIs>
  <innerBoundaryIs><LinearRing><coordinates>8.02,46.02 8.04,46.02 8.04,46.04 8.02,46.02</coordinates></LinearRing></innerBoundaryIs>
 </Polygon></Placemark>
 <Placemark><name>Mehrere</name><MultiGeometry>
  <LineString><coordinates>7,46 7.1,46.1</coordinates></LineString>
  <LineString><coordinates>7.2,46.2 7.3,46.3</coordinates></LineString>
 </MultiGeometry></Placemark>
 <Placemark><name>Kaputt</name><LineString><coordinates>7,46 x,y</coordinates></LineString></Placemark>
 <Placemark><name>Zu kurz</name><Polygon><outerBoundaryIs><LinearRing><coordinates>7,46 7.1,46 7,46</coordinates></LinearRing></outerBoundaryIs></Polygon></Placemark>
 <Placemark><name>Punkt</name><Point><coordinates>8,46</coordinates></Point></Placemark>
</Document></kml>"#;
    let r = import_points(foreign).expect("lesbar");
    let names: Vec<_> = r
        .shapes
        .iter()
        .map(|s| (s.label.as_str(), s.closed, s.points.len()))
        .collect();
    assert_eq!(
        names,
        [
            ("Gebiet", true, 3),
            ("Mehrere (1)", false, 2),
            ("Mehrere (2)", false, 2)
        ]
    );
    assert_eq!(
        r.shapes[0].points[0],
        [46.0, 8.0],
        "KML: Länge zuerst, Breite danach; Höhe wird nicht übernommen"
    );
    assert_eq!(r.points.len(), 1);
    assert!(r.notes.iter().any(|n| n.starts_with("2 Element(e)")), "{:?}", r.notes);
}

#[test]
fn long_tracks_are_thinned_evenly_and_keep_their_ends() {
    let n = 1801;
    let pts: String = (0..n)
        .map(|i| format!("<trkpt lat=\"{:.6}\" lon=\"8.0\"/>", 46.0 + f64::from(i) * 1e-4))
        .collect();
    let r = import_points(&format!(
        "<gpx version=\"1.1\"><trk><name>Lang</name><trkseg>{pts}</trkseg></trk></gpx>"
    ))
    .expect("lesbar");
    let s = &r.shapes[0];
    assert_eq!(
        (s.original_points, s.points.len()),
        (n as usize, MAX_IMPORTED_SHAPE_POINTS)
    );
    assert_eq!(s.points.first(), Some(&[46.0, 8.0]));
    assert_eq!(s.points.last(), Some(&[46.0 + 1800.0 * 1e-4, 8.0]));
    assert!(s.points.windows(2).all(|w| w[1][0] > w[0][0]), "Reihenfolge bleibt");
    assert!(r.notes.iter().any(|n| n.contains("ausgedünnt")));
}
