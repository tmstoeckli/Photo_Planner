//! Manifeste des Paketspeichers erfüllen dieselben Fixtures wie der Zod-Vertrag `DataPackage`.
#![allow(missing_docs)]

use pp_offline::store::{list_checksum, valid_id, Manifest};

fn files(kind: &str) -> Vec<(String, String)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/contracts")
        .join(kind);
    let mut out: Vec<_> = std::fs::read_dir(dir)
        .expect("Fixtures")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("data-package.") && n.ends_with(".json"))
        .map(|n| {
            let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../tests/contracts")
                .join(kind)
                .join(&n);
            (n, std::fs::read_to_string(p).expect("lesbar"))
        })
        .collect();
    out.sort();
    out
}

/// Prüft, was der Paketspeicher beim Lesen voraussetzt.
fn check(json: &str) -> Result<Manifest, String> {
    let m: Manifest = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if !valid_id(&m.id) {
        return Err("ID".into());
    }
    if !m.files.is_empty() {
        if m.files.iter().map(|f| f.size_bytes).sum::<u64>() != m.size_bytes {
            return Err("Grösse".into());
        }
        if m.files
            .iter()
            .any(|f| f.path.contains("..") || f.path.starts_with('/') || f.path.contains('\\'))
        {
            return Err("Pfad".into());
        }
        if list_checksum(&m.files) != m.checksum.value {
            return Err("Prüfsumme".into());
        }
    }
    if m.source_url.as_deref().is_some_and(|u| !u.starts_with("https://")) {
        return Err("Quelle".into());
    }
    Ok(m)
}

#[test]
fn valid_manifests_are_accepted() {
    let all = files("valid");
    assert!(all.len() >= 2);
    for (name, json) in all {
        check(&json).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

#[test]
fn invalid_manifests_are_rejected() {
    let all = files("invalid");
    assert!(all.len() >= 3);
    for (name, json) in all {
        assert!(check(&json).is_err(), "{name} wurde angenommen");
    }
}

/// Brücke zur Oberfläche: Einstellungen eines Dienstes und Regeln, wie die App sie an `provider_set` und
/// `data_set_rules` schickt (`tests/contracts/desktop/exchange-requests.json`, von Vitest geschrieben).
#[test]
fn provider_settings_and_rules_from_the_desktop() {
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/contracts/desktop/exchange-requests.json"),
    )
    .expect("Datei");
    let v: serde_json::Value = serde_json::from_str(&text).expect("JSON");
    let s: pp_offline::providers::ProviderSettings =
        serde_json::from_value(v["providerSettings"].clone()).expect("Einstellungen lesbar");
    assert_eq!((s.enabled, s.daily_quota), (true, Some(1)));
    assert!((s.warn_at_fraction - 0.8).abs() < 1e-12);
    let r: pp_offline::lifecycle::Rules = serde_json::from_value(v["lifecycleRules"].clone()).expect("Regeln lesbar");
    assert_eq!(r.basemap_stale_days, 2);
    r.validate().expect("gültig");
}
