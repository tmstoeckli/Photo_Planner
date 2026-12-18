//! Bahnelemente als Pakete (AST-007, P4 Etappe 5, ADR-0033): Satelliten (TLE von CelesTrak oder aus Datei) und
//! Kometen (`CometEls.txt` des MPC oder aus Datei). Jede Datei wird vor der Übernahme mit dem Kern gelesen; nur
//! lesbare Datensätze zählen, unlesbare werden gemeldet. Datenstand und Ablauf:
//!
//! * Satelliten: Datenstand = jüngste Epoche der Elemente, abgelaufen 14 Tage danach, veraltet ab 3 Tagen
//!   ([`pp_astro::satellites::STALE_AFTER_DAYS`], [`pp_astro::satellites::EXPIRED_AFTER_DAYS`]);
//! * Kometen: Datenstand = jüngste Epoche der Elemente, abgelaufen 1 Jahr danach (Störungen nicht gerechnet).

use crate::jobs::Net;
use crate::store::{Installed, PackageStore};
use crate::{datalog, BBox, OfflineError, OfflineResult};
use pp_astro::comets::{parse_mpc_comets, CometElements};
use pp_astro::satellites::{parse_tle_text, Satellite, EXPIRED_AFTER_DAYS};
use pp_core::time::UtcInstant;
use serde::Serialize;

/// Paket der Satelliten-Bahnelemente.
pub const TLE_ID: &str = "celestrak.tle";
/// Registereintrag CelesTrak.
pub const TLE_REGISTER_ID: &str = "celestrak-gp";
/// Dateiname im Paket.
pub const TLE_FILE: &str = "satellites.tle";
/// Gruppen von CelesTrak: Raumstationen und die hellsten Satelliten.
pub const TLE_URLS: [(&str, &str); 2] = [
    (
        "stations",
        "https://celestrak.org/NORAD/elements/gp.php?GROUP=stations&FORMAT=tle",
    ),
    (
        "visual",
        "https://celestrak.org/NORAD/elements/gp.php?GROUP=visual&FORMAT=tle",
    ),
];
/// Paket der Kometen-Bahnelemente.
pub const COMET_ID: &str = "mpc.comets";
/// Registereintrag MPC.
pub const COMET_REGISTER_ID: &str = "mpc-comet-elements";
/// Dateiname im Paket.
pub const COMET_FILE: &str = "CometEls.txt";
/// Quelle beim MPC.
pub const COMET_URL: &str = "https://www.minorplanetcenter.net/iau/MPCORB/CometEls.txt";
/// Gültigkeit der Kometenelemente nach der jüngsten Epoche [d].
pub const COMET_VALID_DAYS: f64 = 365.0;
const MAX_BYTES: usize = 4 * 1024 * 1024;

/// Ergebnis einer Übernahme.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrbitUpdate {
    /// Gelesene Objekte.
    pub count: usize,
    /// Nicht lesbare Datensätze (Meldungen, höchstens 20).
    pub skipped: Vec<String>,
    /// Datenstand (jüngste Epoche, ISO 8601).
    pub data_date: String,
    /// Abgelaufen ab.
    pub expires_at: String,
    /// Meldung für die Oberfläche.
    pub message: String,
}

fn world() -> BBox {
    BBox {
        min_latitude_deg: -90.0,
        min_longitude_deg: -180.0,
        max_latitude_deg: 90.0,
        max_longitude_deg: 180.0,
    }
}

fn iso(t: f64) -> OfflineResult<String> {
    Ok(UtcInstant::from_unix_seconds(t)
        .map_err(|e| OfflineError::new("E_ORBITS", e.to_string()))?
        .to_iso8601())
}

fn text(bytes: &[u8]) -> OfflineResult<&str> {
    if bytes.len() > MAX_BYTES {
        return Err(OfflineError::new("E_ORBITS", "Datei unerwartet gross (höchstens 4 MB)"));
    }
    std::str::from_utf8(bytes).map_err(|_| OfflineError::new("E_ORBITS", "Datei ist kein Text (UTF-8/ASCII)"))
}

#[allow(clippy::too_many_arguments)]
fn install(
    store: &PackageStore,
    id: &str,
    file: &str,
    label: String,
    layer: &str,
    register: &str,
    bytes: &[u8],
    data_date: String,
    expires_at: String,
    source_url: Option<String>,
) -> OfflineResult<()> {
    let work = store.work_dir(id)?;
    let staging = work.join("pkg");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;
    std::fs::write(staging.join(file), bytes)?;
    let mut m = crate::jobs::base_manifest(id, label, world(), "weltweit".into());
    m.layers = vec![layer.into()];
    m.licence_register_id = register.into();
    m.data_date = data_date;
    m.expires_at = Some(expires_at);
    m.source_url = source_url;
    store.install(&staging, m)?;
    let _ = std::fs::remove_dir_all(&work);
    Ok(())
}

/// Prüft TLE-Text und übernimmt ihn als Satellitenpaket (ersetzt das bisherige).
pub fn install_tle(
    store: &PackageStore,
    bytes: &[u8],
    source: &str,
    source_url: Option<String>,
) -> OfflineResult<OrbitUpdate> {
    let (sats, errors) = parse_tle_text(text(bytes)?);
    if sats.is_empty() {
        return Err(OfflineError::new(
            "E_ORBITS",
            format!("Keine lesbaren Bahnelemente (TLE) gefunden{}", first_error(&errors)),
        ));
    }
    let newest = sats
        .iter()
        .filter_map(|s| s.epoch().ok())
        .map(|e| e.unix_seconds())
        .fold(f64::NEG_INFINITY, f64::max);
    let data_date = iso(newest)?;
    let expires_at = iso(newest + EXPIRED_AFTER_DAYS * 86_400.0)?;
    install(
        store,
        TLE_ID,
        TLE_FILE,
        format!("Satelliten-Bahnelemente ({source}, {} Objekte)", sats.len()),
        "tle",
        TLE_REGISTER_ID,
        bytes,
        data_date.clone(),
        expires_at.clone(),
        source_url,
    )?;
    Ok(OrbitUpdate {
        count: sats.len(),
        message: format!(
            "{} Satelliten übernommen{}; jüngste Epoche {}.",
            sats.len(),
            skipped_text(&errors),
            &data_date[..16]
        ),
        skipped: errors.into_iter().take(20).collect(),
        data_date,
        expires_at,
    })
}

/// Prüft `CometEls.txt` und übernimmt sie als Kometenpaket (ersetzt das bisherige).
pub fn install_comets(
    store: &PackageStore,
    bytes: &[u8],
    source: &str,
    source_url: Option<String>,
) -> OfflineResult<OrbitUpdate> {
    let (comets, errors) = parse_mpc_comets(text(bytes)?);
    if comets.is_empty() {
        return Err(OfflineError::new(
            "E_ORBITS",
            format!(
                "Keine lesbaren Kometenelemente (MPC-Format) gefunden{}",
                first_error(&errors)
            ),
        ));
    }
    let newest_jd = comets
        .iter()
        .filter_map(|c| c.epoch_jd_tt)
        .fold(f64::NEG_INFINITY, f64::max);
    let newest = if newest_jd.is_finite() {
        (newest_jd - 2_440_587.5) * 86_400.0
    } else {
        UtcInstant::parse_iso8601(&datalog::now_utc())
            .map_err(|e| OfflineError::new("E_ORBITS", e.to_string()))?
            .unix_seconds()
    };
    let data_date = iso(newest)?;
    let expires_at = iso(newest + COMET_VALID_DAYS * 86_400.0)?;
    install(
        store,
        COMET_ID,
        COMET_FILE,
        format!("Kometen-Bahnelemente ({source}, {} Kometen)", comets.len()),
        "comets",
        COMET_REGISTER_ID,
        bytes,
        data_date.clone(),
        expires_at.clone(),
        source_url,
    )?;
    Ok(OrbitUpdate {
        count: comets.len(),
        message: format!(
            "{} Kometen übernommen{}; Epoche der Elemente {}.",
            comets.len(),
            skipped_text(&errors),
            &data_date[..10]
        ),
        skipped: errors.into_iter().take(20).collect(),
        data_date,
        expires_at,
    })
}

fn first_error(errors: &[String]) -> String {
    errors.first().map(|e| format!(" (z. B. {e})")).unwrap_or_default()
}

fn skipped_text(errors: &[String]) -> String {
    if errors.is_empty() {
        String::new()
    } else {
        format!(", {} unlesbare Datensätze übersprungen", errors.len())
    }
}

/// Lädt die Gruppen «stations» und «visual» von CelesTrak (nur nach Bestätigung aufrufen) und übernimmt sie.
/// Doppelte Objekte (in beiden Gruppen) bleiben nur einmal.
pub fn update_tle(store: &PackageStore, net: &dyn Net) -> OfflineResult<OrbitUpdate> {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = String::new();
    for (_, url) in TLE_URLS {
        let bytes = net.get(url)?;
        let lines: Vec<&str> = text(&bytes)?
            .lines()
            .map(str::trim_end)
            .filter(|l| !l.trim().is_empty())
            .collect();
        for w in lines.windows(3) {
            if w[1].starts_with("1 ") && w[2].starts_with("2 ") && !w[0].starts_with("1 ") && !w[0].starts_with("2 ") {
                let id = w[1].get(2..7).unwrap_or("").trim().to_owned();
                if seen.insert(id) {
                    out.push_str(&format!("{}\n{}\n{}\n", w[0], w[1], w[2]));
                }
            }
        }
    }
    install_tle(
        store,
        out.as_bytes(),
        "CelesTrak stations + visual",
        Some(TLE_URLS[0].1.into()),
    )
}

/// Lädt `CometEls.txt` vom MPC (nur nach Bestätigung aufrufen) und übernimmt sie.
pub fn update_comets(store: &PackageStore, net: &dyn Net) -> OfflineResult<OrbitUpdate> {
    let bytes = net.get(COMET_URL)?;
    install_comets(store, &bytes, "MPC", Some(COMET_URL.into()))
}

/// Satelliten aus dem installierten Paket.
pub fn load_satellites(p: &Installed) -> OfflineResult<Vec<Satellite>> {
    let t = std::fs::read_to_string(p.dir.join(TLE_FILE))?;
    Ok(parse_tle_text(&t).0)
}

/// Kometen aus dem installierten Paket.
pub fn load_comets(p: &Installed) -> OfflineResult<Vec<CometElements>> {
    let t = std::fs::read_to_string(p.dir.join(COMET_FILE))?;
    Ok(parse_mpc_comets(&t).0)
}
