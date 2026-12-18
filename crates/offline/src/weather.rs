//! Wetterprognosen als Pakete (MET-001, MET-004, P4 Etappe 6, ADR-0034).
//!
//! Je Ort (Breite und Länge auf 0,01° gerundet) liegt die letzte Prognose als Paket `open-meteo.forecast.<ort>`
//! im Paketspeicher: die Antwort von Open-Meteo (`forecast.json`) und die Angaben zu Lauf und Horizont der Modelle
//! (`models.json`). So steht die letzte Prognose auch offline zur Verfügung, mit Datenstand und Ablaufdatum:
//!
//! * Datenstand = Beginn des jüngsten Modelllaufs (ohne Angabe: Zeitpunkt der Übernahme);
//! * «veraltet» ab [`STALE_AFTER_H`] Stunden, «abgelaufen» [`EXPIRES_AFTER_H`] Stunden nach dem Datenstand;
//! * jede Stunde rechnet [`pp_weather`] gegen den Horizont der Modelle.
//!
//! Die Prognose wird nur nach Bestätigung online geladen (der gerundete Standort geht an Open-Meteo) oder aus einer
//! Datei übernommen (z. B. gesicherte Antwort).

use crate::jobs::Net;
use crate::store::{Installed, PackageStore};
use crate::{datalog, BBox, OfflineError, OfflineResult};
use pp_core::time::UtcInstant;
use pp_weather::{meta_url, request_url, Forecast, MODELS};
use serde::Serialize;

/// Anfang der Paket-IDs.
pub const ID_PREFIX: &str = "open-meteo.forecast.";
/// Registereintrag des Dienstes.
pub const REGISTER_ID: &str = "open-meteo";
/// Antwort der Prognose im Paket.
pub const FORECAST_FILE: &str = "forecast.json";
/// Angaben zu Lauf und Horizont im Paket.
pub const META_FILE: &str = "models.json";
/// «Veraltet» ab so vielen Stunden nach dem Datenstand.
pub const STALE_AFTER_H: f64 = 12.0;
/// «Abgelaufen» so viele Stunden nach dem Datenstand.
pub const EXPIRES_AFTER_H: f64 = 48.0;
/// Eine gespeicherte Prognose gilt für Orte bis so weit [km] von ihrem Gitterpunkt.
pub const MAX_DISTANCE_KM: f64 = 15.0;
const MAX_BYTES: usize = 4 * 1024 * 1024;

/// Ergebnis einer Übernahme.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherUpdate {
    /// Paket-ID.
    pub id: String,
    /// Breite des Gitterpunkts [°].
    pub latitude_deg: f64,
    /// Länge des Gitterpunkts [°].
    pub longitude_deg: f64,
    /// Zahl der Modelle mit Werten.
    pub models: usize,
    /// Datenstand (jüngster Modelllauf, ISO 8601).
    pub data_date: String,
    /// Abgelaufen ab.
    pub expires_at: String,
    /// Letzte Stunde der Prognose (ISO 8601).
    pub horizon_end: String,
    /// Meldung für die Oberfläche.
    pub message: String,
}

/// Eine gespeicherte Prognose.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredForecast {
    /// Paket-ID.
    pub id: String,
    /// Breite des Gitterpunkts [°].
    pub latitude_deg: f64,
    /// Länge des Gitterpunkts [°].
    pub longitude_deg: f64,
    /// Anzeigename des Pakets.
    pub label: String,
    /// Datenstand.
    pub data_date: String,
    /// Abgelaufen ab.
    pub expires_at: Option<String>,
}

/// Paket-ID eines Orts: Breite und Länge auf 0,01° gerundet, z. B. `open-meteo.forecast.n4695e00745`.
pub fn package_id(latitude_deg: f64, longitude_deg: f64) -> String {
    let lat = (latitude_deg.abs() * 100.0).round() as u32;
    let lon = (longitude_deg.abs() * 100.0).round() as u32;
    format!(
        "{ID_PREFIX}{}{:04}{}{:05}",
        if latitude_deg < 0.0 { 's' } else { 'n' },
        lat,
        if longitude_deg < 0.0 { 'w' } else { 'e' },
        lon
    )
}

fn werr(e: impl std::fmt::Display) -> OfflineError {
    OfflineError::new("E_WEATHER", e.to_string())
}

fn iso(t: f64) -> OfflineResult<String> {
    Ok(UtcInstant::from_unix_seconds(t).map_err(werr)?.to_iso8601())
}

fn parse_now(now: &str) -> OfflineResult<f64> {
    Ok(UtcInstant::parse_iso8601(now).map_err(werr)?.unix_seconds())
}

/// Prüft eine Prognose-Antwort und übernimmt sie als Paket des Orts (ersetzt die bisherige).
/// `meta` = JSON-Objekt Modellname → Angaben zu Lauf und Horizont (darf fehlen); `now` = jetzt (UTC, ISO 8601).
pub fn install_forecast(
    store: &PackageStore,
    body: &[u8],
    meta: Option<&[u8]>,
    source: &str,
    source_url: Option<String>,
    now: &str,
) -> OfflineResult<WeatherUpdate> {
    if body.len() > MAX_BYTES {
        return Err(OfflineError::new(
            "E_WEATHER",
            "Datei unerwartet gross (höchstens 4 MB)",
        ));
    }
    let forecast = Forecast::parse(body, meta).map_err(werr)?;
    if !forecast.latitude_deg.is_finite() || !forecast.longitude_deg.is_finite() {
        return Err(OfflineError::new("E_WEATHER", "Antwort ohne Ort (latitude/longitude)"));
    }
    let id = package_id(forecast.latitude_deg, forecast.longitude_deg);
    let newest_run = forecast
        .models
        .iter()
        .filter_map(|m| m.run_init)
        .fold(f64::NEG_INFINITY, f64::max);
    let data_t = if newest_run.is_finite() {
        newest_run
    } else {
        parse_now(now)?
    };
    let data_date = iso(data_t)?;
    let expires_at = iso(data_t + EXPIRES_AFTER_H * 3600.0)?;
    let horizon_end = iso(forecast.horizon_end())?;

    let work = store.work_dir(&id)?;
    let staging = work.join("pkg");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;
    std::fs::write(staging.join(FORECAST_FILE), body)?;
    if let Some(m) = meta {
        std::fs::write(staging.join(META_FILE), m)?;
    }
    let label = format!(
        "Wetterprognose {:.2} N {:.2} O ({source}, {} Modelle)",
        forecast.latitude_deg,
        forecast.longitude_deg,
        forecast.models.len()
    );
    let b = BBox {
        min_latitude_deg: forecast.latitude_deg - 0.05,
        min_longitude_deg: forecast.longitude_deg - 0.05,
        max_latitude_deg: forecast.latitude_deg + 0.05,
        max_longitude_deg: forecast.longitude_deg + 0.05,
    };
    let mut m = crate::jobs::base_manifest(&id, label, b, "Standort".into());
    m.layers = vec!["forecast".into()];
    m.licence_register_id = REGISTER_ID.into();
    m.data_date = data_date.clone();
    m.expires_at = Some(expires_at.clone());
    m.source_url = source_url;
    store.install(&staging, m)?;
    let _ = std::fs::remove_dir_all(&work);
    Ok(WeatherUpdate {
        message: format!(
            "Prognose für {:.2} N {:.2} O übernommen: {} Modelle, Stand {} UTC, Horizont bis {} UTC.",
            forecast.latitude_deg,
            forecast.longitude_deg,
            forecast.models.len(),
            data_date[..16].replace('T', " "),
            horizon_end[..16].replace('T', " ")
        ),
        id,
        latitude_deg: forecast.latitude_deg,
        longitude_deg: forecast.longitude_deg,
        models: forecast.models.len(),
        data_date,
        expires_at,
        horizon_end,
    })
}

/// Lädt die Prognose für den Ort von Open-Meteo (nur nach Bestätigung aufrufen; der auf 0,01° gerundete Standort wird
/// übertragen) samt den Angaben zu Lauf und Horizont der Modelle und übernimmt sie. Fehlen die Angaben zu Lauf und
/// Horizont, gilt die Prognose trotzdem; der Horizont folgt dann aus den Werten.
pub fn update_forecast(
    store: &PackageStore,
    net: &dyn Net,
    latitude_deg: f64,
    longitude_deg: f64,
) -> OfflineResult<WeatherUpdate> {
    if !(-90.0..=90.0).contains(&latitude_deg) || !(-180.0..=180.0).contains(&longitude_deg) {
        return Err(OfflineError::new("E_WEATHER", "Standort ausserhalb des Wertebereichs"));
    }
    let url = request_url(latitude_deg, longitude_deg);
    let body = net.get(&url)?;
    let mut meta = serde_json::Map::new();
    for info in MODELS {
        if meta.contains_key(info.meta_id) {
            continue;
        }
        if let Ok(bytes) = net.get(&meta_url(info.meta_id)) {
            if let Ok(mut v) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                if let Some(o) = v.as_object_mut() {
                    o.remove("crs_wkt");
                }
                meta.insert(info.meta_id.to_owned(), v);
            }
        }
    }
    let meta_bytes = if meta.is_empty() {
        None
    } else {
        Some(serde_json::to_vec(&meta).map_err(werr)?)
    };
    install_forecast(
        store,
        &body,
        meta_bytes.as_deref(),
        "Open-Meteo",
        Some(url),
        &datalog::now_utc(),
    )
}

/// Alle gespeicherten Prognosen.
pub fn list(store: &PackageStore) -> Vec<StoredForecast> {
    let (installed, _) = store.list();
    installed
        .into_iter()
        .filter(|p| p.manifest.id.starts_with(ID_PREFIX))
        .filter_map(|p| {
            let f = load(&p).ok()?;
            Some(StoredForecast {
                id: p.manifest.id.clone(),
                latitude_deg: f.latitude_deg,
                longitude_deg: f.longitude_deg,
                label: p.manifest.label.clone(),
                data_date: p.manifest.data_date.clone(),
                expires_at: p.manifest.expires_at.clone(),
            })
        })
        .collect()
}

/// Liest die Prognose eines Pakets.
pub fn load(p: &Installed) -> OfflineResult<Forecast> {
    let body = std::fs::read(p.dir.join(FORECAST_FILE))?;
    let meta = std::fs::read(p.dir.join(META_FILE)).ok();
    Forecast::parse(&body, meta.as_deref()).map_err(werr)
}

/// Entfernung zweier Orte [km] (Kugel, genügt für die Zuordnung).
pub fn distance_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let a = ((p2 - p1) / 2.0).sin().powi(2) + p1.cos() * p2.cos() * ((lon2 - lon1).to_radians() / 2.0).sin().powi(2);
    6371.0 * 2.0 * a.sqrt().asin()
}

/// Die gespeicherte Prognose, die einem Ort am nächsten liegt (höchstens [`MAX_DISTANCE_KM`] entfernt).
pub fn nearest(store: &PackageStore, latitude_deg: f64, longitude_deg: f64) -> Option<(Installed, Forecast)> {
    store
        .list()
        .0
        .into_iter()
        .filter(|p| p.manifest.id.starts_with(ID_PREFIX))
        .filter_map(|p| {
            let f = load(&p).ok()?;
            let d = distance_km(latitude_deg, longitude_deg, f.latitude_deg, f.longitude_deg);
            (d <= MAX_DISTANCE_KM).then_some((d, p, f))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, p, f)| (p, f))
}
