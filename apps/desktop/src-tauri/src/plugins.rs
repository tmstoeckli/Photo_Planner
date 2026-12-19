//! Plugins (SEC-002, P5 Etappe 3, ADR-0039): Verwaltung und Aufrufe. Die Sandbox und die Prüfungen liegen in `pp_plugin`;
//! hier nur Ablageort, die Netzverbindung für freigegebene Hosts und die Umsetzung der Fehler.
//!
//! Ein Plugin sieht nie ein Projekt: Es bekommt nur die Anfrage (Suchtext, Koordinate, Kartenausschnitt, Eingaben des Rechners und,
//! nur nach Freigabe, Planungswerte) und, falls freigegeben, HTTPS-Zugriff
//! auf seine Hosts. Plugins werden nie von selbst aufgerufen, nur auf Knopfdruck.

use crate::{AppState, CmdResult, CommandError};
use pp_plugin::manifest::Manifest;
use pp_plugin::provider::{CalcResult, CatalogObject, MapBounds, MapFeature, PlanningContext, Provided, WeatherSeries};
use pp_plugin::sandbox::Fetcher;
use pp_plugin::store::{PluginInfo, PluginStore};
use pp_plugin::PluginError;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tauri::Manager;

impl From<PluginError> for CommandError {
    fn from(e: PluginError) -> Self {
        CommandError::new(e.code(), e.to_string())
    }
}

/// HTTPS-Abruf für Plugins mit Zeitlimit und Grössenlimit; der Host ist vorher geprüft.
struct UreqFetcher;

impl Fetcher for UreqFetcher {
    fn get(&self, url: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(8))
            .timeout(Duration::from_secs(15))
            .redirects(0)
            .user_agent("PhotoPlannerPro-Plugin")
            .build();
        let response = agent.get(url).call().map_err(|e| e.to_string())?;
        let mut body = Vec::new();
        response
            .into_reader()
            .take(max_bytes as u64 + 1)
            .read_to_end(&mut body)
            .map_err(|e| e.to_string())?;
        if body.len() > max_bytes {
            return Err("Antwort zu gross".into());
        }
        Ok(body)
    }
}

fn store(app: &tauri::AppHandle) -> PluginStore {
    let state = app.state::<AppState>();
    let dir: PathBuf = state
        .database_path
        .parent()
        .map_or_else(|| PathBuf::from("plugins"), |p| p.join("plugins"));
    PluginStore::new(dir)
}

/// Alle installierten Plugins mit Zustand und Freigaben.
#[tauri::command]
pub fn plugin_list(app: tauri::AppHandle) -> Vec<PluginInfo> {
    store(&app).list()
}

/// Installiert ein Plugin aus einem Ordner (`plugin.json` und Modul); es bleibt ausgeschaltet und ohne Freigaben.
#[tauri::command]
pub async fn plugin_install(app: tauri::AppHandle, path: String) -> CmdResult<Manifest> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut source = PathBuf::from(&path);
        if source.file_name().is_some_and(|n| n == "plugin.json") {
            source.pop();
        }
        Ok(store(&app).install(&source)?)
    })
    .await
    .map_err(|e| CommandError::new("E_INTERNAL", e.to_string()))?
}

/// Entfernt ein Plugin.
#[tauri::command]
pub fn plugin_remove(app: tauri::AppHandle, id: String) -> CmdResult<()> {
    Ok(store(&app).remove(&id)?)
}

/// Schaltet ein Plugin ein oder aus.
#[tauri::command]
pub fn plugin_set_enabled(app: tauri::AppHandle, id: String, enabled: bool) -> CmdResult<()> {
    Ok(store(&app).set_enabled(&id, enabled)?)
}

/// Gibt Hosts frei (nur angefragte); die leere Liste nimmt alle Freigaben zurück.
#[tauri::command]
pub fn plugin_grant_network(app: tauri::AppHandle, id: String, hosts: Vec<String>) -> CmdResult<()> {
    Ok(store(&app).grant_network(&id, &hosts)?)
}

/// Gibt Planungswerte (Standort, Kamerahöhe, Zeit, Ziel) frei oder nimmt die Freigabe zurück; nur bei Plugins, die sie angefragt haben.
#[tauri::command]
pub fn plugin_grant_planning(app: tauri::AppHandle, id: String, granted: bool) -> CmdResult<()> {
    Ok(store(&app).grant_planning(&id, granted)?)
}

/// Katalogsuche über ein Plugin.
#[tauri::command]
pub async fn plugin_catalog_search(
    app: tauri::AppHandle,
    id: String,
    query: String,
    limit: Option<usize>,
) -> CmdResult<Provided<Vec<CatalogObject>>> {
    tauri::async_runtime::spawn_blocking(move || {
        let provider = store(&app).load(&id, Arc::new(UreqFetcher))?;
        Ok(provider.catalog_search(&query, limit.unwrap_or(50))?)
    })
    .await
    .map_err(|e| CommandError::new("E_INTERNAL", e.to_string()))?
}

/// Wetterprognose über ein Plugin (die Koordinate geht nur an die freigegebenen Hosts des Plugins).
#[tauri::command]
pub async fn plugin_weather_forecast(
    app: tauri::AppHandle,
    id: String,
    latitude_deg: f64,
    longitude_deg: f64,
) -> CmdResult<Provided<WeatherSeries>> {
    tauri::async_runtime::spawn_blocking(move || {
        let provider = store(&app).load(&id, Arc::new(UreqFetcher))?;
        Ok(provider.weather_forecast(latitude_deg, longitude_deg)?)
    })
    .await
    .map_err(|e| CommandError::new("E_INTERNAL", e.to_string()))?
}

/// Orte, Linien und Flächen eines Karten-Plugins für einen Ausschnitt (der Ausschnitt geht nur an die freigegebenen Hosts).
#[tauri::command]
pub async fn plugin_map_features(
    app: tauri::AppHandle,
    id: String,
    bounds: MapBounds,
    limit: Option<usize>,
) -> CmdResult<Provided<Vec<MapFeature>>> {
    tauri::async_runtime::spawn_blocking(move || {
        let provider = store(&app).load(&id, Arc::new(UreqFetcher))?;
        Ok(provider.map_features(bounds, limit.unwrap_or(200))?)
    })
    .await
    .map_err(|e| CommandError::new("E_INTERNAL", e.to_string()))?
}

/// Rechnet über ein Rechner-Plugin. Planungswerte (`context`) bekommt das Plugin nur, wenn es sie angefragt hat und sie freigegeben sind.
#[tauri::command]
pub async fn plugin_calculate(
    app: tauri::AppHandle,
    id: String,
    inputs: BTreeMap<String, f64>,
    context: Option<PlanningContext>,
) -> CmdResult<Provided<CalcResult>> {
    tauri::async_runtime::spawn_blocking(move || {
        let provider = store(&app).load(&id, Arc::new(UreqFetcher))?;
        Ok(provider.calculate(&inputs, context.as_ref())?)
    })
    .await
    .map_err(|e| CommandError::new("E_INTERNAL", e.to_string()))?
}
