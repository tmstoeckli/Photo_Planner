//! Providerarten der Schnittstelle Version 1: Katalog, Wetter, Karte und Rechner. Der Host stellt die Anfrage, das Plugin antwortet mit JSON;
//! der Host prüft die Antwort auf Form und Wertebereich (ein Plugin kann «nicht gefunden» sagen, aber keine unsinnigen
//! Werte einschleusen) und versieht sie mit der Herkunft.
//!
//! Anfrage: `{"api":1,"method":"catalog.search"|"weather.forecast","params":{…}}`.
//! Antwort: `{"ok":true,"result":{…}}` oder `{"ok":false,"error":{"code":"…","message":"…"}}`.

use crate::manifest::{valid_key, Kind, Manifest};
use crate::sandbox::{CallOutput, Sandbox};
use crate::{PluginError, PluginResult, API_VERSION};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Höchste Zahl Katalogtreffer je Anfrage.
pub const MAX_CATALOG_RESULTS: usize = 200;
/// Höchste Zahl Wetterpunkte je Antwort.
pub const MAX_WEATHER_POINTS: usize = 500;
/// Höchste Zahl Kartenobjekte je Antwort.
pub const MAX_MAP_FEATURES: usize = 500;
/// Höchste Zahl Stützpunkte einer Linie oder Fläche.
pub const MAX_MAP_POINTS: usize = 500;
/// Grösste Seitenlänge eines Kartenausschnitts [°].
pub const MAX_MAP_SPAN_DEG: f64 = 20.0;
/// Höchste Zahl Ergebnisse eines Rechners.
pub const MAX_CALC_OUTPUTS: usize = 50;

/// Treffer eines Katalog-Plugins.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalogObject {
    /// Kennung im Katalog des Plugins.
    pub id: String,
    /// Bezeichnung.
    pub name: String,
    /// Art (frei, höchstens 16 Zeichen, z. B. `G`, `OCl`).
    pub kind: String,
    /// Rektaszension J2000 [°], 0 bis unter 360.
    pub ra_deg: f64,
    /// Deklination J2000 [°], −90 bis 90.
    pub dec_deg: f64,
    /// Helligkeit [mag], −30 bis 40.
    #[serde(default)]
    pub vmag: Option<f64>,
    /// Ausdehnung [′], 0 bis 100000.
    #[serde(default)]
    pub size_arcmin: Option<f64>,
    /// Bemerkung (höchstens 200 Zeichen).
    #[serde(default)]
    pub note: Option<String>,
}

/// Ein Zeitpunkt der Prognose eines Wetter-Plugins; fehlende Werte sind `None` (nie erfunden).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WeatherPoint {
    /// Zeit [s seit 1970-01-01 UTC].
    pub time_unix: i64,
    /// Temperatur 2 m [°C], −90 bis 60.
    #[serde(default)]
    pub temperature_c: Option<f64>,
    /// Bewölkung [%], 0 bis 100.
    #[serde(default)]
    pub cloud_cover_pct: Option<f64>,
    /// Niederschlag je Stunde [mm], 0 bis 500.
    #[serde(default)]
    pub precipitation_mm: Option<f64>,
    /// Wind [m/s], 0 bis 120.
    #[serde(default)]
    pub wind_speed_ms: Option<f64>,
}

/// Prognose eines Wetter-Plugins. Gültig sind nur Punkte zwischen `issued_unix` und `valid_to_unix` (MET-004: keine Werte ausserhalb des Horizonts).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WeatherSeries {
    /// Name des Modells oder der Quelle (höchstens 80 Zeichen).
    pub model: String,
    /// Zeitpunkt der Prognose [s seit 1970 UTC].
    pub issued_unix: i64,
    /// Ende der Gültigkeit [s seit 1970 UTC].
    pub valid_to_unix: i64,
    /// Punkte in aufsteigender Zeit.
    pub points: Vec<WeatherPoint>,
}

/// Kartenausschnitt in Grad (ohne Datumsgrenze: West < Ost).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapBounds {
    /// Westgrenze [°], −180 bis 180.
    pub west_deg: f64,
    /// Südgrenze [°], −90 bis 90.
    pub south_deg: f64,
    /// Ostgrenze [°].
    pub east_deg: f64,
    /// Nordgrenze [°].
    pub north_deg: f64,
}

/// Form eines Kartenobjekts. Stützpunkte als `[Breite, Länge]` in Grad.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum MapGeometry {
    /// Einzelner Ort.
    Point {
        /// Breite [°].
        latitude_deg: f64,
        /// Länge [°].
        longitude_deg: f64,
    },
    /// Linie (2 bis 500 Punkte).
    Line {
        /// Stützpunkte `[Breite, Länge]`.
        points: Vec<[f64; 2]>,
    },
    /// Fläche (3 bis 500 Punkte, die App schliesst sie).
    Area {
        /// Stützpunkte `[Breite, Länge]`.
        points: Vec<[f64; 2]>,
    },
}

/// Objekt eines Karten-Plugins.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapFeature {
    /// Kennung im Plugin (höchstens 64 Zeichen).
    pub id: String,
    /// Bezeichnung (höchstens 120 Zeichen).
    pub name: String,
    /// Art (frei, höchstens 16 Zeichen, z. B. `Aussicht`).
    pub kind: String,
    /// Form.
    pub geometry: MapGeometry,
    /// Bemerkung (höchstens 200 Zeichen).
    #[serde(default)]
    pub note: Option<String>,
}

/// Planungswerte, die ein Rechner mit Freigabe bekommt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlanningContext {
    /// Standort [°].
    pub latitude_deg: f64,
    /// Standort [°].
    pub longitude_deg: f64,
    /// Kamerahöhe über Grund [m], −500 bis 10000.
    pub camera_height_m: f64,
    /// Zeit der Planung (UTC, ISO 8601, höchstens 32 Zeichen).
    pub utc: String,
    /// Ort des gewählten Ziels der Planung (`None` ohne Ziel).
    #[serde(default)]
    pub target: Option<[f64; 2]>,
}

/// Ein Ergebnis eines Rechners.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CalcOutput {
    /// Schlüssel (`[a-z][A-Za-z0-9]{0,23}`), eindeutig.
    pub key: String,
    /// Beschriftung (höchstens 80 Zeichen).
    pub label: String,
    /// Wert (endlich, Betrag höchstens 1e12).
    pub value: f64,
    /// Einheit (höchstens 12 Zeichen, auch leer).
    #[serde(default)]
    pub unit: String,
    /// Bemerkung (höchstens 200 Zeichen).
    #[serde(default)]
    pub note: Option<String>,
}

/// Ergebnis eines Rechners mit der Angabe, ob Planungswerte übergeben wurden.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalcResult {
    /// Ergebnisse.
    pub outputs: Vec<CalcOutput>,
    /// Hat das Plugin Planungswerte bekommen?
    pub planning_used: bool,
}

/// Ergebnis mit Herkunft: der Host hält fest, welches Plugin geantwortet hat.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Provided<T> {
    /// Kennung des Plugins.
    pub plugin_id: String,
    /// Name des Plugins.
    pub plugin_name: String,
    /// Version des Plugins.
    pub plugin_version: String,
    /// Geprüftes Ergebnis.
    pub value: T,
    /// Zeilen, die das Plugin protokolliert hat.
    pub log: Vec<String>,
}

/// Plugin als Provider.
#[derive(Debug)]
pub struct Provider {
    manifest: Manifest,
    sandbox: Sandbox,
    planning_granted: bool,
}

fn bad(m: impl Into<String>) -> PluginError {
    PluginError::Response(m.into())
}

fn in_range(v: f64, lo: f64, hi: f64) -> bool {
    v.is_finite() && (lo..=hi).contains(&v)
}

fn check_opt(v: Option<f64>, lo: f64, hi: f64, what: &str) -> PluginResult<()> {
    match v {
        Some(x) if !in_range(x, lo, hi) => Err(bad(format!("{what} {x} liegt ausserhalb von {lo} bis {hi}"))),
        _ => Ok(()),
    }
}

impl Provider {
    /// Verbindet Manifest und Sandbox.
    pub fn new(manifest: Manifest, sandbox: Sandbox) -> Self {
        Self {
            manifest,
            sandbox,
            planning_granted: false,
        }
    }

    /// Gibt dem Plugin die Planungswerte frei (nur wirksam, wenn das Manifest sie angefragt hat).
    #[must_use]
    pub fn with_planning(mut self, granted: bool) -> Self {
        self.planning_granted = granted && self.manifest.permissions.planning;
        self
    }

    /// Manifest des Plugins.
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn request(&self, method: &str, params: Value) -> PluginResult<(Value, CallOutput)> {
        let body = serde_json::to_vec(&json!({ "api": API_VERSION, "method": method, "params": params }))
            .map_err(|e| bad(e.to_string()))?;
        let out = self.sandbox.call(&body)?;
        let v: Value = serde_json::from_slice(&out.response)
            .map_err(|e| bad(format!("Die Antwort ist kein gültiges JSON: {e}")))?;
        match v.get("ok").and_then(Value::as_bool) {
            Some(true) => {
                let result = v
                    .get("result")
                    .cloned()
                    .ok_or_else(|| bad("Die Antwort enthält kein «result»"))?;
                Ok((result, out))
            }
            Some(false) => {
                let err = v.get("error");
                let text = |k: &str| {
                    err.and_then(|e| e.get(k))
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .chars()
                        .filter(|c| !c.is_control())
                        .take(200)
                        .collect::<String>()
                };
                Err(PluginError::Reported {
                    code: text("code"),
                    message: text("message"),
                })
            }
            None => Err(bad("Die Antwort enthält kein «ok»")),
        }
    }

    fn stamp<T>(&self, value: T, out: CallOutput) -> Provided<T> {
        Provided {
            plugin_id: self.manifest.id.clone(),
            plugin_name: self.manifest.name.clone(),
            plugin_version: self.manifest.version.clone(),
            value,
            log: out.log,
        }
    }

    /// Katalogsuche (nur für Plugins der Art `catalog`).
    pub fn catalog_search(&self, query: &str, limit: usize) -> PluginResult<Provided<Vec<CatalogObject>>> {
        if self.manifest.kind != Kind::Catalog {
            return Err(PluginError::Permission(
                "Dieses Plugin ist kein Katalog-Provider".into(),
            ));
        }
        let query = query.trim();
        if query.is_empty() || query.chars().count() > 80 || query.chars().any(char::is_control) {
            return Err(bad("Suchtext: 1 bis 80 Zeichen"));
        }
        let limit = limit.clamp(1, MAX_CATALOG_RESULTS);
        let (result, out) = self.request("catalog.search", json!({ "query": query, "limit": limit }))?;
        let objects = result
            .get("objects")
            .cloned()
            .ok_or_else(|| bad("Die Antwort enthält kein «objects»"))?;
        let objects: Vec<CatalogObject> = serde_json::from_value(objects)
            .map_err(|e| bad(format!("Treffer haben nicht die vereinbarte Form: {e}")))?;
        if objects.len() > limit {
            return Err(bad(format!(
                "Das Plugin lieferte {} Treffer, verlangt waren höchstens {limit}",
                objects.len()
            )));
        }
        for o in &objects {
            validate_object(o)?;
        }
        Ok(self.stamp(objects, out))
    }

    /// Wetterprognose für einen Ort (nur für Plugins der Art `weather`).
    pub fn weather_forecast(&self, latitude_deg: f64, longitude_deg: f64) -> PluginResult<Provided<WeatherSeries>> {
        if self.manifest.kind != Kind::Weather {
            return Err(PluginError::Permission("Dieses Plugin ist kein Wetter-Provider".into()));
        }
        if !in_range(latitude_deg, -90.0, 90.0) || !in_range(longitude_deg, -180.0, 180.0) {
            return Err(bad("Koordinate ausserhalb des Wertebereichs"));
        }
        let (result, out) = self.request(
            "weather.forecast",
            json!({ "latitudeDeg": latitude_deg, "longitudeDeg": longitude_deg }),
        )?;
        let series: WeatherSeries =
            serde_json::from_value(result).map_err(|e| bad(format!("Prognose hat nicht die vereinbarte Form: {e}")))?;
        validate_series(&series)?;
        Ok(self.stamp(series, out))
    }
}

impl Provider {
    /// Orte, Linien und Flächen für einen Kartenausschnitt (nur für Plugins der Art `map`).
    pub fn map_features(&self, bounds: MapBounds, limit: usize) -> PluginResult<Provided<Vec<MapFeature>>> {
        if self.manifest.kind != Kind::Map {
            return Err(PluginError::Permission("Dieses Plugin ist kein Karten-Provider".into()));
        }
        let ok = in_range(bounds.south_deg, -90.0, 90.0)
            && in_range(bounds.north_deg, -90.0, 90.0)
            && in_range(bounds.west_deg, -180.0, 180.0)
            && in_range(bounds.east_deg, -180.0, 180.0)
            && bounds.south_deg < bounds.north_deg
            && bounds.west_deg < bounds.east_deg
            && bounds.north_deg - bounds.south_deg <= MAX_MAP_SPAN_DEG
            && bounds.east_deg - bounds.west_deg <= MAX_MAP_SPAN_DEG;
        if !ok {
            return Err(bad(format!(
                "Kartenausschnitt ungültig oder grösser als {MAX_MAP_SPAN_DEG}° (zuerst hineinzoomen)"
            )));
        }
        let limit = limit.clamp(1, MAX_MAP_FEATURES);
        let (result, out) = self.request("map.features", json!({ "bounds": bounds, "limit": limit }))?;
        let features = result
            .get("features")
            .cloned()
            .ok_or_else(|| bad("Die Antwort enthält kein «features»"))?;
        let features: Vec<MapFeature> = serde_json::from_value(features)
            .map_err(|e| bad(format!("Objekte haben nicht die vereinbarte Form: {e}")))?;
        if features.len() > limit {
            return Err(bad(format!(
                "Das Plugin lieferte {} Objekte, verlangt waren höchstens {limit}",
                features.len()
            )));
        }
        for f in &features {
            validate_feature(f)?;
        }
        Ok(self.stamp(features, out))
    }

    /// Rechnet mit den Eingaben der Maske (nur für Plugins der Art `calculator`). Planungswerte gehen nur mit Freigabe mit.
    pub fn calculate(
        &self,
        inputs: &BTreeMap<String, f64>,
        context: Option<&PlanningContext>,
    ) -> PluginResult<Provided<CalcResult>> {
        let Some(spec) = self
            .manifest
            .calculator
            .as_ref()
            .filter(|_| self.manifest.kind == Kind::Calculator)
        else {
            return Err(PluginError::Permission("Dieses Plugin ist kein Rechner".into()));
        };
        for key in inputs.keys() {
            if !spec.inputs.iter().any(|i| &i.key == key) {
                return Err(bad(format!("Eingabe «{key}» gibt es bei diesem Rechner nicht")));
            }
        }
        for i in &spec.inputs {
            let v = inputs
                .get(&i.key)
                .ok_or_else(|| bad(format!("Eingabe «{}» fehlt", i.label)))?;
            if !in_range(*v, i.min, i.max) {
                return Err(bad(format!(
                    "«{}»: {v} liegt ausserhalb von {} bis {}",
                    i.label, i.min, i.max
                )));
            }
        }
        let context = if self.planning_granted { context } else { None };
        if let Some(c) = context {
            validate_context(c)?;
        }
        let (result, out) = self.request("calc.run", json!({ "inputs": inputs, "context": context }))?;
        let outputs = result
            .get("outputs")
            .cloned()
            .ok_or_else(|| bad("Die Antwort enthält kein «outputs»"))?;
        let outputs: Vec<CalcOutput> = serde_json::from_value(outputs)
            .map_err(|e| bad(format!("Ergebnisse haben nicht die vereinbarte Form: {e}")))?;
        if outputs.is_empty() || outputs.len() > MAX_CALC_OUTPUTS {
            return Err(bad(format!("Rechner: 1 bis {MAX_CALC_OUTPUTS} Ergebnisse")));
        }
        let mut seen: Vec<&str> = Vec::new();
        for o in &outputs {
            validate_output(o)?;
            if seen.contains(&o.key.as_str()) {
                return Err(bad(format!("Rechner: Schlüssel «{}» doppelt", o.key)));
            }
            seen.push(&o.key);
        }
        Ok(self.stamp(
            CalcResult {
                outputs,
                planning_used: context.is_some(),
            },
            out,
        ))
    }
}

fn text_ok(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control)
}

fn latlon_ok(p: &[f64; 2]) -> bool {
    in_range(p[0], -90.0, 90.0) && in_range(p[1], -180.0, 180.0)
}

fn validate_feature(f: &MapFeature) -> PluginResult<()> {
    if !text_ok(&f.id, 64) || !text_ok(&f.name, 120) || !text_ok(&f.kind, 16) {
        return Err(bad(format!(
            "Objekt «{}»: Kennung, Name oder Art fehlt oder ist zu lang",
            f.id
        )));
    }
    if let Some(n) = &f.note {
        if n.chars().count() > 200 || n.chars().any(char::is_control) {
            return Err(bad(format!("Objekt «{}»: Bemerkung zu lang", f.id)));
        }
    }
    let shape_ok = match &f.geometry {
        MapGeometry::Point {
            latitude_deg,
            longitude_deg,
        } => latlon_ok(&[*latitude_deg, *longitude_deg]),
        MapGeometry::Line { points } => (2..=MAX_MAP_POINTS).contains(&points.len()) && points.iter().all(latlon_ok),
        MapGeometry::Area { points } => (3..=MAX_MAP_POINTS).contains(&points.len()) && points.iter().all(latlon_ok),
    };
    if shape_ok {
        Ok(())
    } else {
        Err(bad(format!(
            "Objekt «{}»: Koordinaten ausserhalb des Wertebereichs oder falsche Zahl Stützpunkte",
            f.id
        )))
    }
}

fn validate_context(c: &PlanningContext) -> PluginResult<()> {
    let ok = latlon_ok(&[c.latitude_deg, c.longitude_deg])
        && in_range(c.camera_height_m, -500.0, 10_000.0)
        && c.utc.chars().count() <= 32
        && !c.utc.chars().any(char::is_control)
        && c.target.as_ref().is_none_or(latlon_ok);
    if ok {
        Ok(())
    } else {
        Err(bad("Planungswerte ausserhalb des Wertebereichs"))
    }
}

fn validate_output(o: &CalcOutput) -> PluginResult<()> {
    if !valid_key(&o.key)
        || !text_ok(&o.label, 80)
        || o.unit.chars().count() > 12
        || o.unit.chars().any(char::is_control)
    {
        return Err(bad(format!(
            "Ergebnis «{}»: Schlüssel, Beschriftung oder Einheit ungültig",
            o.key
        )));
    }
    if !in_range(o.value, -1e12, 1e12) {
        return Err(bad(format!("Ergebnis «{}»: Wert nicht endlich oder zu gross", o.key)));
    }
    if let Some(n) = &o.note {
        if n.chars().count() > 200 || n.chars().any(char::is_control) {
            return Err(bad(format!("Ergebnis «{}»: Bemerkung zu lang", o.key)));
        }
    }
    Ok(())
}

fn validate_object(o: &CatalogObject) -> PluginResult<()> {
    let text_ok =
        |s: &str, max: usize| !s.trim().is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control);
    if !text_ok(&o.id, 64) || !text_ok(&o.name, 120) || !text_ok(&o.kind, 16) {
        return Err(bad(format!(
            "Treffer «{}»: Kennung, Name oder Art fehlt oder ist zu lang",
            o.id
        )));
    }
    if !(o.ra_deg.is_finite() && (0.0..360.0).contains(&o.ra_deg)) {
        return Err(bad(format!(
            "Treffer «{}»: Rektaszension {} ausserhalb von 0 bis 360°",
            o.id, o.ra_deg
        )));
    }
    if !in_range(o.dec_deg, -90.0, 90.0) {
        return Err(bad(format!(
            "Treffer «{}»: Deklination {} ausserhalb von −90 bis 90°",
            o.id, o.dec_deg
        )));
    }
    check_opt(o.vmag, -30.0, 40.0, "Helligkeit")?;
    check_opt(o.size_arcmin, 0.0, 100_000.0, "Ausdehnung")?;
    if let Some(n) = &o.note {
        if n.chars().count() > 200 || n.chars().any(char::is_control) {
            return Err(bad(format!("Treffer «{}»: Bemerkung zu lang", o.id)));
        }
    }
    Ok(())
}

fn validate_series(s: &WeatherSeries) -> PluginResult<()> {
    if s.model.trim().is_empty() || s.model.chars().count() > 80 || s.model.chars().any(char::is_control) {
        return Err(bad("Prognose: Modellname fehlt oder ist zu lang"));
    }
    if s.valid_to_unix <= s.issued_unix {
        return Err(bad(
            "Prognose: Gültigkeitsende liegt nicht nach dem Zeitpunkt der Prognose",
        ));
    }
    if s.points.is_empty() || s.points.len() > MAX_WEATHER_POINTS {
        return Err(bad(format!("Prognose: 1 bis {MAX_WEATHER_POINTS} Punkte")));
    }
    let mut last = i64::MIN;
    for p in &s.points {
        if p.time_unix < s.issued_unix || p.time_unix > s.valid_to_unix {
            return Err(bad(
                "Prognose: Punkt ausserhalb des Gültigkeitszeitraums (keine Werte jenseits des Prognosehorizonts)",
            ));
        }
        if p.time_unix <= last {
            return Err(bad("Prognose: Zeiten müssen streng aufsteigen"));
        }
        last = p.time_unix;
        if p.temperature_c.is_none()
            && p.cloud_cover_pct.is_none()
            && p.precipitation_mm.is_none()
            && p.wind_speed_ms.is_none()
        {
            return Err(bad("Prognose: Punkt ohne jeden Wert"));
        }
        check_opt(p.temperature_c, -90.0, 60.0, "Temperatur")?;
        check_opt(p.cloud_cover_pct, 0.0, 100.0, "Bewölkung")?;
        check_opt(p.precipitation_mm, 0.0, 500.0, "Niederschlag")?;
        check_opt(p.wind_speed_ms, 0.0, 120.0, "Wind")?;
    }
    Ok(())
}
