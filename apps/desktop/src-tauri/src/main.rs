//! PhotoPlanner Pro – Desktop-Shell (Tauri 2, ADR-0008).
//!
//! Die Commands nehmen und liefern nur versionierte Verträge bzw. Ergebnis-Hüllen (JSON).
//! Fehler gehen mit stabilem Code an die Oberfläche (`docs/fehlercodes.md`). Gerechnet wird
//! ausschliesslich in den Kern-Crates.

// Unter Windows im Release kein zusätzliches Konsolenfenster.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod backup;
mod data;
mod dem_store;
mod exchange;
mod jobs;
mod mobile_export;
mod obstacles;
mod offline;
mod photo_calibration;
mod planets;
mod plugins;
mod sky;
mod skyobjects;
mod skyquality;
mod sync_auto;
mod terrain_3d;
mod weather;

use pp_astro::{moon_illumination, Illumination, SofaEphemeris};
use pp_core::atmosphere::RefractionModel;
use pp_core::coords::{GeodeticPosition, Height};
use pp_core::provenance::CalculationResult;
use pp_core::provenance::DataSourceRef;
use pp_core::time::local::local_to_utc;
use pp_core::time::{AmbiguityPolicy, TimeZoneId, UtcInstant};
use pp_geo::shapes::{ShapeMeasure, ShapePoint};
use pp_geo::{
    horizon_mask as mask, line_of_sight as los, measure, refraction_variants, ElevationModel, HorizonMask, LineOfSight,
    LineOfSightSettings, Measurement, RefractionVariant,
};
use pp_photo::equipment::{builtin_profiles, EQUIPMENT_FORMAT, EQUIPMENT_SCHEMA_VERSION};
use pp_photo::{camera::field_of_view as fov, CameraRigV1, EquipmentLibrary, EquipmentProfile, FieldOfView};
use pp_storage::places::{PlacePoint, SavedPlace};
use pp_storage::shapes::Shape;
use pp_storage::{ChecklistTemplateInfo, ImportReport, ProjectStore, ProjectSummary};
use pp_viewfinder::{compose, day_events, DayEvents, Scene, SceneInput};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Mutex, RwLock};
use tauri::Manager;

/// Fehler an die Oberfläche: stabiler Code + Meldung.
#[derive(Debug, Serialize)]
pub(crate) struct CommandError {
    code: &'static str,
    message: String,
}

impl CommandError {
    pub(crate) fn new(code: &'static str, message: impl Into<String>) -> Self {
        CommandError {
            code,
            message: message.into(),
        }
    }
}

impl From<pp_core::CoreError> for CommandError {
    fn from(e: pp_core::CoreError) -> Self {
        CommandError::new(e.code(), e.to_string())
    }
}

impl From<pp_storage::StorageError> for CommandError {
    fn from(e: pp_storage::StorageError) -> Self {
        CommandError::new(e.code(), e.to_string())
    }
}

pub(crate) type CmdResult<T> = Result<T, CommandError>;

pub(crate) struct AppState {
    store: Mutex<ProjectStore>,
    database_path: PathBuf,
    dem: RwLock<dem_store::DemStore>,
    jobs: jobs::JobControl,
    offline: offline::OfflineState,
    sky: sky::SkyCache,
    obstacles: obstacles::ObstacleCache,
    planets: planets::PlanetSearchControl,
    sync_auto: sync_auto::SyncAuto,
}

fn lock(state: &AppState) -> CmdResult<std::sync::MutexGuard<'_, ProjectStore>> {
    state.store.lock().map_err(|_| {
        CommandError::new(
            "E_STORAGE_DATABASE",
            "Projektspeicher ist nach einem früheren Fehler gesperrt",
        )
    })
}

pub(crate) fn dem_read(state: &AppState) -> CmdResult<std::sync::RwLockReadGuard<'_, dem_store::DemStore>> {
    state
        .dem
        .read()
        .map_err(|_| CommandError::new("E_DEM_STORE", "Höhenmodell ist nach einem früheren Fehler gesperrt"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EngineInfo {
    version: &'static str,
    database_path: String,
}

#[tauri::command]
fn engine_info(state: tauri::State<'_, AppState>) -> EngineInfo {
    EngineInfo {
        version: env!("CARGO_PKG_VERSION"),
        database_path: state.database_path.display().to_string(),
    }
}

#[tauri::command]
fn field_of_view(camera_rig: CameraRigV1) -> CmdResult<CalculationResult<FieldOfView>> {
    let rig = camera_rig.validate()?;
    Ok(stamp(fov(&rig)))
}

/// Fotorechner (CAL-001…005, P3 Etappe 1): alle Rechner für alle Kombinationen in einem Durchgang.
#[tauri::command]
fn photo_calc(request: pp_calc::PhotoCalcRequest) -> CmdResult<CalculationResult<pp_calc::PhotoCalcReport>> {
    Ok(stamp(pp_calc::calculate(request)?))
}

/// Setzt den Rechenzeitpunkt (FR-003). Der Kern liest keine Systemuhr; das macht die Anwendungsschicht.
pub(crate) fn stamp<T>(mut result: CalculationResult<T>) -> CalculationResult<T> {
    result.calculated_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| UtcInstant::from_unix_seconds(d.as_secs().min(i64::MAX as u64) as f64).ok())
        .map(|t| t.to_iso8601());
    result
}

// ---------- Projekte ----------

#[tauri::command]
fn list_projects(state: tauri::State<'_, AppState>) -> CmdResult<Vec<ProjectSummary>> {
    Ok(lock(&state)?.list_projects()?)
}

#[tauri::command]
fn save_project(state: tauri::State<'_, AppState>, document: String) -> CmdResult<ProjectSummary> {
    Ok(lock(&state)?.save_project(&document)?)
}

#[tauri::command]
fn load_project(state: tauri::State<'_, AppState>, id: String) -> CmdResult<Option<String>> {
    Ok(lock(&state)?.load_project(&id)?)
}

#[tauri::command]
fn delete_project(state: tauri::State<'_, AppState>, id: String) -> CmdResult<bool> {
    Ok(lock(&state)?.delete_project(&id)?)
}

// ---------- Fotoeinsätze (PRJ-001, P3 Etappe 6) ----------

/// Höchstens so viele Fotos je Aufruf.
const MAX_PHOTOS_PER_READ: usize = 500;

/// Ergebnis je Datei: Foto oder Fehlertext.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PhotoReadItem {
    path: String,
    photo: Option<pp_photo::exif::PhotoFile>,
    error: Option<String>,
}

/// Liest EXIF aus eigenen Fotos (nur lesen, nichts kopieren). `time_zone` gilt für Kamerazeiten ohne Versatz.
#[tauri::command]
async fn photo_read(paths: Vec<String>, time_zone: Option<String>) -> CmdResult<Vec<PhotoReadItem>> {
    if paths.len() > MAX_PHOTOS_PER_READ {
        return Err(CommandError::new(
            "E_OUT_OF_RANGE",
            format!("Höchstens {MAX_PHOTOS_PER_READ} Fotos auf einmal einlesen"),
        ));
    }
    let zone = time_zone.as_deref().map(pp_core::time::TimeZoneId::parse).transpose()?;
    tauri::async_runtime::spawn_blocking(move || {
        paths
            .into_iter()
            .map(
                |path| match pp_photo::exif::read_photo(std::path::Path::new(&path), zone) {
                    Ok(photo) => PhotoReadItem {
                        path,
                        photo: Some(photo),
                        error: None,
                    },
                    Err(e) => PhotoReadItem {
                        path,
                        photo: None,
                        error: Some(e.to_string()),
                    },
                },
            )
            .collect()
    })
    .await
    .map_err(|e| CommandError::new("E_PHOTO", e.to_string()))
}

#[tauri::command]
fn list_saved_places(state: tauri::State<'_, AppState>) -> CmdResult<Vec<SavedPlace>> {
    Ok(lock(&state)?.saved_places()?)
}

#[tauri::command]
fn save_place(state: tauri::State<'_, AppState>, place: SavedPlace) -> CmdResult<SavedPlace> {
    Ok(lock(&state)?.save_place(&place, &jobs::now_utc())?)
}

#[tauri::command]
fn delete_place(state: tauri::State<'_, AppState>, id: String) -> CmdResult<()> {
    Ok(lock(&state)?.delete_place(&id)?)
}

#[tauri::command]
fn list_recent_places(state: tauri::State<'_, AppState>) -> CmdResult<Vec<PlacePoint>> {
    Ok(lock(&state)?.recent_places()?)
}

#[tauri::command]
fn remember_place(state: tauri::State<'_, AppState>, place: PlacePoint) -> CmdResult<()> {
    Ok(lock(&state)?.remember_place(&place)?)
}

#[tauri::command]
fn clear_recent_places(state: tauri::State<'_, AppState>) -> CmdResult<()> {
    Ok(lock(&state)?.clear_recent_places()?)
}

#[tauri::command]
fn list_shapes(state: tauri::State<'_, AppState>) -> CmdResult<Vec<Shape>> {
    Ok(lock(&state)?.shapes()?)
}

#[tauri::command]
fn save_shape(state: tauri::State<'_, AppState>, shape: Shape) -> CmdResult<Shape> {
    Ok(lock(&state)?.save_shape(&shape, &jobs::now_utc())?)
}

#[tauri::command]
fn delete_shape(state: tauri::State<'_, AppState>, id: String) -> CmdResult<()> {
    Ok(lock(&state)?.delete_shape(&id)?)
}

#[tauri::command]
fn measure_shape(points: Vec<ShapePoint>, closed: bool) -> CmdResult<ShapeMeasure> {
    Ok(pp_geo::shapes::measure(&points, closed)?)
}

#[tauri::command]
fn list_checklist_templates(state: tauri::State<'_, AppState>) -> CmdResult<Vec<ChecklistTemplateInfo>> {
    Ok(lock(&state)?.list_checklist_templates()?)
}

#[tauri::command]
fn save_checklist_template(state: tauri::State<'_, AppState>, document: String) -> CmdResult<ChecklistTemplateInfo> {
    Ok(lock(&state)?.save_checklist_template(&document)?)
}

#[tauri::command]
fn list_correction_profiles(state: tauri::State<'_, AppState>) -> CmdResult<Vec<ChecklistTemplateInfo>> {
    Ok(lock(&state)?.list_correction_profiles()?)
}

#[tauri::command]
fn save_correction_profile(state: tauri::State<'_, AppState>, document: String) -> CmdResult<ChecklistTemplateInfo> {
    Ok(lock(&state)?.save_correction_profile(&document)?)
}

#[tauri::command]
fn delete_correction_profile(state: tauri::State<'_, AppState>, id: String) -> CmdResult<bool> {
    Ok(lock(&state)?.delete_correction_profile(&id)?)
}

#[tauri::command]
fn delete_checklist_template(state: tauri::State<'_, AppState>, id: String) -> CmdResult<bool> {
    Ok(lock(&state)?.delete_checklist_template(&id)?)
}

// ---------- Kamera- und Objektivprofile (CAM-001) ----------

/// Grösste Austauschdatei, die gelesen wird.
const MAX_EQUIPMENT_FILE_BYTES: u64 = 10 * 1024 * 1024;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EquipmentList {
    /// Mitgelieferte Profile (schreibgeschützt).
    builtin: Vec<EquipmentProfile>,
    /// Eigene und importierte Profile.
    library: Vec<EquipmentProfile>,
}

#[tauri::command]
fn list_equipment(state: tauri::State<'_, AppState>) -> CmdResult<EquipmentList> {
    Ok(EquipmentList {
        builtin: builtin_profiles(),
        library: lock(&state)?.list_equipment()?,
    })
}

#[tauri::command]
fn save_equipment(state: tauri::State<'_, AppState>, profile: EquipmentProfile) -> CmdResult<EquipmentProfile> {
    Ok(lock(&state)?.save_equipment(profile)?)
}

#[tauri::command]
fn delete_equipment(state: tauri::State<'_, AppState>, id: String) -> CmdResult<bool> {
    Ok(lock(&state)?.delete_equipment(&id)?)
}

#[tauri::command]
fn import_equipment(state: tauri::State<'_, AppState>, path: String) -> CmdResult<ImportReport> {
    let io = |e: std::io::Error| CommandError::new("E_EQUIPMENT_FILE", format!("{path}: {e}"));
    let len = std::fs::metadata(&path).map_err(io)?.len();
    if len > MAX_EQUIPMENT_FILE_BYTES {
        return Err(CommandError::new(
            "E_EQUIPMENT_FILE",
            format!("{path}: Datei grösser als 10 MB, keine Profil-Austauschdatei"),
        ));
    }
    let json = std::fs::read_to_string(&path).map_err(io)?;
    Ok(lock(&state)?.import_equipment(&json)?)
}

/// Schreibt die gewählten Profile (mitgelieferte und eigene) als Austauschdatei.
#[tauri::command]
fn export_equipment(state: tauri::State<'_, AppState>, path: String, ids: Vec<String>) -> CmdResult<usize> {
    let mut all = builtin_profiles();
    all.extend(lock(&state)?.list_equipment()?);
    let profiles: Vec<EquipmentProfile> = all
        .into_iter()
        .filter(|p| ids.iter().any(|id| id.eq_ignore_ascii_case(&p.id().to_string())))
        .collect();
    if profiles.is_empty() {
        return Err(CommandError::new(
            "E_EQUIPMENT_FILE",
            "Keine Profile zum Exportieren gewählt",
        ));
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let exported_at = UtcInstant::from_unix_seconds(now as f64)?.to_iso8601();
    let lib = EquipmentLibrary {
        schema_version: EQUIPMENT_SCHEMA_VERSION,
        format: EQUIPMENT_FORMAT.into(),
        exported_at,
        profiles,
    };
    let text = serde_json::to_string_pretty(&lib).map_err(|e| CommandError::new("E_EQUIPMENT_FILE", e.to_string()))?;
    std::fs::write(&path, text + "\n").map_err(|e| CommandError::new("E_EQUIPMENT_FILE", format!("{path}: {e}")))?;
    Ok(lib.profiles.len())
}

// ---------- Zeit ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UtcConversion {
    utc: String,
}

/// Lokale Zeit (`YYYY-MM-DDTHH:MM[:SS]`) in einer IANA-Zone → UTC. Lücken und Doppelungen bei
/// der Zeitumstellung werden als Fehler gemeldet (die Oberfläche fragt nach).
#[tauri::command]
fn local_to_utc_cmd(local: String, time_zone: String, policy: Option<AmbiguityPolicy>) -> CmdResult<UtcConversion> {
    let zone = TimeZoneId::parse(&time_zone)?;
    let naive = chrono::NaiveDateTime::parse_from_str(&local, "%Y-%m-%dT%H:%M:%S")
        .or_else(|_| chrono::NaiveDateTime::parse_from_str(&local, "%Y-%m-%dT%H:%M"))
        .map_err(|_| CommandError::new("E_INVALID_TIMESTAMP", format!("lokale Zeit nicht lesbar: {local}")))?;
    let utc = local_to_utc(naive, zone, policy.unwrap_or(AmbiguityPolicy::Reject))?;
    Ok(UtcConversion { utc: utc.to_iso8601() })
}

// ---------- Höhenmodell ----------

#[tauri::command]
fn dem_status(state: tauri::State<'_, AppState>) -> CmdResult<dem_store::DemStatus> {
    Ok(dem_read(&state)?.status())
}

#[tauri::command]
async fn dem_import(app: tauri::AppHandle, path: String) -> CmdResult<dem_store::DemStatus> {
    let state = app.state::<AppState>();
    let dir = dem_store::dem_dir(&app).map_err(|e| CommandError::new("E_DEM_STORE", e))?;
    let src = PathBuf::from(path);
    let (name, grid) = tauri::async_runtime::spawn_blocking(move || dem_store::import_file(&src, &dir))
        .await
        .map_err(|e| CommandError::new("E_DEM_STORE", e.to_string()))??;
    let mut dem = state
        .dem
        .write()
        .map_err(|_| CommandError::new("E_DEM_STORE", "Höhenmodell ist gesperrt"))?;
    let version = grid.source().version;
    dem.insert(name.clone(), grid)?;
    pp_offline::datalog::append(
        state.offline.store().root(),
        pp_offline::datalog::Action::Import,
        &name,
        &format!("Höhenkachel {name}"),
        &format!("importiert ({version})"),
    );
    Ok(dem.status())
}

#[tauri::command]
fn terrain_height(state: tauri::State<'_, AppState>, latitude_deg: f64, longitude_deg: f64) -> CmdResult<Option<f64>> {
    Ok(dem_read(&state)?.set().elevation_m(latitude_deg, longitude_deg)?)
}

/// Standort auf dem Gelände; ohne Höhendaten mit Höhe 0 m und Hinweis (Einfluss auf Zeiten und Richtungen am
/// Himmel klein: Parallaxe, Horizontsenkung nicht enthalten).
pub(crate) fn camera_or_sea_level(
    app: &tauri::AppHandle,
    camera: GroundPoint,
    notes: &mut Vec<String>,
) -> CmdResult<GeodeticPosition> {
    let state = app.state::<AppState>();
    let dem = dem_read(&state)?;
    match on_ground(dem.set(), camera) {
        Ok(c) => Ok(c),
        Err(_) => {
            notes.push("Keine Höhendaten am Standort: Höhe 0 m angenommen (Einfluss auf die Zeiten unter 1 s).".into());
            Ok(GeodeticPosition::from_degrees(
                camera.latitude_deg,
                camera.longitude_deg,
                Height::new(0.0, pp_core::coords::VerticalReference::EllipsoidWgs84)?,
            )?)
        }
    }
}

/// Punkt auf dem Gelände plus Höhe darüber.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct GroundPoint {
    latitude_deg: f64,
    longitude_deg: f64,
    height_above_ground_m: f64,
}

pub(crate) fn on_ground(dem: &dyn ElevationModel, p: GroundPoint) -> CmdResult<GeodeticPosition> {
    if !p.height_above_ground_m.is_finite() || !(0.0..=500.0).contains(&p.height_above_ground_m) {
        return Err(CommandError::new("E_OUT_OF_RANGE", "Höhe über Grund: 0 m bis 500 m"));
    }
    let ground =
        dem.elevation_m(p.latitude_deg, p.longitude_deg)?
            .ok_or(pp_core::CoreError::ElevationDataUnavailable {
                latitude_deg: p.latitude_deg,
                longitude_deg: p.longitude_deg,
            })?;
    Ok(GeodeticPosition::from_degrees(
        p.latitude_deg,
        p.longitude_deg,
        Height::new(ground + p.height_above_ground_m, dem.vertical_reference())?,
    )?)
}

/// Sichtlinie im gewählten Modell plus Vergleich geometrisch / Band (TER-002, TER-005).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct LineOfSightReport {
    #[serde(flatten)]
    line: LineOfSight,
    refraction: RefractionModel,
    variants: Vec<RefractionVariant>,
    /// Prüfung gegen Gebäude und Bewuchs (TER-004), wenn angefordert.
    #[serde(skip_serializing_if = "Option::is_none")]
    obstacles: Option<pp_geo::obstacles::SightObstacles>,
}

#[tauri::command]
fn line_of_sight(
    state: tauri::State<'_, AppState>,
    camera: GroundPoint,
    target: GroundPoint,
    refraction: Option<RefractionModel>,
    obstacles: Option<obstacles::ObstacleOptions>,
) -> CmdResult<CalculationResult<LineOfSightReport>> {
    let model = refraction.unwrap_or_default().validate()?;
    let dem = dem_read(&state)?;
    let set = dem.set();
    let settings = LineOfSightSettings {
        refraction_coefficient: model.atmosphere().terrain_k,
        ..LineOfSightSettings::default()
    };
    let (cam, tgt) = (on_ground(set, camera)?, on_ground(set, target)?);
    let r = los(&cam, &tgt, set, settings)?;
    let variants = refraction_variants(&r.value, model);
    let obstacle_check = match obstacles {
        Some(o) => Some(obstacles::line_check(&state, &cam, &tgt, set, o, model)?),
        None => None,
    };
    let mut result = CalculationResult {
        schema_version: r.schema_version,
        value: LineOfSightReport {
            line: r.value,
            refraction: model,
            variants,
            obstacles: obstacle_check,
        },
        units: r.units,
        method: r.method,
        sources: r.sources,
        uncertainty: r.uncertainty,
        warnings: r.warnings,
        calculated_at: None,
    };
    result.method.description = format!("{}; Modell {}", result.method.description, model.describe());
    Ok(stamp(result))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct HorizonMaskRequest {
    camera: GroundPoint,
    step_deg: Option<f64>,
    max_distance_m: Option<f64>,
    refraction: Option<RefractionModel>,
}

/// 360°-Horizontmaske am Standort (TER-003) mit Refraktionsband (TER-005).
#[tauri::command]
async fn horizon_mask(app: tauri::AppHandle, request: HorizonMaskRequest) -> CmdResult<CalculationResult<HorizonMask>> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let dem = dem_read(&state)?;
        let set = dem.set();
        Ok(stamp(mask(
            &on_ground(set, request.camera)?,
            set,
            request.step_deg.unwrap_or(0.25),
            request.max_distance_m.unwrap_or(60_000.0),
            request.refraction.unwrap_or_default(),
        )?))
    })
    .await
    .map_err(|e| CommandError::new("E_DEM_STORE", e.to_string()))?
}

/// Eine Zelle im Vergleich Standort × Ziel (GEO-002). Fehler (z. B. keine Höhendaten) je Zelle.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CompareCell {
    observer_index: usize,
    target_index: usize,
    measurement: Option<Measurement>,
    visible: Option<bool>,
    first_obstruction_distance_m: Option<f64>,
    min_clearance_m: Option<f64>,
    error: Option<CommandError>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Comparison {
    cells: Vec<CompareCell>,
    refraction_coefficient: f64,
    sources: Vec<DataSourceRef>,
}

const MAX_COMPARE_POINTS: usize = 50;

/// Vergleicht alle Standorte mit allen Zielen: Geodäte, Höhenunterschied, Schrägdistanz,
/// Höhenwinkel (GEO-003) und Sichtbarkeit (TER-002). Höhen aus dem Höhenmodell.
#[tauri::command]
async fn compare(
    app: tauri::AppHandle,
    observers: Vec<GroundPoint>,
    targets: Vec<GroundPoint>,
    refraction: Option<RefractionModel>,
) -> CmdResult<Comparison> {
    let model = refraction.unwrap_or_default().validate()?;
    if observers.len() > MAX_COMPARE_POINTS || targets.len() > MAX_COMPARE_POINTS {
        return Err(CommandError::new(
            "E_OUT_OF_RANGE",
            "höchstens 50 Standorte und 50 Ziele",
        ));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let dem = dem_read(&state)?;
        let set = dem.set();
        let settings = LineOfSightSettings {
            refraction_coefficient: model.atmosphere().terrain_k,
            ..LineOfSightSettings::default()
        };
        let k = settings.refraction_coefficient;
        let mut cells = Vec::with_capacity(observers.len() * targets.len());
        for (oi, o) in observers.iter().enumerate() {
            let camera = on_ground(set, *o);
            for (ti, t) in targets.iter().enumerate() {
                let result = (|| -> CmdResult<(Measurement, LineOfSight)> {
                    let camera = camera
                        .as_ref()
                        .map_err(|e| CommandError::new(e.code, e.message.clone()))?;
                    let target = on_ground(set, *t)?;
                    let m = measure(camera, &target, k)?.value;
                    let l = los(camera, &target, set, settings)?.value;
                    Ok((m, l))
                })();
                cells.push(match result {
                    Ok((m, l)) => CompareCell {
                        observer_index: oi,
                        target_index: ti,
                        measurement: Some(m),
                        visible: Some(l.visible),
                        first_obstruction_distance_m: l.first_obstruction.map(|f| f.distance_m),
                        min_clearance_m: Some(l.min_clearance_m),
                        error: None,
                    },
                    Err(e) => CompareCell {
                        observer_index: oi,
                        target_index: ti,
                        measurement: None,
                        visible: None,
                        first_obstruction_distance_m: None,
                        min_clearance_m: None,
                        error: Some(e),
                    },
                });
            }
        }
        Ok(Comparison {
            cells,
            refraction_coefficient: k,
            sources: vec![set.source()],
        })
    })
    .await
    .map_err(|e| CommandError::new("E_DEM_STORE", e.to_string()))?
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SceneRequest {
    camera: GroundPoint,
    target: Option<GroundPoint>,
    camera_rig: CameraRigV1,
    /// [Azimut °, Elevation °]; `null` = auf das Ziel bzw. den Mond.
    pointing: Option<(f64, f64)>,
    utc: String,
    max_distance_m: Option<f64>,
    #[serde(default)]
    refraction: RefractionModel,
    /// Sternhimmel (AST-005); fehlt er, zeigt der Sucher keine Sterne.
    #[serde(default)]
    sky: Option<SceneSky>,
    /// Hindernis-Ebenen (TER-004); fehlt das Feld, zeigt der Sucher keine.
    #[serde(default)]
    obstacles: Option<obstacles::ObstacleOptions>,
    /// Planeten (AST-003); fehlt das Feld, zeigt der Sucher keine.
    #[serde(default)]
    planets: Option<ScenePlanets>,
    /// Satelliten, Kometen und Radianten (AST-007); fehlt das Feld, zeigt der Sucher keine.
    #[serde(default)]
    sky_objects: Option<skyobjects::SceneSkyObjects>,
}

/// Planeten im Sucher: Bahn eines Planeten (optional).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ScenePlanets {
    /// Planet, dessen Bahn ± 3 h gezeigt wird.
    track: Option<pp_astro::Body>,
}

/// Himmel im Sucher: Einstellungen und gesuchtes Objekt.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SceneSky {
    options: pp_viewfinder::sky::SkyOptions,
    target_id: Option<String>,
}

#[tauri::command]
async fn scene(app: tauri::AppHandle, request: SceneRequest) -> CmdResult<CalculationResult<Scene>> {
    tauri::async_runtime::spawn_blocking(move || {
        // Zeitmessung je Schritt: mit der Umgebungsvariable PP_TRACE=1 gestartet, schreibt die App die
        // aufgelaufene Zeit nach jedem Schritt der Szene auf die Fehlerausgabe (sonst nichts).
        let started = std::time::Instant::now();
        let trace = std::env::var_os("PP_TRACE").is_some();
        let state = app.state::<AppState>();
        let dem = dem_read(&state)?;
        let set = dem.set();
        let lap = |step: &str| {
            if trace {
                let tiles = dem.swiss_stats().map_or(String::new(), |(l, r, n)| {
                    format!("; Kacheln geladen {l}, im Speicher {r} von {n}")
                });
                eprintln!("Szene {step}: {} ms{tiles}", started.elapsed().as_millis());
            }
        };
        lap("Höhenmodell gelesen");
        dem.prefetch_swiss(
            request.camera.latitude_deg,
            request.camera.longitude_deg,
            request.max_distance_m.unwrap_or(60_000.0),
        );
        lap("Gelände vorgeladen");
        let input = SceneInput {
            camera: on_ground(set, request.camera)?,
            target: request.target.map(|t| on_ground(set, t)).transpose()?,
            rig: request.camera_rig.validate()?,
            pointing: request.pointing,
            instant: UtcInstant::parse_iso8601(&request.utc)?,
            max_distance_m: request.max_distance_m.unwrap_or(60_000.0),
            refraction: request.refraction,
        };
        let mut result = compose(&input, set)?;
        lap("Horizont und Sucher berechnet");
        if let Some(sky) = request.sky {
            let cat = sky::catalog(&state);
            let view = pp_viewfinder::sky::compose_sky(
                &input,
                &result.value,
                set,
                &pp_viewfinder::sky::SkyInput {
                    data: sky::data()?,
                    catalog: cat.as_deref(),
                    options: sky.options,
                    target_id: sky.target_id,
                },
            )?;
            if view.catalog_loaded {
                result.sources.push(pp_core::provenance::DataSourceRef {
                    id: "hipparcos".into(),
                    version: "ESA 1997 (CDS I/239)".into(),
                });
            }
            result.sources.push(pp_core::provenance::DataSourceRef {
                id: "d3-celestial".into(),
                version: "constellations (2015)".into(),
            });
            result.sources.push(pp_core::provenance::DataSourceRef {
                id: "iau-wgsn-star-names".into(),
                version: "IAU-CSN 2022-04-04".into(),
            });
            if view.options.deep_sky || view.target.as_ref().is_some_and(|t| t.deep_sky.is_some()) {
                result.sources.push(pp_core::provenance::DataSourceRef {
                    id: "openngc".into(),
                    version: pp_sky::deepsky::OPENNGC_VERSION.into(),
                });
            }
            result.value.sky = Some(view);
            lap("Himmel berechnet");
        }
        if let Some(p) = request.planets {
            result.value.planets = Some(pp_viewfinder::planets::planet_view(
                &input,
                &result.value,
                set,
                p.track,
            )?);
        }
        lap("Planeten berechnet");
        if let Some(o) = request.sky_objects {
            result.value.sky_objects = Some(skyobjects::scene_layer(&state, &input, &result.value, o)?);
        }
        lap("Satelliten und Kometen berechnet");
        if let Some(options) = request.obstacles {
            let h = obstacles::horizon_at(&state, &input.camera, set, options, input.refraction)?;
            lap("Hindernisse berechnet");
            let target = match &input.target {
                Some(t) => Some(obstacles::line_check(
                    &state,
                    &input.camera,
                    t,
                    set,
                    options,
                    input.refraction,
                )?),
                None => None,
            };
            for s in &h.sources {
                if !result.sources.contains(s) {
                    result.sources.push(s.clone());
                }
            }
            for w in &h.warnings {
                if !result.warnings.iter().any(|x| x.message == w.message) {
                    result.warnings.push(w.clone());
                }
            }
            result.value.obstacles = Some(pp_viewfinder::obstacles::obstacle_view(&result.value, &h.value, target));
            lap("Hindernisse in den Sucher projiziert");
        }
        Ok(stamp(result))
    })
    .await
    .map_err(|e| CommandError::new("E_DEM_STORE", e.to_string()))?
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DayEventsRequest {
    camera: GroundPoint,
    /// Lokales Datum `YYYY-MM-DD` in `time_zone`.
    date: String,
    time_zone: String,
    /// Zeitpunkt für die Beleuchtung des Mondes.
    utc: String,
    max_distance_m: Option<f64>,
    /// Frei gewählte Sonnenhöhen [°] (Mittelpunkt, ohne Refraktion), AST-002.
    #[serde(default)]
    sun_elevations_deg: Vec<f64>,
    /// Refraktionsmodell (TER-005); fehlt es, gilt die Standardatmosphäre.
    #[serde(default)]
    refraction: RefractionModel,
}

/// Ereignisse von Sonne und Mond für einen lokalen Kalendertag (AST-001), mit Dämmerung und Zeitleiste (AST-002).
#[tauri::command]
async fn sky_events(app: tauri::AppHandle, request: DayEventsRequest) -> CmdResult<CalculationResult<DayEvents>> {
    tauri::async_runtime::spawn_blocking(move || {
        let zone = TimeZoneId::parse(&request.time_zone)?;
        let day = chrono::NaiveDate::parse_from_str(&request.date, "%Y-%m-%d")
            .map_err(|_| CommandError::new("E_INVALID_TIMESTAMP", format!("Datum nicht lesbar: {}", request.date)))?;
        let midnight = |d: chrono::NaiveDate| {
            d.and_hms_opt(0, 0, 0)
                .map(|t| local_to_utc(t, zone, AmbiguityPolicy::Earlier))
        };
        let from = midnight(day).ok_or_else(|| CommandError::new("E_INVALID_TIMESTAMP", "Datum ungültig"))??;
        let next = day
            .succ_opt()
            .ok_or_else(|| CommandError::new("E_INVALID_TIMESTAMP", "Datum ungültig"))?;
        let to = midnight(next).ok_or_else(|| CommandError::new("E_INVALID_TIMESTAMP", "Datum ungültig"))??;
        let state = app.state::<AppState>();
        let dem = dem_read(&state)?;
        let set = dem.set();
        Ok(stamp(day_events(
            &on_ground(set, request.camera)?,
            set,
            from,
            to,
            UtcInstant::parse_iso8601(&request.utc)?,
            request.max_distance_m.unwrap_or(60_000.0),
            &request.sun_elevations_deg,
            request.refraction,
        )?))
    })
    .await
    .map_err(|e| CommandError::new("E_DEM_STORE", e.to_string()))?
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MoonRequest {
    camera: GroundPoint,
    utc: String,
}

/// Beleuchtung des Mondes zu einem Zeitpunkt (leicht, für Zeitleiste und Wiedergabe).
#[tauri::command]
fn moon_now(state: tauri::State<'_, AppState>, request: MoonRequest) -> CmdResult<Illumination> {
    let dem = dem_read(&state)?;
    let camera = on_ground(dem.set(), request.camera)?;
    Ok(moon_illumination(
        &SofaEphemeris,
        &camera,
        UtcInstant::parse_iso8601(&request.utc)?,
    )?)
}

// ---- Komposition und Export (VIS-007, P3 Etappe 8) ----

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ImageUv {
    u: f64,
    v: f64,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct AimDirection {
    azimuth_deg: f64,
    elevation_deg: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AimRequest {
    camera_rig: CameraRigV1,
    /// Aktuelle Ausrichtung der Szene.
    pointing: AimDirection,
    /// Wo das Ziel jetzt im Bild liegt (normiert, −1 … 1).
    from: ImageUv,
    /// Wohin es soll.
    to: ImageUv,
    /// Kameraprofil nach dem Ausrichten, wenn es sich ändert (z. B. Hochformat); sonst wie `camera_rig`.
    #[serde(default)]
    target_rig: Option<CameraRigV1>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SkyGridRequest {
    camera_rig: CameraRigV1,
    overlap: f64,
    extent: pp_calc::sky_grid::SkyExtent,
    /// Belichtung [s] und Pause zwischen zwei Bildern [s] für die Aufnahmedauer.
    shutter_s: f64,
    gap_s: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SkyGridReport {
    grid: pp_calc::sky_grid::SkyGrid,
    /// Aufnahmedauer aller Bilder [s] (ohne Schwenkzeit).
    shooting_s: f64,
}

/// Panorama-Raster am Himmel mit den Umrissen der Aufnahmen (CAL-004, UC-02, P3 Etappe 10).
#[tauri::command]
fn sky_grid(request: SkyGridRequest) -> CmdResult<SkyGridReport> {
    let rig = request.camera_rig.validate()?;
    if !(request.shutter_s.is_finite() && request.shutter_s > 0.0 && request.gap_s.is_finite() && request.gap_s >= 0.0)
    {
        return Err(CommandError::new("E_OUT_OF_RANGE", "Belichtung > 0 s, Pause ≥ 0 s"));
    }
    let grid = pp_calc::sky_grid::sky_grid(&rig, request.overlap, request.extent)?;
    let shooting_s = pp_calc::sky_grid::shooting_s(grid.tiles.len() as u32, request.shutter_s, request.gap_s);
    Ok(SkyGridReport { grid, shooting_s })
}

/// Ausrichtung, bei der das Ziel vom Bildpunkt `from` auf `to` rückt (Roll bleibt).
#[tauri::command]
fn aim_image_point(request: AimRequest) -> CmdResult<AimDirection> {
    let rig = request.camera_rig.validate()?;
    let frame = rig.active_frame();
    for v in [request.from.u, request.from.v, request.to.u, request.to.v] {
        if !v.is_finite() || v.abs() > 1.5 {
            return Err(CommandError::new("E_OUT_OF_RANGE", "Bildpunkt: −1,5 bis 1,5"));
        }
    }
    let roll = pp_core::units::Angle::from_degrees(rig.roll_deg);
    let now = pp_photo::CameraPointing {
        azimuth: pp_core::units::Angle::from_degrees(request.pointing.azimuth_deg),
        elevation: pp_core::units::Angle::from_degrees(request.pointing.elevation_deg),
        roll,
    };
    let (hw, hh) = (frame.width_mm / 2.0, frame.height_mm / 2.0);
    let (az, el) = now.unproject(&frame, request.from.u * hw, request.from.v * hh);
    let target = match request.target_rig {
        Some(r) => r.validate()?,
        None => rig,
    };
    let (tframe, troll) = (
        target.active_frame(),
        pp_core::units::Angle::from_degrees(target.roll_deg),
    );
    let (thw, thh) = (tframe.width_mm / 2.0, tframe.height_mm / 2.0);
    let p = pp_photo::aim_for_image_point(&tframe, troll, az, el, request.to.u * thw, request.to.v * thh).ok_or_else(
        || {
            CommandError::new(
                "E_OUT_OF_RANGE",
                "Bildpunkt nicht erreichbar: die Kamera müsste steiler als 89° nach oben oder unten zeigen",
            )
        },
    )?;
    Ok(AimDirection {
        azimuth_deg: p.azimuth.degrees(),
        elevation_deg: p.elevation.degrees(),
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ExportRequest {
    path: String,
    format: pp_photo::export::ExportFormat,
    /// Bild aus dem Sucher (Base64).
    data_base64: String,
    /// Angaben in der Datei (`null` = keine).
    metadata: Option<pp_photo::export::ExportMetadata>,
}

/// Speichert das Sucherbild, auf Wunsch mit den Angaben zur Planung in der Datei. Gibt die Dateigrösse zurück.
#[tauri::command]
async fn export_image(request: ExportRequest) -> CmdResult<usize> {
    tauri::async_runtime::spawn_blocking(move || {
        let data = pp_exchange::base64::decode(&request.data_base64)
            .ok_or_else(|| CommandError::new("E_EXPORT", "Bilddaten nicht lesbar (Base64)"))?;
        let bytes = match &request.metadata {
            Some(m) => pp_photo::export::embed(&data, request.format, m)
                .map_err(|e| CommandError::new(e.code(), e.to_string()))?,
            None => {
                // Auch ohne Angaben prüfen, dass es das gewählte Format ist.
                match request.format {
                    pp_photo::export::ExportFormat::Png => pp_photo::export::png_chunks(&data).map(|_| ()),
                    pp_photo::export::ExportFormat::Jpeg => pp_photo::export::jpeg_segments(&data).map(|_| ()),
                }
                .map_err(|e| CommandError::new(e.code(), e.to_string()))?;
                data
            }
        };
        std::fs::write(&request.path, &bytes)
            .map_err(|e| CommandError::new("E_EXPORT", format!("{}: {e}", request.path)))?;
        Ok(bytes.len())
    })
    .await
    .map_err(|e| CommandError::new("E_INTERNAL", e.to_string()))?
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EclipseRequest {
    camera: GroundPoint,
    /// Beginn der Suche (UTC).
    from_utc: String,
    /// Dauer der Suche [Jahre], 1 … 30.
    years: f64,
}

/// Finsternisse am Standort (VIS-004, P3 Etappe 7).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct EclipseReport {
    solar: Vec<pp_astro::eclipses::SolarEclipse>,
    lunar: Vec<pp_astro::eclipses::LunarEclipse>,
    notes: Vec<String>,
}

/// Sonnen- und Mondfinsternisse im Zeitraum, selbst gerechnet aus der Ephemeride (ADR-0024).
#[tauri::command]
async fn eclipses(app: tauri::AppHandle, request: EclipseRequest) -> CmdResult<EclipseReport> {
    tauri::async_runtime::spawn_blocking(move || {
        if !request.years.is_finite() || !(1.0..=pp_astro::eclipses::MAX_SEARCH_YEARS).contains(&request.years) {
            return Err(CommandError::new("E_OUT_OF_RANGE", "Zeitraum: 1 bis 30 Jahre"));
        }
        let from = UtcInstant::parse_iso8601(&request.from_utc)?;
        let to = from.plus_seconds(request.years * 365.25 * 86_400.0)?;
        let mut notes = Vec::new();
        let camera = camera_or_sea_level(&app, request.camera, &mut notes)?;
        notes.push(
            "Selbst gerechnet (SOFA-Ephemeride). Abgleich mit veröffentlichten NASA-Werten: Sonnenfinsternis-Kontakte \
             ± 15 s, Mondfinsternis-Kontakte ± 45 s (Schattenmodell nach Danjon)."
                .into(),
        );
        notes.push(
            "Sichtbarkeit: über dem mathematischen Horizont (mit Refraktion); Berge und Hindernisse zeigt der Sucher."
                .into(),
        );
        Ok(EclipseReport {
            solar: pp_astro::eclipses::solar_eclipses(&SofaEphemeris, &camera, from, to)?,
            lunar: pp_astro::eclipses::lunar_eclipses(&SofaEphemeris, &camera, from, to)?,
            notes,
        })
    })
    .await
    .map_err(|e| CommandError::new("E_INTERNAL", e.to_string()))?
}

fn main() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        // Gestaltungs-Etappe G3: gelöste Fenster (Sucher, Sichtlinie, Horizont, Zeitleiste) halten die App nicht offen;
        // wird das Hauptfenster geschlossen, endet die App (die gelösten Fenster öffnen beim nächsten Start wieder).
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::Destroyed = event {
                    window.app_handle().exit(0);
                }
            }
        })
        // Lokale Offline-Kacheln (Grundkarte, Schriften, Relief); Antworten in eigenen Threads.
        .register_asynchronous_uri_scheme_protocol("pptiles", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            let path = request.uri().path().to_string();
            std::thread::spawn(move || responder.respond(offline::serve(&app, &path)));
        })
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let database_path = dir.join("projekte.sqlite");
            let mut store = ProjectStore::open(&database_path).map_err(|e| e.to_string())?;
            // SRCH-004: Aufträge, die beim Beenden liefen, als unterbrochen markieren (Fortsetzen per Klick).
            jobs::interrupt_on_start(&mut store);
            // PRJ-003: tägliche Sicherung, alte Sicherungen und alten Papierkorb aufräumen.
            backup::startup(&mut store, &database_path);
            app.manage(AppState {
                store: Mutex::new(store),
                database_path,
                dem: RwLock::new(dem_store::DemStore::default()),
                jobs: jobs::JobControl::default(),
                offline: {
                    let o = offline::OfflineState::open(&dir)?;
                    // OFF-003/EXT-001: Zählung der Dienste, geladene Schaltsekundentabelle.
                    data::init(o.store());
                    o
                },
                sky: sky::SkyCache::default(),
                obstacles: obstacles::ObstacleCache::default(),
                planets: planets::PlanetSearchControl::default(),
                sync_auto: sync_auto::SyncAuto::default(),
            });
            // PRJ-003: Abgleich im Hintergrund (nur, wenn der Haken gesetzt ist).
            sync_auto::spawn(app.handle().clone());
            // Bereits importierte Kacheln im Hintergrund laden (Start nicht blockieren).
            let handle = app.handle().clone();
            std::thread::spawn(move || dem_store::load_existing(&handle));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            data::data_inventory,
            data::data_set_rules,
            data::data_log,
            data::providers_status,
            data::provider_set,
            data::credential_set,
            data::credential_delete,
            data::leap_seconds_update,
            data::leap_seconds_import,
            eclipses,
            aim_image_point,
            sky_grid,
            export_image,
            photo_read,
            list_saved_places,
            save_place,
            delete_place,
            list_recent_places,
            remember_place,
            clear_recent_places,
            list_shapes,
            save_shape,
            delete_shape,
            measure_shape,
            list_checklist_templates,
            save_checklist_template,
            delete_checklist_template,
            list_correction_profiles,
            save_correction_profile,
            delete_correction_profile,
            photo_calc,
            engine_info,
            moon_now,
            field_of_view,
            list_equipment,
            save_equipment,
            delete_equipment,
            import_equipment,
            export_equipment,
            list_projects,
            save_project,
            load_project,
            delete_project,
            local_to_utc_cmd,
            dem_status,
            dem_import,
            terrain_height,
            line_of_sight,
            horizon_mask,
            compare,
            sky_events,
            scene,
            jobs::search_job_create,
            jobs::search_jobs_list,
            jobs::search_job_load,
            jobs::search_job_status,
            jobs::search_job_pause,
            jobs::search_job_cancel,
            jobs::search_job_resume,
            jobs::search_job_delete,
            jobs::reminder_save,
            jobs::reminders_list,
            jobs::reminders_due,
            jobs::reminder_dismiss,
            jobs::reminder_delete,
            offline::offline_status,
            offline::offline_plan,
            offline::offline_download,
            offline::offline_progress,
            offline::offline_cancel,
            offline::offline_verify,
            offline::offline_delete,
            offline::swiss_delete_all,
            offline::offline_cleanup,
            offline::offline_set_quota,
            offline::place_search,
            sky::sky_search,
            sky::sky_import,
            obstacles::obstacle_horizon,
            mobile_export::export_mobile_project,
            skyquality::sky_quality,
            skyquality::milky_way,
            skyquality::sky_object_window,
            skyquality::lightpollution_import,
            photo_calibration::photo_image,
            photo_calibration::photo_calibrate,
            terrain_3d::terrain_mesh_3d,
            terrain_3d::obstacle_mesh_3d,
            terrain_3d::terrain_path_3d,
            plugins::plugin_list,
            plugins::plugin_install,
            plugins::plugin_remove,
            plugins::plugin_set_enabled,
            plugins::plugin_grant_network,
            plugins::plugin_catalog_search,
            plugins::plugin_weather_forecast,
            ai::ai_list_models,
            ai::ai_interpret_search,
            plugins::plugin_grant_planning,
            plugins::plugin_map_features,
            plugins::plugin_calculate,
            planets::planet_table,
            skyobjects::orbit_catalog,
            skyobjects::satellites_update,
            skyobjects::comets_update,
            skyobjects::satellites_import,
            skyobjects::comets_import,
            skyobjects::satellite_passes_search,
            skyobjects::satellite_track_points,
            skyobjects::comet_table,
            skyobjects::meteor_showers,
            skyobjects::meteor_radiants,
            skyobjects::moon_specials_search,
            weather::weather_catalog,
            weather::weather_update,
            weather::weather_import,
            weather::weather_report,
            weather::weather_outlook,
            backup::safety_status,
            backup::safety_set_settings,
            backup::backup_now,
            backup::backup_restore,
            backup::project_versions,
            backup::project_restore_version,
            backup::trash_restore,
            backup::trash_delete,
            backup::sync_set_folder,
            backup::sync_run,
            backup::sync_encryption_enable,
            backup::sync_encryption_unlock,
            backup::sync_encryption_disable,
            backup::sync_encryption_change,
            backup::library_versions,
            backup::library_version_restore,
            backup::library_trash,
            backup::library_trash_restore,
            backup::sync_passphrase_forget,
            backup::sync_set_auto,
            backup::sync_nudge,
            backup::sync_resolve,
            planets::planet_events_search,
            planets::planet_events_cancel,
            exchange::export_project_file,
            exchange::read_project_file,
            exchange::export_geo_file,
            exchange::import_geo_file,
            exchange::export_csv_file,
            exchange::export_ics_file,
            exchange::export_pdf_file
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        eprintln!("PhotoPlanner Pro konnte nicht gestartet werden: {e}");
        std::process::exit(1);
    }
}
