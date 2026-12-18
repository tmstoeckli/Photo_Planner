//! Datenlebenszyklus und Online-Dienste (OFF-003, EXT-001, P4 Etappe 4, ADR-0032): Datenübersicht,
//! Aktualisierungsprotokoll, Regeln, Dienste mit Kontingent und Schlüsselablage, Schaltsekunden aktualisieren.

use crate::{AppState, CmdResult, CommandError};
use pp_offline::datalog::{self, Entry};
use pp_offline::jobs::HttpNet;
use pp_offline::leapseconds::{self, LeapUpdate};
use pp_offline::lifecycle::{self, DataSet, DemImport, Rules};
use pp_offline::providers::{self, ProviderSettings, ProviderStatus};
use serde::Serialize;
use tauri::Manager;

impl From<pp_keystore::KeystoreError> for CommandError {
    fn from(e: pp_keystore::KeystoreError) -> Self {
        CommandError::new(e.code(), e.0)
    }
}

/// Beim Start: Zählung der Dienste einrichten und eine geladene Schaltsekundentabelle übernehmen.
pub fn init(store: &pp_offline::store::PackageStore) {
    if let Err(e) = providers::install_gate(store.root()) {
        eprintln!("Dienste: {}", e.message);
    }
    if let Err(e) = leapseconds::activate(store) {
        eprintln!("Schaltsekunden: {}", e.message);
    }
}

/// Datenübersicht.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inventory {
    /// Jetzt (UTC).
    now_utc: String,
    /// Regeln.
    rules: Rules,
    /// Datensätze.
    datasets: Vec<DataSet>,
}

/// Alle Datensätze mit Alter und Gültigkeit.
#[tauri::command]
pub fn data_inventory(state: tauri::State<'_, AppState>) -> CmdResult<Inventory> {
    let store = state.offline.store();
    let (list, _) = store.list();
    let manifests: Vec<_> = list.into_iter().map(|p| p.manifest).collect();
    let imports: Vec<DemImport> = state
        .dem
        .read()
        .map(|d| {
            d.imports_with_version()
                .into_iter()
                .map(|(name, version)| DemImport { name, version })
                .collect()
        })
        .unwrap_or_default();
    let rules = lifecycle::load_rules(store.root());
    let now_utc = datalog::now_utc();
    Ok(Inventory {
        datasets: lifecycle::assess(&manifests, &imports, &now_utc, &rules),
        now_utc,
        rules,
    })
}

/// Regeln ändern.
#[tauri::command]
pub fn data_set_rules(state: tauri::State<'_, AppState>, rules: Rules) -> CmdResult<Inventory> {
    lifecycle::save_rules(state.offline.store().root(), &rules)?;
    data_inventory(state)
}

/// Aktualisierungsprotokoll (neueste zuerst).
#[tauri::command]
pub fn data_log(state: tauri::State<'_, AppState>, limit: Option<usize>) -> Vec<Entry> {
    datalog::read(state.offline.store().root(), limit.unwrap_or(200).min(2000))
}

/// Dienst mit Schlüsselstatus (nie der Schlüssel selbst).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderView {
    #[serde(flatten)]
    status: ProviderStatus,
    /// Ein Schlüssel ist hinterlegt.
    key_stored: bool,
    /// Verweis auf den Eintrag (`keychain:photoplannerpro/<dienst>`).
    key_reference: String,
    /// Fehler beim Lesen des Schlüsselspeichers.
    key_error: Option<String>,
}

/// Alle Online-Dienste mit Zählung, Kontingent und Schlüsselstatus.
#[tauri::command]
pub fn providers_status() -> Vec<ProviderView> {
    providers::status()
        .into_iter()
        .map(|status| {
            let (key_stored, key_error) = match pp_keystore::has_secret(&status.id) {
                Ok(b) => (b, None),
                Err(e) => (false, Some(e.0)),
            };
            ProviderView {
                key_reference: pp_keystore::reference(&status.id),
                status,
                key_stored,
                key_error,
            }
        })
        .collect()
}

/// Einstellungen eines Dienstes ändern (Freigabe, Kontingent, Warnschwelle).
#[tauri::command]
pub fn provider_set(id: String, settings: ProviderSettings) -> CmdResult<Vec<ProviderView>> {
    providers::set_settings(&id, settings)?;
    Ok(providers_status())
}

fn known(id: &str) -> CmdResult<()> {
    if providers::provider(id).is_none() {
        return Err(CommandError::new(
            "E_PROVIDER_UNKNOWN",
            format!("Dienst '{id}' unbekannt"),
        ));
    }
    Ok(())
}

/// Schlüssel eines Dienstes in der Windows-Anmeldeinformationsverwaltung speichern.
#[tauri::command]
pub fn credential_set(provider_id: String, secret: String) -> CmdResult<Vec<ProviderView>> {
    known(&provider_id)?;
    pp_keystore::set_secret(&provider_id, &secret)?;
    Ok(providers_status())
}

/// Schlüssel eines Dienstes löschen.
#[tauri::command]
pub fn credential_delete(provider_id: String) -> CmdResult<Vec<ProviderView>> {
    known(&provider_id)?;
    pp_keystore::delete_secret(&provider_id)?;
    Ok(providers_status())
}

/// Schaltsekundentabelle von der IERS laden (nur nach Bestätigung in der Oberfläche).
#[tauri::command]
pub async fn leap_seconds_update(app: tauri::AppHandle) -> CmdResult<LeapUpdate> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        leapseconds::update(state.offline.store(), &HttpNet)
    })
    .await
    .map_err(|e| CommandError::new("E_LEAP_TABLE", e.to_string()))?
    .map_err(Into::into)
}

/// Schaltsekundentabelle aus einer Datei (`Leap_Second.dat`) übernehmen.
#[tauri::command]
pub fn leap_seconds_import(state: tauri::State<'_, AppState>, path: String) -> CmdResult<LeapUpdate> {
    let bytes = std::fs::read(&path).map_err(|e| CommandError::new("E_IO", format!("Datei nicht lesbar: {e}")))?;
    if bytes.len() > 64 * 1024 {
        return Err(CommandError::new("E_LEAP_TABLE", "Datei unerwartet gross"));
    }
    Ok(leapseconds::install_bytes(state.offline.store(), &bytes, None)?)
}
