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
use pp_skyquality::quality::DEFAULT_GC_MIN_ELEVATION_DEG;
use pp_skyquality::{assess, LightPollution, QualityInput, SkyQualityReport};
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

/// Himmelsqualität am aktiven Standort.
#[tauri::command]
pub async fn sky_quality(
    app: tauri::AppHandle,
    request: SkyQualityRequest,
) -> CmdResult<CalculationResult<SkyQualityReport>> {
    tauri::async_runtime::spawn_blocking(move || {
        let zone = TimeZoneId::parse(&request.time_zone)?;
        let day = chrono::NaiveDate::parse_from_str(&request.date, "%Y-%m-%d")
            .map_err(|_| CommandError::new("E_INVALID_TIMESTAMP", format!("Datum nicht lesbar: {}", request.date)))?;
        let noon = |d: chrono::NaiveDate| -> CmdResult<UtcInstant> {
            let t = d
                .and_hms_opt(12, 0, 0)
                .ok_or_else(|| CommandError::new("E_INVALID_TIMESTAMP", "Datum ungültig"))?;
            Ok(local_to_utc(t, zone, AmbiguityPolicy::Earlier)?)
        };
        let next = day
            .succ_opt()
            .ok_or_else(|| CommandError::new("E_INVALID_TIMESTAMP", "Datum ungültig"))?;
        let (from, to) = (noon(day)?, noon(next)?);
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
