//! Erzeugt die Beispiel-Plugins für Handtest und Entwickler: `cargo run -p pp-plugin --example make_example_plugins -- <Zielordner>`.
//! Jedes Plugin liegt in einem eigenen Ordner mit `plugin.json` und `plugin.wasm`. Die Module sind von Hand geschriebenes
//! WebAssembly (Textformat) und zeigen die Schnittstelle Version 1 in ihrer kleinsten Form.
#![allow(missing_docs, clippy::unwrap_used)]

use sha2::{Digest, Sha256};
use std::path::Path;

const RESPONSE_AT: usize = 16;

fn escape(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("\\{b:02x}")).collect()
}

/// Modul, dessen `pp_call` `body` ausführt (Ergebnis: Zeiger/Länge der Antwort als i64).
fn module(data: &str, body: &str) -> String {
    format!(
        r#"(module
  (memory (export "memory") 2)
  (global $heap (mut i32) (i32.const 8192))
  ;; Speicher für die Anfrage; ein einfacher Zeigerzähler genügt, weil jeder Aufruf eine frische Instanz bekommt.
  (func (export "alloc") (param $n i32) (result i32) (local $p i32)
    (local.set $p (global.get $heap))
    (global.set $heap (i32.add (global.get $heap) (local.get $n)))
    (local.get $p))
  (func (export "pp_api_version") (result i32) (i32.const 1))
  (func (export "pp_call") (param $ptr i32) (param $len i32) (result i64) {body})
  {data})"#
    )
}

/// Plugin, das immer dieselbe Antwort gibt.
fn fixed(response: &str) -> String {
    module(
        &format!("(data (i32.const {RESPONSE_AT}) \"{}\")", escape(response.as_bytes())),
        &format!("(i64.const {})", ((RESPONSE_AT as i64) << 32) | response.len() as i64),
    )
}

fn write(out: &Path, id: &str, name: &str, kind: &str, description: &str, wat: &str) {
    let dir = out.join(id);
    std::fs::create_dir_all(&dir).unwrap();
    let wasm = wat::parse_str(wat).unwrap();
    std::fs::write(dir.join("plugin.wasm"), &wasm).unwrap();
    let sha: String = Sha256::digest(&wasm).iter().map(|b| format!("{b:02x}")).collect();
    let manifest = serde_json::json!({
        "schemaVersion": 1, "id": id, "name": name, "version": "1.0.0", "apiVersion": 1, "kind": kind,
        "description": description, "author": "PhotoPlanner Pro (Beispiel)", "licence": "UNLICENSED",
        "permissions": { "network": [] }, "wasm": "plugin.wasm", "wasmSha256": sha
    });
    std::fs::write(
        dir.join("plugin.json"),
        serde_json::to_string_pretty(&manifest).unwrap() + "\n",
    )
    .unwrap();
}

fn main() {
    let out = std::env::args().nth(1).expect("Zielordner angeben");
    let out = Path::new(&out);

    let catalog = r#"{"ok":true,"result":{"objects":[
{"id":"ex-m31","name":"Andromedagalaxie (Beispiel)","kind":"G","raDeg":10.6847,"decDeg":41.2689,"vmag":3.4,"sizeArcmin":178.0,"note":"Festes Beispiel, kein echter Katalog"},
{"id":"ex-m42","name":"Orionnebel (Beispiel)","kind":"HII","raDeg":83.8221,"decDeg":-5.3911,"vmag":4.0,"sizeArcmin":85.0},
{"id":"ex-m45","name":"Plejaden (Beispiel)","kind":"OCl","raDeg":56.75,"decDeg":24.1167,"vmag":1.6,"sizeArcmin":110.0}]}}"#
        .replace('\n', "");
    write(
        out,
        "beispiel.katalog",
        "Beispiel-Katalog",
        "catalog",
        "Liefert immer dieselben drei Objekte (Andromedagalaxie, Orionnebel, Plejaden), unabhängig vom Suchtext.",
        &fixed(&catalog),
    );

    let weather =
        r#"{"ok":true,"result":{"model":"Beispielmodell","issuedUnix":1797638400,"validToUnix":1797897600,"points":[
{"timeUnix":1797638400,"temperatureC":-2.5,"cloudCoverPct":20.0,"precipitationMm":0.0,"windSpeedMs":3.0},
{"timeUnix":1797724800,"temperatureC":-1.0,"cloudCoverPct":65.0,"precipitationMm":0.4,"windSpeedMs":5.5},
{"timeUnix":1797811200,"cloudCoverPct":90.0}]}}"#
            .replace('\n', "");
    write(
        out,
        "beispiel.wetter",
        "Beispiel-Wetter",
        "weather",
        "Liefert eine feste Prognose vom 19. bis 22. Dezember 2026 (3 Punkte, der letzte nur mit Bewölkung).",
        &fixed(&weather),
    );

    write(
        out,
        "fehler.absturz",
        "Fehlerbeispiel: Absturz",
        "catalog",
        "Stürzt bei jedem Aufruf ab. Zeigt, dass die App das abfängt und nichts verändert.",
        &module("", "unreachable"),
    );
    write(
        out,
        "fehler.endlos",
        "Fehlerbeispiel: Endlosschleife",
        "catalog",
        "Rechnet ohne Ende. Zeigt die Begrenzung der Rechenzeit.",
        &module("", "(loop $l (br $l)) (i64.const 0)"),
    );
    write(
        out,
        "fehler.unsinn",
        "Fehlerbeispiel: Unsinnswerte",
        "catalog",
        "Liefert eine Rektaszension von 999°. Zeigt, dass die App ungültige Werte abweist.",
        &fixed(
            r#"{"ok":true,"result":{"objects":[{"id":"x","name":"Unsinn","kind":"G","raDeg":999.0,"decDeg":0.0}]}}"#,
        ),
    );
}
