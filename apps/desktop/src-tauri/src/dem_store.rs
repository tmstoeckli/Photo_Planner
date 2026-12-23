//! Lokaler Speicher für Höhenkacheln (Copernicus DEM GLO-30, ADR-0010).
//!
//! Importierte Dateien werden in den App-Datenordner (`dem/`) kopiert und beim Start geladen.
//! Dazu kommen Höhenpakete aus dem Paketspeicher (`packages/`, P2 Etappe 4); bei gleichem
//! Dateinamen hat der Import Vorrang.

use crate::{AppState, CommandError};
use pp_core::coords::VerticalReference;
use pp_core::provenance::DataSourceRef;
use pp_geo::{
    lv95_bounds, read_geotiff, read_geotiff_lv95, DemSet, ElevationModel, GridDem, LayeredDem, LazyTiles, TileBounds,
};
use std::sync::Arc;

/// Mittlerer Erdradius für die Anzeige der Rasterweite [m].
const MEAN_EARTH_RADIUS_M: f64 = 6_371_008.8;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tauri::Manager;

/// Geladene Kacheln.
#[derive(Default)]
pub struct DemStore {
    tiles: BTreeMap<String, GridDem>,
    /// Herkunft je Kachel: `import` oder `paket:<id>`.
    origins: BTreeMap<String, String>,
    /// Kacheln der Schweiz (swissALTI3D, 2 m), erst bei Bedarf geladen (ADR-0056).
    swiss: Option<Arc<LazyTiles>>,
    /// Alle Ebenen mit Vorrang: swissALTI3D vor Copernicus.
    set: LayeredDem,
    loading: bool,
}

/// Ausdehnung einer Kachel.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TileInfo {
    name: String,
    south_deg: f64,
    west_deg: f64,
    north_deg: f64,
    east_deg: f64,
    /// Version der Quelle (Provenienz, TER-001).
    source_version: String,
    /// Rasterweite Nord-Süd [m].
    spacing_north_m: f64,
    /// Rasterweite Ost-West in Kachelmitte [m].
    spacing_east_m: f64,
    /// Herkunft: `import` oder `paket:<id>`.
    origin: String,
}

/// Zustand des Höhenmodells für die Oberfläche.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DemStatus {
    tiles: Vec<TileInfo>,
    vertical_reference: &'static str,
    source_id: &'static str,
    loading: bool,
    /// Anzahl swissALTI3D-Kacheln im Index und davon im Speicher.
    swiss_tiles: usize,
    swiss_resident: usize,
}

impl DemStore {
    /// Höhenmodell aller Ebenen (swissALTI3D vor Copernicus).
    pub fn set(&self) -> &LayeredDem {
        &self.set
    }

    /// Lädt die swissALTI3D-Kacheln um einen Standort vor (auf mehreren Threads, die nächsten zuerst), damit die erste
    /// Szene dort nicht Kachel für Kachel wartet. Nichts zu tun ohne swissALTI3D oder wenn alles schon geladen ist.
    pub fn prefetch_swiss(&self, latitude_deg: f64, longitude_deg: f64, radius_m: f64) {
        if let Some(s) = &self.swiss {
            s.prefetch(latitude_deg, longitude_deg, radius_m, SWISS_PREFETCH_TILES);
        }
    }

    /// Zähler der swissALTI3D-Kacheln für die Zeitmessung: (insgesamt geladen, jetzt im Speicher, im Index).
    pub fn swiss_stats(&self) -> Option<(u64, usize, usize)> {
        self.swiss.as_ref().map(|s| (s.loads(), s.resident(), s.tile_count()))
    }

    /// Setzt die swissALTI3D-Kacheln (oder entfernt sie).
    pub fn set_swiss(&mut self, swiss: Option<Arc<LazyTiles>>) -> Result<(), CommandError> {
        self.swiss = swiss;
        self.rebuild()
    }

    /// Fügt eine importierte Kachel hinzu (ersetzt eine gleichnamige).
    pub fn insert(&mut self, name: String, grid: GridDem) -> Result<(), CommandError> {
        self.insert_from(name, grid, "import".into())
    }

    /// Fügt eine Kachel mit Herkunft hinzu.
    pub fn insert_from(&mut self, name: String, grid: GridDem, origin: String) -> Result<(), CommandError> {
        self.origins.insert(name.clone(), origin);
        self.tiles.insert(name, grid);
        self.rebuild()
    }

    /// Namen der selbst importierten Kacheln.
    pub fn imported_names(&self) -> Vec<String> {
        self.origins
            .iter()
            .filter(|(_, o)| *o == "import")
            .map(|(n, _)| n.clone())
            .collect()
    }

    /// Selbst importierte Kacheln mit Quellversion (Datenübersicht).
    pub fn imports_with_version(&self) -> Vec<(String, String)> {
        self.origins
            .iter()
            .filter(|(_, o)| *o == "import")
            .filter_map(|(n, _)| self.tiles.get(n).map(|g| (n.clone(), g.source().version)))
            .collect()
    }

    /// Hat eine Kachel dieses Namens.
    pub fn contains(&self, name: &str) -> bool {
        self.tiles.contains_key(name)
    }

    /// Entfernt alle Kacheln einer Herkunft; liefert ihre Namen.
    pub fn remove_origin(&mut self, origin: &str) -> Result<Vec<String>, CommandError> {
        let names: Vec<String> = self
            .origins
            .iter()
            .filter(|(_, o)| *o == origin)
            .map(|(n, _)| n.clone())
            .collect();
        for n in &names {
            self.tiles.remove(n);
            self.origins.remove(n);
        }
        self.rebuild()?;
        Ok(names)
    }

    fn rebuild(&mut self) -> Result<(), CommandError> {
        let mut set = DemSet::new();
        for g in self.tiles.values() {
            set.add(g.clone())?;
        }
        let mut layers: Vec<pp_geo::layered::Layer> = Vec::new();
        if let Some(s) = &self.swiss {
            layers.push(Box::new(s.clone()));
        }
        layers.push(Box::new(set));
        self.set = LayeredDem::new(layers)?;
        Ok(())
    }

    /// Status für die Oberfläche.
    pub fn status(&self) -> DemStatus {
        DemStatus {
            tiles: self
                .tiles
                .iter()
                .map(|(name, g)| {
                    let (s, w, n, e) = g.bounds();
                    let (step_lat, step_lon) = g.steps_deg();
                    let mid = ((s + n) / 2.0).to_radians();
                    TileInfo {
                        name: name.clone(),
                        south_deg: s,
                        west_deg: w,
                        north_deg: n,
                        east_deg: e,
                        source_version: g.source().version,
                        spacing_north_m: step_lat.to_radians() * MEAN_EARTH_RADIUS_M,
                        spacing_east_m: step_lon.to_radians() * MEAN_EARTH_RADIUS_M * mid.cos(),
                        origin: self.origins.get(name).cloned().unwrap_or_else(|| "import".into()),
                    }
                })
                .collect(),
            vertical_reference: VerticalReference::Egm2008.as_str(),
            source_id: SOURCE_ID,
            loading: self.loading,
            swiss_tiles: self.swiss.as_ref().map_or(0, |s| s.tile_count()),
            swiss_resident: self.swiss.as_ref().map_or(0, |s| s.resident()),
        }
    }
}

const SOURCE_ID: &str = "copernicus-dem";

/// Ordner der importierten Kacheln.
pub fn dem_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("dem");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

pub(crate) fn read_tile(path: &Path) -> Result<GridDem, CommandError> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| CommandError::new("E_DEM_STORE", "ungültiger Dateiname"))?;
    let file = std::fs::File::open(path).map_err(|e| CommandError::new("E_DEM_STORE", e.to_string()))?;
    // Alter der Daten (FR-003): Änderungsdatum der Datei (beim Import erhalten, Windows kopiert es mit).
    let dated = file
        .metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|d| pp_core::time::UtcInstant::from_unix_seconds(d.as_secs_f64()).ok())
        .map(|t| format!(", Dateistand {}", &t.to_iso8601()[..10]))
        .unwrap_or_default();
    Ok(read_geotiff(
        std::io::BufReader::new(file),
        VerticalReference::Egm2008,
        DataSourceRef {
            id: SOURCE_ID.into(),
            version: format!("GLO-30 ({name}{dated})"),
        },
    )?)
}

/// Liest eine Kachel und kopiert sie in den App-Datenordner.
pub fn import_file(src: &Path, dir: &Path) -> Result<(String, GridDem), CommandError> {
    let name = src
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| CommandError::new("E_DEM_STORE", "ungültiger Dateiname"))?
        .to_owned();
    if !name.to_ascii_lowercase().ends_with(".tif") && !name.to_ascii_lowercase().ends_with(".tiff") {
        return Err(CommandError::new(
            "E_DEM_STORE",
            "erwartet wird eine GeoTIFF-Datei (.tif)",
        ));
    }
    let grid = read_tile(src)?;
    let target = dir.join(&name);
    if src != target {
        std::fs::copy(src, &target).map_err(|e| CommandError::new("E_DEM_STORE", e.to_string()))?;
    }
    Ok((name, grid))
}

/// Ordner der swissALTI3D-Kacheln (LV95-GeoTIFF).
pub fn swiss_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(dem_dir(app)?.join("swissalti3d"))
}

/// Höchstzahl der feinen Kacheln, die um einen Standort vorgeladen werden (eine Kachel hat rund 254 000 Zellen; im
/// Umkreis von [`SWISS_NEAR_M`] liegen rund 80). Passt das feine Gelände nicht ins Budget, verdrängen sich die Kacheln
/// innerhalb einer Szene gegenseitig und werden immer wieder neu geladen (gemessen: 687 Kacheln bei 400 MB, 2 500
/// Ladevorgänge, bis 28 s je Szene).
const SWISS_PREFETCH_TILES: usize = 200;
/// Bis zu diesem Abstand vom Vorladeort wird swissALTI3D fein (2 m) gelesen, weiter weg nur grob [m].
const SWISS_NEAR_M: f64 = 5_000.0;
/// Blockgrösse der groben Stufe: Höchstwert aus 4 × 4 Zellen, also 8 m. Gemessen an 15 000 Punkten in 5 bis 40 km
/// Abstand: im Mittel 2,6 m über der feinen Höhe, nie mehr als 0,7 m darunter; Speicher je Kachel 1/16.
const SWISS_COARSE_FACTOR: usize = 4;
/// Zellgrösse, auf die swissALTI3D beim Laden umgerechnet wird [m].
const SWISS_STEP_M: f64 = 2.0;
/// Höchstens so viele feine Zellen bleiben im Speicher (4 Bytes je Zelle, rund 240 MB, etwa 230 Kacheln). Die
/// groben Fassungen aller Kacheln kommen dazu (rund 16 KB je Kachel, 687 Kacheln: 44 MB).
const SWISS_BUDGET_CELLS: usize = 60_000_000;
/// ID im Daten- und Lizenzregister (swisstopo-Geodaten).
const SWISS_SOURCE_ID: &str = "swisstopo-geodata";

/// Alle swissALTI3D-Dateien: eigene im Ordner `dem/swissalti3d` und die der geladenen Pakete (Ebene `swissdem`).
pub fn swiss_files(app: &tauri::AppHandle) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = swiss_dir(app)
        .ok()
        .and_then(|d| std::fs::read_dir(d).ok())
        .map(|it| it.filter_map(Result::ok).map(|e| e.path()).collect())
        .unwrap_or_default();
    let state = app.state::<AppState>();
    let (list, _) = state.offline.store().list();
    for p in list
        .iter()
        .filter(|p| p.manifest.layers.iter().any(|l| l == "swissdem"))
    {
        files.extend(p.manifest.files.iter().map(|f| p.dir.join(&f.path)));
    }
    files
        .into_iter()
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase)
                .as_deref()
                == Some("tif")
        })
        .collect()
}

/// Baut den Index neu und setzt ihn (nach dem Start, nach einem Download, nach dem Löschen eines Pakets).
pub fn reload_swiss(app: &tauri::AppHandle) {
    let index = load_swiss_index(swiss_files(app));
    let state = app.state::<AppState>();
    if let Ok(mut dem) = state.dem.write() {
        if let Err(e) = dem.set_swiss(index) {
            eprintln!("swissALTI3D nicht eingebunden: {}", e.message);
        }
    };
}

/// Baut den Kachelindex aus den Dateien (nur die Köpfe werden gelesen). `None`, wenn keine brauchbare Kachel da
/// ist. Die Höhen sind LN02; sie gelten hier als EGM2008 (Näherung, Fehler nicht gemessen, ADR-0056).
pub fn load_swiss_index(mut files: Vec<PathBuf>) -> Option<Arc<LazyTiles>> {
    files.sort();
    files.dedup();
    let mut paths = Vec::new();
    let mut bounds = Vec::new();
    for p in files {
        let head = std::fs::File::open(&p)
            .map_err(|e| e.to_string())
            .and_then(|f| lv95_bounds(std::io::BufReader::new(f)).map_err(|e| e.to_string()));
        match head {
            Ok((s, w, n, e)) => {
                bounds.push(TileBounds {
                    south_deg: s,
                    west_deg: w,
                    north_deg: n,
                    east_deg: e,
                });
                paths.push(p);
            }
            Err(e) => eprintln!("swissALTI3D-Kachel {} übersprungen: {e}", p.display()),
        }
    }
    if paths.is_empty() {
        return None;
    }
    let loader = move |i: usize| {
        let path = &paths[i];
        let file = std::fs::File::open(path).map_err(|e| pp_core::CoreError::InvalidContract {
            contract: "GeoTIFF",
            reason: e.to_string(),
        })?;
        read_geotiff_lv95(
            std::io::BufReader::new(file),
            VerticalReference::Egm2008,
            DataSourceRef {
                id: SWISS_SOURCE_ID.into(),
                version: "swissALTI3D 2 m, ©swisstopo; Höhen LN02, als EGM2008 genähert (Fehler nicht gemessen)".into(),
            },
            SWISS_STEP_M,
        )
    };
    Some(Arc::new(
        LazyTiles::new(
            bounds,
            Box::new(loader),
            SWISS_BUDGET_CELLS,
            VerticalReference::Egm2008,
            DataSourceRef {
                id: SWISS_SOURCE_ID.into(),
                version: "swissALTI3D 2 m, ©swisstopo; Höhen LN02, als EGM2008 genähert (Fehler nicht gemessen)".into(),
            },
            SWISS_STEP_M,
        )
        .with_coarse(SWISS_COARSE_FACTOR, SWISS_NEAR_M),
    ))
}

/// Lädt alle bereits importierten Kacheln (beim Start, im Hintergrund).
pub fn load_existing(app: &tauri::AppHandle) {
    let Ok(dir) = dem_dir(app) else { return };
    let state = app.state::<AppState>();
    if let Ok(mut dem) = state.dem.write() {
        dem.loading = true;
    }
    let mut entries: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|it| it.filter_map(Result::ok).map(|e| e.path()).collect())
        .unwrap_or_default();
    entries.sort();
    for path in entries {
        if path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
            != Some("tif")
        {
            continue;
        }
        match read_tile(&path) {
            Ok(grid) => {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("?").to_owned();
                if let Ok(mut dem) = state.dem.write() {
                    if let Err(e) = dem.insert(name, grid) {
                        eprintln!("Kachel {} übersprungen: {}", path.display(), e.message);
                    }
                }
            }
            Err(e) => eprintln!("Kachel {} nicht lesbar: {}", path.display(), e.message),
        }
    }
    crate::offline::load_dem_packages(app);
    reload_swiss(app);
    if let Ok(mut dem) = state.dem.write() {
        dem.loading = false;
    };
}
