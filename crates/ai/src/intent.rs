//! Absicht des Benutzers als Suchfilter und die Prüfung der Modellantwort.

use crate::{AiError, AiResult};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Suchmodus der Rückwärtssuche.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Mode {
    /// Termine am aktiven Standort.
    Dates,
    /// Standorte im Suchgebiet.
    Locations,
}

/// Himmelskörper der Suche.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Body {
    /// Mond.
    Moon,
    /// Sonne.
    Sun,
}

/// Kompositionsziel (nur die festen Vorgaben, keine freien Winkel).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Composition {
    /// Scheibe sitzt auf dem Ziel.
    OnTop,
    /// Scheibenmitte auf dem Ziel.
    Center,
    /// Eine Scheibe über dem Ziel.
    Above,
}

/// Sonnenstand als Bereich der Suche (benannte Bereiche, keine freien Winkel).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SunRange {
    /// Beliebig.
    Any,
    /// Nacht.
    Night,
    /// Astronomische Dämmerung.
    Astronomical,
    /// Nautische Dämmerung.
    Nautical,
    /// Blaue Stunde.
    Blue,
    /// Bürgerliche Dämmerung.
    Civil,
    /// Goldene Stunde.
    Golden,
    /// Tag.
    Day,
}

/// Geprüfte Absicht: nur Felder, die die Suche kennt, nur gültige Werte; fehlende Felder bleiben, wie sie im Formular sind.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchIntent {
    /// Suchmodus.
    pub mode: Option<Mode>,
    /// Körper.
    pub body: Option<Body>,
    /// Bezeichnung des Ziels, wie es das Modell aus der Liste der Ziele gewählt hat (die App ordnet es zu).
    pub target: Option<String>,
    /// Beginn (lokaler Kalendertag `JJJJ-MM-TT`).
    pub start_date: Option<String>,
    /// Ende einschliesslich.
    pub end_date: Option<String>,
    /// Komposition.
    pub composition: Option<Composition>,
    /// Mindestbeleuchtung des Mondes [%], 0 bis 100.
    pub min_illumination_pct: Option<f64>,
    /// Sonnenstand.
    pub sun_range: Option<SunRange>,
    /// Kleinste Entfernung [km], 0 bis 500.
    pub distance_min_km: Option<f64>,
    /// Grösste Entfernung [km], 0 bis 500.
    pub distance_max_km: Option<f64>,
    /// Sicht frei im Band.
    pub clear_in_band: Option<bool>,
    /// Scheibe muss ins Bild passen.
    pub fit_in_frame: Option<bool>,
    /// Höchste Zahl Ergebnisse, 1 bis 200.
    pub max_results: Option<u32>,
    /// Was das Modell nicht deuten konnte (höchstens 10 Einträge zu je 200 Zeichen).
    pub unclear: Vec<String>,
}

/// Ergebnis der Interpretation.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Interpretation {
    /// Geprüfte Absicht.
    pub intent: SearchIntent,
    /// Felder, die das Modell geliefert hat, die aber ungültig waren (mit Grund); sie wurden nicht übernommen.
    pub rejected: Vec<String>,
    /// Fremde Felder (z. B. Winkel), die die Suche nicht kennt; sie wurden nicht übernommen.
    pub ignored: Vec<String>,
    /// Name des Modells.
    pub model: String,
}

const KNOWN: [&str; 14] = [
    "mode",
    "body",
    "target",
    "startDate",
    "endDate",
    "composition",
    "minIlluminationPct",
    "sunRange",
    "distanceMinKm",
    "distanceMaxKm",
    "clearInBand",
    "fitInFrame",
    "maxResults",
    "unclear",
];

/// Gültiges Datum `JJJJ-MM-TT` (Jahr 1900 bis 2200) als (Jahr, Monat, Tag).
fn parse_date(s: &str) -> Option<(i32, u32, u32)> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let y: i32 = s.get(0..4)?.parse().ok()?;
    let m: u32 = s.get(5..7)?.parse().ok()?;
    let d: u32 = s.get(8..10)?.parse().ok()?;
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    ((1900..=2200).contains(&y) && (1..=days).contains(&d)).then_some((y, m, d))
}

/// Schneidet Umrandung wie ```json … ``` ab und liefert das äusserste `{ … }`.
fn extract_object(content: &str) -> Option<&str> {
    let start = content.find('{')?;
    let end = content.rfind('}')?;
    (end > start).then(|| &content[start..=end])
}

fn clean(s: &str, max: usize) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .take(max)
        .collect::<String>()
        .trim()
        .to_string()
}

/// Prüft die Antwort des Modells (Text) und liefert die geprüfte Absicht.
/// Unlesbarer Text ist ein Fehler; ungültige oder fremde Felder werden einzeln verworfen und ausgewiesen.
pub fn interpret_reply(content: &str) -> AiResult<Interpretation> {
    let text =
        extract_object(content).ok_or_else(|| AiError::Response("Die KI hat kein JSON-Objekt geliefert".into()))?;
    let value: Value = serde_json::from_str(text)
        .map_err(|_| AiError::Response("Die Antwort der KI ist kein gültiges JSON".into()))?;
    let Value::Object(map) = value else {
        return Err(AiError::Response("Die Antwort der KI ist kein JSON-Objekt".into()));
    };
    let mut out = Interpretation::default();
    let mut ignored: Vec<String> = map
        .keys()
        .filter(|k| !KNOWN.contains(&k.as_str()))
        .map(|k| clean(k, 40))
        .collect();
    ignored.sort();
    out.ignored = ignored;
    let mut reject = |field: &str, why: &str| out.rejected.push(format!("{field}: {why}"));
    let mut intent = SearchIntent::default();

    let get = |k: &str| map.get(k).filter(|v| !v.is_null());
    let word = |v: &Value| {
        v.as_str()
            .map(|s| s.trim().to_ascii_uppercase().replace([' ', '-'], "_"))
    };

    if let Some(v) = get("mode") {
        match word(v).as_deref() {
            Some("DATES") => intent.mode = Some(Mode::Dates),
            Some("LOCATIONS") => intent.mode = Some(Mode::Locations),
            _ => reject("mode", "nur DATES oder LOCATIONS"),
        }
    }
    if let Some(v) = get("body") {
        match word(v).as_deref() {
            Some("MOON") => intent.body = Some(Body::Moon),
            Some("SUN") => intent.body = Some(Body::Sun),
            _ => reject("body", "nur moon oder sun"),
        }
    }
    if let Some(v) = get("target") {
        match v.as_str().map(|s| clean(s, 120)) {
            Some(s) if !s.is_empty() => intent.target = Some(s),
            Some(_) => {}
            None => reject("target", "Text erwartet"),
        }
    }
    let date = |field: &str, v: &Value, reject: &mut dyn FnMut(&str, &str)| -> Option<String> {
        let s = v.as_str().map(str::trim);
        match s.and_then(|s| parse_date(s).map(|_| s.to_string())) {
            Some(d) => Some(d),
            None => {
                reject(field, "kein gültiges Datum der Form JJJJ-MM-TT (1900 bis 2200)");
                None
            }
        }
    };
    if let Some(v) = get("startDate") {
        intent.start_date = date("startDate", v, &mut reject);
    }
    if let Some(v) = get("endDate") {
        intent.end_date = date("endDate", v, &mut reject);
    }
    if let (Some(s), Some(e)) = (&intent.start_date, &intent.end_date) {
        let years = parse_date(e).map(|d| d.0).unwrap_or(0) - parse_date(s).map(|d| d.0).unwrap_or(0);
        if e < s {
            reject("endDate", "liegt vor dem Beginn");
            intent.end_date = None;
        } else if years > 10 {
            reject("endDate", "mehr als 10 Jahre nach dem Beginn");
            intent.end_date = None;
        }
    }
    if let Some(v) = get("composition") {
        match word(v).as_deref() {
            Some("ON_TOP") => intent.composition = Some(Composition::OnTop),
            Some("CENTER") => intent.composition = Some(Composition::Center),
            Some("ABOVE") => intent.composition = Some(Composition::Above),
            _ => reject("composition", "nur ON_TOP, CENTER oder ABOVE"),
        }
    }
    let number = |field: &str, v: &Value, lo: f64, hi: f64, reject: &mut dyn FnMut(&str, &str)| -> Option<f64> {
        match v.as_f64().filter(|n| n.is_finite() && (lo..=hi).contains(n)) {
            Some(n) => Some(n),
            None => {
                reject(field, &format!("Zahl von {lo} bis {hi} erwartet"));
                None
            }
        }
    };
    if let Some(v) = get("minIlluminationPct") {
        intent.min_illumination_pct = number("minIlluminationPct", v, 0.0, 100.0, &mut reject);
    }
    if let Some(v) = get("sunRange") {
        intent.sun_range = match word(v).as_deref() {
            Some("ANY") => Some(SunRange::Any),
            Some("NIGHT") => Some(SunRange::Night),
            Some("ASTRONOMICAL") => Some(SunRange::Astronomical),
            Some("NAUTICAL") => Some(SunRange::Nautical),
            Some("BLUE") => Some(SunRange::Blue),
            Some("CIVIL") => Some(SunRange::Civil),
            Some("GOLDEN") => Some(SunRange::Golden),
            Some("DAY") => Some(SunRange::Day),
            _ => {
                reject(
                    "sunRange",
                    "nur ANY, NIGHT, ASTRONOMICAL, NAUTICAL, BLUE, CIVIL, GOLDEN oder DAY",
                );
                None
            }
        };
    }
    if let Some(v) = get("distanceMinKm") {
        intent.distance_min_km = number("distanceMinKm", v, 0.0, 500.0, &mut reject);
    }
    if let Some(v) = get("distanceMaxKm") {
        intent.distance_max_km = number("distanceMaxKm", v, 0.0, 500.0, &mut reject);
    }
    if let (Some(a), Some(b)) = (intent.distance_min_km, intent.distance_max_km) {
        if a > b {
            reject("distanceMinKm", "grösser als distanceMaxKm");
            intent.distance_min_km = None;
            intent.distance_max_km = None;
        }
    }
    for (key, slot) in [
        ("clearInBand", &mut intent.clear_in_band),
        ("fitInFrame", &mut intent.fit_in_frame),
    ] {
        if let Some(v) = get(key) {
            match v.as_bool() {
                Some(b) => *slot = Some(b),
                None => reject(key, "true oder false erwartet"),
            }
        }
    }
    if let Some(v) = get("maxResults") {
        match v.as_u64().filter(|n| (1..=200).contains(n)) {
            Some(n) => intent.max_results = Some(n as u32),
            None => reject("maxResults", "ganze Zahl von 1 bis 200 erwartet"),
        }
    }
    if let Some(v) = get("unclear") {
        match v.as_array() {
            Some(a) => {
                intent.unclear = a
                    .iter()
                    .filter_map(Value::as_str)
                    .map(|s| clean(s, 200))
                    .filter(|s| !s.is_empty())
                    .take(10)
                    .collect();
            }
            None => reject("unclear", "Liste erwartet"),
        }
    }
    out.intent = intent;
    Ok(out)
}
