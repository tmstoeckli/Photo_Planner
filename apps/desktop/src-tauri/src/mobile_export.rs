//! Projektdatei für das Telefon (VIS-006, ADR-0055): Standorte mit Kamerahöhe und dem Umriss von Gebäuden und
//! Bäumen, dazu die Ziele. Das Format steht in [`pp_mobile::project`].

use crate::obstacles::{horizon_at, ObstacleOptions};
use crate::{dem_read, on_ground, AppState, CmdResult, CommandError, GroundPoint};
use pp_core::atmosphere::RefractionModel;
use pp_geo::obstacles::Coverage;
use pp_mobile::project::{
    coarse_skyline, parse, MobileProject, ProjectObserver, ProjectTarget, FORMAT, MAX_ITEMS, VERSION,
};
use serde::{Deserialize, Serialize};
use tauri::Manager;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MobileExportRequest {
    path: String,
    title: String,
    observers: Vec<ExportPoint>,
    targets: Vec<ExportPoint>,
    #[serde(default)]
    refraction: RefractionModel,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ExportPoint {
    name: String,
    latitude_deg: f64,
    longitude_deg: f64,
    /// Höhe über Grund [m].
    height_above_ground_m: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedObserver {
    name: String,
    buildings: Coverage,
    vegetation: Coverage,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileExportResult {
    bytes: usize,
    observers: Vec<ExportedObserver>,
    targets: usize,
}

fn point(p: &ExportPoint) -> GroundPoint {
    GroundPoint {
        latitude_deg: p.latitude_deg,
        longitude_deg: p.longitude_deg,
        height_above_ground_m: p.height_above_ground_m,
    }
}

/// Schreibt die Datei an den gewählten Pfad.
#[tauri::command]
pub async fn export_mobile_project(
    app: tauri::AppHandle,
    request: MobileExportRequest,
) -> CmdResult<MobileExportResult> {
    if request.observers.is_empty() || request.observers.len() > MAX_ITEMS || request.targets.len() > MAX_ITEMS {
        return Err(CommandError::new(
            "E_OUT_OF_RANGE",
            "1 bis 100 Standorte und höchstens 100 Ziele",
        ));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let dem = dem_read(&state)?;
        let set = dem.set();
        let mut observers = Vec::with_capacity(request.observers.len());
        let mut report = Vec::with_capacity(request.observers.len());
        for o in &request.observers {
            let camera = on_ground(set, point(o))?;
            let options = ObstacleOptions {
                buildings: true,
                vegetation: true,
                surface: true,
            };
            let h = horizon_at(&state, &camera, set, options, request.refraction)?;
            let v = &h.value;
            let skyline = coarse_skyline(
                v.buildings
                    .points
                    .iter()
                    .chain(&v.vegetation.points)
                    .chain(&v.surface.points)
                    .map(|p| (p.azimuth_deg, p.elevation_deg)),
            );
            report.push(ExportedObserver {
                name: o.name.clone(),
                buildings: v.buildings.coverage,
                vegetation: v.vegetation.coverage,
            });
            observers.push(ProjectObserver {
                name: o.name.clone(),
                latitude_deg: o.latitude_deg,
                longitude_deg: o.longitude_deg,
                camera_height_m: camera.height.meters,
                obstacles: skyline,
                buildings: v.buildings.coverage,
                vegetation: v.vegetation.coverage,
            });
        }
        let targets = request
            .targets
            .iter()
            .map(|t| {
                Ok(ProjectTarget {
                    name: t.name.clone(),
                    latitude_deg: t.latitude_deg,
                    longitude_deg: t.longitude_deg,
                    height_m: on_ground(set, point(t))?.height.meters,
                })
            })
            .collect::<CmdResult<Vec<_>>>()?;
        let count = targets.len();
        let text = serde_json::to_string(&MobileProject {
            format: FORMAT.into(),
            version: VERSION,
            title: request.title.clone(),
            observers,
            targets,
        })
        .map_err(|e| CommandError::new("E_INTERNAL", e.to_string()))?;
        // Nur schreiben, was das Telefon auch liest.
        parse(&text).map_err(|e| CommandError::new("E_OUT_OF_RANGE", e.to_string()))?;
        std::fs::write(&request.path, &text)
            .map_err(|e| CommandError::new("E_EXCHANGE_IO", format!("{}: {e}", request.path)))?;
        Ok(MobileExportResult {
            bytes: text.len(),
            observers: report,
            targets: count,
        })
    })
    .await
    .map_err(|e| CommandError::new("E_INTERNAL", e.to_string()))?
}
