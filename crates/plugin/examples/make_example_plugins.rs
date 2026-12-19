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
    write_with(out, id, name, kind, description, wat, serde_json::json!({}));
}

/// Wie `write`, mit zusätzlichen Feldern des Manifests (`permissions.planning`, `calculator`).
fn write_with(out: &Path, id: &str, name: &str, kind: &str, description: &str, wat: &str, extra: serde_json::Value) {
    let dir = out.join(id);
    std::fs::create_dir_all(&dir).unwrap();
    let wasm = wat::parse_str(wat).unwrap();
    std::fs::write(dir.join("plugin.wasm"), &wasm).unwrap();
    let sha: String = Sha256::digest(&wasm).iter().map(|b| format!("{b:02x}")).collect();
    let mut manifest = serde_json::json!({
        "schemaVersion": 1, "id": id, "name": name, "version": "1.0.0", "apiVersion": 1, "kind": kind,
        "description": description, "author": "PhotoPlanner Pro (Beispiel)", "licence": "UNLICENSED",
        "permissions": { "network": [] }, "wasm": "plugin.wasm", "wasmSha256": sha
    });
    for (k, v) in extra.as_object().unwrap() {
        if k == "planning" {
            manifest["permissions"]["planning"] = v.clone();
        } else {
            manifest[k] = v.clone();
        }
    }
    std::fs::write(
        dir.join("plugin.json"),
        serde_json::to_string_pretty(&manifest).unwrap() + "\n",
    )
    .unwrap();
}

/// Rechner-Beispiel: liest die Eingabe `n` aus der Anfrage (Dezimalzahl), antwortet mit n² (drei Nachkommastellen) und
/// meldet, ob die Anfrage Planungswerte (`"context":{`) enthielt. Zeigt, dass ein Plugin nur bekommt, was freigegeben ist.
fn calculator_module() -> String {
    let pre = r#"{"ok":true,"result":{"outputs":[{"key":"square","label":"Quadrat von n","value":"#;
    let mid = r#","unit":"","note":"n zum Quadrat, vom Plugin gerechnet"},{"key":"hasContext","label":"Planungswerte erhalten (1 = ja)","value":"#;
    let suf = r#","unit":""}]}}"#;
    let (n_at, ctx_at, pre_at) = (16usize, 32usize, 64usize);
    let mid_at = pre_at + pre.len();
    let suf_at = mid_at + mid.len();
    let data = format!(
        "(data (i32.const {n_at}) \"{}\") (data (i32.const {ctx_at}) \"{}\") (data (i32.const {pre_at}) \"{}\") (data (i32.const {mid_at}) \"{}\") (data (i32.const {suf_at}) \"{}\")",
        escape(br#""n":"#),
        escape(br#""context":{"#),
        escape(pre.as_bytes()),
        escape(mid.as_bytes()),
        escape(suf.as_bytes()),
    );
    let helpers = r#"
  (func $find (param $h i32) (param $hl i32) (param $n i32) (param $nl i32) (result i32)
    (local $i i32) (local $j i32)
    (block $done
      (loop $outer
        (br_if $done (i32.gt_s (i32.add (local.get $i) (local.get $nl)) (local.get $hl)))
        (local.set $j (i32.const 0))
        (block $mismatch
          (loop $inner
            (br_if $mismatch (i32.ne
              (i32.load8_u (i32.add (local.get $h) (i32.add (local.get $i) (local.get $j))))
              (i32.load8_u (i32.add (local.get $n) (local.get $j)))))
            (local.set $j (i32.add (local.get $j) (i32.const 1)))
            (br_if $inner (i32.lt_s (local.get $j) (local.get $nl))))
          (return (local.get $i)))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br $outer)))
    (i32.const -1))
  (func $parse (param $p i32) (result f64)
    (local $v f64) (local $scale f64) (local $c i32)
    (local.set $scale (f64.const 1))
    (block $intdone
      (loop $int
        (local.set $c (i32.load8_u (local.get $p)))
        (br_if $intdone (i32.or (i32.lt_u (local.get $c) (i32.const 48)) (i32.gt_u (local.get $c) (i32.const 57))))
        (local.set $v (f64.add (f64.mul (local.get $v) (f64.const 10)) (f64.convert_i32_u (i32.sub (local.get $c) (i32.const 48)))))
        (local.set $p (i32.add (local.get $p) (i32.const 1)))
        (br $int)))
    (if (i32.eq (i32.load8_u (local.get $p)) (i32.const 46))
      (then
        (local.set $p (i32.add (local.get $p) (i32.const 1)))
        (block $fracdone
          (loop $frac
            (local.set $c (i32.load8_u (local.get $p)))
            (br_if $fracdone (i32.or (i32.lt_u (local.get $c) (i32.const 48)) (i32.gt_u (local.get $c) (i32.const 57))))
            (local.set $scale (f64.div (local.get $scale) (f64.const 10)))
            (local.set $v (f64.add (local.get $v) (f64.mul (local.get $scale) (f64.convert_i32_u (i32.sub (local.get $c) (i32.const 48))))))
            (local.set $p (i32.add (local.get $p) (i32.const 1)))
            (br $frac)))))
    (local.get $v))
  (func $put (param $dst i32) (param $src i32) (param $len i32) (result i32)
    (memory.copy (local.get $dst) (local.get $src) (local.get $len))
    (i32.add (local.get $dst) (local.get $len)))
  (func $int (param $dst i32) (param $v i64) (result i32)
    (local $d i64) (local $started i32)
    (local.set $d (i64.const 1000000000000))
    (block $end
      (loop $l
        (if (i32.or (local.get $started) (i32.or (i64.ge_u (local.get $v) (local.get $d)) (i64.eq (local.get $d) (i64.const 1))))
          (then
            (i32.store8 (local.get $dst) (i32.add (i32.const 48) (i32.wrap_i64 (i64.div_u (local.get $v) (local.get $d)))))
            (local.set $dst (i32.add (local.get $dst) (i32.const 1)))
            (local.set $v (i64.rem_u (local.get $v) (local.get $d)))
            (local.set $started (i32.const 1))))
        (br_if $end (i64.eq (local.get $d) (i64.const 1)))
        (local.set $d (i64.div_u (local.get $d) (i64.const 10)))
        (br $l)))
    (local.get $dst))
  (func $num3 (param $dst i32) (param $x i64) (result i32)
    (local.set $dst (call $int (local.get $dst) (i64.div_u (local.get $x) (i64.const 1000))))
    (i32.store8 (local.get $dst) (i32.const 46))
    (local.set $dst (i32.add (local.get $dst) (i32.const 1)))
    (local.set $x (i64.rem_u (local.get $x) (i64.const 1000)))
    (i32.store8 (local.get $dst) (i32.add (i32.const 48) (i32.wrap_i64 (i64.div_u (local.get $x) (i64.const 100)))))
    (i32.store8 (i32.add (local.get $dst) (i32.const 1)) (i32.add (i32.const 48) (i32.wrap_i64 (i64.rem_u (i64.div_u (local.get $x) (i64.const 10)) (i64.const 10)))))
    (i32.store8 (i32.add (local.get $dst) (i32.const 2)) (i32.add (i32.const 48) (i32.wrap_i64 (i64.rem_u (local.get $x) (i64.const 10)))))
    (i32.add (local.get $dst) (i32.const 3)))
"#;
    let body = format!(
        r#"(local $i i32) (local $n f64) (local $o i32)
    (local.set $i (call $find (local.get $ptr) (local.get $len) (i32.const {n_at}) (i32.const 4)))
    (if (i32.ge_s (local.get $i) (i32.const 0))
      (then (local.set $n (call $parse (i32.add (local.get $ptr) (i32.add (local.get $i) (i32.const 4)))))))
    (local.set $o (call $put (i32.const 1024) (i32.const {pre_at}) (i32.const {})))
    (local.set $o (call $num3 (local.get $o)
      (i64.trunc_f64_u (f64.nearest (f64.mul (f64.mul (local.get $n) (local.get $n)) (f64.const 1000))))))
    (local.set $o (call $put (local.get $o) (i32.const {mid_at}) (i32.const {})))
    (local.set $o (call $int (local.get $o)
      (i64.extend_i32_u (i32.ge_s (call $find (local.get $ptr) (local.get $len) (i32.const {ctx_at}) (i32.const 11)) (i32.const 0)))))
    (local.set $o (call $put (local.get $o) (i32.const {suf_at}) (i32.const {})))
    (i64.or (i64.shl (i64.const 1024) (i64.const 32)) (i64.extend_i32_u (i32.sub (local.get $o) (i32.const 1024))))"#,
        pre.len(),
        mid.len(),
        suf.len()
    );
    module(&format!("{data} {helpers}"), &body)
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

    let map = r#"{"ok":true,"result":{"features":[
{"id":"ex-grindelwald","name":"Grindelwald (Beispiel)","kind":"Ort","geometry":{"type":"point","latitudeDeg":46.6244,"longitudeDeg":8.0411},"note":"Festes Beispiel, kein echter Kartendienst"},
{"id":"ex-weg","name":"Beispielweg Grindelwald - Kleine Scheidegg","kind":"Weg","geometry":{"type":"line","points":[[46.6244,8.0411],[46.6150,8.0300],[46.6080,8.0180],[46.5850,8.0200]]}},
{"id":"ex-feld","name":"Beispielgebiet Eigernordwand","kind":"Gebiet","geometry":{"type":"area","points":[[46.5900,8.0000],[46.5900,8.0150],[46.5780,8.0150],[46.5780,8.0000]]}}]}}"#
        .replace('\n', "");
    write(
        out,
        "beispiel.karte",
        "Beispiel-Karte",
        "map",
        "Liefert immer dieselben Objekte rund um Grindelwald (ein Ort, ein Weg, ein Gebiet), unabhängig vom Kartenausschnitt.",
        &fixed(&map),
    );

    write_with(
        out,
        "beispiel.rechner",
        "Beispiel-Rechner",
        "calculator",
        "Quadriert die Eingabe n und meldet, ob es Planungswerte (Standort, Zeit, Ziel) bekommen hat. Fragt Planungswerte an, bekommt sie aber nur nach Ihrer Freigabe.",
        &calculator_module(),
        serde_json::json!({
            "planning": true,
            "calculator": { "inputs": [
                { "key": "n", "label": "Zahl n", "unit": "", "default": 3.0, "min": 0.0, "max": 1000.0 }
            ] }
        }),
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
