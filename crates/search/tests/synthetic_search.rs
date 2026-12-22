//! SRCH-001/002/003 mit synthetischem Gelände (SYNTHETISCH): Kegelberg, dessen Spitze vom Standort aus
//! genau dort steht, wo der Mond zu einer gewählten Zeit t0 erscheint. Termin- und Standortsuche müssen
//! diesen Fall finden; eine unmögliche Geometrie liefert null Treffer mit Begründung (T-08).

use pp_astro::{Body, SofaEphemeris};
use pp_core::atmosphere::RefractionModel;
use pp_core::coords::{GeodeticPosition, Height, VerticalReference};
use pp_core::provenance::DataSourceRef;
use pp_core::time::UtcInstant;
use pp_core::CoreResult;
use pp_geo::ElevationModel;
use pp_search::path::exact;
use pp_search::{run_search, run_search_with_access, AccessField, AccessRequest, SearchMode, SearchRequest, Weights};
use pp_viewfinder::direction_to;

/// Kegel mit Spitze `peak` (Breite, Länge, Höhe), Basisradius `radius`, sonst Ebene 0 m.
struct Cone {
    peak: (f64, f64, f64),
    radius: f64,
}

impl ElevationModel for Cone {
    fn elevation_m(&self, lat: f64, lon: f64) -> CoreResult<Option<f64>> {
        let dy = (lat - self.peak.0).to_radians() * 6_367_000.0;
        let dx = (lon - self.peak.1).to_radians() * 6_389_000.0 * self.peak.0.to_radians().cos();
        Ok(Some((self.peak.2 * (1.0 - dx.hypot(dy) / self.radius)).max(0.0)))
    }
    fn vertical_reference(&self) -> VerticalReference {
        VerticalReference::EllipsoidWgs84
    }
    fn ground_spacing_m(&self) -> f64 {
        25.0
    }
    fn source(&self) -> DataSourceRef {
        DataSourceRef {
            id: "synthetic-test-data".into(),
            version: "search-cone".into(),
        }
    }
}

const OBS: (f64, f64) = (46.5, 7.9);
const DIST_M: f64 = 12_000.0;

fn pos(lat: f64, lon: f64, h: f64) -> GeodeticPosition {
    GeodeticPosition::from_degrees(lat, lon, Height::new(h, VerticalReference::EllipsoidWgs84).expect("h"))
        .expect("pos")
}

/// Wählt t0 (Mond 8–14° hoch) und baut den Kegel so, dass der Mond zu t0 auf der Spitze sitzt (v = 0,5).
fn scenario() -> (f64, Cone) {
    let o = pos(OBS.0, OBS.1, 1.6);
    let mut t = UtcInstant::parse_iso8601("2027-03-15T00:00:00Z")
        .expect("t")
        .unix_seconds();
    let (az, el, sd) = loop {
        let (az, el, sd) = exact(&SofaEphemeris, Body::Moon, &o, t).expect("Mond");
        if (8.0..14.0).contains(&el) {
            break (az, el, sd);
        }
        t += 1800.0;
    };
    let observed = RefractionModel::Standard.atmosphere().apparent_elevation_deg(el);
    let wanted = observed - sd; // Mitte eine halbe Scheibe über der Spitze
    let a = az.to_radians();
    let lat = OBS.0 + (DIST_M * a.cos() / 6_367_000.0).to_degrees();
    let lon = OBS.1 + (DIST_M * a.sin() / (6_389_000.0 * OBS.0.to_radians().cos())).to_degrees();
    // Höhe der Spitze so, dass der scheinbare Höhenwinkel stimmt (Bisektion).
    let (mut lo, mut hi) = (0.0, 8_000.0);
    for _ in 0..60 {
        let h = 0.5 * (lo + hi);
        let (_, e, _) = direction_to(&o, &pos(lat, lon, h), 0.13);
        if e < wanted {
            lo = h;
        } else {
            hi = h;
        }
    }
    (
        t,
        Cone {
            peak: (lat, lon, 0.5 * (lo + hi)),
            radius: 2_000.0,
        },
    )
}

fn request(mode: SearchMode, cone: &Cone, t0: f64, days: f64) -> SearchRequest {
    let iso = |t: f64| UtcInstant::from_unix_seconds(t).expect("t").to_iso8601();
    let d = 0.0135; // ≈ 1,5 km
    let json = serde_json::json!({
        "mode": mode,
        "body": "moon",
        "target": { "latitudeDeg": cone.peak.0, "longitudeDeg": cone.peak.1 },
        "observer": { "latitudeDeg": OBS.0, "longitudeDeg": OBS.1, "heightAboveGroundM": 1.6 },
        "searchArea": [
            { "latitudeDeg": OBS.0 - d, "longitudeDeg": OBS.1 - d },
            { "latitudeDeg": OBS.0 - d, "longitudeDeg": OBS.1 + d },
            { "latitudeDeg": OBS.0 + d, "longitudeDeg": OBS.1 + d },
            { "latitudeDeg": OBS.0 + d, "longitudeDeg": OBS.1 - d }
        ],
        "startUtc": iso(t0 - days * 86_400.0),
        "endUtc": iso(t0 + days * 86_400.0),
        "composition": { "horizontalDiameters": 0, "verticalDiameters": 0.5, "toleranceDiameters": 0.5 },
        "maxResults": 20
    });
    serde_json::from_value(json).expect("Auftrag")
}

fn t(iso: &str) -> f64 {
    UtcInstant::parse_iso8601(iso).expect("t").unix_seconds()
}

#[test]
fn date_search_finds_the_constructed_moment() {
    let (t0, cone) = scenario();
    let req = request(SearchMode::Dates, &cone, t0, 2.0);
    let r = run_search(&req, &cone, &SofaEphemeris, &|_, _| true)
        .expect("Suche")
        .value;
    assert!(!r.candidates.is_empty(), "{:?}", r.explanation);
    let best = r
        .candidates
        .iter()
        .min_by(|a, b| (t(&a.utc) - t0).abs().total_cmp(&(t(&b.utc) - t0).abs()))
        .expect("Treffer");
    assert!((t(&best.utc) - t0).abs() < 120.0, "Zeit {} statt t0", best.utc);
    assert!(best.error_diameters < 0.1, "Abweichung {}", best.error_diameters);
    assert!((best.offset_diameters[1] - 0.5).abs() < 0.1);
    assert!(t(&best.window_utc[0]) <= t(&best.utc) && t(&best.utc) <= t(&best.window_utc[1]));
    assert!(best.sight.visible);
    assert!(best.illumination.is_some());
}

#[test]
fn location_search_finds_points_on_the_moon_line() {
    let (t0, cone) = scenario();
    let req = request(SearchMode::Locations, &cone, t0, 0.5);
    let r = run_search(&req, &cone, &SofaEphemeris, &|_, _| true)
        .expect("Suche")
        .value;
    assert!(!r.candidates.is_empty(), "{:?} / {:?}", r.explanation, r.rejections);
    let area = req.search_area.as_ref().expect("Gebiet");
    let (la0, la1) = (area[0].latitude_deg, area[2].latitude_deg);
    let (lo0, lo1) = (area[0].longitude_deg, area[2].longitude_deg);
    for c in &r.candidates {
        assert!(c.error_diameters <= 0.5, "Rang {}: {}", c.rank, c.error_diameters);
        assert!((la0..=la1).contains(&c.observer.latitude_deg) && (lo0..=lo1).contains(&c.observer.longitude_deg));
        // Unabhängige Nachrechnung am gefundenen Standort.
        let o = pos(c.observer.latitude_deg, c.observer.longitude_deg, 1.6);
        let (az_t, el_t, _) = direction_to(&o, &pos(cone.peak.0, cone.peak.1, cone.peak.2), 0.13);
        let (az, el, sd) = exact(&SofaEphemeris, Body::Moon, &o, t(&c.utc)).expect("Mond");
        let el = RefractionModel::Standard.atmosphere().apparent_elevation_deg(el);
        let h = (az - az_t) * el_t.to_radians().cos() / (2.0 * sd);
        let v = (el - el_t) / (2.0 * sd);
        assert!(
            h.hypot(v - 0.5) <= 0.5 + 0.02,
            "Nachrechnung Rang {}: h {h:.3} v {v:.3}",
            c.rank
        );
    }
    // Der konstruierte Standort (Mitte des Gebiets) liegt auf einer Mondlinie nahe t0.
    assert!(
        r.candidates.iter().any(|c| (t(&c.utc) - t0).abs() < 1800.0),
        "kein Treffer nahe t0"
    );
    // Ranking deterministisch: gleiche Eingabe, gleiche Treffer.
    let again = run_search(&req, &cone, &SofaEphemeris, &|_, _| true)
        .expect("Suche")
        .value;
    assert_eq!(again.candidates, r.candidates);
}

/// T-08: Suchauftrag mit unmöglicher Geometrie – keine Treffer, verständliche Ursache.
#[test]
fn impossible_geometry_yields_no_hits_with_reason() {
    // Spitze 8 km hoch in 1,2 km Entfernung: Höhenwinkel ≈ 81°, den der Mond bei 46,5° N nie erreicht.
    let (t0, _) = scenario();
    let steep = Cone {
        peak: (OBS.0 + 0.0108, OBS.1, 8_000.0),
        radius: 1_000.0,
    };
    let req = request(SearchMode::Dates, &steep, t0, 30.0);
    let r = run_search(&req, &steep, &SofaEphemeris, &|_, _| true)
        .expect("Suche")
        .value;
    assert!(r.candidates.is_empty());
    assert!(
        r.explanation.iter().any(|e| e.contains("nie")),
        "Erklärung: {:?}",
        r.explanation
    );
}

/// SRCH-002: Eine nicht erfüllbare Bedingung wird ausgewiesen, nicht durch Treffer ersetzt.
#[test]
fn unsatisfiable_constraint_is_reported() {
    let (t0, cone) = scenario();
    let mut req = request(SearchMode::Dates, &cone, t0, 2.0);
    req.constraints.sun_elevation_deg = Some([80.0, 90.0]);
    let r = run_search(&req, &cone, &SofaEphemeris, &|_, _| true)
        .expect("Suche")
        .value;
    assert!(r.candidates.is_empty());
    let rej = r
        .rejections
        .iter()
        .find(|x| x.code == "SUN_ELEVATION")
        .expect("Ausweis");
    assert!(rej.count >= 1);
    assert!(r.explanation.iter().any(|e| e.contains("Sonnenhöhe")));
}

/// SRCH-003: Gewichtsänderung ändert den Score deterministisch und nachvollziehbar.
#[test]
fn weight_change_changes_score_as_documented() {
    let (t0, cone) = scenario();
    let mut req = request(SearchMode::Dates, &cone, t0, 2.0);
    let a = run_search(&req, &cone, &SofaEphemeris, &|_, _| true)
        .expect("Suche")
        .value;
    req.weights = Weights {
        composition: 0.1,
        sight: 0.1,
        astronomy: 1.0,
        accessibility: 0.0,
        weather: 0.0,
    };
    let b = run_search(&req, &cone, &SofaEphemeris, &|_, _| true)
        .expect("Suche")
        .value;
    assert_eq!(a.candidates.len(), b.candidates.len());
    for r in [&a, &b] {
        for c in &r.candidates {
            let sum: f64 = c
                .scores
                .iter()
                .map(|s| {
                    let w = r
                        .criteria
                        .iter()
                        .find(|k| k.id == s.id)
                        .expect("Kriterium")
                        .effective_weight;
                    w * s.score
                })
                .sum();
            assert!((sum - c.score).abs() < 1e-12, "Score = Σ Gewicht · Einzel-Score");
        }
    }
    let first = |r: &pp_search::SearchReport| {
        r.candidates
            .iter()
            .find(|c| (t(&c.utc) - t0).abs() < 120.0)
            .cloned()
            .expect("Treffer")
    };
    let (ca, cb) = (first(&a), first(&b));
    assert_eq!(ca.utc, cb.utc, "Treffer unverändert");
    assert!((ca.score - cb.score).abs() > 1e-6, "Score ändert sich");
    let w_astro = b
        .criteria
        .iter()
        .find(|k| k.id == "astronomy")
        .expect("k")
        .effective_weight;
    assert!((w_astro - 1.0 / 1.2).abs() < 1e-12);
}

#[test]
fn cancel_stops_the_search() {
    let (t0, cone) = scenario();
    let req = request(SearchMode::Dates, &cone, t0, 60.0);
    let err = run_search(&req, &cone, &SofaEphemeris, &|_, _| false).expect_err("Abbruch");
    assert_eq!(err.code(), "E_CANCELLED");
}

/// SRCH-004 (P4 Etappe 3): Dieselbe Suche in Monatsabschnitten – mit Unterbrechung und Wiederaufnahme aus dem
/// gespeicherten JSON-Zwischenstand – liefert dieselben Treffer wie die Suche am Stück.
#[test]
fn chunked_search_with_resume_matches_the_single_run() {
    use pp_core::provenance::CalculationResult;
    use pp_search::jobs::{chunk_request, merge, plan_chunks};
    use pp_search::SearchReport;

    let (t0, cone) = scenario();
    let req = request(SearchMode::Dates, &cone, t0, 45.0);
    let single = run_search(&req, &cone, &SofaEphemeris, &|_, _| true)
        .expect("Suche am Stück")
        .value;
    assert!(
        single.candidates.len() >= 2,
        "mehrere Treffer erwartet: {:?}",
        single.explanation
    );

    let chunks = plan_chunks(&req).expect("Abschnitte");
    assert!(chunks.len() >= 3, "Zeitraum über mindestens drei Monate");
    // Erste Hälfte rechnen, Stand als JSON ablegen (wie in der Datenbank), dann fortsetzen.
    let half = chunks.len() / 2;
    let mut acc: Option<CalculationResult<SearchReport>> = None;
    for c in &chunks[..half] {
        let r = run_search(&chunk_request(&req, c), &cone, &SofaEphemeris, &|_, _| true).expect("Abschnitt");
        acc = Some(merge(acc, r, req.max_results));
    }
    let saved = serde_json::to_string(&acc).expect("speichern");
    let mut acc: Option<CalculationResult<SearchReport>> = serde_json::from_str(&saved).expect("laden");
    for c in &chunks[half..] {
        let r = run_search(&chunk_request(&req, c), &cone, &SofaEphemeris, &|_, _| true).expect("Abschnitt");
        acc = Some(merge(acc, r, req.max_results));
    }
    let chunked = acc.expect("Ergebnis").value;

    assert_eq!(
        chunked.candidates.len(),
        single.candidates.len(),
        "gleich viele Treffer, keine Doppelten"
    );
    for (a, b) in chunked.candidates.iter().zip(&single.candidates) {
        assert_eq!(a.rank, b.rank);
        assert!((t(&a.utc) - t(&b.utc)).abs() < 5.0, "{} gegen {}", a.utc, b.utc);
        assert!((a.score - b.score).abs() < 1e-3, "Score {} gegen {}", a.score, b.score);
    }
}

/// Abschnitte: Kalendermonate (UTC), lückenlos, mit 1 h Überlappung; höchstens 10 Jahre.
#[test]
fn job_chunks_are_calendar_months_with_overlap() {
    use pp_search::jobs::plan_chunks;
    let (t0, cone) = scenario();
    let mut req = request(SearchMode::Dates, &cone, t0, 1.0);
    req.start_utc = "2026-12-18T10:00:00Z".into();
    req.end_utc = "2027-03-01T00:00:00Z".into();
    let c = plan_chunks(&req).expect("Abschnitte");
    let got: Vec<(&str, &str)> = c.iter().map(|c| (c.start_utc.as_str(), c.end_utc.as_str())).collect();
    assert_eq!(
        got,
        [
            ("2026-12-18T10:00:00Z", "2027-01-01T01:00:00Z"),
            ("2027-01-01T00:00:00Z", "2027-02-01T01:00:00Z"),
            ("2027-02-01T00:00:00Z", "2027-03-01T00:00:00Z"),
        ]
    );
    req.end_utc = "2036-12-18T10:00:00Z".into();
    assert_eq!(
        plan_chunks(&req).expect("10 Jahre").len(),
        121,
        "erster Abschnitt 13,6 Tage"
    );
    // Handtest: 01.01.2027–31.12.2036 Ortszeit = 2026-12-31T23:00Z bis 2036-12-31T23:00Z.
    req.start_utc = "2026-12-31T23:00:00Z".into();
    req.end_utc = "2036-12-31T23:00:00Z".into();
    let c = plan_chunks(&req).expect("Handtest");
    assert_eq!(c.len(), 120, "die Stunde im Dezember 2026 gehört zum Januar");
    assert_eq!(
        (c[0].start_utc.as_str(), c[0].end_utc.as_str()),
        ("2026-12-31T23:00:00Z", "2027-02-01T01:00:00Z")
    );
    assert_eq!(c[119].start_utc, "2036-12-01T00:00:00Z");
    req.start_utc = "2026-12-18T10:00:00Z".into();
    req.end_utc = "2037-01-01T00:00:00Z".into();
    assert!(plan_chunks(&req).is_err(), "über 10 Jahre");
}

/// Gehzeit = Luftlinie vom Ausgangspunkt mit 5 km/h (nur für den Test); jenseits von 2 km nicht erreichbar.
struct Beeline(f64, f64);

impl AccessField for Beeline {
    fn walking_minutes(&self, lat: f64, lon: f64) -> Option<f64> {
        let dy = (lat - self.0).to_radians() * 6_371_000.0;
        let dx = (lon - self.1).to_radians() * 6_371_000.0 * self.0.to_radians().cos();
        let d = dx.hypot(dy);
        (d <= 2_000.0).then(|| d / 5_000.0 * 60.0)
    }
}

/// Erreichbarkeit als Bedingung und Kriterium: Treffer jenseits der Gehzeit fallen weg, der Score folgt der Gehzeit.
#[test]
fn location_search_respects_the_walking_time_limit() {
    let (t0, cone) = scenario();
    let mut req = request(SearchMode::Locations, &cone, t0, 0.5);
    let free = run_search(&req, &cone, &SofaEphemeris, &|_, _| true)
        .expect("Suche")
        .value;
    req.access = Some(AccessRequest {
        start_latitude_deg: OBS.0,
        start_longitude_deg: OBS.1,
        max_minutes: 10.0,
    });
    req.weights = Weights {
        accessibility: 1.0,
        ..Weights::default()
    };
    let field = Beeline(OBS.0, OBS.1);
    let r = run_search_with_access(&req, &cone, &SofaEphemeris, Some(&field), &|_, _| true)
        .expect("Suche")
        .value;
    assert!(!r.candidates.is_empty(), "{:?} / {:?}", r.explanation, r.rejections);
    // Ohne Grenze liegen Treffer jenseits von 833 m (sonst prüfte der Test nichts).
    let beyond = |c: &pp_search::Candidate| {
        Beeline(OBS.0, OBS.1)
            .walking_minutes(c.observer.latitude_deg, c.observer.longitude_deg)
            .is_none_or(|m| m > 10.0)
    };
    assert!(free.candidates.iter().any(beyond), "alle freien Treffer liegen nah");
    assert!(r.rejections.iter().any(|x| x.code == "ACCESS"), "{:?}", r.rejections);
    for c in &r.candidates {
        let m = c.walking_minutes.expect("Gehzeit");
        // 10 min bei 5 km/h = 833 m Luftlinie.
        let d = m / 60.0 * 5_000.0;
        assert!(m <= 10.0 && d <= 833.4, "Gehzeit {m}");
        let s = c
            .scores
            .iter()
            .find(|s| s.id == "accessibility")
            .expect("Erreichbarkeit");
        assert!(
            (s.score - (1.0 - m / 10.0)).abs() < 1e-12,
            "Score {} bei {m} min",
            s.score
        );
    }
    let k = r.criteria.iter().find(|k| k.id == "accessibility").expect("Kriterium");
    assert!(k.available && k.effective_weight > 0.0);
}

/// Terminsuche: Ist der feste Standort zu weit weg, gibt es keine Treffer, und die Ursache steht dabei.
#[test]
fn date_search_reports_an_unreachable_observer() {
    let (t0, cone) = scenario();
    let mut req = request(SearchMode::Dates, &cone, t0, 2.0);
    req.access = Some(AccessRequest {
        start_latitude_deg: OBS.0 + 0.012,
        start_longitude_deg: OBS.1,
        max_minutes: 30.0,
    });
    // Ausgangspunkt ≈ 1,3 km entfernt: 16 min – innerhalb der Grenze, also Treffer.
    let near = Beeline(OBS.0 + 0.012, OBS.1);
    let ok = run_search_with_access(&req, &cone, &SofaEphemeris, Some(&near), &|_, _| true)
        .expect("Suche")
        .value;
    assert!(!ok.candidates.is_empty());
    assert!(ok
        .candidates
        .iter()
        .all(|c| c.walking_minutes.is_some_and(|m| m < 30.0)));
    // Grenze 5 min: nicht erreichbar.
    req.access = req.access.map(|a| AccessRequest { max_minutes: 5.0, ..a });
    let r = run_search_with_access(&req, &cone, &SofaEphemeris, Some(&near), &|_, _| true)
        .expect("Suche")
        .value;
    assert!(r.candidates.is_empty());
    assert!(
        r.explanation.iter().any(|e| e.contains("nicht in 5,00 min erreichbar")),
        "{:?}",
        r.explanation
    );
    // Ausserhalb des Netzes: eigene Ursache.
    let far = Beeline(OBS.0 + 0.2, OBS.1);
    let r = run_search_with_access(&req, &cone, &SofaEphemeris, Some(&far), &|_, _| true)
        .expect("Suche")
        .value;
    assert!(
        r.rejections.iter().any(|x| x.code == "ACCESS_UNREACHABLE"),
        "{:?}",
        r.rejections
    );
}

#[test]
fn access_without_a_walking_field_is_refused() {
    let (t0, cone) = scenario();
    let mut req = request(SearchMode::Dates, &cone, t0, 1.0);
    req.access = Some(AccessRequest {
        start_latitude_deg: OBS.0,
        start_longitude_deg: OBS.1,
        max_minutes: 30.0,
    });
    assert!(run_search(&req, &cone, &SofaEphemeris, &|_, _| true).is_err());
    req.access = Some(AccessRequest {
        max_minutes: 2.0,
        ..req.access.expect("access")
    });
    assert!(req.validate().is_err(), "unter 5 min ist ungültig");
}
