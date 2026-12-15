//! Namensindex aus dem echten Testauszug Berner Oberland (`data/offline-test/`, nicht im Repository).
//! Ohne Testpakete übersprungen.
#![allow(missing_docs)]

use pp_offline::store::PackageStore;
use pp_places::{PlaceIndex, PlaceKind, Source};

#[test]
fn finds_peaks_places_and_huts_offline() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/offline-test");
    if !root.exists() {
        println!("übersprungen: data/offline-test/ fehlt");
        return;
    }
    let store = PackageStore::open(&root).expect("Speicher");
    let sources: Vec<Source> = store
        .list()
        .0
        .into_iter()
        .filter(|p| p.manifest.layers == ["basemap"])
        .map(|p| Source {
            package_id: p.manifest.id.clone(),
            bbox: p.manifest.region.bbox,
            max_zoom: p.manifest.max_zoom.unwrap_or(14),
            path: p.dir.join("basemap.pmtiles"),
        })
        .collect();
    let t = std::time::Instant::now();
    let idx = PlaceIndex::build(&sources);
    println!("Index: {} Einträge in {:?}", idx.len(), t.elapsed());
    assert!(idx.problems.is_empty(), "{:?}", idx.problems);
    assert!(idx.len() > 300, "{}", idx.len());

    let eiger = &idx.search("eiger", 5)[0];
    assert_eq!((eiger.name.as_str(), eiger.kind), ("Eiger", PlaceKind::Peak));
    assert!(
        (eiger.latitude_deg - 46.5776).abs() < 0.002 && (eiger.longitude_deg - 8.0053).abs() < 0.002,
        "{eiger:?}"
    );
    assert_eq!(eiger.elevation_m, Some(3970.0));

    let m = &idx.search("Monch", 5)[0];
    assert_eq!((m.name.as_str(), m.kind), ("Mönch", PlaceKind::Peak));

    let ks = idx.search("kleine scheidegg", 5);
    assert!(ks.iter().any(|p| p.name == "Kleine Scheidegg"), "{ks:?}");
    let g = idx.search("grindelwald", 5);
    assert!(
        g.iter()
            .any(|p| p.name == "Grindelwald" && p.kind == PlaceKind::Locality),
        "{g:?}"
    );
    let huts = idx.search("hütte", 50);
    println!(
        "Hütten: {:?}",
        huts.iter()
            .filter(|p| p.kind == PlaceKind::Hut)
            .map(|p| &p.name)
            .collect::<Vec<_>>()
    );
    assert!(huts.iter().any(|p| p.kind == PlaceKind::Hut), "keine Hütte gefunden");
}
