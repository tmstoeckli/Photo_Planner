//! KI-Assistent (SRCH-005 «Natürlichsprachliche Planung», AI-001 «Hybrid-KI»; P5 Etappe 7, ADR-0042).
//!
//! Die KI **übersetzt einen Wunsch in Worten in Suchfilter** (Körper, Zeitraum, Komposition, Mondphase, Sonnenstand,
//! Entfernung, Ergebnisse); **gerechnet wird ausschliesslich von der deterministischen Suche**. Die Antwort der KI ist
//! Text eines Modells und wird nie ungeprüft verwendet: Sie muss ein JSON-Objekt aus der vereinbarten Liste von Feldern
//! sein; jedes Feld wird auf Form und Wertebereich geprüft, ungültige oder fremde Felder werden verworfen und
//! ausgewiesen (`rejected`, `ignored`), was die KI nicht deuten konnte, steht in `unclear`. Winkel, Positionen oder
//! Ereigniszeiten kann die KI hier gar nicht liefern.
//!
//! Das Modell läuft lokal: Der Modellserver (OpenAI-kompatible Schnittstelle, z. B. Ollama oder LM Studio) muss auf
//! dem eigenen Rechner (`127.0.0.1`, `localhost`, `[::1]`) antworten; jede andere Adresse weist [`Endpoint::parse`] ab.
//! Dieses Crate öffnet selbst keine Verbindung: Das macht ein vom Aufrufer übergebener [`Transport`].

mod intent;
mod prompt;

pub use intent::{interpret_reply, Body, Composition, Interpretation, Mode, SearchIntent, SunRange};
pub use prompt::{chat_request, InterpretRequest, MAX_TEXT_CHARS};

use serde_json::Value;

/// Fehler mit stabilem Code (siehe `docs/fehlercodes.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiError {
    /// Adresse des Modellservers ist nicht lokal oder ungültig.
    Endpoint(String),
    /// Modellserver nicht erreichbar oder antwortet mit einem Fehler.
    Unreachable(String),
    /// Antwort der KI hat nicht die vereinbarte Form.
    Response(String),
    /// Eingabe ungültig (leer, zu lang).
    Input(String),
}

impl AiError {
    /// Stabiler Fehlercode.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Endpoint(_) => "E_AI_ENDPOINT",
            Self::Unreachable(_) => "E_AI_UNREACHABLE",
            Self::Response(_) => "E_AI_RESPONSE",
            Self::Input(_) => "E_AI_INPUT",
        }
    }
}

impl std::fmt::Display for AiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Endpoint(m) | Self::Unreachable(m) | Self::Response(m) | Self::Input(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for AiError {}

/// Ergebnis der Funktionen dieses Crates.
pub type AiResult<T> = Result<T, AiError>;

/// Verbindung zum Modellserver (vom Aufrufer bereitgestellt, mit Zeit- und Grössenlimit).
pub trait Transport {
    /// GET; Antwortkörper.
    fn get(&self, url: &str) -> Result<Vec<u8>, String>;
    /// POST mit JSON-Körper; Antwortkörper.
    fn post_json(&self, url: &str, body: &[u8]) -> Result<Vec<u8>, String>;
}

/// Geprüfte Adresse eines lokalen Modellservers (`http://127.0.0.1:11434`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    base: String,
}

impl Endpoint {
    /// Prüft die Adresse: nur `http://`, nur der eigene Rechner, optional ein Port, kein Pfad, keine Zugangsdaten.
    pub fn parse(text: &str) -> AiResult<Self> {
        let bad = |m: &str| {
            AiError::Endpoint(format!(
                "Adresse des Modellservers «{}»: {m}",
                text.chars().take(80).collect::<String>()
            ))
        };
        let t = text.trim().trim_end_matches('/');
        let rest = t
            .strip_prefix("http://")
            .ok_or_else(|| bad("nur «http://» zum eigenen Rechner ist erlaubt"))?;
        if rest.is_empty() || rest.contains(['/', '?', '#', '@', ' ']) {
            return Err(bad(
                "ohne Pfad, Zugangsdaten und Leerzeichen angeben (z. B. http://127.0.0.1:11434)",
            ));
        }
        let (host, port) = match rest.rsplit_once(':') {
            Some((h, p)) if !h.ends_with(':') || h.starts_with('[') => (h, Some(p)),
            _ => (rest, None),
        };
        if !matches!(host, "127.0.0.1" | "localhost" | "[::1]") {
            return Err(bad(
                "nur der eigene Rechner ist erlaubt (127.0.0.1, localhost oder [::1])",
            ));
        }
        if let Some(p) = port {
            if p.parse::<u16>().map_or(true, |n| n == 0) {
                return Err(bad("ungültiger Port"));
            }
        }
        Ok(Self { base: t.to_string() })
    }

    /// Basisadresse ohne Schrägstrich am Ende.
    pub fn base(&self) -> &str {
        &self.base
    }
}

/// Höchste Zahl angezeigter Modelle.
pub const MAX_MODELS: usize = 100;

/// Namen der Modelle, die der Server anbietet (`GET /v1/models`).
pub fn list_models(transport: &dyn Transport, endpoint: &Endpoint) -> AiResult<Vec<String>> {
    let body = transport
        .get(&format!("{}/v1/models", endpoint.base()))
        .map_err(|e| AiError::Unreachable(format!("Der Modellserver antwortet nicht: {e}")))?;
    let v: Value = serde_json::from_slice(&body)
        .map_err(|_| AiError::Response("Der Modellserver liefert keine lesbare Modellliste".into()))?;
    let data = v
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| AiError::Response("Die Modellliste hat nicht die erwartete Form".into()))?;
    let mut names: Vec<String> = data
        .iter()
        .filter_map(|m| m.get("id").and_then(Value::as_str))
        .filter(|n| !n.is_empty() && n.chars().count() <= 120 && !n.chars().any(char::is_control))
        .map(str::to_string)
        .take(MAX_MODELS)
        .collect();
    names.sort();
    names.dedup();
    Ok(names)
}

/// Übersetzt einen Wunsch in Suchfilter: fragt das Modell und prüft seine Antwort.
pub fn interpret(
    transport: &dyn Transport,
    endpoint: &Endpoint,
    request: &InterpretRequest,
) -> AiResult<Interpretation> {
    let body = chat_request(request)?;
    let reply = transport
        .post_json(&format!("{}/v1/chat/completions", endpoint.base()), &body)
        .map_err(|e| AiError::Unreachable(format!("Der Modellserver antwortet nicht: {e}")))?;
    let v: Value = serde_json::from_slice(&reply)
        .map_err(|_| AiError::Response("Die Antwort des Modellservers ist kein gültiges JSON".into()))?;
    if let Some(err) = v.get("error") {
        let text = err
            .get("message")
            .and_then(Value::as_str)
            .or_else(|| err.as_str())
            .unwrap_or("unbekannter Fehler");
        return Err(AiError::Unreachable(format!(
            "Der Modellserver meldet: {}",
            text.chars().filter(|c| !c.is_control()).take(200).collect::<String>()
        )));
    }
    let content = v
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .ok_or_else(|| AiError::Response("Die Antwort des Modellservers enthält keinen Text".into()))?;
    let mut out = interpret_reply(content)?;
    out.model = request.model.clone();
    Ok(out)
}
