//! UC-01 «Vollmond über dem Eiger» mit den lokalen Copernicus-Kacheln (`data/dem/`, nicht im Repository).
//! Ohne Dateien wird der Test übersprungen.
#![allow(missing_docs)]

use pp_astro::SofaEphemeris;
use pp_core::coords::VerticalReference;
use pp_core::provenance::DataSourceRef;
use pp_geo::{read_geotiff, DemSet};
use pp_search::{run_search, SearchRequest};
use std::path::PathBuf;

fn load() -> Option<DemSet> {
    let mut set = DemSet::new();
    for name in [
        "Copernicus_DSM_COG_10_N46_00_E007_00_DEM.tif",
        "Copernicus_DSM_COG_10_N46_00_E008_00_DEM.tif",
    ] {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/dem")
            .join(name);
        if !p.exists() {
            println!("übersprungen: {name} fehlt in data/dem/");
            return None;
        }
        let grid = read_geotiff(
            std::io::BufReader::new(std::fs::File::open(p).expect("Datei")),
            VerticalReference::Egm2008,
            DataSourceRef {
                id: "copernicus-dem".into(),
                version: "GLO-30 (lokale Testkopie)".into(),
            },
        )
        .expect("Kachel");
        set.add(grid).expect("passt");
    }
    Some(set)
}

fn req(json: serde_json::Value) -> SearchRequest {
    serde_json::from_value(json).expect("Auftrag")
}

/// Terminsuche Männlichen → Eiger 2027: findet die Nacht 23./24. Juni (P1-Planung, Unterrand frei 23:52 UTC).
#[test]
fn dates_from_maennlichen_find_the_june_moon() {
    let Some(dem) = load() else { return };
    let r = req(serde_json::json!({
        "mode": "DATES", "body": "moon",
        "target": { "latitudeDeg": 46.5776, "longitudeDeg": 8.0053 },
        "observer": { "latitudeDeg": 46.6122, "longitudeDeg": 7.9416, "heightAboveGroundM": 1.6 },
        "startUtc": "2027-01-01T00:00:00Z", "endUtc": "2028-01-01T00:00:00Z",
        "composition": { "horizontalDiameters": 0, "verticalDiameters": 0.5, "toleranceDiameters": 1.0 }
    }));
    let res = run_search(&r, &dem, &SofaEphemeris, &|_, _| true).expect("Suche").value;
    let june = res
        .candidates
        .iter()
        .find(|c| c.utc.starts_with("2027-06-23T23:"))
        .unwrap_or_else(|| {
            panic!(
                "Juni-Termin fehlt: {:?}",
                res.candidates.iter().map(|c| &c.utc).collect::<Vec<_>>()
            )
        });
    assert!(
        june.utc.as_str() >= "2027-06-23T23:45" && june.utc.as_str() <= "2027-06-23T23:59",
        "{}",
        june.utc
    );
    assert!(
        (june.target_azimuth_deg - 128.7).abs() < 1.0,
        "Az {}",
        june.target_azimuth_deg
    );
    assert!(june.error_diameters <= 1.0);
    // Mit Vollmond-Bedingung bleibt nur, was ≥ 95 % beleuchtet ist – der Juni-Termin (≈ 79 %) fällt weg und wird ausgewiesen.
    let mut full = r.clone();
    full.constraints.min_illumination = Some(0.95);
    let f = run_search(&full, &dem, &SofaEphemeris, &|_, _| true)
        .expect("Suche")
        .value;
    assert!(f.candidates.iter().all(|c| c.illumination.unwrap_or(0.0) >= 0.95));
    assert!(f.rejections.iter().any(|x| x.code == "ILLUMINATION"));
}

/// Standortsuche um den Männlichen: Vollmond (≥ 95 %) auf dem Eiger, alle Treffer im Gebiet, im Band frei.
#[test]
fn locations_near_maennlichen_find_full_moon_on_the_eiger() {
    let Some(dem) = load() else { return };
    let r = req(serde_json::json!({
        "mode": "LOCATIONS", "body": "moon",
        "target": { "latitudeDeg": 46.5776, "longitudeDeg": 8.0053 },
        "searchArea": [
            { "latitudeDeg": 46.59, "longitudeDeg": 7.90 }, { "latitudeDeg": 46.63, "longitudeDeg": 7.90 },
            { "latitudeDeg": 46.63, "longitudeDeg": 7.97 }, { "latitudeDeg": 46.59, "longitudeDeg": 7.97 }
        ],
        "startUtc": "2027-01-01T00:00:00Z", "endUtc": "2028-01-01T00:00:00Z",
        "composition": { "horizontalDiameters": 0, "verticalDiameters": 0.5, "toleranceDiameters": 0.5 },
        "constraints": { "minIllumination": 0.95 },
        "maxResults": 20
    }));
    let res = run_search(&r, &dem, &SofaEphemeris, &|_, _| true).expect("Suche").value;
    assert!(res.candidates.len() >= 5, "{:?}", res.explanation);
    for c in &res.candidates {
        assert!((46.59..=46.63).contains(&c.observer.latitude_deg));
        assert!((7.90..=7.97).contains(&c.observer.longitude_deg));
        assert!(c.illumination.expect("Mond") >= 0.95);
        assert!(c.error_diameters <= 0.5 && c.sight.visible);
    }
    assert!(
        res.candidates.windows(2).all(|w| w[0].score >= w[1].score),
        "nach Score sortiert"
    );
}

/// SRCH-004 (P4 Etappe 3), Handtest-Sollwerte mit dem echten Gelände: Männlichen → Eiger, Mond, «Scheibe sitzt auf
/// dem Ziel», Toleranz 0,5, Standard-Refraktion, Gewichte wie die App. 2027 in Monatsabschnitten = am Stück;
/// dazu der 10-Jahres-Auftrag 2027–2036 (Ortszeit) wie im Handtest.
#[test]
fn chunked_job_matches_single_run_on_copernicus() {
    use pp_core::provenance::CalculationResult;
    use pp_search::jobs::{chunk_request, merge, plan_chunks};
    use pp_search::SearchReport;
    let Some(dem) = load() else { return };
    let make = |start: &str, end: &str| {
        req(serde_json::json!({
            "mode": "DATES", "body": "moon",
            "target": { "latitudeDeg": 46.5775, "longitudeDeg": 8.0053 },
            "observer": { "latitudeDeg": 46.6122, "longitudeDeg": 7.9416, "heightAboveGroundM": 1.6 },
            "startUtc": start, "endUtc": end,
            "composition": { "horizontalDiameters": 0, "verticalDiameters": 0.5, "toleranceDiameters": 0.5 },
            "constraints": { "clearInBand": false, "fitInFrame": false },
            "weights": { "composition": 0.5, "sight": 0.3, "astronomy": 0.2, "accessibility": 0, "weather": 0 },
            "refraction": { "kind": "STANDARD" },
            "maxResults": 50
        }))
    };
    let chunked = |r: &SearchRequest| {
        let mut acc: Option<CalculationResult<SearchReport>> = None;
        for c in plan_chunks(r).expect("Abschnitte") {
            let one = run_search(&chunk_request(r, &c), &dem, &SofaEphemeris, &|_, _| true).expect("Abschnitt");
            acc = Some(merge(acc, one, r.max_results));
        }
        acc.expect("Ergebnis").value
    };
    let y2027 = make("2026-12-31T23:00:00Z", "2027-12-31T23:00:00Z");
    let single = run_search(&y2027, &dem, &SofaEphemeris, &|_, _| true)
        .expect("Suche")
        .value;
    let parts = chunked(&y2027);
    let show = |r: &SearchReport| {
        r.candidates
            .iter()
            .map(|c| format!("{} {} {:.3} {:.2}D", c.rank, c.utc, c.score, c.error_diameters))
            .collect::<Vec<_>>()
    };
    println!("2027 am Stück: {:#?}", show(&single));
    println!("2027 in Monaten: {:#?}", show(&parts));
    assert_eq!(parts.candidates.len(), single.candidates.len());
    for (a, b) in parts.candidates.iter().zip(&single.candidates) {
        assert_eq!(a.utc.get(..16), b.utc.get(..16), "gleiche Minute");
        assert!((a.score - b.score).abs() < 1e-3);
    }
    let decade = make("2026-12-31T23:00:00Z", "2036-12-31T23:00:00Z");
    assert_eq!(plan_chunks(&y2027).expect("2027").len(), 12);
    assert_eq!(plan_chunks(&decade).expect("10 Jahre").len(), 120);
    let ten = chunked(&decade);
    println!(
        "2027–2036: {} Treffer: {:#?}",
        ten.candidates.len(),
        show(&ten).into_iter().take(10).collect::<Vec<_>>()
    );
    println!(
        "Verworfene: {:?}",
        ten.rejections
            .iter()
            .map(|r| (r.label.clone(), r.count))
            .collect::<Vec<_>>()
    );
}
