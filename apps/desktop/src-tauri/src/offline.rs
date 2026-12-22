//! Offline-Pakete (OFF-001/002, P2 Etappe 4): Paketverwaltung, Downloads und das lokale
//! Kachelprotokoll `pptiles` (Grundkarte, Schriften, Schummerung, Höhenlinien).
//!
//! Netz nur in `offline_plan` (Kopfdaten) und `offline_download`, beide erst nach Bestätigung in der
//! Oberfläche. Alles andere arbeitet ausschliesslich mit lokalen Dateien.

use crate::{AppState, CmdResult, CommandError};
use pp_offline::fetch::FileSource;
use pp_offline::jobs::{self, DownloadPlan, DownloadRequest, HttpNet, RunReport};
use pp_offline::pmtiles::Reader;
use pp_offline::relief::{self, Layer};
use pp_offline::store::{Installed, Manifest, PackageStore, Usage, VerifyReport};
use pp_offline::{BBox, OfflineError};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, RwLock};
use tauri::http::{header, Response, StatusCode};
use tauri::Manager;

impl From<OfflineError> for CommandError {
    fn from(e: OfflineError) -> Self {
        CommandError::new(e.code, e.message)
    }
}

/// Geöffnete Grundkarte.
struct Basemap {
    bbox: BBox,
    reader: Reader<FileSource>,
}

/// Zustand der Offline-Funktionen.
pub struct OfflineState {
    store: PackageStore,
    plan: Mutex<Option<DownloadPlan>>,
    running: AtomicBool,
    cancel: AtomicBool,
    progress: Mutex<(u64, u64, String)>,
    last: Mutex<Option<RunReport>>,
    basemaps: RwLock<Vec<Basemap>>,
    /// Namensindex der Grundkarten (lazy; nach Paketänderungen verworfen).
    places: RwLock<Option<std::sync::Arc<pp_places::PlaceIndex>>>,
}

impl OfflineState {
    /// Öffnet den Paketspeicher unter `app_data/packages`.
    pub fn open(app_data: &std::path::Path) -> Result<Self, String> {
        let store = PackageStore::open(app_data.join("packages")).map_err(|e| e.message)?;
        let state = OfflineState {
            store,
            plan: Mutex::new(None),
            running: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
            progress: Mutex::new((0, 0, String::new())),
            last: Mutex::new(None),
            basemaps: RwLock::new(Vec::new()),
            places: RwLock::new(None),
        };
        state.reload_basemaps();
        Ok(state)
    }

    fn reload_basemaps(&self) {
        if let Ok(mut p) = self.places.write() {
            *p = None;
        }
        let (list, _) = self.store.list();
        let maps: Vec<Basemap> = list
            .iter()
            .filter(|p| p.manifest.layers.iter().any(|l| l == "basemap"))
            .filter_map(|p| {
                Reader::open(FileSource::new(p.dir.join("basemap.pmtiles")))
                    .map_err(|e| eprintln!("Grundkarte {} nicht lesbar: {}", p.manifest.id, e.message))
                    .ok()
                    .map(|reader| Basemap {
                        bbox: p.manifest.region.bbox,
                        reader,
                    })
            })
            .collect();
        if let Ok(mut b) = self.basemaps.write() {
            *b = maps;
        }
    }

    /// Namensindex (baut ihn beim ersten Aufruf aus den Grundkarten-Paketen).
    fn place_index(&self) -> std::sync::Arc<pp_places::PlaceIndex> {
        if let Some(i) = self.places.read().ok().and_then(|p| p.clone()) {
            return i;
        }
        let sources = self.basemap_sources();
        let idx = std::sync::Arc::new(pp_places::PlaceIndex::build(&sources));
        if let Ok(mut p) = self.places.write() {
            *p = Some(idx.clone());
        }
        idx
    }

    /// Gehzeit-Feld vom Ausgangspunkt aus den geladenen Grundkarten (SRCH-002 «Erreichbarkeit»).
    pub fn walking_field(
        &self,
        start: [f64; 2],
        max_minutes: f64,
        elevation: &dyn Fn(f64, f64) -> Option<f64>,
    ) -> Result<pp_offline::walking::WalkingField, String> {
        let maps = self
            .basemaps
            .read()
            .map_err(|_| "Grundkarten nicht lesbar".to_string())?;
        let readers: Vec<&Reader<FileSource>> = maps.iter().map(|m| &m.reader).collect();
        if readers.is_empty() {
            return Err(
                "Keine Grundkarte geladen: Für die Erreichbarkeit zu Fuss das Kartenpaket des Gebiets laden".into(),
            );
        }
        pp_offline::walking::build(&readers, start, max_minutes, elevation).map_err(|e| e.message)
    }

    /// Paketspeicher (für den Sternhimmel).
    pub fn store(&self) -> &PackageStore {
        &self.store
    }

    /// Grundkarten-Pakete als Quellen (Ortssuche, Gebäude-Ebene).
    pub fn basemap_sources(&self) -> Vec<pp_places::Source> {
        self.store
            .list()
            .0
            .into_iter()
            .filter(|p| p.manifest.layers.iter().any(|l| l == "basemap"))
            .map(|p| pp_places::Source {
                package_id: p.manifest.id.clone(),
                bbox: p.manifest.region.bbox,
                max_zoom: p.manifest.max_zoom.unwrap_or(14),
                path: p.dir.join("basemap.pmtiles"),
            })
            .collect()
    }

    fn glyph_dir(&self) -> Option<PathBuf> {
        self.store.get(jobs::GLYPHS_ID).map(|p| p.dir.join("glyphs"))
    }
}

/// Lädt die Höhenpakete in das Höhenmodell (Import hat bei gleichem Namen Vorrang).
pub fn load_dem_packages(app: &tauri::AppHandle) {
    let state = app.state::<AppState>();
    let (list, _) = state.offline.store.list();
    for p in list.iter().filter(|p| p.manifest.layers.iter().any(|l| l == "dem")) {
        load_dem_package(&state, p);
    }
}

fn load_dem_package(state: &AppState, p: &Installed) {
    for f in &p.manifest.files {
        let name = f.path.rsplit('/').next().unwrap_or(&f.path).to_string();
        if !name.to_ascii_lowercase().ends_with(".tif") {
            continue;
        }
        if state.dem.read().map(|d| d.contains(&name)).unwrap_or(true) {
            continue;
        }
        match crate::dem_store::read_tile(&p.dir.join(&f.path)) {
            Ok(grid) => {
                if let Ok(mut dem) = state.dem.write() {
                    if let Err(e) = dem.insert_from(name, grid, format!("paket:{}", p.manifest.id)) {
                        eprintln!("Paket {} übersprungen: {}", p.manifest.id, e.message);
                    }
                }
            }
            Err(e) => eprintln!("Paket {} nicht lesbar: {}", p.manifest.id, e.message),
        }
    }
}

/// Übersicht für die Oberfläche.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfflineStatus {
    packages: Vec<Manifest>,
    broken: Vec<String>,
    usage: Usage,
    running: bool,
    last_report: Option<RunReport>,
    /// Grundkarte vorhanden: Ausdehnungen und höchste Zoomstufe.
    basemap_bounds: Vec<BBox>,
    basemap_max_zoom: Option<u8>,
    glyphs: bool,
}

pub(crate) fn offline(state: &AppState) -> &OfflineState {
    &state.offline
}

#[tauri::command]
pub fn offline_status(state: tauri::State<'_, AppState>) -> OfflineStatus {
    let o = offline(&state);
    let (list, broken) = o.store.list();
    let maps: Vec<&Installed> = list
        .iter()
        .filter(|p| p.manifest.layers.iter().any(|l| l == "basemap"))
        .collect();
    OfflineStatus {
        basemap_bounds: maps.iter().map(|p| p.manifest.region.bbox).collect(),
        basemap_max_zoom: maps.iter().filter_map(|p| p.manifest.max_zoom).max(),
        glyphs: list.iter().any(|p| p.manifest.id == jobs::GLYPHS_ID),
        packages: list.into_iter().map(|p| p.manifest).collect(),
        broken,
        usage: o.store.usage(),
        running: o.running.load(Ordering::SeqCst),
        last_report: o.last.lock().ok().and_then(|l| l.clone()),
    }
}

/// Prognose (fragt Kopfdaten bei den Anbietern ab; erst nach Bestätigung aufrufen).
#[tauri::command]
pub async fn offline_plan(app: tauri::AppHandle, request: DownloadRequest) -> CmdResult<DownloadPlan> {
    let handle = app.clone();
    let plan = tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let imported = state.dem.read().map(|d| d.imported_names()).unwrap_or_default();
        jobs::plan_with_imports(&state.offline.store, &HttpNet, request, &imported)
    })
    .await
    .map_err(|e| CommandError::new("E_DOWNLOAD", e.to_string()))??;
    let state = app.state::<AppState>();
    if let Ok(mut p) = state.offline.plan.lock() {
        *p = Some(plan.clone());
    }
    Ok(plan)
}

/// Führt die zuletzt erstellte Prognose aus.
#[tauri::command]
pub async fn offline_download(app: tauri::AppHandle) -> CmdResult<RunReport> {
    let plan = {
        let state = app.state::<AppState>();
        let o = offline(&state);
        let plan = o
            .plan
            .lock()
            .ok()
            .and_then(|p| p.clone())
            .ok_or_else(|| CommandError::new("E_PACKAGE", "zuerst eine Prognose erstellen"))?;
        if o.running.swap(true, Ordering::SeqCst) {
            return Err(CommandError::new("E_DOWNLOAD_BUSY", "Es läuft bereits ein Download"));
        }
        o.cancel.store(false, Ordering::SeqCst);
        if let Ok(mut p) = o.progress.lock() {
            *p = (0, plan.download_bytes, "Start".into());
        }
        plan
    };
    let handle = app.clone();
    let report = tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let o = offline(&state);
        let progress = |done: u64, total: u64, phase: &str| {
            if let Ok(mut p) = o.progress.lock() {
                *p = (done, total, phase.to_string());
            }
            !o.cancel.load(Ordering::Relaxed)
        };
        let report = jobs::run(&o.store, &HttpNet, &plan, &progress);
        // Neue Pakete sofort nutzbar machen.
        for id in &report.installed {
            if let Some(p) = o.store.get(id) {
                load_dem_package(&state, &p);
            }
        }
        o.reload_basemaps();
        state.sky.reset();
        if report.installed.iter().any(|id| id.starts_with("swissalti3d.")) {
            crate::dem_store::reload_swiss(&handle);
        }
        report
    })
    .await
    .map_err(|e| CommandError::new("E_DOWNLOAD", e.to_string()));
    let state = app.state::<AppState>();
    let o = offline(&state);
    o.running.store(false, Ordering::SeqCst);
    if let Ok(mut p) = o.plan.lock() {
        *p = None;
    }
    let report = report?;
    if let Ok(mut l) = o.last.lock() {
        *l = Some(report.clone());
    }
    Ok(report)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    running: bool,
    done_bytes: u64,
    total_bytes: u64,
    phase: String,
}

#[tauri::command]
pub fn offline_progress(state: tauri::State<'_, AppState>) -> DownloadProgress {
    let o = offline(&state);
    let (done_bytes, total_bytes, phase) = o.progress.lock().map(|p| p.clone()).unwrap_or_default();
    DownloadProgress {
        running: o.running.load(Ordering::SeqCst),
        done_bytes,
        total_bytes,
        phase,
    }
}

#[tauri::command]
pub fn offline_cancel(state: tauri::State<'_, AppState>) {
    offline(&state).cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub async fn offline_verify(app: tauri::AppHandle, id: String) -> CmdResult<VerifyReport> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        Ok(offline(&state).store.verify(&id)?)
    })
    .await
    .map_err(|e| CommandError::new("E_PACKAGE", e.to_string()))?
}

/// Fehler, wenn gerade ein Download läuft.
pub fn ensure_idle(o: &OfflineState) -> CmdResult<()> {
    busy(o)
}

fn busy(o: &OfflineState) -> CmdResult<()> {
    if o.running.load(Ordering::SeqCst) {
        return Err(CommandError::new(
            "E_DOWNLOAD_BUSY",
            "Während eines Downloads nicht möglich",
        ));
    }
    Ok(())
}

/// Löscht ein Paket und nimmt seine Daten aus dem Speicher.
#[tauri::command]
pub fn offline_delete(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    id: String,
) -> CmdResult<OfflineStatus> {
    let o = offline(&state);
    busy(o)?;
    // Grundkarten-Datei erst schliessen (Windows sperrt offene Dateien nicht beim Lesen, aber sicher ist sicher).
    if let Ok(mut b) = o.basemaps.write() {
        b.clear();
    }
    let result = o.store.delete(&id);
    o.reload_basemaps();
    state.sky.reset();
    result?;
    let removed = state
        .dem
        .write()
        .map_err(|_| CommandError::new("E_DEM_STORE", "Höhenmodell ist gesperrt"))?
        .remove_origin(&format!("paket:{id}"))?;
    // Gleichnamige Importe (falls vorhanden) bleiben die Quelle; sonst ist das Gebiet jetzt ohne Höhen.
    drop(removed);
    if id.starts_with("swissalti3d.") {
        crate::dem_store::reload_swiss(&app);
    }
    Ok(offline_status(state))
}

/// Löscht alle swissALTI3D-Kachelpakete und baut den Index einmal neu; mit `surface` stattdessen alle Pakete der
/// Oberfläche (swissSURFACE3D, werden beim nächsten Zugriff nicht mehr gefunden, kein Index nötig).
#[tauri::command]
pub fn swiss_delete_all(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    surface: Option<bool>,
) -> CmdResult<OfflineStatus> {
    let o = offline(&state);
    busy(o)?;
    let surface = surface.unwrap_or(false);
    let prefix = if surface { "swisssurface." } else { "swissalti3d." };
    let (list, _) = o.store.list();
    for p in list.iter().filter(|p| p.manifest.id.starts_with(prefix)) {
        o.store.delete(&p.manifest.id)?;
    }
    if !surface {
        crate::dem_store::reload_swiss(&app);
    }
    Ok(offline_status(state))
}

#[tauri::command]
pub fn offline_cleanup(state: tauri::State<'_, AppState>) -> CmdResult<u64> {
    let o = offline(&state);
    busy(o)?;
    if let Ok(mut p) = o.plan.lock() {
        *p = None;
    }
    Ok(o.store.cleanup()?)
}

#[tauri::command]
pub fn offline_set_quota(state: tauri::State<'_, AppState>, bytes: u64) -> CmdResult<Usage> {
    let o = offline(&state);
    o.store.set_quota(bytes)?;
    Ok(o.store.usage())
}

// ---------- Ortssuche (GEO-002, P2 Etappe 5) ----------

/// Ergebnis der Ortssuche: erkannte Koordinate und/oder Namen aus den Kartenpaketen.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaceSearch {
    coordinate: Option<pp_places::ParsedCoordinate>,
    places: Vec<pp_places::Place>,
    /// Einträge im Namensindex (0 = keine Grundkarte geladen).
    indexed: usize,
    problems: Vec<String>,
}

/// Sucht offline: zuerst als Koordinate, sonst nach Namen in den Grundkarten-Paketen.
#[tauri::command]
pub async fn place_search(app: tauri::AppHandle, query: String) -> CmdResult<PlaceSearch> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let idx = offline(&state).place_index();
        let coordinate = pp_places::parse_coordinate(&query);
        Ok(PlaceSearch {
            places: if coordinate.is_some() {
                Vec::new()
            } else {
                idx.search(&query, 20)
            },
            coordinate,
            indexed: idx.len(),
            problems: idx.problems.clone(),
        })
    })
    .await
    .map_err(|e| CommandError::new("E_PACKAGE", e.to_string()))?
}

// ---------- Kachelprotokoll ----------

fn respond(status: StatusCode, mime: &str, body: Vec<u8>) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, mime)
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(header::CACHE_CONTROL, "no-cache")
        .body(body)
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn zxy(parts: &[&str], ext: &str) -> Option<(u8, u32, u32)> {
    if parts.len() != 3 {
        return None;
    }
    let y = parts[2].strip_suffix(ext)?;
    let z: u8 = parts[0].parse().ok()?;
    if z > 22 {
        return None;
    }
    let (x, y): (u32, u32) = (parts[1].parse().ok()?, y.parse().ok()?);
    (x < 1 << z && y < 1 << z).then_some((z, x, y))
}

/// Beantwortet eine Anfrage an `pptiles` (läuft in einem eigenen Thread).
pub fn serve(app: &tauri::AppHandle, path: &str) -> Response<Vec<u8>> {
    let state = app.state::<AppState>();
    let o = offline(&state);
    let path = percent_decode(path.trim_start_matches('/'));
    let parts: Vec<&str> = path.split('/').collect();
    let not_found = || respond(StatusCode::NOT_FOUND, "text/plain", b"nicht gefunden".to_vec());
    match parts.first().copied() {
        Some("basemap") => {
            let Some((z, x, y)) = zxy(&parts[1..], ".mvt") else {
                return not_found();
            };
            let Ok(maps) = o.basemaps.read() else {
                return not_found();
            };
            for m in maps.iter() {
                let (x0, x1, y0, y1) = pp_offline::pmtiles::tile_range(&m.bbox, z);
                if x < x0 || x > x1 || y < y0 || y > y1 {
                    continue;
                }
                match m.reader.tile(z, x, y) {
                    Ok(Some(t)) => return respond(StatusCode::OK, "application/x-protobuf", t),
                    Ok(None) => {}
                    Err(e) => eprintln!("Kachel {z}/{x}/{y}: {}", e.message),
                }
            }
            // Leere Vektorkachel (ausserhalb der Pakete).
            respond(StatusCode::OK, "application/x-protobuf", Vec::new())
        }
        Some("glyphs") if parts.len() == 3 => {
            let Some(dir) = o.glyph_dir() else { return not_found() };
            let stack = parts[1].split(',').next().unwrap_or("").trim();
            let range = parts[2];
            if !jobs::FONTS.contains(&stack) || range.contains("..") {
                return respond(StatusCode::OK, "application/x-protobuf", Vec::new());
            }
            match std::fs::read(dir.join(stack).join(range)) {
                Ok(b) => respond(StatusCode::OK, "application/x-protobuf", b),
                // Fehlender Zeichenbereich: leer (MapLibre zeichnet die Zeichen dann nicht).
                Err(_) => respond(StatusCode::OK, "application/x-protobuf", Vec::new()),
            }
        }
        Some(kind @ ("relief" | "contours")) => {
            let Some((z, x, y)) = zxy(&parts[1..], ".png") else {
                return not_found();
            };
            let layer = if kind == "relief" {
                Layer::Hillshade
            } else {
                Layer::Contours
            };
            let Ok(dem) = state.dem.read() else { return not_found() };
            match relief::render(dem.set(), layer, z, x, y) {
                Ok(Some(png)) => respond(StatusCode::OK, "image/png", png),
                Ok(None) => respond(StatusCode::OK, "image/png", relief::empty_png()),
                Err(e) => respond(StatusCode::INTERNAL_SERVER_ERROR, "text/plain", e.message.into_bytes()),
            }
        }
        _ => not_found(),
    }
}
