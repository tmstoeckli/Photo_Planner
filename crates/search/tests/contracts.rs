//! Drift-Schutz: dieselben Fixtures wie Zod (`tests/contracts/*/search-query.*`).
#![allow(missing_docs)]

use pp_search::SearchRequest;
use std::path::PathBuf;

fn files(kind: &str) -> Vec<(String, String)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/contracts")
        .join(kind);
    let mut out: Vec<(String, String)> = std::fs::read_dir(&dir)
        .expect("Verzeichnis")
        .map(|e| e.expect("Eintrag").file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("search-query."))
        .map(|n| {
            let s = std::fs::read_to_string(dir.join(&n)).expect("lesbar");
            (n, s)
        })
        .collect();
    out.sort();
    out
}

fn check(json: &str) -> Result<(), String> {
    let r: SearchRequest = serde_json::from_str(json).map_err(|e| e.to_string())?;
    r.validate().map_err(|e| format!("{} ({e})", e.code()))?;
    let (a, b) = (
        pp_core::time::UtcInstant::parse_iso8601(&r.start_utc).map_err(|e| e.to_string())?,
        pp_core::time::UtcInstant::parse_iso8601(&r.end_utc).map_err(|e| e.to_string())?,
    );
    if a.unix_seconds() >= b.unix_seconds() {
        return Err("Zeitraum".into());
    }
    Ok(())
}

#[test]
fn valid_queries_are_accepted() {
    let v = files("valid");
    assert!(v.len() >= 2);
    for (n, s) in v {
        check(&s).unwrap_or_else(|e| panic!("{n}: {e}"));
    }
}

#[test]
fn invalid_queries_are_rejected() {
    let v = files("invalid");
    assert!(v.len() >= 6);
    for (n, s) in v {
        let e = check(&s).expect_err(&n);
        println!("{n}: {e}");
    }
}
