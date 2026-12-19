//! Ablage der Plugins: ein Ordner je Plugin mit `plugin.json`, Modul und `state.json` (aktiviert, freigegebene Hosts).
//!
//! Ein neues Plugin ist **ausgeschaltet** und hat **keine Freigaben**. Berechtigungen vergibt nur der Benutzer, und nur aus
//! dem, was das Manifest angefragt hat. Die Ablage kennt weder Projekte noch Einstellungen der App.

use crate::manifest::{valid_id, Manifest};
use crate::provider::Provider;
use crate::sandbox::{Fetcher, Sandbox, MAX_MODULE_BYTES};
use crate::{PluginError, PluginResult};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MANIFEST_FILE: &str = "plugin.json";
const STATE_FILE: &str = "state.json";

/// Zustand eines Plugins (vom Benutzer gesetzt).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginState {
    /// Aktiviert?
    #[serde(default)]
    pub enabled: bool,
    /// Freigegebene Hosts (Teilmenge der angefragten).
    #[serde(default)]
    pub granted_network: Vec<String>,
    /// Planungswerte freigegeben (nur wirksam, wenn das Manifest sie angefragt hat).
    #[serde(default)]
    pub granted_planning: bool,
}

/// Eintrag der Liste.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginInfo {
    /// Kennung (Ordnername).
    pub id: String,
    /// Manifest, wenn lesbar.
    pub manifest: Option<Manifest>,
    /// Zustand.
    pub state: PluginState,
    /// Problem beim Lesen (fehlerhafte Plugins stören die Liste nicht).
    pub problem: Option<String>,
}

/// Ablage unter einem Wurzelordner.
#[derive(Debug, Clone)]
pub struct PluginStore {
    root: PathBuf,
}

fn io(what: &str, e: &std::io::Error) -> PluginError {
    PluginError::Store(format!("{what}: {e}"))
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn read_limited(path: &Path, max: u64, what: &str) -> PluginResult<Vec<u8>> {
    let meta = fs::metadata(path).map_err(|e| io(&format!("{what} nicht lesbar"), &e))?;
    if !meta.is_file() {
        return Err(PluginError::Store(format!("{what} ist keine Datei")));
    }
    if meta.len() > max {
        return Err(PluginError::Module(format!("{what} ist zu gross")));
    }
    fs::read(path).map_err(|e| io(&format!("{what} nicht lesbar"), &e))
}

/// Liest Manifest und Modul aus `dir` und prüft Prüfsumme.
fn read_plugin(dir: &Path) -> PluginResult<(Manifest, Vec<u8>)> {
    let manifest = Manifest::parse(&read_limited(
        &dir.join(MANIFEST_FILE),
        crate::manifest::MAX_MANIFEST_BYTES,
        "plugin.json",
    )?)?;
    let wasm = read_limited(&dir.join(&manifest.wasm), MAX_MODULE_BYTES as u64, &manifest.wasm)?;
    if sha256_hex(&wasm) != manifest.wasm_sha256 {
        return Err(PluginError::Module(
            "Die Prüfsumme des Moduls stimmt nicht mit dem Manifest überein (Datei verändert?)".into(),
        ));
    }
    Ok((manifest, wasm))
}

impl PluginStore {
    /// Ablage unter `root` (der Ordner wird bei Bedarf angelegt).
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn dir(&self, id: &str) -> PluginResult<PathBuf> {
        if !valid_id(id) {
            return Err(PluginError::NotFound(format!(
                "«{id}» ist keine gültige Plugin-Kennung"
            )));
        }
        Ok(self.root.join(id))
    }

    fn read_state(dir: &Path) -> PluginState {
        // Beschädigter Zustand = ausgeschaltet und ohne Freigaben (sicherer Ausgang).
        fs::read(dir.join(STATE_FILE))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    fn write_state(dir: &Path, state: &PluginState) -> PluginResult<()> {
        let json = serde_json::to_vec_pretty(state).map_err(|e| PluginError::Store(e.to_string()))?;
        let tmp = dir.join(format!("{STATE_FILE}.part"));
        fs::write(&tmp, json).map_err(|e| io("Zustand nicht schreibbar", &e))?;
        fs::rename(&tmp, dir.join(STATE_FILE)).map_err(|e| io("Zustand nicht schreibbar", &e))
    }

    /// Prüft ein Plugin im Ordner `source` (Manifest, Prüfsumme, Modul, Schnittstelle) und legt es ausgeschaltet ab.
    pub fn install(&self, source: &Path) -> PluginResult<Manifest> {
        let (manifest, wasm) = read_plugin(source)?;
        // Nur prüfen (übersetzen, Importe, Schnittstelle); es wird dabei nichts ausgeführt ausser dem Start des Moduls in der Sandbox.
        Sandbox::new(&wasm, Vec::new(), Arc::new(crate::sandbox::NoNetwork))?;
        let target = self.dir(&manifest.id)?;
        if target.exists() {
            return Err(PluginError::Store(format!(
                "«{}» ist schon installiert; zuerst entfernen, dann neu installieren",
                manifest.id
            )));
        }
        fs::create_dir_all(&self.root).map_err(|e| io("Plugin-Ordner nicht anlegbar", &e))?;
        let tmp = self.root.join(format!("{}.part", manifest.id));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir(&tmp).map_err(|e| io("Plugin-Ordner nicht anlegbar", &e))?;
        let result = (|| {
            fs::write(
                tmp.join(MANIFEST_FILE),
                serde_json::to_vec_pretty(&manifest).map_err(|e| PluginError::Store(e.to_string()))?,
            )
            .map_err(|e| io("Manifest nicht schreibbar", &e))?;
            fs::write(tmp.join(&manifest.wasm), &wasm).map_err(|e| io("Modul nicht schreibbar", &e))?;
            Self::write_state(&tmp, &PluginState::default())?;
            fs::rename(&tmp, &target).map_err(|e| io("Plugin nicht ablegbar", &e))
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(&tmp);
        }
        result?;
        Ok(manifest)
    }

    /// Alle abgelegten Plugins; Fehlerhaftes erscheint mit `problem`.
    pub fn list(&self) -> Vec<PluginInfo> {
        let Ok(entries) = fs::read_dir(&self.root) else {
            return Vec::new();
        };
        let mut out: Vec<PluginInfo> = entries
            .flatten()
            .filter(|e| e.path().is_dir())
            .filter_map(|e| {
                let id = e.file_name().to_string_lossy().into_owned();
                if id.ends_with(".part") || !valid_id(&id) {
                    return None;
                }
                let dir = e.path();
                let state = Self::read_state(&dir);
                Some(match read_plugin(&dir) {
                    Ok((manifest, _)) if manifest.id == id => PluginInfo {
                        id,
                        manifest: Some(manifest),
                        state,
                        problem: None,
                    },
                    Ok(_) => PluginInfo {
                        id,
                        manifest: None,
                        state: PluginState::default(),
                        problem: Some("Die Kennung im Manifest passt nicht zum Ordner".into()),
                    },
                    Err(e) => PluginInfo {
                        id,
                        manifest: None,
                        state: PluginState::default(),
                        problem: Some(e.to_string()),
                    },
                })
            })
            .collect();
        out.sort_by(|a, b| a.id.cmp(&b.id));
        out
    }

    fn existing(&self, id: &str) -> PluginResult<PathBuf> {
        let dir = self.dir(id)?;
        if dir.is_dir() {
            Ok(dir)
        } else {
            Err(PluginError::NotFound(format!("Kein Plugin «{id}» installiert")))
        }
    }

    /// Schaltet ein Plugin ein oder aus.
    pub fn set_enabled(&self, id: &str, enabled: bool) -> PluginResult<()> {
        let dir = self.existing(id)?;
        read_plugin(&dir)?;
        let mut state = Self::read_state(&dir);
        state.enabled = enabled;
        Self::write_state(&dir, &state)
    }

    /// Setzt die freigegebenen Hosts. Nur Hosts, die das Manifest angefragt hat; die leere Liste nimmt alle Freigaben zurück.
    pub fn grant_network(&self, id: &str, hosts: &[String]) -> PluginResult<()> {
        let dir = self.existing(id)?;
        let (manifest, _) = read_plugin(&dir)?;
        if let Some(h) = hosts.iter().find(|h| !manifest.permissions.network.contains(h)) {
            return Err(PluginError::Permission(format!(
                "Das Plugin hat «{h}» nicht angefragt; es lässt sich nicht freigeben"
            )));
        }
        let mut state = Self::read_state(&dir);
        state.granted_network = hosts.to_vec();
        state.granted_network.dedup();
        Self::write_state(&dir, &state)
    }

    /// Gibt Planungswerte frei oder nimmt die Freigabe zurück. Nur möglich, wenn das Manifest sie angefragt hat.
    pub fn grant_planning(&self, id: &str, granted: bool) -> PluginResult<()> {
        let dir = self.existing(id)?;
        let (manifest, _) = read_plugin(&dir)?;
        if granted && !manifest.permissions.planning {
            return Err(PluginError::Permission(
                "Das Plugin hat Planungswerte nicht angefragt; sie lassen sich nicht freigeben".into(),
            ));
        }
        let mut state = Self::read_state(&dir);
        state.granted_planning = granted;
        Self::write_state(&dir, &state)
    }

    /// Entfernt ein Plugin samt Zustand. Berührt nur den Ordner des Plugins.
    pub fn remove(&self, id: &str) -> PluginResult<()> {
        let dir = self.existing(id)?;
        fs::remove_dir_all(dir).map_err(|e| io("Plugin nicht entfernbar", &e))
    }

    /// Lädt ein aktiviertes Plugin als Provider. Netz nur zu den freigegebenen Hosts.
    pub fn load(&self, id: &str, fetcher: Arc<dyn Fetcher>) -> PluginResult<Provider> {
        let dir = self.existing(id)?;
        let state = Self::read_state(&dir);
        if !state.enabled {
            return Err(PluginError::Disabled(format!("Das Plugin «{id}» ist ausgeschaltet")));
        }
        let (manifest, wasm) = read_plugin(&dir)?;
        let hosts: Vec<String> = state
            .granted_network
            .into_iter()
            .filter(|h| manifest.permissions.network.contains(h))
            .collect();
        let sandbox = Sandbox::new(&wasm, hosts, fetcher)?;
        Ok(Provider::new(manifest, sandbox).with_planning(state.granted_planning))
    }
}
