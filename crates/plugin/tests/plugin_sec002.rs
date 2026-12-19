//! SEC-002 Plugins (P5 Etappe 3, ADR-0039). Abnahme: «Fehlerhaftes Plugin beschädigt kein Projekt».
//! Die Testmodule sind WebAssembly im Textformat; sie verhalten sich wie gute und böse Plugins.
#![allow(missing_docs, clippy::unwrap_used)]

use pp_plugin::manifest::{Kind, Manifest, Permissions};
use pp_plugin::provider::Provider;
use pp_plugin::sandbox::{Fetcher, NoNetwork, Sandbox};
use pp_plugin::store::PluginStore;
use pp_plugin::PluginError;
use pp_storage::ProjectStore;
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::{Arc, Mutex};

const RESPONSE_AT: usize = 16;

fn escape(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("\\{b:02x}")).collect()
}

/// Rahmen: Speicher, Bump-Speicherverwaltung, Schnittstellenversion; `body` ist der Rumpf von `pp_call` (Ergebnis i64).
fn module(extra: &str, version: i32, memory_pages: u32, data: &str, body: &str) -> String {
    format!(
        r#"(module
  {extra}
  (memory (export "memory") {memory_pages})
  (global $heap (mut i32) (i32.const 8192))
  (func (export "alloc") (param $n i32) (result i32) (local $p i32)
    (local.set $p (global.get $heap))
    (global.set $heap (i32.add (global.get $heap) (local.get $n)))
    (local.get $p))
  (func (export "pp_api_version") (result i32) (i32.const {version}))
  (func (export "pp_call") (param $ptr i32) (param $len i32) (result i64) {body})
  {data})"#
    )
}

fn packed(ptr: usize, len: usize) -> i64 {
    ((ptr as i64) << 32) | len as i64
}

/// Plugin, das immer `response` antwortet.
fn fixed(response: &str) -> String {
    module(
        "",
        1,
        2,
        &format!("(data (i32.const {RESPONSE_AT}) \"{}\")", escape(response.as_bytes())),
        &format!("(i64.const {})", packed(RESPONSE_AT, response.len())),
    )
}

fn bin(wat: &str) -> Vec<u8> {
    wat::parse_str(wat).unwrap()
}

fn sandbox(wat: &str) -> Result<Sandbox, PluginError> {
    Sandbox::new(&bin(wat), Vec::new(), Arc::new(NoNetwork))
}

fn call(wat: &str) -> Result<Vec<u8>, PluginError> {
    sandbox(wat)?.call(br#"{"api":1}"#).map(|o| o.response)
}

fn code(r: Result<impl std::fmt::Debug, PluginError>) -> &'static str {
    r.unwrap_err().code()
}

// ---------- Fehlverhalten bleibt im Plugin ----------

#[test]
fn a_well_behaved_plugin_answers() {
    let r = call(&fixed(r#"{"ok":true,"result":{}}"#)).unwrap();
    assert_eq!(r, br#"{"ok":true,"result":{}}"#);
}

#[test]
fn an_endless_loop_is_stopped_by_the_fuel_limit() {
    let wat = module("", 1, 2, "", "(loop $l (br $l)) (i64.const 0)");
    let started = std::time::Instant::now();
    assert_eq!(code(call(&wat)), "E_PLUGIN_LIMIT");
    assert!(started.elapsed().as_secs() < 60);
}

#[test]
fn a_crash_is_reported_not_propagated() {
    let wat = module("", 1, 2, "", "unreachable");
    assert_eq!(code(call(&wat)), "E_PLUGIN_TRAPPED");
}

#[test]
fn a_division_by_zero_and_out_of_bounds_access_are_traps() {
    let div = module(
        "",
        1,
        2,
        "",
        "(drop (i32.div_u (i32.const 1) (i32.const 0))) (i64.const 0)",
    );
    assert_eq!(code(call(&div)), "E_PLUGIN_TRAPPED");
    let oob = module("", 1, 2, "", "(drop (i32.load (i32.const 0x7ffffff0))) (i64.const 0)");
    assert_eq!(code(call(&oob)), "E_PLUGIN_TRAPPED");
}

#[test]
fn memory_beyond_the_limit_is_refused_at_load() {
    // 1000 Seiten = 64 MB > 32 MB.
    let wat = module("", 1, 1000, "", "(i64.const 0)");
    let e = sandbox(&wat).unwrap_err();
    assert_eq!(e.code(), "E_PLUGIN_MODULE", "{e}");
}

#[test]
fn growing_memory_past_the_limit_fails_inside_the_plugin() {
    // memory.grow über 32 MB liefert −1; nur dann antwortet das Plugin gültig.
    let data = format!(
        "(data (i32.const {RESPONSE_AT}) \"{}\")",
        escape(br#"{"ok":true,"result":{}}"#)
    );
    let body = format!(
        "(if (result i64) (i32.eq (memory.grow (i32.const 1000)) (i32.const -1)) (then (i64.const {})) (else (i64.const 0x7fffffff00000001)))",
        packed(RESPONSE_AT, br#"{"ok":true,"result":{}}"#.len())
    );
    let wat = module("", 1, 2, &data, &body);
    assert_eq!(call(&wat).unwrap(), br#"{"ok":true,"result":{}}"#);
}

#[test]
fn an_answer_outside_the_plugin_memory_is_refused() {
    let wat = module("", 1, 2, "", &format!("(i64.const {})", packed(0x7fff_0000, 10)));
    assert_eq!(code(call(&wat)), "E_PLUGIN_RESPONSE");
}

#[test]
fn an_oversized_answer_is_refused() {
    let wat = module("", 1, 2, "", &format!("(i64.const {})", packed(16, 0x7fff_ffff)));
    assert_eq!(code(call(&wat)), "E_PLUGIN_RESPONSE");
}

#[test]
fn a_module_that_wants_file_access_is_refused() {
    let wat = module(
        r#"(import "wasi_snapshot_preview1" "fd_write" (func (param i32 i32 i32 i32) (result i32)))"#,
        1,
        2,
        "",
        "(i64.const 0)",
    );
    let e = sandbox(&wat).unwrap_err();
    assert_eq!(e.code(), "E_PLUGIN_IMPORT");
    assert!(e.to_string().contains("fd_write"));
}

#[test]
fn a_wrong_interface_version_is_refused() {
    assert_eq!(code(sandbox(&module("", 2, 2, "", "(i64.const 0)"))), "E_PLUGIN_API");
}

#[test]
fn text_that_is_not_a_module_is_refused() {
    assert_eq!(
        code(Sandbox::new(b"not wasm", Vec::new(), Arc::new(NoNetwork))),
        "E_PLUGIN_MODULE"
    );
    let mut broken = b"\0asm\x01\0\0\0".to_vec();
    broken.extend_from_slice(&[0xff; 12]);
    assert_eq!(
        code(Sandbox::new(&broken, Vec::new(), Arc::new(NoNetwork))),
        "E_PLUGIN_MODULE"
    );
}

#[test]
fn every_call_starts_fresh() {
    // Das Plugin zählt in einer globalen Variable; eine frische Instanz liefert immer 1.
    let wat = module(
        "(global $n (mut i32) (i32.const 0))",
        1,
        2,
        &format!("(data (i32.const {RESPONSE_AT}) \"{}\")", escape(b"1")),
        &format!(
            "(global.set $n (i32.add (global.get $n) (i32.const 1))) (i32.store8 (i32.const {RESPONSE_AT}) (i32.add (i32.const 48) (global.get $n))) (i64.const {})",
            packed(RESPONSE_AT, 1)
        ),
    );
    let s = sandbox(&wat).unwrap();
    assert_eq!(s.call(b"{}").unwrap().response, b"1");
    assert_eq!(s.call(b"{}").unwrap().response, b"1");
}

// ---------- Netz ----------

#[derive(Default)]
struct Mock {
    urls: Mutex<Vec<String>>,
}
impl Fetcher for Mock {
    fn get(&self, url: &str, _max: usize) -> Result<Vec<u8>, String> {
        self.urls.lock().unwrap().push(url.to_string());
        Ok(br#"{"ok":true,"result":{"fetched":true}}"#.to_vec())
    }
}

/// Plugin, das `url` abruft und die Antwort weitergibt; bei Ablehnung meldet es einen Fehler.
fn fetching(url: &str) -> String {
    let denied = r#"{"ok":false,"error":{"code":"denied","message":"kein Netz"}}"#;
    let data = format!(
        "(data (i32.const {RESPONSE_AT}) \"{}\") (data (i32.const 512) \"{}\")",
        escape(denied.as_bytes()),
        escape(url.as_bytes())
    );
    let body = format!(
        "(local $r i64) (local.set $r (call $http (i32.const 512) (i32.const {}))) (if (result i64) (i64.lt_s (local.get $r) (i64.const 0)) (then (i64.const {})) (else (local.get $r)))",
        url.len(),
        packed(RESPONSE_AT, denied.len())
    );
    module(
        r#"(import "pp" "http_get" (func $http (param i32 i32) (result i64)))"#,
        1,
        2,
        &data,
        &body,
    )
}

fn fetch_with(hosts: &[&str], url: &str, fetcher: Arc<dyn Fetcher>) -> Result<Vec<u8>, PluginError> {
    let s = Sandbox::new(
        &bin(&fetching(url)),
        hosts.iter().map(|h| (*h).to_string()).collect(),
        fetcher,
    )?;
    s.call(b"{}").map(|o| o.response)
}

#[test]
fn network_only_to_granted_hosts_over_https() {
    let mock = Arc::new(Mock::default());
    let ok = fetch_with(&["api.example.org"], "https://api.example.org/v1/x", mock.clone()).unwrap();
    assert_eq!(ok, br#"{"ok":true,"result":{"fetched":true}}"#);
    assert_eq!(mock.urls.lock().unwrap().as_slice(), ["https://api.example.org/v1/x"]);

    for (hosts, url) in [
        (vec![], "https://api.example.org/v1/x"),               // nichts freigegeben
        (vec!["api.example.org"], "https://evil.example.net/"), // anderer Host
        (vec!["api.example.org"], "http://api.example.org/"),   // kein HTTPS
        (vec!["api.example.org"], "https://api.example.org@evil.net/"), // Zugangsdaten-Trick
        (vec!["example.org"], "https://api.example.org/"),      // Unterdomain ohne Freigabe
    ] {
        let m = Arc::new(Mock::default());
        let r = fetch_with(&hosts, url, m.clone()).unwrap();
        assert!(String::from_utf8(r).unwrap().contains("denied"), "{url}");
        assert!(m.urls.lock().unwrap().is_empty(), "{url} darf nicht verbinden");
    }
}

// ---------- Provider: Antworten werden geprüft ----------

fn manifest(kind: Kind) -> Manifest {
    Manifest {
        schema_version: 1,
        id: "test.plugin".into(),
        name: "Testplugin".into(),
        version: "1.0.0".into(),
        api_version: 1,
        kind,
        description: String::new(),
        author: String::new(),
        licence: String::new(),
        permissions: Permissions::default(),
        wasm: "plugin.wasm".into(),
        wasm_sha256: "0".repeat(64),
    }
}

fn provider(kind: Kind, response: &str) -> Provider {
    Provider::new(manifest(kind), sandbox(&fixed(response)).unwrap())
}

const GOOD_CATALOG: &str = r#"{"ok":true,"result":{"objects":[{"id":"x1","name":"Testnebel","kind":"G","raDeg":10.68,"decDeg":41.27,"vmag":3.4,"sizeArcmin":178.0}]}}"#;

#[test]
fn catalog_results_are_validated_and_stamped() {
    let p = provider(Kind::Catalog, GOOD_CATALOG)
        .catalog_search("nebel", 10)
        .unwrap();
    assert_eq!(p.plugin_id, "test.plugin");
    assert_eq!(p.plugin_version, "1.0.0");
    assert_eq!(p.value.len(), 1);
    assert_eq!(p.value[0].name, "Testnebel");
}

#[test]
fn nonsense_catalog_values_are_refused() {
    for bad in [
        r#"{"ok":true,"result":{"objects":[{"id":"x","name":"a","kind":"G","raDeg":400.0,"decDeg":0.0}]}}"#,
        r#"{"ok":true,"result":{"objects":[{"id":"x","name":"a","kind":"G","raDeg":10.0,"decDeg":95.0}]}}"#,
        r#"{"ok":true,"result":{"objects":[{"id":"x","name":"a","kind":"G","raDeg":10.0,"decDeg":0.0,"vmag":99.0}]}}"#,
        r#"{"ok":true,"result":{"objects":[{"id":"","name":"a","kind":"G","raDeg":10.0,"decDeg":0.0}]}}"#,
        r#"{"ok":true,"result":{"objects":[{"id":"x","name":"a","kind":"G","raDeg":10.0,"decDeg":0.0,"extra":1}]}}"#,
        r#"{"ok":true,"result":{"objects":"viele"}}"#,
        r#"{"ok":true,"result":{}}"#,
        r#"{"ok":true}"#,
        r#"{"result":{}}"#,
        "kein json",
    ] {
        let e = provider(Kind::Catalog, bad).catalog_search("nebel", 10).unwrap_err();
        assert_eq!(e.code(), "E_PLUGIN_RESPONSE", "{bad}");
    }
}

#[test]
fn too_many_hits_are_refused() {
    let e = provider(Kind::Catalog, GOOD_CATALOG)
        .catalog_search("nebel", 0)
        .map(|_| ());
    assert!(e.is_ok(), "limit wird auf mindestens 1 gesetzt");
    let two = r#"{"ok":true,"result":{"objects":[{"id":"a","name":"a","kind":"G","raDeg":1.0,"decDeg":1.0},{"id":"b","name":"b","kind":"G","raDeg":2.0,"decDeg":2.0}]}}"#;
    assert_eq!(
        code(provider(Kind::Catalog, two).catalog_search("a", 1)),
        "E_PLUGIN_RESPONSE"
    );
}

#[test]
fn a_reported_error_is_passed_on_with_the_plugin_text() {
    let r = provider(
        Kind::Catalog,
        r#"{"ok":false,"error":{"code":"quota","message":"Kontingent erschöpft"}}"#,
    )
    .catalog_search("nebel", 5)
    .unwrap_err();
    assert_eq!(r.code(), "E_PLUGIN_ERROR");
    assert!(r.to_string().contains("quota") && r.to_string().contains("Kontingent"));
}

#[test]
fn the_wrong_kind_is_refused_before_anything_runs() {
    assert_eq!(
        code(provider(Kind::Weather, GOOD_CATALOG).catalog_search("a", 5)),
        "E_PLUGIN_PERMISSION"
    );
    assert_eq!(
        code(provider(Kind::Catalog, GOOD_CATALOG).weather_forecast(46.5, 8.0)),
        "E_PLUGIN_PERMISSION"
    );
    assert_eq!(
        code(provider(Kind::Catalog, GOOD_CATALOG).catalog_search("", 5)),
        "E_PLUGIN_RESPONSE"
    );
}

const T0: i64 = 1_800_000_000;

fn weather(points: &str, issued: i64, valid_to: i64) -> String {
    format!(
        r#"{{"ok":true,"result":{{"model":"Testmodell","issuedUnix":{issued},"validToUnix":{valid_to},"points":{points}}}}}"#
    )
}

#[test]
fn a_forecast_is_checked_for_validity_and_ranges() {
    let good = weather(
        &format!(
            r#"[{{"timeUnix":{},"temperatureC":4.5,"cloudCoverPct":80.0}},{{"timeUnix":{},"windSpeedMs":3.0}}]"#,
            T0,
            T0 + 3600
        ),
        T0,
        T0 + 7200,
    );
    let ok = provider(Kind::Weather, &good).weather_forecast(46.5, 8.0).unwrap();
    assert_eq!(ok.value.points.len(), 2);
    assert_eq!(ok.value.points[0].precipitation_mm, None, "fehlende Werte bleiben leer");

    let cases = [
        weather(
            &format!(r#"[{{"timeUnix":{},"temperatureC":4.5}}]"#, T0 + 9000),
            T0,
            T0 + 7200,
        ), // nach dem Horizont
        weather(
            &format!(r#"[{{"timeUnix":{},"temperatureC":4.5}}]"#, T0 - 1),
            T0,
            T0 + 7200,
        ), // vor der Prognose
        weather(
            &format!(r#"[{{"timeUnix":{},"temperatureC":200.0}}]"#, T0),
            T0,
            T0 + 7200,
        ),
        weather(
            &format!(r#"[{{"timeUnix":{},"cloudCoverPct":140.0}}]"#, T0),
            T0,
            T0 + 7200,
        ),
        weather(&format!(r#"[{{"timeUnix":{}}}]"#, T0), T0, T0 + 7200), // Punkt ohne Wert
        weather(
            &format!(
                r#"[{{"timeUnix":{},"temperatureC":1.0}},{{"timeUnix":{},"temperatureC":2.0}}]"#,
                T0 + 10,
                T0 + 10
            ),
            T0,
            T0 + 7200,
        ),
        weather("[]", T0, T0 + 7200),
        weather(&format!(r#"[{{"timeUnix":{},"temperatureC":1.0}}]"#, T0), T0, T0), // Ende nicht nach Beginn
    ];
    for bad in cases {
        assert_eq!(
            code(provider(Kind::Weather, &bad).weather_forecast(46.5, 8.0)),
            "E_PLUGIN_RESPONSE",
            "{bad}"
        );
    }
    assert_eq!(
        code(provider(Kind::Weather, &good).weather_forecast(95.0, 8.0)),
        "E_PLUGIN_RESPONSE"
    );
}

// ---------- Ablage und Berechtigungen ----------

fn write_plugin(dir: &Path, id: &str, wat: &str, hosts: &[&str]) {
    let wasm = bin(wat);
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("plugin.wasm"), &wasm).unwrap();
    let sha: String = Sha256::digest(&wasm).iter().map(|b| format!("{b:02x}")).collect();
    let m = serde_json::json!({
        "schemaVersion": 1, "id": id, "name": "Testplugin", "version": "1.0.0", "apiVersion": 1,
        "kind": "catalog", "permissions": { "network": hosts }, "wasm": "plugin.wasm", "wasmSha256": sha
    });
    std::fs::write(dir.join("plugin.json"), serde_json::to_vec_pretty(&m).unwrap()).unwrap();
}

#[test]
fn a_new_plugin_is_off_and_has_no_rights_until_the_user_grants_them() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src");
    write_plugin(&src, "my.catalog", &fixed(GOOD_CATALOG), &["api.example.org"]);
    let store = PluginStore::new(tmp.path().join("plugins"));
    let m = store.install(&src).unwrap();
    assert_eq!(m.id, "my.catalog");

    let list = store.list();
    assert_eq!(list.len(), 1);
    assert!(!list[0].state.enabled && list[0].state.granted_network.is_empty());
    assert_eq!(code(store.load("my.catalog", Arc::new(NoNetwork))), "E_PLUGIN_DISABLED");

    store.set_enabled("my.catalog", true).unwrap();
    let p = store.load("my.catalog", Arc::new(NoNetwork)).unwrap();
    assert_eq!(p.catalog_search("nebel", 5).unwrap().value.len(), 1);

    // Nur angefragte Hosts sind freigebbar.
    assert_eq!(
        store
            .grant_network("my.catalog", &["evil.example.net".into()])
            .unwrap_err()
            .code(),
        "E_PLUGIN_PERMISSION"
    );
    store.grant_network("my.catalog", &["api.example.org".into()]).unwrap();
    assert_eq!(store.list()[0].state.granted_network, ["api.example.org"]);
    store.grant_network("my.catalog", &[]).unwrap();
    assert!(store.list()[0].state.granted_network.is_empty());

    // Doppelt installieren geht nicht, entfernen schon.
    assert_eq!(store.install(&src).unwrap_err().code(), "E_PLUGIN_STORE");
    store.remove("my.catalog").unwrap();
    assert!(store.list().is_empty());
    assert_eq!(store.remove("my.catalog").unwrap_err().code(), "E_PLUGIN_NOT_FOUND");
}

#[test]
fn a_tampered_module_is_refused_at_install_and_at_load() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src");
    write_plugin(&src, "my.catalog", &fixed(GOOD_CATALOG), &[]);
    let wasm_path = src.join("plugin.wasm");
    let mut bytes = std::fs::read(&wasm_path).unwrap();
    bytes.extend_from_slice(b"\0\0"); // Nachträglich verändert
    std::fs::write(&wasm_path, &bytes).unwrap();
    let store = PluginStore::new(tmp.path().join("plugins"));
    assert_eq!(store.install(&src).unwrap_err().code(), "E_PLUGIN_MODULE");

    // Nach der Installation verändert: Liste zeigt das Problem, Laden scheitert, nichts läuft.
    write_plugin(&src, "my.catalog", &fixed(GOOD_CATALOG), &[]);
    store.install(&src).unwrap();
    store.set_enabled("my.catalog", true).unwrap();
    let installed = tmp.path().join("plugins/my.catalog/plugin.wasm");
    let mut b = std::fs::read(&installed).unwrap();
    b.push(0);
    std::fs::write(&installed, b).unwrap();
    assert!(store.list()[0].problem.is_some());
    assert_eq!(
        store.load("my.catalog", Arc::new(NoNetwork)).unwrap_err().code(),
        "E_PLUGIN_MODULE"
    );
}

#[test]
fn bad_manifests_are_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let store = PluginStore::new(tmp.path().join("plugins"));
    for (field, value) in [
        ("id", serde_json::json!("../evil")),
        ("id", serde_json::json!("A")),
        ("version", serde_json::json!("1.0")),
        ("wasm", serde_json::json!("../plugin.wasm")),
        ("wasm", serde_json::json!("sub/plugin.wasm")),
        ("apiVersion", serde_json::json!(2)),
        ("permissions", serde_json::json!({ "network": ["*.example.org"] })),
        ("permissions", serde_json::json!({ "network": ["192.168.0.1"] })),
        ("permissions", serde_json::json!({ "network": ["Example.org"] })),
        ("permissions", serde_json::json!({ "files": ["/"] })),
        ("kind", serde_json::json!("map")),
    ] {
        let src = tmp.path().join("src");
        let _ = std::fs::remove_dir_all(&src);
        write_plugin(&src, "my.catalog", &fixed(GOOD_CATALOG), &[]);
        let mut m: serde_json::Value =
            serde_json::from_slice(&std::fs::read(src.join("plugin.json")).unwrap()).unwrap();
        m[field] = value;
        std::fs::write(src.join("plugin.json"), serde_json::to_vec(&m).unwrap()).unwrap();
        let e = store.install(&src).unwrap_err();
        assert!(e.code().starts_with("E_PLUGIN_"), "{field}: {e}");
        assert!(store.list().is_empty(), "{field}: nichts darf abgelegt sein");
    }
}

#[test]
fn a_broken_plugin_folder_does_not_disturb_the_list() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("plugins");
    let store = PluginStore::new(&root);
    let src = tmp.path().join("src");
    write_plugin(&src, "good.one", &fixed(GOOD_CATALOG), &[]);
    store.install(&src).unwrap();
    std::fs::create_dir_all(root.join("broken.one")).unwrap();
    std::fs::write(root.join("broken.one/plugin.json"), b"{").unwrap();
    let list = store.list();
    assert_eq!(list.len(), 2);
    assert!(list.iter().find(|p| p.id == "broken.one").unwrap().problem.is_some());
    assert!(list.iter().find(|p| p.id == "good.one").unwrap().problem.is_none());
}

#[test]
fn a_corrupt_state_file_means_off_and_no_rights() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("plugins");
    let store = PluginStore::new(&root);
    let src = tmp.path().join("src");
    write_plugin(&src, "my.catalog", &fixed(GOOD_CATALOG), &["api.example.org"]);
    store.install(&src).unwrap();
    store.set_enabled("my.catalog", true).unwrap();
    std::fs::write(root.join("my.catalog/state.json"), b"kaputt").unwrap();
    assert_eq!(code(store.load("my.catalog", Arc::new(NoNetwork))), "E_PLUGIN_DISABLED");
}

#[test]
fn ids_cannot_escape_the_store_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let store = PluginStore::new(tmp.path().join("plugins"));
    std::fs::create_dir_all(tmp.path().join("plugins")).unwrap();
    for id in ["..", "../x", "a/b", "a\\b", "", "A.B"] {
        assert_eq!(store.remove(id).unwrap_err().code(), "E_PLUGIN_NOT_FOUND", "{id}");
        assert_eq!(
            store.set_enabled(id, true).unwrap_err().code(),
            "E_PLUGIN_NOT_FOUND",
            "{id}"
        );
    }
    assert!(tmp.path().join("plugins").exists());
}

// ---------- Abnahme: Fehlerhaftes Plugin beschädigt kein Projekt ----------

#[test]
fn faulty_plugins_leave_the_project_untouched() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/contracts/valid/project.v1.json"
    ))
    .unwrap();
    let mut project = ProjectStore::open_in_memory().unwrap();
    let summary = project.save_project(&text).unwrap();
    let before = project.load_project(&summary.id).unwrap().unwrap();
    let list_before = project.list_projects().unwrap().len();

    let hostile: Vec<(&str, String)> = vec![
        (
            "Endlosschleife",
            module("", 1, 2, "", "(loop $l (br $l)) (i64.const 0)"),
        ),
        ("Absturz", module("", 1, 2, "", "unreachable")),
        (
            "Speicherzugriff",
            module("", 1, 2, "", "(drop (i32.load (i32.const 0x7ffffff0))) (i64.const 0)"),
        ),
        ("Müllantwort", fixed("{{{{ kein json")),
        (
            "Unsinnswerte",
            fixed(r#"{"ok":true,"result":{"objects":[{"id":"x","name":"a","kind":"G","raDeg":999.0,"decDeg":0.0}]}}"#),
        ),
        (
            "Zeiger ins Leere",
            module("", 1, 2, "", &format!("(i64.const {})", packed(0x7fff_0000, 10))),
        ),
        ("Netzversuch", fetching("https://evil.example.net/steal")),
    ];
    for (name, wat) in hostile {
        let result = Sandbox::new(&bin(&wat), Vec::new(), Arc::new(NoNetwork)).and_then(|s| {
            Provider::new(manifest(Kind::Catalog), s)
                .catalog_search("x", 5)
                .map(|_| ())
        });
        assert!(result.is_err(), "{name} hätte scheitern müssen");
        // Das Projekt ist nach jedem Versuch byte-genau dasselbe.
        assert_eq!(project.load_project(&summary.id).unwrap().unwrap(), before, "{name}");
        assert_eq!(project.list_projects().unwrap().len(), list_before, "{name}");
    }
}

// ---------- Beispiel-Plugins im Repository (Handtest) ----------

#[test]
fn the_committed_example_plugins_behave_as_documented() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/reference/plugins");
    let tmp = tempfile::tempdir().unwrap();
    let store = PluginStore::new(tmp.path().join("plugins"));
    for id in [
        "beispiel.katalog",
        "beispiel.wetter",
        "fehler.absturz",
        "fehler.endlos",
        "fehler.unsinn",
    ] {
        store
            .install(&examples.join(id))
            .unwrap_or_else(|e| panic!("{id}: {e}"));
        store.set_enabled(id, true).unwrap();
    }
    let load = |id: &str| store.load(id, Arc::new(NoNetwork)).unwrap();

    let hits = load("beispiel.katalog").catalog_search("irgendwas", 10).unwrap().value;
    assert_eq!(
        hits.iter().map(|h| h.id.as_str()).collect::<Vec<_>>(),
        ["ex-m31", "ex-m42", "ex-m45"]
    );

    let w = load("beispiel.wetter").weather_forecast(46.6, 7.9).unwrap().value;
    assert_eq!(
        (w.issued_unix, w.valid_to_unix, w.points.len()),
        (1_797_638_400, 1_797_897_600, 3)
    );
    assert_eq!(w.points[2].temperature_c, None);

    assert_eq!(code(load("fehler.absturz").catalog_search("x", 5)), "E_PLUGIN_TRAPPED");
    assert_eq!(code(load("fehler.endlos").catalog_search("x", 5)), "E_PLUGIN_LIMIT");
    let e = load("fehler.unsinn").catalog_search("x", 5).unwrap_err();
    assert_eq!(e.code(), "E_PLUGIN_RESPONSE");
    assert!(e.to_string().contains("999"));
}
