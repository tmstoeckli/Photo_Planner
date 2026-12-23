//! Sicherheitsprüfung P5 (SEC-001, SEC-002; Abschluss P5): Die **Angriffsfläche ist festgeschrieben**. Diese Tests lesen den Quelltext
//! und die Konfiguration und schlagen an, sobald jemand eine neue Netzverbindung, ein neues Fenster-Recht, eine neue Quelle in der
//! Inhaltsrichtlinie oder einen Zugriff aus der Sandbox hinzufügt, ohne dass dies hier bewusst eingetragen wird.
#![allow(missing_docs, clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap()
}

fn files(dir: &Path, exts: &[&str], out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if p.is_dir() {
            if !matches!(
                name.as_str(),
                "target" | "node_modules" | "dist" | "gen" | ".git" | ".claude" | "tests" | "examples"
            ) {
                files(&p, exts, out);
            }
        } else if p.extension().is_some_and(|x| exts.iter().any(|y| x == *y)) {
            out.push(p);
        }
    }
}

/// Quelltext ohne Testteil (alles ab `#[cfg(test)]`) und ohne Kommentarzeilen.
fn production(path: &Path) -> String {
    let text = fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    let cut = text.find("#[cfg(test)]").map_or(text.as_str(), |i| &text[..i]);
    cut.lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn rel(p: &Path) -> String {
    p.strip_prefix(root()).unwrap().to_string_lossy().replace('\\', "/")
}

fn rust_sources() -> Vec<PathBuf> {
    let mut v = Vec::new();
    files(&root().join("crates"), &["rs"], &mut v);
    files(&root().join("apps/desktop/src-tauri/src"), &["rs"], &mut v);
    v
}

fn ts_sources() -> Vec<PathBuf> {
    let mut v = Vec::new();
    files(&root().join("apps/desktop/src"), &["ts", "tsx"], &mut v);
    v.retain(|p| !p.to_string_lossy().ends_with(".test.ts") && !p.to_string_lossy().ends_with(".test.tsx"));
    v
}

#[test]
fn only_four_places_in_rust_open_network_connections() {
    let allowed: BTreeSet<&str> = [
        "crates/offline/src/fetch.rs", // Datenpakete: nur auf Knopfdruck, nach Freigabe des Dienstes
        "apps/desktop/src-tauri/src/plugins.rs", // Plugins: nur freigegebene Hosts, HTTPS
        "apps/desktop/src-tauri/src/ai.rs", // KI: nur der eigene Rechner (Endpoint::parse)
    ]
    .into_iter()
    .collect();
    let mut users = BTreeSet::new();
    for p in rust_sources() {
        let src = production(&p);
        for needle in [
            "ureq::",
            "reqwest",
            "hyper::",
            "std::net::",
            "tokio::net",
            "TcpStream",
            "UdpSocket",
            "TcpListener",
            "isahc",
            "surf::",
        ] {
            if src.contains(needle) {
                users.insert((rel(&p), needle));
            }
        }
    }
    let unexpected: Vec<_> = users.iter().filter(|(f, _)| !allowed.contains(f.as_str())).collect();
    assert!(
        unexpected.is_empty(),
        "neue Netzverbindung ohne Eintrag in dieser Prüfung: {unexpected:?}"
    );
    // Und es sind tatsächlich nur ureq-Aufrufe, nichts Rohes.
    assert!(users.iter().all(|(_, n)| *n == "ureq::"), "{users:?}");
}

#[test]
fn the_http_library_is_a_dependency_of_exactly_two_crates() {
    let mut with = BTreeSet::new();
    let mut tomls = Vec::new();
    files(&root().join("crates"), &["toml"], &mut tomls);
    files(&root().join("apps"), &["toml"], &mut tomls);
    for p in tomls {
        let t = fs::read_to_string(&p).unwrap();
        if t.lines().any(|l| l.trim_start().starts_with("ureq")) {
            with.insert(rel(&p));
        }
    }
    let want: BTreeSet<String> = ["crates/offline/Cargo.toml", "apps/desktop/src-tauri/Cargo.toml"]
        .into_iter()
        .map(String::from)
        .collect();
    assert_eq!(with, want);
}

#[test]
fn the_sandbox_the_plugin_providers_and_the_ai_crate_touch_neither_network_nor_processes() {
    for f in [
        "crates/plugin/src/sandbox.rs",
        "crates/plugin/src/provider.rs",
        "crates/plugin/src/manifest.rs",
        "crates/ai/src/lib.rs",
        "crates/ai/src/intent.rs",
        "crates/ai/src/prompt.rs",
        "crates/mobile/src/lib.rs",
        "crates/mobile/src/pose.rs",
        "crates/geo/src/copernicus.rs",
    ] {
        let src = production(&root().join(f));
        for needle in [
            "std::net",
            "ureq",
            "std::process",
            "Command::new",
            "std::fs",
            "std::env",
            "libc::",
            "unsafe ",
        ] {
            assert!(!src.contains(needle), "{f} enthält {needle}");
        }
    }
    // Der Speicher der Plugins liest und schreibt nur Dateien, öffnet aber keine Verbindung und startet nichts.
    let store = production(&root().join("crates/plugin/src/store.rs"));
    for needle in ["std::net", "ureq", "std::process", "Command::new"] {
        assert!(!store.contains(needle), "store.rs enthält {needle}");
    }
}

#[test]
fn the_sandbox_offers_a_plugin_exactly_two_imports() {
    let src = production(&root().join("crates/plugin/src/sandbox.rs"));
    let imports = src.matches("linker").count();
    assert!(imports > 0);
    for name in ["\"log\"", "\"http_get\""] {
        assert!(src.contains(name), "Import {name} fehlt");
    }
    // Keine WASI-Anbindung (Dateien, Uhr, Zufall, Umgebung) und keine weiteren Funktionen.
    for needle in [
        "wasi",
        "add_to_linker",
        "preview1",
        "func_wrap(\"pp\", \"fs",
        "func_wrap(\"pp\", \"env",
        "func_wrap(\"pp\", \"clock",
    ] {
        assert!(!src.contains(needle), "unerwartet: {needle}");
    }
    assert_eq!(
        src.matches("func_wrap(").count(),
        2,
        "die Sandbox bietet genau zwei Funktionen an"
    );
}

#[test]
fn the_user_interface_makes_no_requests_of_its_own() {
    for p in ts_sources() {
        let src = fs::read_to_string(&p).unwrap();
        for needle in [
            "fetch(",
            "XMLHttpRequest",
            "WebSocket",
            "EventSource",
            "sendBeacon",
            "importScripts",
            "eval(",
            "new Function(",
            "dangerouslySetInnerHTML",
        ] {
            assert!(!src.contains(needle), "{} enthält {needle}", rel(&p));
        }
    }
}

#[test]
fn the_only_web_addresses_in_the_user_interface_are_the_known_ones() {
    let allowed_hosts: BTreeSet<&str> = [
        "tiles.openfreemap.org",   // Online-Karte, erst nach Zustimmung (K-11)
        "gibs.earthdata.nasa.gov", // Nachtlichter NASA, erst nach Zustimmung (ADR-0046)
        "wmts.geo.admin.ch",       // Luftbild swisstopo, erst nach Zustimmung (ADR-0045)
        "www.openstreetmap.org",   // Namensnennung (Link)
        "protomaps.com",           // Namensnennung (Link)
        "pptiles.localhost",       // eigenes Kartenprotokoll
        "127.0.0.1",               // Vorgabe des lokalen Modellservers
        "www.w3.org",              // XML-Namensräume
    ]
    .into_iter()
    .collect();
    let mut found = BTreeSet::new();
    for p in ts_sources() {
        let src = fs::read_to_string(&p).unwrap();
        let mut rest = src.as_str();
        while let Some(i) = rest.find("://") {
            let scheme_start = rest[..i].rfind(|c: char| !c.is_ascii_alphabetic()).map_or(0, |k| k + 1);
            let scheme = &rest[scheme_start..i];
            let after = &rest[i + 3..];
            let end = after
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-'))
                .unwrap_or(after.len());
            if matches!(scheme, "http" | "https" | "ws" | "wss" | "ftp") {
                found.insert(after[..end].to_string());
            }
            rest = after;
        }
    }
    let unexpected: Vec<_> = found.iter().filter(|h| !allowed_hosts.contains(h.as_str())).collect();
    assert!(
        unexpected.is_empty(),
        "unbekannte Adressen in der Oberfläche: {unexpected:?}"
    );
}

#[test]
fn the_content_security_policy_allows_only_the_known_sources() {
    let conf: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root().join("apps/desktop/src-tauri/tauri.conf.json")).unwrap())
            .unwrap();
    let csp = conf["app"]["security"]["csp"].as_str().unwrap();
    let directive = |name: &str| -> BTreeSet<String> {
        csp.split(';')
            .map(str::trim)
            .find_map(|d| d.strip_prefix(name).filter(|r| r.starts_with(' ')))
            .map(|r| r.split_whitespace().map(String::from).collect())
            .unwrap_or_default()
    };
    let set = |v: &[&str]| -> BTreeSet<String> { v.iter().map(|s| (*s).to_string()).collect() };
    assert_eq!(directive("default-src"), set(&["'self'"]));
    assert_eq!(
        directive("connect-src"),
        set(&[
            "ipc:",
            "http://ipc.localhost",
            "https://tiles.openfreemap.org",
            "https://wmts.geo.admin.ch",
            "https://gibs.earthdata.nasa.gov",
            "http://pptiles.localhost",
            "pptiles://localhost"
        ])
    );
    assert_eq!(
        directive("img-src"),
        set(&[
            "'self'",
            "data:",
            "blob:",
            "https://tiles.openfreemap.org",
            "https://wmts.geo.admin.ch",
            "https://gibs.earthdata.nasa.gov",
            "http://pptiles.localhost",
            "pptiles://localhost"
        ])
    );
    assert!(
        directive("script-src").is_empty(),
        "Skripte nur aus 'self' (default-src)"
    );
    assert!(
        !csp.contains("unsafe-eval") && !csp.contains("unsafe-inline'")
            || directive("style-src").contains("'unsafe-inline'")
    );
    assert!(!directive("script-src").contains("'unsafe-inline'") && !csp.contains("unsafe-eval"));
    // Der Modellserver und die Hosts der Plugins stehen nicht darin: Die Oberfläche spricht nie selbst mit ihnen.
    assert!(!csp.contains("11434") && !csp.contains("127.0.0.1"));
}

#[test]
fn windows_get_no_file_shell_http_or_process_rights() {
    let mut seen = BTreeSet::new();
    for name in ["default", "panes"] {
        let cap: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(root().join(format!("apps/desktop/src-tauri/capabilities/{name}.json"))).unwrap(),
        )
        .unwrap();
        for p in cap["permissions"].as_array().unwrap() {
            let p = p.as_str().unwrap();
            for banned in [
                "fs:",
                "shell:",
                "http:",
                "process:",
                "opener:",
                "os:",
                "clipboard",
                "global-shortcut",
                "updater:",
                "notification:",
            ] {
                assert!(!p.starts_with(banned), "{name}: {p}");
            }
            seen.insert(format!("{name}:{p}"));
        }
        // Gelöste Fenster dürfen keine Fenster erzeugen.
        if name == "panes" {
            assert!(!cap["permissions"].to_string().contains("create-webview-window"));
        }
    }
    assert!(seen.contains("default:dialog:allow-open") && seen.contains("panes:dialog:allow-open"));
}

#[test]
fn every_crate_inherits_the_unsafe_ban_and_the_ai_commands_check_the_address_first() {
    let ws = fs::read_to_string(root().join("Cargo.toml")).unwrap();
    assert!(ws.contains("unsafe_code = \"forbid\""));
    let mut tomls = Vec::new();
    files(&root().join("crates"), &["toml"], &mut tomls);
    files(&root().join("apps"), &["toml"], &mut tomls);
    for p in tomls
        .iter()
        .filter(|p| p.file_name().is_some_and(|n| n == "Cargo.toml"))
    {
        let t = fs::read_to_string(p).unwrap();
        if rel(p) == "crates/keystore/Cargo.toml" || rel(p) == "crates/mobile-jni/Cargo.toml" {
            // Die beiden einzigen Ausnahmen: vier Systemaufrufe der Windows-Anmeldeinformationsverwaltung (ADR-0032)
            // und das Exportsymbol der JNI-Hülle der Android-App (ADR-0043); `deny` statt `forbid`.
            assert!(t.contains("unsafe_code = \"deny\""), "{}", rel(p));
        } else {
            assert!(
                t.contains("[lints]") && t.contains("workspace = true"),
                "{} erbt die Lint-Regeln nicht",
                rel(p)
            );
        }
    }
    // `unsafe` steht in genau einer Quelldatei; die JNI-Hülle hat nur das Exportsymbol (siehe unten).
    let with_unsafe: Vec<String> = rust_sources()
        .iter()
        .filter(|p| {
            production(p)
                .lines()
                .any(|l| l.contains("unsafe {") || l.contains("unsafe fn") || l.contains("unsafe impl"))
        })
        .map(|p| rel(p))
        .collect();
    assert_eq!(with_unsafe, ["crates/keystore/src/lib.rs"]);
    // Die JNI-Hülle (ADR-0043) öffnet `unsafe_code` genau einmal, nur für die ungemangelten Symbole der nativen Methoden,
    // und in keiner anderen Quelldatei kommt eine solche Öffnung vor. Je nativer Methode (fünf) eine Öffnung und ein Symbol.
    let opened: Vec<(String, usize)> = rust_sources()
        .iter()
        .map(|p| {
            (
                rel(p),
                production(p).matches("allow(unsafe_code)").count()
                    + production(p).matches("unsafe(no_mangle)").count(),
            )
        })
        .filter(|(f, n)| *n > 0 && !f.starts_with("crates/keystore/"))
        .collect();
    assert_eq!(opened, [("crates/mobile-jni/src/lib.rs".to_owned(), 10)]);
    let jni = production(&root().join("crates/mobile-jni/src/lib.rs"));
    assert_eq!(
        jni.matches("extern \"system\"").count(),
        5,
        "genau fünf native Methoden"
    );
    for needle in [
        "std::net",
        "ureq",
        "std::process",
        "Command::new",
        "std::fs",
        "std::env",
        "libc::",
    ] {
        assert!(!jni.contains(needle), "JNI-Hülle enthält {needle}");
    }
    let ai = production(&root().join("apps/desktop/src-tauri/src/ai.rs"));
    assert_eq!(
        ai.matches("Endpoint::parse(").count(),
        2,
        "beide KI-Befehle prüfen die Adresse vor jeder Verbindung"
    );
    assert!(
        ai.contains(".redirects(0)"),
        "keine Weiterleitung weg vom eigenen Rechner"
    );
}

/// Android-App (ADR-0043, Etappe 4): Netzzugriff nur in `TerrainStore.kt`, nur HTTPS ohne Weiterleitung und nur
/// zu den Adressen, die der Kern nennt; im Kotlin-Code steht keine Adresse. Der Kern liest Kacheln nur.
#[test]
fn the_android_app_talks_to_the_network_in_one_place_only() {
    let dir = root().join("apps/mobile/app/src/main/java/ch/photoplanner/mobile");
    let mut seen = 0;
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let src = fs::read_to_string(&path).unwrap();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        seen += 1;
        for needle in ["http://", "https://", "java.net.Socket", "WebView", "DownloadManager"] {
            assert!(!src.contains(needle), "{name}: {needle}");
        }
        if name != "TerrainStore.kt" {
            for needle in ["java.net.", "openConnection", "HttpsURLConnection"] {
                assert!(!src.contains(needle), "{name}: {needle}");
            }
        } else {
            assert!(src.contains("instanceFollowRedirects = false"));
            assert!(src.contains("as HttpsURLConnection"));
        }
    }
    assert!(seen >= 5);
    let core = production(&root().join("crates/mobile/src/terrain.rs"));
    for needle in [
        "std::net",
        "ureq",
        "std::process",
        "File::create",
        "fs::write",
        "remove_file",
        "OpenOptions",
    ] {
        assert!(!core.contains(needle), "terrain.rs: {needle}");
    }
}
