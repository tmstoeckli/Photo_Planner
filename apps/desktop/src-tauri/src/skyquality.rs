//! Himmelsqualität (AST-008) und Fenster des galaktischen Zentrums (AST-004), P3 Etappe 3, ADR-0020.
//! Lichtverschmutzung aus importierten Ausschnitten des Falchi-Atlas (kein Netz; der Atlas kommt vom Benutzer).

use crate::{dem_read, on_ground, stamp, AppState, CmdResult, CommandError, GroundPoint};
use pp_core::atmosphere::RefractionModel;
use pp_core::provenance::{
    units_map, CalculationResult, DataSourceRef, MethodInfo, Uncertainty, Warning, WarningCode,
    CALCULATION_RESULT_SCHEMA_VERSION,
};
use pp_core::time::local::local_to_utc;
use pp_core::time::{AmbiguityPolicy, TimeZoneId, UtcInstant};
use pp_offline::lightpollution;
use pp_offline::BBox;
use pp_skyquality::arch::{
    arch_timeline, milky_way_arch, ArchInput, ArchStep, MilkyWayArch, TerrainEdge, TIMELINE_STEP_S,
};
use pp_skyquality::object::DEFAULT_OBJECT_MIN_ELEVATION_DEG;
use pp_skyquality::quality::DEFAULT_GC_MIN_ELEVATION_DEG;
use pp_skyquality::{
    assess, object_window, LightPollution, ObjectWindow, ObjectWindowInput, QualityInput, SkyQualityReport,
};
use serde::{Deserialize, Serialize};
use tauri::Manager;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SkyQualityRequest {
    camera: GroundPoint,
    /// Zeitpunkt der Einzelkriterien.
    utc: String,
    /// Lokales Datum `YYYY-MM-DD`: untersucht wird die Nacht von 12 Uhr dieses Tages bis 12 Uhr am Folgetag.
    date: String,
    time_zone: String,
    #[serde(default)]
    refraction: RefractionModel,
    /// Mindesthöhe des galaktischen Zentrums [°] (Vorgabe 10°).
    gc_min_elevation_deg: Option<f64>,
}

/// Zeitraum einer Nacht: 12 Uhr des lokalen Datums bis 12 Uhr am Folgetag.
fn night_span(date: &str, time_zone: &str) -> CmdResult<(UtcInstant, UtcInstant)> {
    let zone = TimeZoneId::parse(time_zone)?;
    let day = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .map_err(|_| CommandError::new("E_INVALID_TIMESTAMP", format!("Datum nicht lesbar: {date}")))?;
    let noon = |d: chrono::NaiveDate| -> CmdResult<UtcInstant> {
        let t = d
            .and_hms_opt(12, 0, 0)
            .ok_or_else(|| CommandError::new("E_INVALID_TIMESTAMP", "Datum ungültig"))?;
        Ok(local_to_utc(t, zone, AmbiguityPolicy::Earlier)?)
    };
    let next = day
        .succ_opt()
        .ok_or_else(|| CommandError::new("E_INVALID_TIMESTAMP", "Datum ungültig"))?;
    Ok((noon(day)?, noon(next)?))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ObjectWindowRequest {
    camera: GroundPoint,
    /// Kennung aus der Himmelssuche (`DSO NGC0224`, `HIP 32349`, `IAU Sirius`, `CON Ori`).
    target_id: String,
    /// Zeitpunkt der Einzelwerte (Mondabstand).
    utc: String,
    /// Lokales Datum der Nacht `YYYY-MM-DD` (12 Uhr bis 12 Uhr).
    date: String,
    time_zone: String,
    #[serde(default)]
    refraction: RefractionModel,
    /// Mindesthöhe [°] (Vorgabe 30°).
    min_elevation_deg: Option<f64>,
}

/// Objektbahn und Sichtbarkeitsfenster eines Himmelsobjekts in einer Nacht (AST-006, UC-03).
#[tauri::command]
pub async fn sky_object_window(
    app: tauri::AppHandle,
    request: ObjectWindowRequest,
) -> CmdResult<CalculationResult<ObjectWindow>> {
    tauri::async_runtime::spawn_blocking(move || {
        let (from, to) = night_span(&request.date, &request.time_zone)?;
        let state = app.state::<AppState>();
        let camera = {
            let dem = dem_read(&state)?;
            on_ground(dem.set(), request.camera)?
        };
        let cat = crate::sky::catalog(&state);
        let target = crate::sky::data()?
            .resolve(cat.as_deref(), &request.target_id)
            .map_err(|e| CommandError::new(e.code, e.message))?;
        let mut sources = vec![DataSourceRef {
            id: "sofa-ephemerides".into(),
            version: "sofars 0.6.3 (IAU SOFA moon98/epv00, c2t06a, ab)".into(),
        }];
        if target.deep_sky.is_some() {
            sources.push(DataSourceRef {
                id: "openngc".into(),
                version: pp_sky::deepsky::OPENNGC_VERSION.into(),
            });
        } else if request.target_id.starts_with("HIP ") && cat.is_some() {
            sources.push(DataSourceRef {
                id: "hipparcos".into(),
                version: "ESA 1997 (CDS I/239)".into(),
            });
        }
        let window = object_window(
            &pp_astro::SofaEphemeris,
            &ObjectWindowInput {
                observer: &camera,
                object: target.star,
                instant: UtcInstant::parse_iso8601(&request.utc)?,
                window_from: from,
                window_to: to,
                refraction: request.refraction,
                min_elevation_deg: request.min_elevation_deg.unwrap_or(DEFAULT_OBJECT_MIN_ELEVATION_DEG),
            },
        )?;
        Ok(stamp(CalculationResult {
            schema_version: CALCULATION_RESULT_SCHEMA_VERSION,
            value: window,
            units: units_map(&[
                ("elevationDeg", "deg"),
                ("azimuthDeg", "deg"),
                ("minElevationDeg", "deg"),
                ("moonSeparationDeg", "deg"),
            ]),
            method: MethodInfo {
                id: "object-window.v1".into(),
                description:
                    "Objektbahn in 5-Minuten-Schritten (scheinbarer Ort mit SOFA, gewähltes Refraktionsmodell); \
                              Fenster = astronomische Nacht und Objekt über der Mindesthöhe, ohne störenden Mond \
                              (Mond unter dem Horizont oder ≤ 10 % beleuchtet); AST-006/UC-03"
                        .into(),
                implementation_version: env!("CARGO_PKG_VERSION").into(),
            },
            sources,
            uncertainty: Uncertainty::unknown(
                "Örter auf Bogensekunden (gegen SOFA atco13 < 1″); Fenstergrenzen auf ±5 min; Refraktion in \
                 Horizontnähe modellabhängig.",
            ),
            warnings: vec![Warning::new(
                WarningCode::ApproximateModel,
                "Fenster in 5-Minuten-Schritten; Grenzen auf ±5 min genau.",
            )],
            calculated_at: None,
        }))
    })
    .await
    .map_err(|e| CommandError::new("E_SKY_QUALITY", e.to_string()))?
}

/// Himmelsqualität am aktiven Standort.
#[tauri::command]
pub async fn sky_quality(
    app: tauri::AppHandle,
    request: SkyQualityRequest,
) -> CmdResult<CalculationResult<SkyQualityReport>> {
    tauri::async_runtime::spawn_blocking(move || {
        let (from, to) = night_span(&request.date, &request.time_zone)?;
        let state = app.state::<AppState>();
        let camera = {
            let dem = dem_read(&state)?;
            on_ground(dem.set(), request.camera)?
        };
        let (lat, lon) = (camera.latitude().degrees(), camera.longitude().degrees());
        let mut sources = vec![DataSourceRef {
            id: "sofa-ephemerides".into(),
            version: "sofars 0.6.3 (IAU SOFA moon98/epv00, g2icrs)".into(),
        }];
        let mut light = None;
        for p in lightpollution::covering(state.offline.store(), lat, lon) {
            match lightpollution::load(&p) {
                Ok(g) => {
                    if let Some(v) = g.sample(lat, lon) {
                        light = Some(LightPollution::from_artificial(v, p.manifest.label.clone()));
                        sources.push(DataSourceRef {
                            id: lightpollution::REGISTER_ID.into(),
                            version: format!("Falchi et al. 2016 (Paket {})", p.manifest.id),
                        });
                        break;
                    }
                }
                Err(e) => eprintln!("Lichtverschmutzungs-Paket {} nicht lesbar: {}", p.manifest.id, e.message),
            }
        }
        let report = assess(
            &pp_astro::SofaEphemeris,
            &QualityInput {
                observer: &camera,
                instant: UtcInstant::parse_iso8601(&request.utc)?,
                window_from: from,
                window_to: to,
                light,
                refraction: request.refraction,
                gc_min_elevation_deg: request.gc_min_elevation_deg.unwrap_or(DEFAULT_GC_MIN_ELEVATION_DEG),
            },
        )?;
        let warnings = vec![
            Warning::new(
                WarningCode::ApproximateModel,
                "Bortle-Klasse und Gesamtbewertung sind Schätzungen: Atlaswerte gelten für den Zenit bei klarem Himmel \
                 (Modell 2014/15, ohne Mond, Wolken und Horizontaufhellung).",
            ),
            Warning::new(
                WarningCode::ApproximateModel,
                "Fenster in 5-Minuten-Schritten; Grenzen auf ±5 min genau.",
            ),
        ];
        Ok(stamp(CalculationResult {
            schema_version: CALCULATION_RESULT_SCHEMA_VERSION,
            value: report,
            units: units_map(&[
                ("sunElevationDeg", "deg"),
                ("galacticCenterElevationDeg", "deg"),
                ("lightPollution.artificialMcdM2", "mcd/m^2"),
                ("lightPollution.zenithSqm", "mag/arcsec^2"),
            ]),
            method: MethodInfo {
                id: "skyquality.v1".into(),
                description: "Einzelkriterien Dunkelheit (Sonnenhöhe), Mond (Höhe, beleuchteter Anteil), Lichtverschmutzung \
                              (Falchi-Atlas → mag/″² → Bortle-Näherung), galaktisches Zentrum (Sgr A*, SOFA); \
                              Gesamtbewertung = schlechtestes Kriterium (AST-008, AST-004)"
                    .into(),
                implementation_version: env!("CARGO_PKG_VERSION").into(),
            },
            sources,
            uncertainty: Uncertainty::unknown(
                "Astronomische Grössen wie Sonne/Mond/Sterne (Bogensekunden); Lichtverschmutzung und Bortle-Klasse sind \
                 Modellschätzungen ohne belegte Schranke.",
            ),
            warnings,
            calculated_at: None,
        }))
    })
    .await
    .map_err(|e| CommandError::new("E_SKY_QUALITY", e.to_string()))?
}

/// Ergebnis des Atlas-Imports.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LightImport {
    id: String,
    rows: usize,
    cols: usize,
    size_bytes: u64,
    min_mcd_m2: f64,
    max_mcd_m2: f64,
}

/// Schneidet ein Gebiet aus dem Falchi-Atlas (GeoTIFF des Benutzers) aus und speichert es als Paket.
#[tauri::command]
pub async fn lightpollution_import(
    app: tauri::AppHandle,
    path: String,
    bbox: BBox,
    region_name: String,
) -> CmdResult<LightImport> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        crate::offline::ensure_idle(&state.offline)?;
        let name = region_name.trim();
        let (installed, grid) = lightpollution::import(
            state.offline.store(),
            std::path::Path::new(&path),
            bbox,
            if name.is_empty() { "Gebiet".into() } else { name.into() },
            // Datenstand des Atlas: VIIRS 2014, Veröffentlichung 2016-06-10
            "2016-06-10T00:00:00Z".into(),
        )?;
        let finite = grid.values.iter().filter(|v| v.is_finite()).map(|v| f64::from(*v));
        let (min, max) = finite.fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
        Ok(LightImport {
            id: installed.manifest.id,
            rows: grid.rows,
            cols: grid.cols,
            size_bytes: installed.manifest.size_bytes,
            min_mcd_m2: min,
            max_mcd_m2: max,
        })
    })
    .await
    .map_err(|e| CommandError::new("E_PACKAGE", e.to_string()))?
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MilkyWayRequest {
    camera: GroundPoint,
    /// Zeitpunkt des Bogens.
    utc: String,
    /// Lokales Datum der Nacht `YYYY-MM-DD` (12 Uhr bis 12 Uhr) für den Verlauf.
    date: String,
    time_zone: String,
    #[serde(default)]
    refraction: RefractionModel,
    /// Geländekante der Horizontmaske (beobachtete Höhen) für Fusspunkte und Sichtbarkeit des Zentrums.
    #[serde(default)]
    terrain: Option<TerrainEdge>,
}

/// Milchstrassenbogen und sein Verlauf in der Nacht.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MilkyWayReport {
    arch: MilkyWayArch,
    /// Verlauf von 12 Uhr bis 12 Uhr im Schritt 15 min.
    timeline: Vec<ArchStep>,
}

/// Milchstrassenbogen im 360°-Horizont (AST-004, UC-02, P3 Etappe 10, ADR-0027).
#[tauri::command]
pub async fn milky_way(
    app: tauri::AppHandle,
    request: MilkyWayRequest,
) -> CmdResult<CalculationResult<MilkyWayReport>> {
    tauri::async_runtime::spawn_blocking(move || {
        let (from, to) = night_span(&request.date, &request.time_zone)?;
        let state = app.state::<AppState>();
        let camera = {
            let dem = dem_read(&state)?;
            on_ground(dem.set(), request.camera)?
        };
        let input = ArchInput {
            observer: &camera,
            instant: UtcInstant::parse_iso8601(&request.utc)?,
            refraction: request.refraction,
            terrain: request.terrain.as_ref(),
        };
        let arch = milky_way_arch(&pp_astro::SofaEphemeris, &input)?;
        let timeline = arch_timeline(&pp_astro::SofaEphemeris, &input, from, to, TIMELINE_STEP_S)?;
        Ok(stamp(CalculationResult {
            schema_version: CALCULATION_RESULT_SCHEMA_VERSION,
            value: MilkyWayReport { arch, timeline },
            units: units_map(&[("azimuthDeg", "deg"), ("elevationDeg", "deg"), ("lDeg", "deg")]),
            method: MethodInfo {
                id: "milky-way-arch.v1".into(),
                description: "Galaktischer Äquator und Band ±10° (IAU 1958/Hipparcos, SOFA g2icrs) als scheinbare Örter \
                              (SOFA), beobachtete Höhe im gewählten Refraktionsmodell; Scheitel = höchster Punkt des \
                              Äquators, Neigung = Scheitelhöhe ohne Refraktion, Fusspunkte am mathematischen Horizont \
                              und an der Geländekante; AST-004/UC-02"
                    .into(),
                implementation_version: env!("CARGO_PKG_VERSION").into(),
            },
            sources: vec![DataSourceRef {
                id: "sofa-ephemerides".into(),
                version: "sofars 0.6.3 (IAU SOFA g2icrs, c2t06a, ab)".into(),
            }],
            uncertainty: Uncertainty::unknown(
                "Örter auf Bogensekunden; das Band ±10° ist schematisch (die sichtbare Milchstrasse ist unregelmässig \
                 breit); Fusspunkte am Gelände so genau wie die Horizontmaske.",
            ),
            warnings: vec![Warning::new(
                WarningCode::ApproximateModel,
                "Milchstrassenband schematisch (galaktische Breite ±10°), nicht die tatsächliche Helligkeitsverteilung.",
            )],
            calculated_at: None,
        }))
    })
    .await
    .map_err(|e| CommandError::new("E_SKY_QUALITY", e.to_string()))?
}
