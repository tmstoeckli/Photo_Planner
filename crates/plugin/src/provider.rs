//! Providerarten der Schnittstelle Version 1: Katalog und Wetter. Der Host stellt die Anfrage, das Plugin antwortet mit JSON;
//! der Host prüft die Antwort auf Form und Wertebereich (ein Plugin kann «nicht gefunden» sagen, aber keine unsinnigen
//! Werte einschleusen) und versieht sie mit der Herkunft.
//!
//! Anfrage: `{"api":1,"method":"catalog.search"|"weather.forecast","params":{…}}`.
//! Antwort: `{"ok":true,"result":{…}}` oder `{"ok":false,"error":{"code":"…","message":"…"}}`.

use crate::manifest::{Kind, Manifest};
use crate::sandbox::{CallOutput, Sandbox};
use crate::{PluginError, PluginResult, API_VERSION};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Höchste Zahl Katalogtreffer je Anfrage.
pub const MAX_CATALOG_RESULTS: usize = 200;
/// Höchste Zahl Wetterpunkte je Antwort.
pub const MAX_WEATHER_POINTS: usize = 500;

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
        Self { manifest, sandbox }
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
