//! Wetter (MET-001, MET-004, P4 Etappe 6, ADR-0034): Prognosen mehrerer Modelle, Modellvergleich, Prognosehorizont,
//! Nebelobergrenze (Schätzung). Gerechnet wird in `pp_weather`; die Prognose liegt als Paket im Speicher
//! (`pp_offline::weather`) und steht damit auch offline zur Verfügung.

use crate::planets::local_day;
use crate::{dem_read, on_ground, AppState, CmdResult, CommandError, GroundPoint};
use pp_core::time::UtcInstant;
use pp_offline::jobs::HttpNet;
use pp_offline::lifecycle::{assess, Rules, State};
use pp_offline::weather::{self, WeatherUpdate, EXPIRES_AFTER_H, MAX_DISTANCE_KM, STALE_AFTER_H};
use pp_weather::day::{day_outlook, DayOutlook};
use pp_weather::fog::{fog_top, FogEstimate};
use pp_weather::{Agreement, Parameter, Regime, MODELS, PARAMETERS, SHORT_RANGE_H};
use serde::{Deserialize, Serialize};
use tauri::Manager;

/// Hinweis zur Herkunft der Daten (CC BY 4.0 verlangt die Nennung).
const ATTRIBUTION: &str =
    "Wetterdaten: Open-Meteo.com (CC BY 4.0). Modelle: ICON-CH1/CH2 (MeteoSchweiz), IFS (ECMWF), GFS (NOAA NCEP).";

fn internal(e: impl std::fmt::Display) -> CommandError {
    CommandError::new("E_INTERNAL", e.to_string())
}

fn now_s() -> CmdResult<f64> {
    Ok(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(internal)?
        .as_secs_f64())
}

fn iso(t: f64) -> Option<String> {
    UtcInstant::from_unix_seconds(t).ok().map(|u| u.to_iso8601())
}

/// Eine gespeicherte Prognose mit Zustand.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForecastInfo {
    id: String,
    label: String,
    latitude_deg: f64,
    longitude_deg: f64,
    data_date: String,
    expires_at: Option<String>,
    /// `CURRENT`, `STALE` oder `EXPIRED`.
    state: State,
    reason: String,
    /// Alter des jüngsten Modelllaufs [h].
    age_h: Option<f64>,
}

fn info_for(store: &pp_offline::store::PackageStore, s: &weather::StoredForecast, now: f64) -> Option<ForecastInfo> {
    let p = store.get(&s.id)?;
    let now_iso = iso(now)?;
    let d = assess(std::slice::from_ref(&p.manifest), &[], &now_iso, &Rules::default())
        .into_iter()
        .find(|d| d.id == s.id)?;
    let age_h = UtcInstant::parse_iso8601(&s.data_date)
        .ok()
        .map(|u| (now - u.unix_seconds()) / 3600.0);
    Some(ForecastInfo {
        id: s.id.clone(),
        label: s.label.clone(),
        latitude_deg: s.latitude_deg,
        longitude_deg: s.longitude_deg,
        data_date: s.data_date.clone(),
        expires_at: s.expires_at.clone(),
        state: d.state,
        reason: d.reason,
        age_h,
    })
}

/// Angaben zu einem Modell der Abfrage (unabhängig von einer Prognose).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelCatalogEntry {
    #[serde(flatten)]
    model: pp_weather::ModelInfo,
    /// Lizenz mit Stand der Prüfung im Register.
    licence_status: String,
}

fn licence_status(m: &pp_weather::ModelInfo) -> String {
    format!(
        "{} – Nutzung über Open-Meteo bestätigt (nichtkommerziell, CC BY 4.0; Bestätigung des Auftraggebers 2026-12-18)",
        m.licence
    )
}

/// Bestand der gespeicherten Prognosen und Regeln.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherCatalog {
    forecasts: Vec<ForecastInfo>,
    models: Vec<ModelCatalogEntry>,
    stale_after_h: f64,
    expires_after_h: f64,
    short_range_h: f64,
    max_distance_km: f64,
    attribution: &'static str,
}

/// Gespeicherte Prognosen und Modelle.
#[tauri::command]
pub fn weather_catalog(state: tauri::State<'_, AppState>) -> CmdResult<WeatherCatalog> {
    let store = state.offline.store();
    let now = now_s()?;
    let forecasts = weather::list(store)
        .iter()
        .filter_map(|s| info_for(store, s, now))
        .collect();
    Ok(WeatherCatalog {
        forecasts,
        models: MODELS
            .iter()
            .map(|m| ModelCatalogEntry {
                model: *m,
                licence_status: licence_status(m),
            })
            .collect(),
        stale_after_h: STALE_AFTER_H,
        expires_after_h: EXPIRES_AFTER_H,
        short_range_h: SHORT_RANGE_H,
        max_distance_km: MAX_DISTANCE_KM,
        attribution: ATTRIBUTION,
    })
}

async fn blocking<T: Send + 'static>(
    app: tauri::AppHandle,
    f: impl FnOnce(&tauri::AppHandle) -> CmdResult<T> + Send + 'static,
) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(move || f(&app))
        .await
        .map_err(internal)?
}

/// Prognose für den Ort von Open-Meteo laden (nur nach Bestätigung in der Oberfläche).
#[tauri::command]
pub async fn weather_update(app: tauri::AppHandle, latitude_deg: f64, longitude_deg: f64) -> CmdResult<WeatherUpdate> {
    blocking(app, move |app| {
        Ok(weather::update_forecast(
            app.state::<AppState>().offline.store(),
            &HttpNet,
            latitude_deg,
            longitude_deg,
        )?)
    })
    .await
}

/// Prognose aus einer Datei übernehmen (gesicherte Antwort von Open-Meteo, optional `models.json` im selben Ordner).
#[tauri::command]
pub fn weather_import(state: tauri::State<'_, AppState>, path: String) -> CmdResult<WeatherUpdate> {
    let body = std::fs::read(&path).map_err(|e| CommandError::new("E_IO", format!("Datei nicht lesbar: {e}")))?;
    let dir = std::path::Path::new(&path).parent();
    let meta = dir.and_then(|d| std::fs::read(d.join(weather::META_FILE)).ok());
    let name = std::path::Path::new(&path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Datei".into());
    Ok(weather::install_forecast(
        state.offline.store(),
        &body,
        meta.as_deref(),
        &format!("Datei {name}"),
        None,
        &pp_offline::datalog::now_utc(),
    )?)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WeatherRequest {
    latitude_deg: f64,
    longitude_deg: f64,
    /// Zeitpunkt (UTC, ISO 8601).
    utc: String,
    /// Lokales Datum `YYYY-MM-DD` für den Tagesverlauf.
    date: String,
    time_zone: String,
    /// Wert für den Tagesverlauf (Schlüssel aus `parameters`).
    parameter: String,
}

/// Ein Modell zum Zeitpunkt.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelStatus {
    id: &'static str,
    label: &'static str,
    provider: &'static str,
    licence: &'static str,
    licence_status: String,
    pressure_levels: bool,
    /// Beginn des Modelllaufs (ISO 8601), wenn bekannt.
    run_init: Option<String>,
    /// Zeitschritt des Modells [h].
    resolution_h: Option<f64>,
    /// Letzte Stunde mit Werten (ISO 8601): Prognosehorizont des Modells.
    horizon_end: Option<String>,
    /// Das Modell hat Werte zum Zeitpunkt.
    covers: bool,
}

/// Ein Wert im Vergleich der Modelle.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParameterRow {
    #[serde(flatten)]
    parameter: Parameter,
    values: Vec<Option<f64>>,
    min: Option<f64>,
    max: Option<f64>,
    spread: Option<f64>,
    agreement: Agreement,
}

/// Nebelobergrenze eines Modells.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelFog {
    model_id: &'static str,
    label: &'static str,
    #[serde(flatten)]
    estimate: FogEstimate,
}

/// Eine Stunde des Tagesverlaufs.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayHour {
    utc: String,
    values: Vec<Option<f64>>,
}

/// Tagesverlauf eines Werts je Modell.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DaySeries {
    #[serde(flatten)]
    parameter: Parameter,
    hours: Vec<DayHour>,
}

/// Wetter zum Zeitpunkt.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherReport {
    available: bool,
    /// Erklärung, wenn keine Prognose vorliegt.
    message: Option<String>,
    forecast: Option<ForecastInfo>,
    distance_km: Option<f64>,
    /// Höhe des Modellgeländes [m ü. M.].
    model_elevation_m: Option<f64>,
    regime: Option<Regime>,
    models: Vec<ModelStatus>,
    parameters: Vec<ParameterRow>,
    fog: Vec<ModelFog>,
    day: Option<DaySeries>,
    notes: Vec<String>,
}

fn find_parameter(key: &str) -> Parameter {
    PARAMETERS
        .iter()
        .copied()
        .find(|p| p.key == key)
        .unwrap_or(PARAMETERS[2])
}

/// Wetter am Standort zum Zeitpunkt, mit Modellvergleich, Horizont, Nebelobergrenze und Tagesverlauf.
#[tauri::command]
pub fn weather_report(state: tauri::State<'_, AppState>, request: WeatherRequest) -> CmdResult<WeatherReport> {
    let store = state.offline.store();
    let now = now_s()?;
    let at = UtcInstant::parse_iso8601(&request.utc)?.unix_seconds();
    let Some((package, forecast)) = weather::nearest(store, request.latitude_deg, request.longitude_deg) else {
        return Ok(WeatherReport {
            available: false,
            message: Some(
                "Keine gespeicherte Prognose für diesen Standort (Umkreis 15 km). Unter «Wetter» die Prognose von \
                 Open-Meteo laden oder eine gesicherte Antwort importieren. Ohne Prognose gibt es keine konkrete \
                 Wettervorhersage; Sonne, Mond und Dämmerung gelten unabhängig davon."
                    .into(),
            ),
            forecast: None,
            distance_km: None,
            model_elevation_m: None,
            regime: None,
            models: Vec::new(),
            parameters: Vec::new(),
            fog: Vec::new(),
            day: None,
            notes: vec![ATTRIBUTION.into()],
        });
    };
    let stored = weather::StoredForecast {
        id: package.manifest.id.clone(),
        latitude_deg: forecast.latitude_deg,
        longitude_deg: forecast.longitude_deg,
        label: package.manifest.label.clone(),
        data_date: package.manifest.data_date.clone(),
        expires_at: package.manifest.expires_at.clone(),
    };
    let info = info_for(store, &stored, now).ok_or_else(|| internal("Zustand der Prognose"))?;
    let distance = weather::distance_km(
        request.latitude_deg,
        request.longitude_deg,
        forecast.latitude_deg,
        forecast.longitude_deg,
    );

    let models = forecast
        .models
        .iter()
        .map(|m| {
            let i = &MODELS[m.model];
            ModelStatus {
                id: i.id,
                label: i.label,
                provider: i.provider,
                licence: i.licence,
                licence_status: licence_status(i),
                pressure_levels: i.pressure_levels,
                run_init: m.run_init.and_then(iso),
                resolution_h: m.resolution_s.map(|s| f64::from(s) / 3600.0),
                horizon_end: m.horizon_end.and_then(iso),
                covers: forecast.covers(m, at),
            }
        })
        .collect();
    let parameters = PARAMETERS
        .iter()
        .map(|p| {
            let c = forecast.compare(p, at);
            ParameterRow {
                parameter: *p,
                values: c.values,
                min: c.min,
                max: c.max,
                spread: c.spread,
                agreement: c.agreement,
            }
        })
        .collect();
    let fog = forecast
        .models
        .iter()
        .map(|m| ModelFog {
            model_id: MODELS[m.model].id,
            label: MODELS[m.model].label,
            estimate: fog_top(&forecast, m, at),
        })
        .collect();

    let parameter = find_parameter(&request.parameter);
    let (from, to) = local_day(&request.date, &request.time_zone)?;
    let mut hours = Vec::new();
    let mut t = from.unix_seconds();
    while t < to.unix_seconds() {
        hours.push(DayHour {
            utc: iso(t).unwrap_or_default(),
            values: forecast
                .models
                .iter()
                .map(|m| forecast.value(m, parameter.api, t))
                .collect(),
        });
        t += 3600.0;
    }

    let mut notes = vec![
        format!(
            "Modellgelände {:.0} m ü. M. am Gitterpunkt {:.2} N {:.2} O ({distance:.1} km vom Standort); Werte gelten für das Modellgelände, nicht für die Geländehöhe Ihres Standorts.",
            forecast.elevation_m, forecast.latitude_deg, forecast.longitude_deg
        ),
        "Prognosen sind Modellrechnungen, keine Messungen. Stimmen die Modelle nicht überein («Modelle uneinig»), ist die Unsicherheit gross; \
         ein Modell allein gibt keine Wahrscheinlichkeit an."
            .into(),
        "Sichtweite liefert nur GFS, die Nullgradgrenze liefern ICON-CH1, ICON-CH2 und GFS (nicht ECMWF); «–» heisst: das Modell liefert hier keinen Wert."
            .into(),
        ATTRIBUTION.into(),
    ];
    if info.state == State::Expired {
        notes.insert(
            0,
            "Die gespeicherte Prognose ist abgelaufen (älter als 48 Stunden nach dem Modelllauf): nur noch als Rückblick brauchbar, bitte aktualisieren."
                .into(),
        );
    } else if info.state == State::Stale {
        notes.insert(
            0,
            "Die gespeicherte Prognose ist veraltet (Modelllauf älter als 12 Stunden): neuere Läufe liegen vor, bitte aktualisieren.".into(),
        );
    }
    Ok(WeatherReport {
        available: true,
        message: None,
        forecast: Some(info),
        distance_km: Some(distance),
        model_elevation_m: Some(forecast.elevation_m),
        regime: Some(forecast.regime(at, now)),
        models,
        parameters,
        fog,
        day: Some(DaySeries { parameter, hours }),
        notes,
    })
}

/// Anfrage für Astrowetter und Chancen eines Tages.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OutlookRequest {
    latitude_deg: f64,
    longitude_deg: f64,
    /// Lokales Datum `YYYY-MM-DD`.
    date: String,
    time_zone: String,
    /// Zeit der App (UTC, ISO 8601).
    utc: String,
    /// Höhe der Kamera über Grund [m].
    #[serde(default)]
    height_above_ground_m: f64,
    /// Blickrichtung [°] für Gegenlicht, wenn bekannt.
    view_azimuth_deg: Option<f64>,
}

/// Astrowetter und Chancen eines Tages (MET-002, MET-003).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutlookReport {
    available: bool,
    message: Option<String>,
    /// Höhe des Standorts über Meer [m], wenn aus den Höhendaten bekannt.
    observer_height_m: Option<f64>,
    #[serde(flatten)]
    outlook: Option<DayOutlook>,
    /// Immer «keine Angabe»: es gibt keine Datenquelle für Seeing.
    seeing: &'static str,
    notes: Vec<String>,
}

/// Astrowetter (Nachtstunden) und fotografische Chancen für Sonnenaufgang, Sonnenuntergang und die Zeit der App.
#[tauri::command]
pub fn weather_outlook(state: tauri::State<'_, AppState>, request: OutlookRequest) -> CmdResult<OutlookReport> {
    let store = state.offline.store();
    let now = now_s()?;
    let seeing = "keine Angabe";
    let Some((_, forecast)) = weather::nearest(store, request.latitude_deg, request.longitude_deg) else {
        return Ok(OutlookReport {
            available: false,
            message: Some(
                "Keine gespeicherte Prognose für diesen Standort (Umkreis 15 km): keine Chancen und kein Astrowetter. \
                 Unter «Wetter» die Prognose laden."
                    .into(),
            ),
            observer_height_m: None,
            outlook: None,
            seeing,
            notes: vec![ATTRIBUTION.into()],
        });
    };
    let mut notes = Vec::new();
    let ground = GroundPoint {
        latitude_deg: request.latitude_deg,
        longitude_deg: request.longitude_deg,
        height_above_ground_m: request.height_above_ground_m,
    };
    let dem = dem_read(&state)?;
    let (observer, height) = match on_ground(dem.set(), ground) {
        Ok(o) => {
            let h = o.height.meters;
            (o, Some(h))
        }
        Err(_) => {
            notes.push(
                "Keine Höhendaten am Standort: Sonnenzeiten mit Höhe 0 m; die Nebelmeer-Chance braucht die Höhe und \
                 bleibt «keine Angabe»."
                    .into(),
            );
            (
                pp_core::coords::GeodeticPosition::from_degrees(
                    request.latitude_deg,
                    request.longitude_deg,
                    pp_core::coords::Height::new(0.0, pp_core::coords::VerticalReference::EllipsoidWgs84)?,
                )?,
                None,
            )
        }
    };
    drop(dem);
    let (from, to) = local_day(&request.date, &request.time_zone)?;
    let app_t = UtcInstant::parse_iso8601(&request.utc)?.unix_seconds();
    let outlook = day_outlook(
        &forecast,
        &observer,
        height,
        request.view_azimuth_deg,
        from.unix_seconds(),
        to.unix_seconds(),
        app_t,
        now,
    )?;
    notes.extend(outlook.notes.iter().cloned());
    notes.extend([
        "Chancen sind regelbasierte Stufen (gering, mittel, hoch) mit Begründung aus den Wetterwerten, keine statistischen \
         Wahrscheinlichkeiten. Die Regeln und Schwellen stehen in ADR-0035."
            .into(),
        "Seeing: keine Angabe. Dafür gibt es keine Datenquelle; die Hinweise zu Höhenwind (Jetstream), Bodenwind und \
         Transparenz sind getrennt ausgewiesen und ersetzen kein Seeing."
            .into(),
        "Sonnenauf- und -untergang am glatten Horizont; Berge am Horizont verschieben die Zeiten (Sucher und Tageszeiten rechnen mit Gelände)."
            .into(),
        "Standorthöhe ist die Höhe der Höhendaten plus Kamerahöhe; die Nebelmeer-Regel vergleicht sie mit der geschätzten Obergrenze (Genauigkeit der Schätzung: einige hundert Meter)."
            .into(),
        ATTRIBUTION.into(),
    ]);
    Ok(OutlookReport {
        available: true,
        message: None,
        observer_height_m: height,
        outlook: Some(outlook),
        seeing,
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_from_the_surface_are_read() {
        let r: WeatherRequest = serde_json::from_str(
            r#"{"latitudeDeg":46.948,"longitudeDeg":7.4474,"utc":"2026-12-19T06:00:00Z","date":"2026-12-19","timeZone":"Europe/Zurich","parameter":"cloudCover"}"#,
        )
        .expect("Anfrage");
        assert_eq!(find_parameter(&r.parameter).api, "cloud_cover");
        assert_eq!(find_parameter("unbekannt").key, "cloudCover");
    }

    #[test]
    fn outlook_requests_are_read_and_strict() {
        let r: OutlookRequest = serde_json::from_str(
            r#"{"latitudeDeg":46.948,"longitudeDeg":7.4474,"date":"2026-12-19","timeZone":"Europe/Zurich","utc":"2026-12-19T06:00:00Z","viewAzimuthDeg":250}"#,
        )
        .expect("Anfrage");
        assert_eq!(r.view_azimuth_deg, Some(250.0));
        assert_eq!(r.height_above_ground_m, 0.0);
        assert!(serde_json::from_str::<OutlookRequest>(r#"{"latitudeDeg":1,"extra":1}"#).is_err());
    }
}
