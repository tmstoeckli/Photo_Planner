//! Hindernis-Ebenen Gebäude und Bewuchs (TER-004, ADR-0022): Daten aus den Offline-Paketen laden,
//! Silhouetten zwischenspeichern und für Sucher, Horizontmaske und Sichtlinie bereitstellen.
//!
//! Gebäude: OSM-Grundrisse aus den Grundkarten-Paketen (ab Zoom 14). Bewuchs: Pakete mit Vegetationshöhe
//! (ETH Global Canopy Height). Ohne Pakete melden die Ebenen «keine Daten» – nie eine freie Sicht.

use crate::{dem_read, on_ground, stamp, AppState, CmdResult, CommandError, GroundPoint};
use pp_core::atmosphere::RefractionModel;
use pp_core::coords::GeodeticPosition;
use pp_core::provenance::CalculationResult;
use pp_geo::obstacles::{
    obstacle_horizon as compute, obstacles_on_line, BuildingLayer, CanopyGrid, ObstacleHorizon, SightObstacles,
    BUILDING_RADIUS_M,
};
use pp_geo::ElevationModel;
use pp_offline::canopy;
use serde::Deserialize;
use std::sync::{Arc, Mutex};
use tauri::Manager;

/// Azimutschritt der Silhouetten [°].
pub const STEP_DEG: f64 = 0.1;

/// Welche Ebenen verwendet werden.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ObstacleOptions {
    /// Gebäude-Ebene.
    #[serde(default = "yes")]
    pub buildings: bool,
    /// Bewuchs-Ebene.
    #[serde(default = "yes")]
    pub vegetation: bool,
}

fn yes() -> bool {
    true
}

/// Geladene Daten für einen Ort.
pub(crate) struct Data {
    pub(crate) buildings: Option<BuildingLayer>,
    pub(crate) canopy: Option<Arc<CanopyGrid>>,
}

type DataKey = (i64, i64, String);
type HorizonKey = (i64, i64, i64, String, String, bool, bool);

/// Zwischenspeicher (je ein Eintrag: der Sucher fragt beim Zeitschieben immer denselben Ort ab).
#[derive(Default)]
pub struct ObstacleCache {
    data: Mutex<Option<(DataKey, Arc<Data>)>>,
    canopy: Mutex<Option<(String, Arc<CanopyGrid>)>>,
    horizon: Mutex<Option<(HorizonKey, Arc<CalculationResult<ObstacleHorizon>>)>>,
}

fn round(v: f64) -> i64 {
    (v * 1e6).round() as i64
}

/// Kennung des Paketstands (Grundkarten und Vegetationspakete): ändert sich bei Download oder Löschen.
fn packages_key(state: &AppState) -> String {
    let (list, _) = state.offline.store().list();
    let mut ids: Vec<String> = list
        .iter()
        .filter(|p| p.manifest.layers.iter().any(|l| l == "basemap" || l == canopy::LAYER))
        .map(|p| format!("{}:{}", p.manifest.id, p.manifest.checksum.value))
        .collect();
    ids.sort();
    ids.join(",")
}

pub(crate) fn load_data(state: &AppState, lat: f64, lon: f64) -> Arc<Data> {
    let key = (round(lat), round(lon), packages_key(state));
    if let Some((k, d)) = state.obstacles.data.lock().ok().and_then(|g| g.clone()) {
        if k == key {
            return d;
        }
    }
    let (buildings, problems) =
        pp_places::buildings::load_buildings(&state.offline.basemap_sources(), lat, lon, BUILDING_RADIUS_M);
    for p in problems {
        eprintln!("Gebäude: {p}");
    }
    let mut grid = None;
    for p in canopy::covering(state.offline.store(), lat, lon) {
        if let Some((id, g)) = state.obstacles.canopy.lock().ok().and_then(|g| g.clone()) {
            if id == p.manifest.id {
                grid = Some(g);
                break;
            }
        }
        match canopy::load(&p) {
            Ok(g) => {
                let g = Arc::new(g);
                if let Ok(mut c) = state.obstacles.canopy.lock() {
                    *c = Some((p.manifest.id.clone(), g.clone()));
                }
                grid = Some(g);
                break;
            }
            Err(e) => eprintln!("Vegetationspaket {} nicht lesbar: {}", p.manifest.id, e.message),
        }
    }
    let d = Arc::new(Data {
        buildings,
        canopy: grid,
    });
    if let Ok(mut g) = state.obstacles.data.lock() {
        *g = Some((key, d.clone()));
    }
    d
}

/// Silhouetten am Standort (zwischengespeichert).
pub fn horizon_at(
    state: &AppState,
    camera: &GeodeticPosition,
    dem: &dyn ElevationModel,
    options: ObstacleOptions,
    model: RefractionModel,
) -> CmdResult<Arc<CalculationResult<ObstacleHorizon>>> {
    let (lat, lon) = (camera.latitude().degrees(), camera.longitude().degrees());
    let data = load_data(state, lat, lon);
    let key = (
        round(lat),
        round(lon),
        (camera.height.meters * 100.0).round() as i64,
        serde_json::to_string(&model).unwrap_or_default(),
        packages_key(state),
        options.buildings,
        options.vegetation,
    );
    if let Some((k, h)) = state.obstacles.horizon.lock().ok().and_then(|g| g.clone()) {
        if k == key {
            return Ok(h);
        }
    }
    let h = Arc::new(compute(
        camera,
        dem,
        data.buildings.as_ref().filter(|_| options.buildings),
        data.canopy.as_deref().filter(|_| options.vegetation),
        STEP_DEG,
        model,
    )?);
    if let Ok(mut g) = state.obstacles.horizon.lock() {
        *g = Some((key, h.clone()));
    }
    Ok(h)
}

/// Prüft die Sichtlinie Kamera → Ziel gegen die Ebenen.
pub fn line_check(
    state: &AppState,
    camera: &GeodeticPosition,
    target: &GeodeticPosition,
    dem: &dyn ElevationModel,
    options: ObstacleOptions,
    model: RefractionModel,
) -> CmdResult<SightObstacles> {
    let data = load_data(state, camera.latitude().degrees(), camera.longitude().degrees());
    Ok(obstacles_on_line(
        camera,
        target,
        dem,
        data.buildings.as_ref().filter(|_| options.buildings),
        data.canopy.as_deref().filter(|_| options.vegetation),
        model,
    )?)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ObstacleHorizonRequest {
    camera: GroundPoint,
    #[serde(default)]
    refraction: RefractionModel,
    options: ObstacleOptions,
}

/// 360°-Silhouetten von Gebäuden und Bewuchs am Standort (TER-004), z. B. für die Horizontmaske.
#[tauri::command]
pub async fn obstacle_horizon(
    app: tauri::AppHandle,
    request: ObstacleHorizonRequest,
) -> CmdResult<CalculationResult<ObstacleHorizon>> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let dem = dem_read(&state)?;
        let set = dem.set();
        let camera = on_ground(set, request.camera)?;
        let h = horizon_at(&state, &camera, set, request.options, request.refraction)?;
        Ok(stamp((*h).clone()))
    })
    .await
    .map_err(|e| CommandError::new("E_DEM_STORE", e.to_string()))?
}
