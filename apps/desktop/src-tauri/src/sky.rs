//! Sternhimmel (AST-005, P3 Etappe 2): Sternpaket laden und zwischenspeichern, Suche, Import von `hip_main.dat`.
//! Kein Netz: Der Download läuft über die Offline-Pakete (Prognose und Bestätigung in der Oberfläche).

use crate::{AppState, CmdResult, CommandError};
use pp_offline::stars::{self, STARS_ID};
use pp_sky::{SkyData, SkyHit, StarCatalog};
use serde::Serialize;
use std::sync::{Arc, RwLock};
use tauri::Manager;

/// Zwischenspeicher des geladenen Sternpakets (nach Paketänderungen verworfen).
#[derive(Default)]
pub struct SkyCache {
    catalog: RwLock<Option<Option<Arc<StarCatalog>>>>,
}

impl SkyCache {
    /// Verwirft das geladene Paket (nach Download, Import oder Löschen).
    pub fn reset(&self) {
        if let Ok(mut c) = self.catalog.write() {
            *c = None;
        }
    }
}

/// Sternpaket (lädt es beim ersten Aufruf; `None`, wenn nicht installiert oder defekt).
pub fn catalog(state: &AppState) -> Option<Arc<StarCatalog>> {
    if let Some(c) = state.sky.catalog.read().ok().and_then(|c| c.clone()) {
        return c;
    }
    let loaded = state.offline.store().get(STARS_ID).and_then(|p| {
        stars::load(&p)
            .map_err(|e| eprintln!("Sternpaket nicht lesbar: {}", e.message))
            .ok()
            .map(Arc::new)
    });
    if let Ok(mut c) = state.sky.catalog.write() {
        *c = Some(loaded.clone());
    }
    loaded
}

/// Mitgelieferte Himmelsdaten.
pub fn data() -> CmdResult<&'static SkyData> {
    SkyData::embedded()
        .as_ref()
        .map_err(|e| CommandError::new("E_CATALOG", e.message.clone()))
}

/// Suche nach Sternen und Sternbildern (höchstens 20 Treffer).
#[tauri::command]
pub async fn sky_search(app: tauri::AppHandle, query: String) -> CmdResult<Vec<SkyHit>> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let cat = catalog(&state);
        Ok(pp_sky::search(data()?, cat.as_deref(), &query, 20))
    })
    .await
    .map_err(|e| CommandError::new("E_CATALOG", e.to_string()))?
}

/// Ergebnis des Imports.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StarImport {
    stars: usize,
    without_magnitude: usize,
    position_from_hms: usize,
    size_bytes: u64,
}

/// Wandelt eine lokale `hip_main.dat` in das Sternpaket um (ersetzt ein vorhandenes).
#[tauri::command]
pub async fn sky_import(app: tauri::AppHandle, path: String) -> CmdResult<StarImport> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        crate::offline::ensure_idle(&state.offline)?;
        let date = std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .and_then(|d| pp_core::time::UtcInstant::from_unix_seconds(d.as_secs() as f64).ok())
            .map(|t| t.to_iso8601())
            .unwrap_or_else(|| "1997-06-01T00:00:00Z".into());
        let (installed, st) = stars::install_from_file(state.offline.store(), std::path::Path::new(&path), None, date)?;
        state.sky.reset();
        Ok(StarImport {
            stars: st.stars,
            without_magnitude: st.without_magnitude,
            position_from_hms: st.position_from_hms,
            size_bytes: installed.manifest.size_bytes,
        })
    })
    .await
    .map_err(|e| CommandError::new("E_PACKAGE", e.to_string()))?
}
