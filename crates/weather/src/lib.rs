//! Wetterdaten (MET-001, MET-004, P4 Etappe 6, ADR-0034).
//!
//! Der Kern liest die Antwort der Prognose-Schnittstelle von Open-Meteo (mehrere Modelle in einer Antwort) und
//! beantwortet daraus, was die App zeigt: Werte je Modell zu einem Zeitpunkt, Modellvergleich mit Streuung,
//! Prognosehorizont je Modell und insgesamt, und die Nebelobergrenze als Schätzung aus Druckflächen ([`fog`]).
//! Es gibt keinen Netzzugriff und keine Uhr: «jetzt» wird übergeben.
//!
//! Grundsatz (MET-004): Ausserhalb des Horizonts aller Modelle gibt es keine konkrete Wettervorhersage; [`Forecast::regime`]
//! sagt das ausdrücklich.

pub mod day;
pub mod fog;
pub mod outlook;

use pp_core::time::UtcInstant;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

/// Ein Wettermodell, das die App abfragt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    /// Name des Modells bei Open-Meteo (Teil der Spaltennamen und des Abrufs).
    pub id: &'static str,
    /// Name des Modells bei den Angaben zu Lauf und Horizont (`meta.json`; kann vom Abrufnamen abweichen).
    pub meta_id: &'static str,
    /// Anzeigename.
    pub label: &'static str,
    /// Wer das Modell rechnet.
    pub provider: &'static str,
    /// Lizenz der Modelldaten laut Anbieter (zu bestätigen, siehe Register).
    pub licence: &'static str,
    /// Das Modell liefert Temperatur, Feuchte und Höhe auf Druckflächen (Voraussetzung der Nebelgrenze).
    pub pressure_levels: bool,
}

/// Modelle in der Reihenfolge der Anzeige: feinste Kurzfrist zuerst, Globalmodelle danach.
pub const MODELS: [ModelInfo; 4] = [
    ModelInfo {
        id: "meteoswiss_icon_ch1",
        meta_id: "meteoswiss_icon_ch1",
        label: "ICON-CH1 (1 km)",
        provider: "MeteoSchweiz",
        licence: "CC BY 4.0",
        pressure_levels: false,
    },
    ModelInfo {
        id: "meteoswiss_icon_ch2",
        meta_id: "meteoswiss_icon_ch2",
        label: "ICON-CH2 (2 km)",
        provider: "MeteoSchweiz",
        licence: "CC BY 4.0",
        pressure_levels: false,
    },
    ModelInfo {
        id: "ecmwf_ifs025",
        meta_id: "ecmwf_ifs025",
        label: "ECMWF IFS (0,25°)",
        provider: "ECMWF",
        licence: "CC BY 4.0",
        pressure_levels: true,
    },
    ModelInfo {
        id: "gfs_global",
        meta_id: "ncep_gfs025",
        label: "GFS (global)",
        provider: "NOAA NCEP",
        licence: "Public Domain (US-Regierung)",
        pressure_levels: true,
    },
];

/// Druckflächen [hPa], die abgefragt werden.
pub const LEVELS_HPA: [u32; 8] = [1000, 975, 950, 925, 900, 850, 800, 700];

/// Ein Wetterwert, den die Oberfläche zeigt und vergleicht.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Parameter {
    /// Schlüssel in der Oberfläche.
    pub key: &'static str,
    /// Name der Variable bei Open-Meteo.
    pub api: &'static str,
    /// Anzeigename.
    pub label: &'static str,
    /// Einheit.
    pub unit: &'static str,
    /// Nachkommastellen der Anzeige.
    pub decimals: u8,
    /// Grösste Streuung zwischen den Modellen, bei der sie noch als «einig» gelten.
    pub agree_spread: f64,
}

/// Wetterwerte der Anzeige.
pub const PARAMETERS: [Parameter; 12] = [
    Parameter {
        key: "temperature",
        api: "temperature_2m",
        label: "Temperatur 2 m",
        unit: "°C",
        decimals: 1,
        agree_spread: 1.5,
    },
    Parameter {
        key: "humidity",
        api: "relative_humidity_2m",
        label: "Relative Feuchte 2 m",
        unit: "%",
        decimals: 0,
        agree_spread: 15.0,
    },
    Parameter {
        key: "cloudCover",
        api: "cloud_cover",
        label: "Bewölkung gesamt",
        unit: "%",
        decimals: 0,
        agree_spread: 20.0,
    },
    Parameter {
        key: "cloudLow",
        api: "cloud_cover_low",
        label: "Wolken tief (bis 3 km)",
        unit: "%",
        decimals: 0,
        agree_spread: 20.0,
    },
    Parameter {
        key: "cloudMid",
        api: "cloud_cover_mid",
        label: "Wolken mittel (3–8 km)",
        unit: "%",
        decimals: 0,
        agree_spread: 20.0,
    },
    Parameter {
        key: "cloudHigh",
        api: "cloud_cover_high",
        label: "Wolken hoch (über 8 km)",
        unit: "%",
        decimals: 0,
        agree_spread: 20.0,
    },
    Parameter {
        key: "precipitation",
        api: "precipitation",
        label: "Niederschlag je Stunde",
        unit: "mm",
        decimals: 1,
        agree_spread: 0.5,
    },
    Parameter {
        key: "wind",
        api: "wind_speed_10m",
        label: "Wind 10 m",
        unit: "km/h",
        decimals: 0,
        agree_spread: 8.0,
    },
    Parameter {
        key: "gusts",
        api: "wind_gusts_10m",
        label: "Böen 10 m",
        unit: "km/h",
        decimals: 0,
        agree_spread: 12.0,
    },
    Parameter {
        key: "visibility",
        api: "visibility",
        label: "Sichtweite",
        unit: "m",
        decimals: 0,
        agree_spread: 5000.0,
    },
    Parameter {
        key: "freezingLevel",
        api: "freezing_level_height",
        label: "Nullgradgrenze",
        unit: "m",
        decimals: 0,
        agree_spread: 300.0,
    },
    Parameter {
        key: "jetWind",
        api: "wind_speed_250hPa",
        label: "Höhenwind 250 hPa",
        unit: "km/h",
        decimals: 0,
        agree_spread: 30.0,
    },
];

/// Adresse der Prognose. Breite und Länge werden auf 0,01° (rund 1 km) gerundet; mehr braucht das Modellgitter nicht,
/// und der Standort bleibt ungenauer, als er in der App steht.
pub fn request_url(latitude_deg: f64, longitude_deg: f64) -> String {
    let mut vars: Vec<String> = PARAMETERS.iter().map(|p| p.api.to_owned()).collect();
    for l in LEVELS_HPA {
        vars.push(format!("temperature_{l}hPa"));
        vars.push(format!("relative_humidity_{l}hPa"));
        vars.push(format!("geopotential_height_{l}hPa"));
    }
    let models: Vec<&str> = MODELS.iter().map(|m| m.id).collect();
    format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.2}&longitude={:.2}&hourly={}&models={}&forecast_days=16&timezone=UTC",
        latitude_deg,
        longitude_deg,
        vars.join(","),
        models.join(",")
    )
}

/// Adresse der Angaben zu Lauf und Horizont eines Modells ([`ModelInfo::meta_id`], ohne Standort).
pub fn meta_url(meta_id: &str) -> String {
    format!("https://api.open-meteo.com/data/{meta_id}/static/meta.json")
}

/// Fehler beim Lesen einer Antwort.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeatherError(pub String);

impl std::fmt::Display for WeatherError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for WeatherError {}

fn err<T>(m: impl Into<String>) -> Result<T, WeatherError> {
    Err(WeatherError(m.into()))
}

/// Zeitreihen eines Modells.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelSeries {
    /// Index in [`MODELS`].
    pub model: usize,
    /// Werte je Variable (Open-Meteo-Name), eine je Stunde von [`Forecast::times`]; `None` = kein Wert.
    pub series: BTreeMap<String, Vec<Option<f64>>>,
    /// Beginn des Modelllaufs (UNIX-Sekunden, UTC), wenn bekannt.
    pub run_init: Option<f64>,
    /// Zeitschritt des Modells [s], wenn bekannt.
    pub resolution_s: Option<u32>,
    /// Abstand der Modellläufe [s], wenn bekannt.
    pub update_interval_s: Option<u32>,
    /// Letzte Stunde mit Temperaturwert (UNIX-Sekunden, UTC): Prognosehorizont des Modells.
    pub horizon_end: Option<f64>,
}

/// Eine gelesene Prognose für einen Ort.
#[derive(Debug, Clone, PartialEq)]
pub struct Forecast {
    /// Breite des Gitterpunkts [°].
    pub latitude_deg: f64,
    /// Länge des Gitterpunkts [°].
    pub longitude_deg: f64,
    /// Höhe des Gitterpunkts über Meer [m] (Gelände des Modells).
    pub elevation_m: f64,
    /// Stunden (UNIX-Sekunden, UTC), aufsteigend.
    pub times: Vec<f64>,
    /// Zeitreihen je Modell, in der Reihenfolge von [`MODELS`] (nur Modelle mit Werten).
    pub models: Vec<ModelSeries>,
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().filter(|x| x.is_finite())
}

impl Forecast {
    /// Liest die Antwort der Prognose-Schnittstelle (`body`) und, wenn vorhanden, die Angaben zu Lauf und Horizont
    /// (`meta`: JSON-Objekt Modellname → Inhalt der `meta.json`).
    pub fn parse(body: &[u8], meta: Option<&[u8]>) -> Result<Self, WeatherError> {
        let root: Value = serde_json::from_slice(body)
            .map_err(|e| WeatherError(format!("keine gültige Wetterantwort (JSON): {e}")))?;
        if root.get("error").and_then(Value::as_bool) == Some(true) {
            let reason = root
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("unbekannter Fehler");
            return err(format!("Der Wetterdienst meldet einen Fehler: {reason}"));
        }
        let hourly = root
            .get("hourly")
            .and_then(Value::as_object)
            .ok_or_else(|| WeatherError("Antwort ohne Stundenwerte («hourly»)".into()))?;
        let times: Vec<f64> = hourly
            .get("time")
            .and_then(Value::as_array)
            .ok_or_else(|| WeatherError("Antwort ohne Zeitachse («hourly.time»)".into()))?
            .iter()
            .map(|t| {
                let s = t.as_str().ok_or_else(|| WeatherError("Zeit ist kein Text".into()))?;
                // «2026-12-18T00:00» (UTC, weil timezone=UTC angefragt wird)
                let full = if s.len() == 16 {
                    format!("{s}:00Z")
                } else {
                    s.to_owned()
                };
                UtcInstant::parse_iso8601(&full)
                    .map(|u| u.unix_seconds())
                    .map_err(|e| WeatherError(format!("Zeit «{s}» nicht lesbar: {e}")))
            })
            .collect::<Result<_, _>>()?;
        if times.is_empty() {
            return err("Antwort ohne Stunden");
        }
        if times.windows(2).any(|w| w[1] <= w[0]) {
            return err("Zeitachse nicht aufsteigend");
        }
        let meta: Option<Value> = meta.and_then(|m| serde_json::from_slice(m).ok());
        let mut models = Vec::new();
        for (index, info) in MODELS.iter().enumerate() {
            let suffix = format!("_{}", info.id);
            let mut series = BTreeMap::new();
            for (key, value) in hourly {
                if let Some(name) = key.strip_suffix(&suffix) {
                    let arr = value
                        .as_array()
                        .ok_or_else(|| WeatherError(format!("«{key}» ist keine Reihe")))?;
                    if arr.len() != times.len() {
                        return err(format!("«{key}» hat {} statt {} Werte", arr.len(), times.len()));
                    }
                    let values: Vec<Option<f64>> = arr.iter().map(number).collect();
                    if values.iter().any(Option::is_some) {
                        series.insert(name.to_owned(), values);
                    }
                }
            }
            let temp = match series.get("temperature_2m") {
                Some(t) => t,
                None => continue,
            };
            let horizon_end = temp.iter().rposition(Option::is_some).map(|i| times[i]);
            let m = meta.as_ref().and_then(|m| m.get(info.meta_id));
            let get = |k: &str| m.and_then(|m| m.get(k)).and_then(Value::as_f64);
            models.push(ModelSeries {
                model: index,
                run_init: get("last_run_initialisation_time"),
                resolution_s: get("temporal_resolution_seconds").map(|v| v as u32),
                update_interval_s: get("update_interval_seconds").map(|v| v as u32),
                horizon_end,
                series,
            });
        }
        if models.is_empty() {
            return err("Keines der Modelle liefert Werte für diesen Ort");
        }
        Ok(Self {
            latitude_deg: root.get("latitude").and_then(Value::as_f64).unwrap_or(f64::NAN),
            longitude_deg: root.get("longitude").and_then(Value::as_f64).unwrap_or(f64::NAN),
            elevation_m: root.get("elevation").and_then(Value::as_f64).unwrap_or(0.0),
            times,
            models,
        })
    }

    /// Letzte Stunde, für die irgendein Modell einen Wert hat (UNIX-Sekunden).
    pub fn horizon_end(&self) -> f64 {
        self.models
            .iter()
            .filter_map(|m| m.horizon_end)
            .fold(f64::NEG_INFINITY, f64::max)
    }

    /// Index der Stunde, in der `t` liegt.
    fn index_at(&self, t: f64) -> Option<usize> {
        let first = *self.times.first()?;
        if t < first {
            return None;
        }
        let i = ((t - first) / 3600.0).floor() as usize;
        (i < self.times.len()).then_some(i)
    }

    /// Wert einer Variable (Open-Meteo-Name) eines Modells in der Stunde von `t`; `None` ausserhalb des Horizonts
    /// dieses Modells.
    pub fn value(&self, model: &ModelSeries, api: &str, t: f64) -> Option<f64> {
        let i = self.index_at(t)?;
        model.series.get(api)?.get(i).copied().flatten()
    }

    /// Das Modell hat in der Stunde von `t` Werte.
    pub fn covers(&self, model: &ModelSeries, t: f64) -> bool {
        self.value(model, "temperature_2m", t).is_some()
    }

    /// Vergleich einer Variable über alle Modelle zum Zeitpunkt `t`.
    pub fn compare(&self, parameter: &Parameter, t: f64) -> Comparison {
        let values: Vec<Option<f64>> = self.models.iter().map(|m| self.value(m, parameter.api, t)).collect();
        let present: Vec<f64> = values.iter().flatten().copied().collect();
        let (min, max) = present.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(*v), hi.max(*v))
        });
        let spread = if present.is_empty() { None } else { Some(max - min) };
        let agreement = match present.len() {
            0 => Agreement::None,
            1 => Agreement::Single,
            _ if max - min <= parameter.agree_spread => Agreement::Agree,
            _ => Agreement::Differ,
        };
        Comparison {
            values,
            min: spread.map(|_| min),
            max: spread.map(|_| max),
            spread,
            agreement,
        }
    }

    /// Einordnung des Zeitpunkts `t` gegenüber «jetzt» (MET-004).
    pub fn regime(&self, t: f64, now: f64) -> Regime {
        let end = self.horizon_end();
        let first = self.times[0];
        let (kind, text) = if t < first {
            (
                RegimeKind::Before,
                format!(
                    "Vor dem Beginn der gespeicherten Prognose ({}): keine Wetterwerte.",
                    day_hour(first)
                ),
            )
        } else if t > end + 3599.0 {
            (
                RegimeKind::Beyond,
                format!(
                    "Ausserhalb des Prognosehorizonts (bis {}): keine konkrete Wettervorhersage. \
                     Mond, Dämmerung und Sonne gelten unabhängig davon (Astronomie).",
                    day_hour(end)
                ),
            )
        } else if t < now - 3600.0 {
            (
                RegimeKind::Past,
                "Vergangenheit: Werte des gespeicherten Modelllaufs (keine Messung).".to_owned(),
            )
        } else if t - now <= SHORT_RANGE_H * 3600.0 {
            (
                RegimeKind::Short,
                format!("Kurzfrist (bis {SHORT_RANGE_H:.0} h): Prognose der Modelle."),
            )
        } else {
            (
                RegimeKind::Medium,
                format!(
                    "Mittelfrist (bis {}): Modellprognose, die Unsicherheit wächst; die Modelle stimmen oft nur im Trend überein.",
                    day_hour(end)
                ),
            )
        };
        Regime { kind, text }
    }
}

/// Grenze der Kurzfrist [h] ab jetzt.
pub const SHORT_RANGE_H: f64 = 48.0;

fn day_hour(t: f64) -> String {
    UtcInstant::from_unix_seconds(t)
        .map(|u| {
            let s = u.to_iso8601();
            format!("{} {} UTC", &s[..10], &s[11..16])
        })
        .unwrap_or_default()
}

/// Wert einer Variable in allen Modellen.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    /// Wert je Modell (Reihenfolge wie [`Forecast::models`]).
    pub values: Vec<Option<f64>>,
    /// Kleinster Wert.
    pub min: Option<f64>,
    /// Grösster Wert.
    pub max: Option<f64>,
    /// Streuung (grösster minus kleinster Wert).
    pub spread: Option<f64>,
    /// Übereinstimmung der Modelle.
    pub agreement: Agreement,
}

/// Wie gut die Modelle übereinstimmen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Agreement {
    /// Streuung innerhalb der Schwelle des Werts.
    Agree,
    /// Streuung über der Schwelle.
    Differ,
    /// Nur ein Modell hat einen Wert (kein Vergleich möglich).
    Single,
    /// Kein Modell hat einen Wert.
    None,
}

/// Art der zeitlichen Verfügbarkeit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RegimeKind {
    /// Vor dem Beginn der gespeicherten Prognose.
    Before,
    /// Vergangenheit (Werte des Modelllaufs).
    Past,
    /// Kurzfrist.
    Short,
    /// Mittelfrist.
    Medium,
    /// Ausserhalb des Horizonts: keine konkrete Vorhersage.
    Beyond,
}

/// Einordnung samt Text für die Oberfläche.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Regime {
    /// Art.
    pub kind: RegimeKind,
    /// Erklärung.
    pub text: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic() -> Forecast {
        // 6 Stunden ab 2026-12-18 00:00 UTC; Modell 0 bis Stunde 3, Modell 2 bis Stunde 5.
        let t0 = UtcInstant::parse_iso8601("2026-12-18T00:00:00Z")
            .unwrap()
            .unix_seconds();
        let times: Vec<f64> = (0..6).map(|i| t0 + f64::from(i) * 3600.0).collect();
        let mk = |model: usize, vals: Vec<Option<f64>>| {
            let horizon_end = vals.iter().rposition(Option::is_some).map(|i| times[i]);
            let mut series = BTreeMap::new();
            series.insert("temperature_2m".to_owned(), vals.clone());
            series.insert(
                "cloud_cover".to_owned(),
                vals.iter().map(|v| v.map(|x| x * 10.0)).collect(),
            );
            ModelSeries {
                model,
                series,
                run_init: None,
                resolution_s: None,
                update_interval_s: None,
                horizon_end,
            }
        };
        let models = vec![
            mk(0, vec![Some(1.0), Some(2.0), Some(3.0), Some(4.0), None, None]),
            mk(
                2,
                vec![Some(2.0), Some(2.5), Some(6.0), Some(5.0), Some(4.0), Some(3.0)],
            ),
        ];
        Forecast {
            latitude_deg: 46.95,
            longitude_deg: 7.45,
            elevation_m: 511.0,
            times,
            models,
        }
    }

    #[test]
    fn horizon_is_the_latest_model_and_each_model_ends_alone() {
        let f = synthetic();
        let t0 = f.times[0];
        assert_eq!(f.horizon_end(), t0 + 5.0 * 3600.0);
        assert!(f.covers(&f.models[0], t0 + 3.0 * 3600.0 + 59.0 * 60.0));
        assert!(!f.covers(&f.models[0], t0 + 4.0 * 3600.0));
        assert!(f.covers(&f.models[1], t0 + 4.0 * 3600.0));
    }

    #[test]
    fn comparison_reports_spread_and_agreement() {
        let f = synthetic();
        let temp = PARAMETERS[0];
        let t0 = f.times[0];
        let c = f.compare(&temp, t0 + 3600.0); // 2.0 und 2.5
        assert_eq!(c.spread, Some(0.5));
        assert_eq!(c.agreement, Agreement::Agree);
        let c = f.compare(&temp, t0 + 2.0 * 3600.0); // 3.0 und 6.0
        assert_eq!(c.spread, Some(3.0));
        assert_eq!(c.agreement, Agreement::Differ);
        let c = f.compare(&temp, t0 + 4.0 * 3600.0); // nur ein Modell
        assert_eq!(c.agreement, Agreement::Single);
        assert_eq!(c.spread, Some(0.0));
        let c = f.compare(&temp, t0 + 7.0 * 3600.0); // ausserhalb
        assert_eq!(c.agreement, Agreement::None);
        assert_eq!(c.spread, None);
    }

    #[test]
    fn beyond_the_horizon_there_is_no_concrete_forecast() {
        let f = synthetic();
        let t0 = f.times[0];
        let now = t0;
        assert_eq!(f.regime(t0 + 2.0 * 3600.0, now).kind, RegimeKind::Short);
        assert_eq!(f.regime(t0 + 5.5 * 3600.0, now).kind, RegimeKind::Short);
        let r = f.regime(t0 + 6.0 * 3600.0, now);
        assert_eq!(r.kind, RegimeKind::Beyond);
        assert!(r.text.contains("keine konkrete Wettervorhersage"));
        assert_eq!(f.regime(t0 - 3600.0, now).kind, RegimeKind::Before);
        assert_eq!(f.regime(t0 + 1800.0, t0 + 3.0 * 3600.0).kind, RegimeKind::Past);
    }

    #[test]
    fn medium_range_starts_after_48_hours() {
        let mut f = synthetic();
        // Zeitachse auf 100 Stunden ausdehnen
        let t0 = f.times[0];
        f.times = (0..100).map(|i| t0 + f64::from(i) * 3600.0).collect();
        for m in &mut f.models {
            for v in m.series.values_mut() {
                v.resize(100, Some(1.0));
            }
            m.horizon_end = Some(f.times[99]);
        }
        assert_eq!(f.regime(t0 + 48.0 * 3600.0, t0).kind, RegimeKind::Short);
        assert_eq!(f.regime(t0 + 49.0 * 3600.0, t0).kind, RegimeKind::Medium);
    }

    #[test]
    fn the_request_names_every_model_and_variable_once() {
        let u = request_url(46.948, 7.4474);
        assert!(u.starts_with("https://api.open-meteo.com/v1/forecast?latitude=46.95&longitude=7.45&hourly="));
        for m in MODELS {
            assert!(u.contains(m.id));
        }
        assert!(u.contains("geopotential_height_925hPa") && u.contains("relative_humidity_700hPa"));
        assert!(u.ends_with("&forecast_days=16&timezone=UTC"));
        assert_eq!(
            meta_url(MODELS[2].meta_id),
            "https://api.open-meteo.com/data/ecmwf_ifs025/static/meta.json"
        );
    }

    #[test]
    fn errors_of_the_service_are_reported_in_german() {
        let e = Forecast::parse(br#"{"error":true,"reason":"The service is overloaded"}"#, None).unwrap_err();
        assert!(e.0.contains("overloaded"));
        assert!(Forecast::parse(b"nicht json", None).is_err());
        assert!(Forecast::parse(br#"{"hourly":{"time":["2026-12-18T00:00"]}}"#, None).is_err());
    }
}
