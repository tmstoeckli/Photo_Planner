//! KI-Assistent (SRCH-005, AI-001; P5 Etappe 7, ADR-0042): Verbindung zum lokalen Modellserver. Die Prüfungen liegen in `pp_ai`;
//! hier nur die Netzverbindung zum eigenen Rechner und die Umsetzung der Fehler. Es geht nur der Wunsch, das heutige Datum und die
//! Namen der Ziele an den Server; nie ein Projekt, Standort oder Foto. Aufruf nur auf Knopfdruck.

use crate::{CmdResult, CommandError};
use pp_ai::{AiError, Endpoint, InterpretRequest, Interpretation, Transport};
use std::io::Read;
use std::time::Duration;

impl From<AiError> for CommandError {
    fn from(e: AiError) -> Self {
        CommandError::new(e.code(), e.to_string())
    }
}

/// Grösste Antwort des Modellservers.
const MAX_REPLY_BYTES: u64 = 1024 * 1024;

/// HTTP zum eigenen Rechner, ohne Weiterleitungen (die Adresse ist vorher als lokal geprüft).
struct LocalTransport;

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(3))
        // Lokale Modelle brauchen beim ersten Mal oft lange (Laden ins Speicher).
        .timeout(Duration::from_secs(180))
        .redirects(0)
        .user_agent("PhotoPlannerPro-KI")
        .build()
}

fn read(response: ureq::Response) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    response
        .into_reader()
        .take(MAX_REPLY_BYTES + 1)
        .read_to_end(&mut body)
        .map_err(|e| e.to_string())?;
    if body.len() as u64 > MAX_REPLY_BYTES {
        return Err("Antwort zu gross".into());
    }
    Ok(body)
}

/// Fehlertext mit dem Körper der Antwort, damit «Modell nicht gefunden» sichtbar bleibt.
fn describe(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(code, r) => {
            let body = r.into_string().unwrap_or_default();
            format!(
                "HTTP {code} {}",
                body.chars().filter(|c| !c.is_control()).take(200).collect::<String>()
            )
        }
        other => other.to_string(),
    }
}

impl Transport for LocalTransport {
    fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        read(agent().get(url).call().map_err(describe)?)
    }

    fn post_json(&self, url: &str, body: &[u8]) -> Result<Vec<u8>, String> {
        read(
            agent()
                .post(url)
                .set("Content-Type", "application/json")
                .send_bytes(body)
                .map_err(describe)?,
        )
    }
}

/// Namen der Modelle des lokalen Servers.
#[tauri::command]
pub async fn ai_list_models(endpoint: String) -> CmdResult<Vec<String>> {
    let endpoint = Endpoint::parse(&endpoint)?;
    tauri::async_runtime::spawn_blocking(move || Ok(pp_ai::list_models(&LocalTransport, &endpoint)?))
        .await
        .map_err(|e| CommandError::new("E_INTERNAL", e.to_string()))?
}

/// Übersetzt einen Wunsch in Suchfilter (die Antwort der KI wird geprüft; gerechnet wird nicht).
#[tauri::command]
pub async fn ai_interpret_search(
    endpoint: String,
    model: String,
    text: String,
    today: String,
    target_labels: Vec<String>,
) -> CmdResult<Interpretation> {
    let endpoint = Endpoint::parse(&endpoint)?;
    let request = InterpretRequest {
        model,
        text,
        today,
        target_labels,
    };
    tauri::async_runtime::spawn_blocking(move || Ok(pp_ai::interpret(&LocalTransport, &endpoint, &request)?))
        .await
        .map_err(|e| CommandError::new("E_INTERNAL", e.to_string()))?
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    /// Mini-Server auf dem eigenen Rechner: beantwortet `requests` Anfragen der Reihe nach und liefert die Anfragezeilen zurück.
    fn serve(replies: Vec<(u16, String)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let handle = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for (status, body) in replies {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                seen.push(line.trim().to_string());
                let mut length = 0usize;
                loop {
                    let mut h = String::new();
                    reader.read_line(&mut h).unwrap();
                    if h.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = h.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = v.trim().parse().unwrap();
                    }
                }
                let mut payload = vec![0u8; length];
                std::io::Read::read_exact(&mut reader, &mut payload).unwrap();
                write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
            seen
        });
        (url, handle)
    }

    #[test]
    fn real_http_round_trip_to_a_local_server() {
        let chat = serde_json::json!({ "choices": [{ "message": { "content": "{\"body\":\"moon\",\"sunRange\":\"BLUE\",\"azimuthDeg\":12}" } }] });
        let (url, server) = serve(vec![
            (200, r#"{"data":[{"id":"m1"}]}"#.to_string()),
            (200, chat.to_string()),
            (404, r#"{"error":{"message":"model 'x' not found"}}"#.to_string()),
        ]);
        let endpoint = Endpoint::parse(&url).unwrap();
        assert_eq!(pp_ai::list_models(&LocalTransport, &endpoint).unwrap(), ["m1"]);
        let request = InterpretRequest {
            model: "m1".into(),
            text: "Vollmond".into(),
            today: "2026-12-19".into(),
            target_labels: vec!["Eiger".into()],
        };
        let out = pp_ai::interpret(&LocalTransport, &endpoint, &request).unwrap();
        assert_eq!(out.ignored, ["azimuthDeg"]);
        assert_eq!(out.model, "m1");
        let e = pp_ai::interpret(&LocalTransport, &endpoint, &request).unwrap_err();
        assert_eq!(e.code(), "E_AI_UNREACHABLE");
        assert!(e.to_string().contains("not found"), "{e}");
        let seen = server.join().unwrap();
        assert_eq!(seen[0], "GET /v1/models HTTP/1.1");
        assert_eq!(seen[1], "POST /v1/chat/completions HTTP/1.1");
    }

    #[test]
    fn a_server_that_is_not_there_is_reported_not_hung() {
        let port = {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let endpoint = Endpoint::parse(&format!("http://127.0.0.1:{port}")).unwrap();
        let e = pp_ai::list_models(&LocalTransport, &endpoint).unwrap_err();
        assert_eq!(e.code(), "E_AI_UNREACHABLE");
    }
}
