//! Satelliten, Kometen, Meteorströme und besondere Mondkonstellationen (AST-007, P4 Etappe 5, ADR-0033).
//! Gerechnet wird im Kern (`pp_astro::satellites`, `comets`, `meteors`, `moon_specials`); die Bahnelemente kommen
//! aus den Paketen `celestrak.tle` und `mpc.comets` (`pp_offline::orbits`).

use crate::planets::local_day;
use crate::{camera_or_sea_level, AppState, CmdResult, CommandError, GroundPoint};
use pp_astro::comets::{comet_positions, CometPosition, EPOCH_WARNING_DAYS};
use pp_astro::meteors::{active_radiants, shower_reports, RadiantView, ShowerReport, SOURCE};
use pp_astro::moon_specials::{moon_specials, MoonSpecial, MoonSpecialOptions};
use pp_astro::satellites::{
    satellite_passes, satellite_track, PassOptions, PassPoint, Satellite, SatellitePass, EXPIRED_AFTER_DAYS,
    MAX_PASS_WINDOW_DAYS, PASS_TOLERANCE_S, STALE_AFTER_DAYS, TRANSIT_TOLERANCE_S,
};
use pp_astro::SofaEphemeris;
use pp_core::time::{TimeZoneId, UtcInstant};
use pp_offline::jobs::HttpNet;
use pp_offline::orbits::{self, OrbitUpdate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tauri::Manager;

fn internal(e: impl std::fmt::Display) -> CommandError {
    CommandError::new("E_INTERNAL", e.to_string())
}

fn now() -> CmdResult<UtcInstant> {
    let s = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(internal)?
        .as_secs_f64();
    Ok(UtcInstant::from_unix_seconds(s)?)
}

fn satellites(app: &tauri::AppHandle) -> CmdResult<Vec<Satellite>> {
    let state = app.state::<AppState>();
    let p = state.offline.store().get(orbits::TLE_ID).ok_or_else(|| {
        CommandError::new(
            "E_ORBITS_MISSING",
            "Keine Bahnelemente von Satelliten: unter Himmel › Satelliten von CelesTrak laden oder eine TLE-Datei \
             importieren.",
        )
    })?;
    Ok(orbits::load_satellites(&p)?)
}

/// Zustand eines Satelliten (Alter der Elemente).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SatelliteInfo {
    norad_id: u64,
    name: String,
    epoch: UtcInstant,
    /// Alter der Elemente jetzt [d].
    age_days: f64,
    /// `CURRENT`, `STALE` (ab 3 d) oder `EXPIRED` (ab 14 d).
    state: &'static str,
}

/// Bestand der Bahnelemente.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrbitCatalog {
    satellites: Vec<SatelliteInfo>,
    /// Paketbeschreibung (Quelle, Anzahl) oder `None`.
    satellite_package: Option<String>,
    comet_count: usize,
    comet_package: Option<String>,
    /// Datenstand der Kometenelemente (jüngste Epoche).
    comet_data_date: Option<String>,
    stale_after_days: f64,
    expired_after_days: f64,
}

fn age_state(age: f64) -> &'static str {
    if age >= EXPIRED_AFTER_DAYS {
        "EXPIRED"
    } else if age >= STALE_AFTER_DAYS {
        "STALE"
    } else {
        "CURRENT"
    }
}

/// Bestand der Satelliten- und Kometenelemente.
#[tauri::command]
pub fn orbit_catalog(state: tauri::State<'_, AppState>) -> CmdResult<OrbitCatalog> {
    let store = state.offline.store();
    let t = now()?;
    let tle = store.get(orbits::TLE_ID);
    let mut satellites: Vec<SatelliteInfo> = match &tle {
        Some(p) => orbits::load_satellites(p)?
            .into_iter()
            .filter_map(|s| {
                let age = s.age_days(t);
                Some(SatelliteInfo {
                    norad_id: s.norad_id,
                    epoch: s.epoch().ok()?,
                    name: s.name,
                    age_days: age,
                    state: age_state(age),
                })
            })
            .collect(),
        None => Vec::new(),
    };
    satellites.sort_by(|a, b| a.name.cmp(&b.name));
    let comets = store.get(orbits::COMET_ID);
    Ok(OrbitCatalog {
        satellites,
        satellite_package: tle.map(|p| p.manifest.label),
        comet_count: match &comets {
            Some(p) => orbits::load_comets(p)?.len(),
            None => 0,
        },
        comet_data_date: comets.as_ref().map(|p| p.manifest.data_date.clone()),
        comet_package: comets.map(|p| p.manifest.label),
        stale_after_days: STALE_AFTER_DAYS,
        expired_after_days: EXPIRED_AFTER_DAYS,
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

/// Bahnelemente der Satelliten von CelesTrak laden (nur nach Bestätigung in der Oberfläche).
#[tauri::command]
pub async fn satellites_update(app: tauri::AppHandle) -> CmdResult<OrbitUpdate> {
    blocking(app, |app| {
        Ok(orbits::update_tle(app.state::<AppState>().offline.store(), &HttpNet)?)
    })
    .await
}

/// Bahnelemente der Kometen vom MPC laden (nur nach Bestätigung in der Oberfläche).
#[tauri::command]
pub async fn comets_update(app: tauri::AppHandle) -> CmdResult<OrbitUpdate> {
    blocking(app, |app| {
        Ok(orbits::update_comets(
            app.state::<AppState>().offline.store(),
            &HttpNet,
        )?)
    })
    .await
}

fn read_file(path: &str) -> CmdResult<Vec<u8>> {
    std::fs::read(path).map_err(|e| CommandError::new("E_IO", format!("Datei nicht lesbar: {e}")))
}

fn file_name(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| String::from("Datei"))
}

/// Satelliten aus einer TLE-Datei übernehmen (ersetzt den bisherigen Bestand).
#[tauri::command]
pub fn satellites_import(state: tauri::State<'_, AppState>, path: String) -> CmdResult<OrbitUpdate> {
    let bytes = read_file(&path)?;
    Ok(orbits::install_tle(
        state.offline.store(),
        &bytes,
        &format!("Datei {}", file_name(&path)),
        None,
    )?)
}

/// Kometen aus einer Datei im MPC-Format übernehmen (ersetzt den bisherigen Bestand).
#[tauri::command]
pub fn comets_import(state: tauri::State<'_, AppState>, path: String) -> CmdResult<OrbitUpdate> {
    let bytes = read_file(&path)?;
    Ok(orbits::install_comets(
        state.offline.store(),
        &bytes,
        &format!("Datei {}", file_name(&path)),
        None,
    )?)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PassRequest {
    camera: GroundPoint,
    /// Lokales Startdatum `YYYY-MM-DD`.
    date: String,
    time_zone: String,
    /// Tage ab dem Startdatum, 1 … 10.
    days: u32,
    /// Ausgewählte Satelliten (NORAD).
    norad_ids: Vec<u64>,
    min_elevation_deg: f64,
    transits: bool,
    /// Standardhelligkeiten je Satellit (NORAD als Text) aus den Einstellungen.
    #[serde(default)]
    standard_magnitudes: BTreeMap<String, f64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PassReport {
    passes: Vec<SatellitePass>,
    resolution: Vec<String>,
    notes: Vec<String>,
}

/// Überflüge der gewählten Satelliten am Standort, mit Transiten vor Sonne und Mond.
#[tauri::command]
pub async fn satellite_passes_search(app: tauri::AppHandle, request: PassRequest) -> CmdResult<PassReport> {
    blocking(app, move |app| {
        if !(1..=MAX_PASS_WINDOW_DAYS as u32).contains(&request.days) {
            return Err(CommandError::new("E_OUT_OF_RANGE", "Zeitraum: 1 bis 10 Tage"));
        }
        if request.norad_ids.is_empty() || request.norad_ids.len() > 20 {
            return Err(CommandError::new("E_OUT_OF_RANGE", "1 bis 20 Satelliten auswählen"));
        }
        let (from, _) = local_day(&request.date, &request.time_zone)?;
        let to = from.plus_seconds(f64::from(request.days) * 86_400.0)?;
        let mut notes = Vec::new();
        let camera = camera_or_sea_level(app, request.camera, &mut notes)?;
        let all = satellites(app)?;
        let package = app
            .state::<AppState>()
            .offline
            .store()
            .get(orbits::TLE_ID)
            .map(|p| p.manifest.label)
            .unwrap_or_default();
        let mut passes = Vec::new();
        for id in &request.norad_ids {
            let sat = all.iter().find(|s| s.norad_id == *id).ok_or_else(|| {
                CommandError::new("E_ORBITS_MISSING", format!("Satellit {id} ist nicht im geladenen Bestand"))
            })?;
            let age = sat.age_days(from).max(sat.age_days(to));
            if age >= EXPIRED_AFTER_DAYS {
                notes.push(format!(
                    "{}: Bahnelemente bis {:.0} Tage alt (abgelaufen) – Zeiten können um Minuten, Orte um viele \
                     Kilometer abweichen. Bitte aktualisieren.",
                    sat.name, age
                ));
            } else if age >= STALE_AFTER_DAYS {
                notes.push(format!(
                    "{}: Bahnelemente bis {:.1} Tage alt (veraltet) – Zeiten können um einige Sekunden abweichen, \
                     Transite verschieben sich um Kilometer.",
                    sat.name, age
                ));
            }
            let options = PassOptions {
                min_elevation_deg: request.min_elevation_deg,
                standard_magnitude: request.standard_magnitudes.get(&id.to_string()).copied(),
                transits: request.transits,
            };
            passes.extend(satellite_passes(&SofaEphemeris, sat, &camera, from, to, options)?);
        }
        passes.sort_by(|a, b| a.rise.utc.unix_seconds().total_cmp(&b.rise.utc.unix_seconds()));
        let resolution = vec![
            format!(
                "Ephemeridenbasis: SGP4 (Vallado 2006, Bibliothek sgp4 2.4) aus {package}; Sonne und Mond SOFA \
                 (epv00, moon98). Aktualitätsgrenze: veraltet ab {STALE_AFTER_DAYS} Tagen, abgelaufen ab \
                 {EXPIRED_AFTER_DAYS} Tagen nach der Epoche der Elemente."
            ),
            format!(
                "Auf-, Untergang und höchster Punkt auf {PASS_TOLERANCE_S} s, Transite auf {TRANSIT_TOLERANCE_S} s gerechnet."
            ),
            String::from(
                "Helligkeit nur mit eingetragener Standardhelligkeit (Kugel, diffus; Unsicherheit etwa ±1 mag).",
            ),
        ];
        Ok(PassReport { passes, resolution, notes })
    })
    .await
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrackRequest {
    camera: GroundPoint,
    norad_id: u64,
    from_utc: String,
    to_utc: String,
    step_s: f64,
    #[serde(default)]
    standard_magnitude: Option<f64>,
}

/// Bahn eines Satelliten am Himmel (für Sucher und Horizont).
#[tauri::command]
pub async fn satellite_track_points(app: tauri::AppHandle, request: TrackRequest) -> CmdResult<Vec<PassPoint>> {
    blocking(app, move |app| {
        let mut notes = Vec::new();
        let camera = camera_or_sea_level(app, request.camera, &mut notes)?;
        let all = satellites(app)?;
        let sat = all
            .iter()
            .find(|s| s.norad_id == request.norad_id)
            .ok_or_else(|| CommandError::new("E_ORBITS_MISSING", "Satellit nicht im geladenen Bestand"))?;
        let mut track = satellite_track(
            &SofaEphemeris,
            sat,
            &camera,
            UtcInstant::parse_iso8601(&request.from_utc)?,
            UtcInstant::parse_iso8601(&request.to_utc)?,
            request.step_s,
            -1.0,
        )?;
        if let Some(m) = request.standard_magnitude {
            for p in &mut track {
                p.magnitude =
                    pp_astro::satellites::magnitude(m, p.range_km, p.phase_angle_deg, if p.sunlit { 1.0 } else { 0.0 });
            }
        }
        Ok(track)
    })
    .await
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CometRequest {
    camera: GroundPoint,
    utc: String,
    /// Nur Kometen bis zu dieser Helligkeit [mag] (dazu immer die ausgewählten).
    max_magnitude: f64,
    #[serde(default)]
    selected: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CometReport {
    comets: Vec<CometPosition>,
    /// Kometen im Bestand.
    total: usize,
    notes: Vec<String>,
}

/// Kometen am Standort zum Zeitpunkt (heller als die Grenze, dazu die ausgewählten).
#[tauri::command]
pub async fn comet_table(app: tauri::AppHandle, request: CometRequest) -> CmdResult<CometReport> {
    blocking(app, move |app| {
        let state = app.state::<AppState>();
        let p = state.offline.store().get(orbits::COMET_ID).ok_or_else(|| {
            CommandError::new(
                "E_ORBITS_MISSING",
                "Keine Kometenelemente: unter Himmel › Kometen vom MPC laden oder CometEls.txt importieren.",
            )
        })?;
        let all = orbits::load_comets(&p)?;
        let mut notes = Vec::new();
        let camera = camera_or_sea_level(app, request.camera, &mut notes)?;
        let utc = UtcInstant::parse_iso8601(&request.utc)?;
        let positions = comet_positions(&SofaEphemeris, &all, &camera, utc)?;
        let mut comets: Vec<CometPosition> = positions
            .into_iter()
            .filter(|c| {
                request.selected.contains(&c.designation) || c.magnitude.is_some_and(|m| m <= request.max_magnitude)
            })
            .collect();
        comets.sort_by(|a, b| {
            a.magnitude
                .unwrap_or(f64::INFINITY)
                .total_cmp(&b.magnitude.unwrap_or(f64::INFINITY))
        });
        if comets
            .iter()
            .any(|c| c.days_from_epoch.is_some_and(|d| d.abs() > EPOCH_WARNING_DAYS))
        {
            notes.push(String::from(
                "Für einige Kometen liegt der Zeitpunkt mehr als 1 Jahr von der Epoche der Elemente entfernt: \
                 Örter ohne Störungsrechnung, Abweichung bis Bogenminuten. Bitte Elemente aktualisieren.",
            ));
        }
        notes.push(format!(
            "Ephemeridenbasis: Zweikörperbahn aus den Elementen des MPC ({}), Erde und Sonne SOFA epv00, ohne Störungen \
             durch Planeten. Aktualitätsgrenze: Warnung ab 1 Jahr Abstand zur Epoche der Elemente.",
            p.manifest.label
        ));
        notes.push(String::from(
            "Helligkeit nach der Formel des MPC (H, G): oft um 1–2 mag unsicher, besonders bei Ausbrüchen.",
        ));
        Ok(CometReport {
            comets,
            total: all.len(),
            notes,
        })
    })
    .await
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShowerRequest {
    camera: GroundPoint,
    /// Kalenderjahr (1900 … 2100).
    year: i32,
    time_zone: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShowerTable {
    reports: Vec<ShowerReport>,
    source: &'static str,
    notes: Vec<String>,
}

/// Meteorströme eines Jahres am Standort.
#[tauri::command]
pub async fn meteor_showers(app: tauri::AppHandle, request: ShowerRequest) -> CmdResult<ShowerTable> {
    blocking(app, move |app| {
        if !(1900..=2100).contains(&request.year) {
            return Err(CommandError::new("E_OUT_OF_RANGE", "Jahr 1900 bis 2100"));
        }
        let (from, _) = local_day(&format!("{:04}-01-01", request.year), &request.time_zone)?;
        let (to, _) = local_day(&format!("{:04}-01-01", request.year + 1), &request.time_zone)?;
        let mut notes = Vec::new();
        let camera = camera_or_sea_level(app, request.camera, &mut notes)?;
        let reports = shower_reports(&SofaEphemeris, &camera, from, to)?;
        notes.push(String::from(
            "Ephemeridenbasis: Sonnenlänge (J2000.0) aus SOFA epv00, Mond moon98; Aktivität nach der IMO-Liste. \
             Aktualitätsgrenze: Liste für 2027; Ströme mit wechselnder Aktivität (z. B. Draconiden) können stark \
             abweichen.",
        ));
        notes.push(String::from(
            "Maxima nach Sonnenlänge (IMO); die Zeiten gelten auf etwa ±1 Tag, manche Ströme haben breite Maxima. \
             Stündliche Rate = ZHR × sin(Radiantenhöhe), ohne Grenzgrösse und Mondlicht.",
        ));
        Ok(ShowerTable {
            reports,
            source: SOURCE,
            notes,
        })
    })
    .await
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RadiantRequest {
    camera: GroundPoint,
    utc: String,
}

/// Aktive Radianten zum Zeitpunkt (für Sucher und Horizont).
#[tauri::command]
pub async fn meteor_radiants(app: tauri::AppHandle, request: RadiantRequest) -> CmdResult<Vec<RadiantView>> {
    blocking(app, move |app| {
        let mut notes = Vec::new();
        let camera = camera_or_sea_level(app, request.camera, &mut notes)?;
        Ok(active_radiants(
            &SofaEphemeris,
            &camera,
            UtcInstant::parse_iso8601(&request.utc)?,
        )?)
    })
    .await
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MoonSpecialRequest {
    camera: GroundPoint,
    /// Lokales Startdatum `YYYY-MM-DD`.
    from: String,
    /// Lokales Enddatum (einschliesslich), höchstens 366 Tage nach dem Start.
    to: String,
    time_zone: String,
    options: MoonSpecialOptions,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoonSpecialReport {
    events: Vec<MoonSpecial>,
    notes: Vec<String>,
}

/// Besondere Mondkonstellationen im Zeitraum am Standort.
#[tauri::command]
pub async fn moon_specials_search(app: tauri::AppHandle, request: MoonSpecialRequest) -> CmdResult<MoonSpecialReport> {
    blocking(app, move |app| {
        let (from, _) = local_day(&request.from, &request.time_zone)?;
        let (_, to) = local_day(&request.to, &request.time_zone)?;
        if to.unix_seconds() - from.unix_seconds() > 367.0 * 86_400.0 || to.unix_seconds() <= from.unix_seconds() {
            return Err(CommandError::new("E_OUT_OF_RANGE", "Zeitraum: 1 Tag bis 1 Jahr"));
        }
        let mut notes = Vec::new();
        let camera = camera_or_sea_level(app, request.camera, &mut notes)?;
        let zone = TimeZoneId::parse(&request.time_zone)?;
        let events = moon_specials(&SofaEphemeris, &camera, from, to, zone, request.options)?;
        notes.push(String::from(
            "Ephemeridenbasis: Mond SOFA moon98 (Meeus/ELP), Sonne epv00, Sterne Hipparcos (mit Eigenbewegung); \
             Mondrand als Kugel ohne Randprofil, Kontakte auf 0,1 s gerechnet.",
        ));
        notes.push(String::from(
            "Supermond: Voll- oder Neumond ≤ 360 000 km (Mittelpunkte, geozentrisch), Minimond ≥ 405 000 km. \
             Blue Moon: zweiter Vollmond im Kalendermonat (Ortszeit) bzw. dritter von vier Vollmonden einer \
             astronomischen Jahreszeit. Sichel: Alter bis 48 h, bei Sonnenuntergang bzw. -aufgang am Standort.",
        ));
        Ok(MoonSpecialReport { events, notes })
    })
    .await
}

/// Ebene «Satelliten, Kometen, Radianten» im Sucher.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SceneSkyObjects {
    /// Satellit, dessen Bahn ± 10 min gezeigt wird.
    satellite: Option<u64>,
    /// Standardhelligkeit dieses Satelliten (Einstellungen).
    #[serde(default)]
    standard_magnitude: Option<f64>,
    /// Gewählte Kometen (Bezeichnung wie im MPC-Bestand), höchstens 10.
    #[serde(default)]
    comets: Vec<String>,
    /// Aktive Meteor-Radianten zeigen.
    #[serde(default)]
    radiants: bool,
}

/// Ebene für die Szene; fehlen Bahnelemente, bleibt der betroffene Teil leer.
pub fn scene_layer(
    state: &AppState,
    input: &pp_viewfinder::SceneInput,
    scene: &pp_viewfinder::Scene,
    o: SceneSkyObjects,
) -> CmdResult<pp_viewfinder::skyobjects::SkyObjectsView> {
    let store = state.offline.store();
    let sats = match (o.satellite, store.get(orbits::TLE_ID)) {
        (Some(_), Some(p)) => orbits::load_satellites(&p)?,
        _ => Vec::new(),
    };
    let comets: Vec<_> = match store.get(orbits::COMET_ID) {
        Some(p) if !o.comets.is_empty() => orbits::load_comets(&p)?
            .into_iter()
            .filter(|c| o.comets.iter().take(10).any(|d| *d == c.designation))
            .collect(),
        _ => Vec::new(),
    };
    let satellite = o
        .satellite
        .and_then(|id| sats.iter().find(|s| s.norad_id == id))
        .map(|s| (s, o.standard_magnitude));
    Ok(pp_viewfinder::skyobjects::sky_objects_view(
        input,
        scene,
        &pp_viewfinder::skyobjects::SkyObjectsInput {
            satellite,
            comets: &comets,
            radiants: o.radiants,
        },
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Die Oberfläche schickt camelCase (api.ts); jedes Feld muss ankommen (`deny_unknown_fields`).
    #[test]
    fn requests_from_the_surface_are_read() {
        let camera = r#"{"latitudeDeg":46.948,"longitudeDeg":7.4474,"heightAboveGroundM":1.6}"#;
        let pass: PassRequest = serde_json::from_str(&format!(
            r#"{{"camera":{camera},"date":"2026-12-20","timeZone":"Europe/Zurich","days":3,"noradIds":[25544],
                "minElevationDeg":10,"transits":true,"standardMagnitudes":{{"25544":-1.8}}}}"#
        ))
        .expect("Überflüge");
        assert_eq!(pass.standard_magnitudes.get("25544"), Some(&-1.8));
        let _: CometRequest = serde_json::from_str(&format!(
            r#"{{"camera":{camera},"utc":"2027-01-20T18:00:00Z","maxMagnitude":12,"selected":["2P/Encke"]}}"#
        ))
        .expect("Kometen");
        let _: ShowerRequest = serde_json::from_str(&format!(
            r#"{{"camera":{camera},"year":2027,"timeZone":"Europe/Zurich"}}"#
        ))
        .expect("Meteore");
        let m: MoonSpecialRequest = serde_json::from_str(&format!(
            r#"{{"camera":{camera},"from":"2027-01-01","to":"2027-12-31","timeZone":"Europe/Zurich",
                "options":{{"distance":true,"blueMoon":false,"crescent":true,"stars":true}}}}"#
        ))
        .expect("Mond");
        assert!(!m.options.blue_moon);
        let s: SceneSkyObjects = serde_json::from_str(
            r#"{"satellite":25544,"standardMagnitude":-1.8,"comets":["2P/Encke"],"radiants":true}"#,
        )
        .expect("Szene");
        assert_eq!(s.satellite, Some(25544));
        assert_eq!(s.standard_magnitude, Some(-1.8));
    }
}
