//! Lokaler Speicher für Höhenkacheln (Copernicus DEM GLO-30, ADR-0010).
//!
//! Importierte Dateien werden in den App-Datenordner (`dem/`) kopiert und beim Start geladen.
//! Dazu kommen Höhenpakete aus dem Paketspeicher (`packages/`, P2 Etappe 4); bei gleichem
//! Dateinamen hat der Import Vorrang.

use crate::{AppState, CommandError};
use pp_core::coords::VerticalReference;
use pp_core::provenance::DataSourceRef;
use pp_geo::{read_geotiff, DemSet, ElevationModel, GridDem};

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
    set: DemSet,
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
}

impl DemStore {
    /// Höhenmodell aller geladenen Kacheln.
    pub fn set(&self) -> &DemSet {
        &self.set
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
        self.set = set;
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
    if let Ok(mut dem) = state.dem.write() {
        dem.loading = false;
    };
}
