//! 3D-Szene (VIS-003, P5 Etappe 2, ADR-0038): Geländegitter für die Darstellung. Gerechnet wird im Kern
//! (`pp_viewfinder::terrain3d`); hier nur Höhenmodell und Binärformat.

use crate::obstacles::{load_data, ObstacleOptions};
use crate::{dem_read, on_ground, AppState, CmdResult, CommandError, GroundPoint};
use pp_core::atmosphere::RefractionModel;
use pp_viewfinder::obstacle3d::{obstacle_mesh, Vertex};
use pp_viewfinder::terrain3d::{path_points, terrain_mesh, TerrainMeshOptions};
use serde::Deserialize;
use tauri::Manager;

/// Anfrage des Geländegitters.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerrainMeshRequest {
    camera: GroundPoint,
    radius_m: Option<f64>,
    rings: Option<usize>,
    azimuth_steps: Option<usize>,
    refraction: Option<RefractionModel>,
}

/// Geländegitter als Binärantwort (alles little-endian): `u32` Ringe, `u32` Azimutschritte, `u32` Ecken ohne Daten,
/// `f32` Kamerahöhe [m], dann Ringe × `f32` horizontaler Abstand [m], dann Ringe · Schritte · 3 `f32` (Ost, oben, Nord)
/// relativ zur Kamera (`NaN` = keine Höhendaten), dann Ringe · Schritte · 2 `f32` (Breite, Länge).
#[tauri::command]
pub async fn terrain_mesh_3d(app: tauri::AppHandle, request: TerrainMeshRequest) -> CmdResult<tauri::ipc::Response> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let dem = dem_read(&state)?;
        let set = dem.set();
        let camera = on_ground(set, request.camera)?;
        let defaults = TerrainMeshOptions::default();
        let k = request
            .refraction
            .unwrap_or_default()
            .validate()?
            .atmosphere()
            .terrain_k;
        let options = TerrainMeshOptions {
            radius_m: request.radius_m.unwrap_or(defaults.radius_m),
            rings: request.rings.unwrap_or(defaults.rings),
            azimuth_steps: request.azimuth_steps.unwrap_or(defaults.azimuth_steps),
            refraction_k: k,
        };
        let mesh = terrain_mesh(&camera, set, options)?;
        let mut out = Vec::with_capacity(16 + 4 * (mesh.rings + mesh.positions.len() + mesh.geo_deg.len()));
        out.extend_from_slice(&(mesh.rings as u32).to_le_bytes());
        out.extend_from_slice(&(mesh.azimuth_steps as u32).to_le_bytes());
        out.extend_from_slice(&(mesh.missing as u32).to_le_bytes());
        out.extend_from_slice(&(camera.height.meters as f32).to_le_bytes());
        for d in &mesh.ring_distance_m {
            out.extend_from_slice(&(*d as f32).to_le_bytes());
        }
        for v in mesh.positions.iter().chain(&mesh.geo_deg) {
            out.extend_from_slice(&v.to_le_bytes());
        }
        Ok(tauri::ipc::Response::new(out))
    })
    .await
    .map_err(|e| CommandError::new("E_INTERNAL", e.to_string()))?
}

/// Anfrage der Hinderniskörper.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ObstacleMeshRequest {
    camera: GroundPoint,
    refraction: Option<RefractionModel>,
    options: ObstacleOptions,
}

/// Gebäude, Bewuchs und Oberfläche als Binärantwort (little-endian): `u32` Gebäude, `u32` Bewuchs-Ecken, `u32`
/// Oberflächen-Ecken; je Gebäude `u32` Ecken, `u32` Höhe angenommen, Ecken × 3 `f32` Fuss und ebenso Dach; dann die
/// Bewuchs-Dreiecke und die Oberflächen-Dreiecke. Lagen wie beim Gelände.
#[tauri::command]
pub async fn obstacle_mesh_3d(app: tauri::AppHandle, request: ObstacleMeshRequest) -> CmdResult<tauri::ipc::Response> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let dem = dem_read(&state)?;
        let set = dem.set();
        let camera = on_ground(set, request.camera)?;
        let k = request
            .refraction
            .unwrap_or_default()
            .validate()?
            .atmosphere()
            .terrain_k;
        let data = load_data(&state, camera.latitude().degrees(), camera.longitude().degrees());
        let surface: Vec<&pp_geo::obstacles::CanopyGrid> = if request.options.surface {
            data.surface.iter().map(|g| g.as_ref()).collect()
        } else {
            Vec::new()
        };
        let mesh = obstacle_mesh(
            &camera,
            set,
            data.buildings.as_ref().filter(|_| request.options.buildings),
            data.canopy.as_deref().filter(|_| request.options.vegetation),
            &surface,
            k,
        )?;
        let mut out = Vec::new();
        let put = |out: &mut Vec<u8>, vertices: &[Vertex]| {
            for v in vertices.iter().flatten() {
                out.extend_from_slice(&v.to_le_bytes());
            }
        };
        out.extend_from_slice(&(mesh.buildings.len() as u32).to_le_bytes());
        out.extend_from_slice(&(mesh.vegetation.len() as u32).to_le_bytes());
        out.extend_from_slice(&(mesh.surface.len() as u32).to_le_bytes());
        for b in &mesh.buildings {
            out.extend_from_slice(&(b.base.len() as u32).to_le_bytes());
            out.extend_from_slice(&u32::from(b.estimated).to_le_bytes());
            put(&mut out, &b.base);
            put(&mut out, &b.top);
        }
        put(&mut out, &mesh.vegetation);
        put(&mut out, &mesh.surface);
        Ok(tauri::ipc::Response::new(out))
    })
    .await
    .map_err(|e| CommandError::new("E_INTERNAL", e.to_string()))?
}

/// Anfrage der Bodenpunkte entlang einer Linie.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerrainPathRequest {
    camera: GroundPoint,
    refraction: Option<RefractionModel>,
    points: Vec<PathPoint>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PathPoint {
    latitude_deg: f64,
    longitude_deg: f64,
}

/// Bodenpunkte einer gezeichneten Linie für die Kamerafahrt: je Punkt 3 `f32` (Ost, oben, Nord), alle 50 m.
#[tauri::command]
pub async fn terrain_path_3d(app: tauri::AppHandle, request: TerrainPathRequest) -> CmdResult<tauri::ipc::Response> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let dem = dem_read(&state)?;
        let set = dem.set();
        let camera = on_ground(set, request.camera)?;
        let k = request
            .refraction
            .unwrap_or_default()
            .validate()?
            .atmosphere()
            .terrain_k;
        let line: Vec<(f64, f64)> = request
            .points
            .iter()
            .map(|p| (p.latitude_deg, p.longitude_deg))
            .collect();
        let out: Vec<u8> = path_points(&camera, set, &line, 50.0, k)?
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        Ok(tauri::ipc::Response::new(out))
    })
    .await
    .map_err(|e| CommandError::new("E_INTERNAL", e.to_string()))?
}
