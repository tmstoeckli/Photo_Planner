//! Projektexport als JSON-Datei mit Hülle (`*.ppproj.json`).
//!
//! ```json
//! {
//!   "format": "photoplanner-pro/project-export",
//!   "exportVersion": 1,
//!   "application": "PhotoPlanner Pro",
//!   "applicationVersion": "0.1.0",
//!   "exportedAt": "2026-12-18T10:00:00Z",
//!   "projectSchemaVersion": 1,
//!   "projectId": "…",
//!   "projectTitle": "…",
//!   "sha256": "…",
//!   "project": { … }
//! }
//! ```
//!
//! Die Prüfsumme gilt für die **kanonische Form** des Projekts: JSON ohne Leerraum, Schlüssel nach Unicode-Codepunkten
//! sortiert, Zahlen und Zeichenketten so, wie `serde_json` sie schreibt. Damit bleibt sie gültig, wenn ein Werkzeug
//! nur Einrückung oder Schlüsselreihenfolge ändert, und schlägt an, wenn sich ein Wert ändert. Der Import nimmt auch
//! ein blosses Projektdokument (ohne Hülle) an und sagt, dass dann keine Prüfsumme geprüft werden konnte.
//! Die vollständige Vertragsprüfung und Migration macht danach die Oberfläche (Zod, ADR-0005).

use crate::{parse_utc, ExchangeError, ExchangeResult};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Formatkennung.
pub const FORMAT: &str = "photoplanner-pro/project-export";
/// Version der Hülle.
pub const EXPORT_VERSION: u64 = 1;
/// Programmname in der Hülle.
pub const APPLICATION: &str = "PhotoPlanner Pro";
/// Höchste Schemaversion des Projekts, die diese Programmversion liest (wie `pp_storage::PROJECT_SCHEMA_VERSION`).
pub const PROJECT_SCHEMA_VERSION: u64 = 1;

fn write_canonical(v: &Value, out: &mut String) {
    match v {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push('{');
            for (i, k) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String((*k).clone()).to_string());
                out.push(':');
                write_canonical(&map[k.as_str()], out);
            }
            out.push('}');
        }
        Value::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical(x, out);
            }
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

/// Kanonische Form (siehe Moduldoku).
pub fn canonical(v: &Value) -> String {
    let mut s = String::new();
    write_canonical(v, &mut s);
    s
}

/// SHA-256 der kanonischen Form, hexadezimal (Kleinbuchstaben).
pub fn checksum(project: &Value) -> String {
    let digest = Sha256::digest(canonical(project).as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Angaben der Hülle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportInfo {
    /// Formatkennung.
    pub format: String,
    /// Version der Hülle.
    pub export_version: u64,
    /// Programm.
    pub application: String,
    /// Programmversion beim Export.
    pub application_version: String,
    /// Zeitpunkt des Exports (UTC).
    pub exported_at: String,
    /// Schemaversion des Projekts.
    pub project_schema_version: u64,
    /// Projekt-ID.
    pub project_id: String,
    /// Projekttitel.
    pub project_title: String,
    /// SHA-256 der kanonischen Form.
    pub sha256: String,
}

fn project_header(project: &Value) -> ExchangeResult<(u64, String, String)> {
    let obj = project
        .as_object()
        .ok_or_else(|| ExchangeError::Format("Projekt ist kein JSON-Objekt".into()))?;
    let version = obj
        .get("schemaVersion")
        .and_then(Value::as_u64)
        .filter(|v| *v >= 1)
        .ok_or_else(|| ExchangeError::Format("Projekt ohne gültige schemaVersion".into()))?;
    let id = obj
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| ExchangeError::Format("Projekt ohne id".into()))?;
    let title = obj.get("title").and_then(Value::as_str).unwrap_or("");
    Ok((version, id.to_string(), title.to_string()))
}

/// Schreibt die Exportdatei (eingerückt; das Projekt in kanonischer Schlüsselreihenfolge).
pub fn wrap(project_json: &str, application_version: &str, exported_at: &str) -> ExchangeResult<(String, ExportInfo)> {
    let project: Value =
        serde_json::from_str(project_json).map_err(|e| ExchangeError::InvalidInput(format!("Projekt-JSON: {e}")))?;
    let (version, id, title) = project_header(&project).map_err(|e| ExchangeError::InvalidInput(e.to_string()))?;
    if version > PROJECT_SCHEMA_VERSION {
        return Err(ExchangeError::InvalidInput(format!(
            "Schemaversion {version} unbekannt"
        )));
    }
    let exported_at = parse_utc(exported_at, "Exportzeit")?
        .format("%Y-%m-%dT%H:%M:%SZ")
        .to_string();
    let info = ExportInfo {
        format: FORMAT.into(),
        export_version: EXPORT_VERSION,
        application: APPLICATION.into(),
        application_version: application_version.into(),
        exported_at,
        project_schema_version: version,
        project_id: id,
        project_title: title,
        sha256: checksum(&project),
    };
    // Hülle in fester Reihenfolge, Projekt mit sortierten Schlüsseln (über die kanonische Form).
    let sorted: Value = serde_json::from_str(&canonical(&project))
        .map_err(|e| ExchangeError::InvalidInput(format!("Projekt-JSON: {e}")))?;
    let pretty_project = to_pretty_sorted(&sorted, 1);
    let head = serde_json::to_value(&info).map_err(|e| ExchangeError::InvalidInput(e.to_string()))?;
    let mut s = String::from("{\n");
    for key in [
        "format",
        "exportVersion",
        "application",
        "applicationVersion",
        "exportedAt",
        "projectSchemaVersion",
        "projectId",
        "projectTitle",
        "sha256",
    ] {
        s.push_str(&format!("  \"{key}\": {},\n", head[key]));
    }
    s.push_str(&format!("  \"project\": {pretty_project}\n}}\n"));
    Ok((s, info))
}

fn to_pretty_sorted(v: &Value, depth: usize) -> String {
    let pad = "  ".repeat(depth + 1);
    let end = "  ".repeat(depth);
    match v {
        Value::Object(map) if !map.is_empty() => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let items: Vec<String> = keys
                .iter()
                .map(|k| {
                    format!(
                        "{pad}{}: {}",
                        Value::String((*k).clone()),
                        to_pretty_sorted(&map[k.as_str()], depth + 1)
                    )
                })
                .collect();
            format!("{{\n{}\n{end}}}", items.join(",\n"))
        }
        Value::Array(a) if !a.is_empty() => {
            let items: Vec<String> = a
                .iter()
                .map(|x| format!("{pad}{}", to_pretty_sorted(x, depth + 1)))
                .collect();
            format!("[\n{}\n{end}]", items.join(",\n"))
        }
        other => other.to_string(),
    }
}

/// Ergebnis des Lesens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnwrappedProject {
    /// Projektdokument (kanonische Form) zur Vertragsprüfung in der Oberfläche.
    pub project_json: String,
    /// Angaben der Hülle; `None` bei einem blossen Projektdokument.
    pub info: Option<ExportInfo>,
    /// Hinweise.
    pub notes: Vec<String>,
}

/// Liest eine Exportdatei oder ein blosses Projektdokument und prüft Format, Version und Prüfsumme.
pub fn unwrap(text: &str) -> ExchangeResult<UnwrappedProject> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let doc: Value = serde_json::from_str(text).map_err(|e| ExchangeError::Format(format!("kein JSON: {e}")))?;
    let obj = doc
        .as_object()
        .ok_or_else(|| ExchangeError::Format("kein JSON-Objekt".into()))?;
    let mut notes = Vec::new();
    let (project, info) = match obj.get("format") {
        None if obj.contains_key("schemaVersion") => {
            notes.push("Projektdokument ohne Exporthülle: keine Prüfsumme vorhanden, nichts geprüft.".into());
            (doc.clone(), None)
        }
        Some(Value::String(f)) if f == FORMAT => {
            let version = obj
                .get("exportVersion")
                .and_then(Value::as_u64)
                .ok_or_else(|| ExchangeError::Format("exportVersion fehlt".into()))?;
            if version > EXPORT_VERSION {
                return Err(ExchangeError::NewerVersion {
                    found: version,
                    supported: EXPORT_VERSION,
                });
            }
            let project = obj
                .get("project")
                .cloned()
                .ok_or_else(|| ExchangeError::Format("Hülle ohne project".into()))?;
            let expected = obj
                .get("sha256")
                .and_then(Value::as_str)
                .ok_or_else(|| ExchangeError::Format("Hülle ohne sha256".into()))?
                .to_ascii_lowercase();
            let actual = checksum(&project);
            if expected != actual {
                return Err(ExchangeError::Checksum { expected, actual });
            }
            let (pv, id, title) = project_header(&project)?;
            let s = |k: &str| obj.get(k).and_then(Value::as_str).unwrap_or("").to_string();
            let info = ExportInfo {
                format: FORMAT.into(),
                export_version: version,
                application: s("application"),
                application_version: s("applicationVersion"),
                exported_at: s("exportedAt"),
                project_schema_version: pv,
                project_id: id,
                project_title: title,
                sha256: actual,
            };
            (project, Some(info))
        }
        Some(other) => return Err(ExchangeError::Format(format!("unbekanntes Format {other}"))),
        None => return Err(ExchangeError::Format("weder Projektexport noch Projektdokument".into())),
    };
    let (pv, _, _) = project_header(&project)?;
    if pv > PROJECT_SCHEMA_VERSION {
        return Err(ExchangeError::NewerVersion {
            found: pv,
            supported: PROJECT_SCHEMA_VERSION,
        });
    }
    Ok(UnwrappedProject {
        project_json: canonical(&project),
        info,
        notes,
    })
}

/// Pfade der Fotodateien im Projekt (`sessions[].photos[].path` und `photoOverlay.path`).
pub fn photo_paths(project_json: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<Value>(project_json) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(path) = v.pointer("/photoOverlay/path").and_then(Value::as_str) {
        out.push(path.to_string());
    }
    for s in v.get("sessions").and_then(Value::as_array).into_iter().flatten() {
        for p in s.get("photos").and_then(Value::as_array).into_iter().flatten() {
            if let Some(path) = p.get("path").and_then(Value::as_str) {
                out.push(path.to_string());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn project() -> String {
        json!({
            "schemaVersion": 1,
            "id": "8d0a4a43-5d2f-4c1e-9a52-1d8c2a0c0e11",
            "title": "Mond «über» dem Eiger",
            "tags": ["a", "b"],
            "observers": [{"latitudeDeg": 46.9188, "longitudeDeg": 7.4396, "x": 1e-7, "y": -0.0}],
            "sessions": [{"photos": [{"path": "C:\\Fotos\\a.jpg"}]}]
        })
        .to_string()
    }

    #[test]
    fn round_trip_keeps_the_project() {
        let (text, info) = wrap(&project(), "0.1.0", "2026-12-18T10:00:00Z").expect("ok");
        assert!(text.starts_with("{\n  \"format\": \"photoplanner-pro/project-export\",\n"));
        let back = unwrap(&text).expect("lesbar");
        assert_eq!(back.info.as_ref().map(|i| i.sha256.clone()), Some(info.sha256.clone()));
        let a: Value = serde_json::from_str(&project()).expect("json");
        let b: Value = serde_json::from_str(&back.project_json).expect("json");
        assert_eq!(a, b);
        assert_eq!(canonical(&a), back.project_json);
        assert_eq!(photo_paths(&back.project_json), vec!["C:\\Fotos\\a.jpg".to_string()]);
        assert_eq!(
            photo_paths(r#"{"photoOverlay":{"path":"D:/o.jpg"}}"#),
            vec!["D:/o.jpg".to_string()]
        );
    }

    #[test]
    fn detects_changed_values_but_not_formatting() {
        let (text, _) = wrap(&project(), "0.1.0", "2026-12-18T10:00:00Z").expect("ok");
        let reformatted: Value = serde_json::from_str(&text).expect("json");
        assert!(unwrap(&serde_json::to_string(&reformatted).expect("json")).is_ok());
        let changed = text.replace("46.9188", "46.9189");
        match unwrap(&changed) {
            Err(e @ ExchangeError::Checksum { .. }) => assert_eq!(e.code(), "E_EXCHANGE_CHECKSUM"),
            other => panic!("erwartet Prüfsummenfehler: {other:?}"),
        }
    }

    #[test]
    fn accepts_bare_documents_and_rejects_newer_versions() {
        let bare = unwrap(&project()).expect("lesbar");
        assert!(bare.info.is_none() && !bare.notes.is_empty());
        let newer = project().replace("\"schemaVersion\":1", "\"schemaVersion\":2");
        assert!(matches!(
            unwrap(&newer),
            Err(ExchangeError::NewerVersion { found: 2, .. })
        ));
        let (text, _) = wrap(&project(), "0.1.0", "2026-12-18T10:00:00Z").expect("ok");
        let future = text.replace("\"exportVersion\": 1", "\"exportVersion\": 7");
        assert!(matches!(
            unwrap(&future),
            Err(ExchangeError::NewerVersion { found: 7, .. })
        ));
        assert!(unwrap("[1,2]").is_err());
        assert!(unwrap("{\"format\":\"x\"}").is_err());
    }

    #[test]
    fn checksum_matches_a_known_vector() {
        // SHA-256 von «{}» (kanonisch) – Prüfwert unabhängig berechnet (sha256sum).
        assert_eq!(
            checksum(&json!({})),
            "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"
        );
    }
}
