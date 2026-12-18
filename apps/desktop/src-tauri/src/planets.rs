//! Planeten und Planetenereignisse (AST-003, P4 Etappe 1, ADR-0029): Tabelle der Planeten am Standort mit Auf- und
//! Untergang, Ereignissuche (Opposition, Konjunktionen, Elongation, Bedeckungen, Transite) und frei definierter
//! Winkelabstand. Gerechnet wird im Kern (`pp_astro::planets`, `pp_astro::planet_events`).

use crate::{camera_or_sea_level, stamp, CmdResult, CommandError, GroundPoint};
use pp_astro::planet_events::{
    planet_events, separation_events, PlanetEvent, PlanetEventOptions, CONTACT_TOLERANCE_S, ELONGATION_TOLERANCE_S,
    MAX_SEARCH_YEARS, MINIMUM_TOLERANCE_S, ROOT_TOLERANCE_S, STEP_MOON_S, STEP_PLANET_S,
};
use pp_astro::planets::{planet_positions, PlanetPosition};
use pp_astro::{horizon_crossings, transits, Body, EarthOrientation, Limb, RefractionMode, SofaEphemeris};
use pp_core::provenance::CalculationResult;
use pp_core::time::local::local_to_utc;
use pp_core::time::{AmbiguityPolicy, TimeZoneId, UtcInstant};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use tauri::Manager;

/// Abbruch einer laufenden Planetensuche: jede neue Suche und jeder Abbruch erhöht die Generation; eine Suche
/// bricht ab, sobald die Generation nicht mehr ihre eigene ist (eine neue Suche ersetzt die alte).
#[derive(Default)]
pub struct PlanetSearchControl {
    generation: AtomicU64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlanetTableRequest {
    camera: GroundPoint,
    /// Zeitpunkt der Örter.
    utc: String,
    /// Lokales Datum `YYYY-MM-DD` für Auf- und Untergang.
    date: String,
    time_zone: String,
}

/// Auf-, Untergang und Kulmination eines Planeten am lokalen Tag.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanetDay {
    body: Body,
    /// Aufgang (Mittelpunkt am mathematischen Horizont, Standardrefraktion).
    rise: Option<UtcInstant>,
    /// Kulmination (oberer Meridiandurchgang).
    transit: Option<UtcInstant>,
    /// Höhe bei der Kulmination (ohne Refraktion) [°].
    transit_elevation_deg: Option<f64>,
    /// Untergang.
    set: Option<UtcInstant>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanetTable {
    positions: CalculationResult<Vec<PlanetPosition>>,
    days: Vec<PlanetDay>,
    notes: Vec<String>,
}

pub(crate) fn local_day(date: &str, time_zone: &str) -> CmdResult<(UtcInstant, UtcInstant)> {
    let zone = TimeZoneId::parse(time_zone)?;
    let day = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .map_err(|_| CommandError::new("E_INVALID_TIMESTAMP", format!("Datum nicht lesbar: {date}")))?;
    let midnight = |d: chrono::NaiveDate| -> CmdResult<UtcInstant> {
        let t = d
            .and_hms_opt(0, 0, 0)
            .ok_or_else(|| CommandError::new("E_INVALID_TIMESTAMP", "Datum ungültig"))?;
        Ok(local_to_utc(t, zone, AmbiguityPolicy::Earlier)?)
    };
    let next = day
        .succ_opt()
        .ok_or_else(|| CommandError::new("E_INVALID_TIMESTAMP", "Datum ungültig"))?;
    Ok((midnight(day)?, midnight(next)?))
}

/// Planeten am Standort: Ort und Erscheinung zum Zeitpunkt, Auf-/Untergang und Kulmination am lokalen Tag.
#[tauri::command]
pub async fn planet_table(app: tauri::AppHandle, request: PlanetTableRequest) -> CmdResult<PlanetTable> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut notes = Vec::new();
        let camera = camera_or_sea_level(&app, request.camera, &mut notes)?;
        let t = UtcInstant::parse_iso8601(&request.utc)?;
        let positions = stamp(planet_positions(
            &SofaEphemeris,
            &camera,
            t,
            EarthOrientation::default(),
        )?);
        let (from, to) = local_day(&request.date, &request.time_zone)?;
        let mut days = Vec::new();
        for body in Body::PLANETS {
            let crossings = horizon_crossings(
                &SofaEphemeris,
                body,
                &camera,
                from,
                to,
                Limb::Center,
                RefractionMode::Standard,
                600.0,
                &mut |_, _| Ok(0.0),
            )?;
            let tr = transits(&SofaEphemeris, body, &camera, from, to)?;
            days.push(PlanetDay {
                body,
                rise: crossings.iter().find(|c| c.rising).map(|c| c.utc),
                set: crossings.iter().find(|c| !c.rising).map(|c| c.utc),
                transit: tr.first().map(|x| x.utc),
                transit_elevation_deg: tr.first().map(|x| x.elevation_airless_deg),
            });
        }
        notes.push(
            "Auf- und Untergang: Mittelpunkt am mathematischen Horizont mit Standardrefraktion; Berge und Hindernisse \
             zeigen Sucher und Horizont 360°."
                .into(),
        );
        notes.push(
            "Helligkeit nach Mallama & Hilton (2018), Durchmesser aus dem Äquatorradius (IAU 2015). Ephemeride SOFA \
             plan94: Richtungsfehler je Planet 4″ (Merkur) bis 100″ (Mars, in Opposition) – geprüft gegen JPL Horizons."
                .into(),
        );
        Ok(PlanetTable { positions, days, notes })
    })
    .await
    .map_err(|e| CommandError::new("E_INTERNAL", e.to_string()))?
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlanetEventsRequest {
    camera: GroundPoint,
    /// Beginn der Suche (UTC).
    from_utc: String,
    /// Dauer [Jahre], 0,1 … 30.
    years: f64,
    options: PlanetEventOptions,
    /// Frei definierter Winkelabstand (optional): zwei Körper und Winkel.
    separation: Option<SeparationSpec>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SeparationSpec {
    a: Body,
    b: Body,
    angle_deg: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanetEventReport {
    events: Vec<PlanetEvent>,
    /// Dokumentierte Suchauflösung (Abnahme AST-003).
    resolution: Vec<String>,
    notes: Vec<String>,
}

/// Planetenereignisse im Zeitraum am Standort (AST-003).
#[tauri::command]
pub async fn planet_events_search(app: tauri::AppHandle, request: PlanetEventsRequest) -> CmdResult<PlanetEventReport> {
    tauri::async_runtime::spawn_blocking(move || {
        if !request.years.is_finite() || !(0.05..=MAX_SEARCH_YEARS).contains(&request.years) {
            return Err(CommandError::new("E_OUT_OF_RANGE", "Zeitraum: 0,05 bis 30 Jahre"));
        }
        let from = UtcInstant::parse_iso8601(&request.from_utc)?;
        let to = from.plus_seconds(request.years * 365.25 * 86_400.0)?;
        let mut notes = Vec::new();
        let camera = camera_or_sea_level(&app, request.camera, &mut notes)?;
        let control = &app.state::<crate::AppState>().planets;
        let mine = control.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let cancel = || control.generation.load(Ordering::SeqCst) != mine;
        let mut events = planet_events(&SofaEphemeris, &camera, from, to, request.options, &cancel)?;
        if let Some(s) = request.separation {
            events.extend(separation_events(
                &SofaEphemeris,
                &camera,
                s.a,
                s.b,
                s.angle_deg,
                from,
                to,
                &cancel,
            )?);
            events.sort_by(|x, y| x.utc.unix_seconds().total_cmp(&y.utc.unix_seconds()));
        }
        let resolution = vec![
            format!(
                "Opposition, Konjunktion mit der Sonne, Planet–Planet: Abtastung {} d, Verfeinerung auf {} s; \
                 grösste Elongation auf {} s.",
                STEP_PLANET_S / 86_400.0,
                ROOT_TOLERANCE_S,
                ELONGATION_TOLERANCE_S
            ),
            format!(
                "Mond–Planet: Abtastung {} h, Verfeinerung auf {} s; Bedeckungen und Transite: Kontakte auf {} s; \
                 engster Abstand auf {} s.",
                STEP_MOON_S / 3600.0,
                ROOT_TOLERANCE_S,
                CONTACT_TOLERANCE_S,
                MINIMUM_TOLERANCE_S
            ),
            "Winkelabstand: Abtastung 1 h (mit Mond), 6 h (Sonne, Merkur, Venus) bzw. 1 d, Kandidatenfenster mit \
             Schranke der Abstandsänderung erweitert; Kreuzungen auf 1 s."
                .into(),
        ];
        notes.push(
            "Konjunktion = gleiche geozentrische ekliptikale Länge (wie in Jahrbüchern); dazu der engste Abstand am \
             Standort. Bedeckungen und Transite am Standort, Kontakte I–IV."
                .into(),
        );
        notes.push(
            "«±» = Unsicherheit der Zeit aus der geprüften Richtungsschranke der Ephemeride (SOFA plan94) und der \
             Annäherungsgeschwindigkeit; bei äusseren Planeten bis etwa ½ h."
                .into(),
        );
        Ok(PlanetEventReport {
            events,
            resolution,
            notes,
        })
    })
    .await
    .map_err(|e| CommandError::new("E_INTERNAL", e.to_string()))?
}

/// Bricht eine laufende Planetensuche ab.
#[tauri::command]
pub fn planet_events_cancel(app: tauri::AppHandle) {
    app.state::<crate::AppState>()
        .planets
        .generation
        .fetch_add(1, Ordering::SeqCst);
}
