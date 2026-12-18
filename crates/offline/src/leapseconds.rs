//! Schaltsekundentabelle als Paket (OFF-003, P4 Etappe 4): IERS-Datei `Leap_Second.dat` laden oder importieren,
//! gegen die eingebaute Tabelle prüfen ([`pp_core::time::leap_seconds::check`]) und mit Ablaufdatum
//! («File expires on …») als Paket übernehmen. Beim Start wird ein vorhandenes Paket in den Kern übernommen,
//! wenn es länger gilt als die eingebaute Tabelle.

use crate::jobs::Net;
use crate::store::{Installed, PackageStore};
use crate::{datalog, BBox, OfflineError, OfflineResult};
use pp_core::time::leap_seconds::{self, LeapTable};
use serde::Serialize;

/// Paket-ID.
pub const LEAP_ID: &str = "iers.leap-seconds";
/// Quelle (IERS Earth Orientation Center, Observatoire de Paris).
pub const LEAP_URL: &str = "https://hpiers.obspm.fr/iers/bul/bulc/Leap_Second.dat";
/// Registereintrag.
pub const LEAP_REGISTER_ID: &str = "iers-leap-seconds";
/// Dateiname im Paket.
pub const LEAP_FILE: &str = "Leap_Second.dat";

/// Ergebnis einer Aktualisierung.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeapUpdate {
    /// `true`, wenn ein neuerer Stand übernommen wurde.
    pub installed: bool,
    /// Stand der gelesenen Datei.
    pub version: String,
    /// Gültig bis (JJJJ-MM-TT).
    pub valid_until: String,
    /// Meldung für die Oberfläche.
    pub message: String,
}

fn days(t: (i32, u32, u32)) -> i64 {
    i64::from(t.0) * 372 + i64::from(t.1) * 31 + i64::from(t.2)
}

fn iso_day(t: (i32, u32, u32)) -> String {
    format!("{:04}-{:02}-{:02}T00:00:00Z", t.0, t.1, t.2)
}

/// Prüft eine IERS-Datei und übernimmt sie, wenn sie länger gilt als die verwendete Tabelle.
pub fn install_bytes(store: &PackageStore, bytes: &[u8], source_url: Option<String>) -> OfflineResult<LeapUpdate> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| OfflineError::new("E_LEAP_TABLE", "Leap_Second.dat ist keine Textdatei"))?;
    let table = leap_seconds::parse_iers(text).map_err(|e| OfflineError::new("E_LEAP_TABLE", e.to_string()))?;
    let current = leap_seconds::current();
    let label = "Schaltsekunden TAI−UTC (IERS)";
    if days(table.valid_until) < days(current.valid_until) {
        return Err(OfflineError::new(
            "E_LEAP_TABLE",
            format!(
                "Die Datei ({}, gültig bis {}) ist älter als die verwendete Tabelle ({}, gültig bis {}).",
                table.version,
                table.valid_until_iso(),
                current.version,
                current.valid_until_iso()
            ),
        ));
    }
    if days(table.valid_until) == days(current.valid_until) && table.entries == current.entries {
        let message = format!(
            "Kein neuerer Stand: {} ist gültig bis {}.",
            table.version,
            table.valid_until_iso()
        );
        datalog::append(store.root(), datalog::Action::Checked, LEAP_ID, label, &message);
        return Ok(LeapUpdate {
            installed: false,
            valid_until: table.valid_until_iso(),
            version: table.version,
            message,
        });
    }
    let work = store.work_dir(LEAP_ID)?;
    let staging = work.join("pkg");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;
    std::fs::write(staging.join(LEAP_FILE), bytes)?;
    let mut m = crate::jobs::base_manifest(
        LEAP_ID,
        format!("{label}, {}", table.version),
        BBox {
            min_latitude_deg: -90.0,
            min_longitude_deg: -180.0,
            max_latitude_deg: 90.0,
            max_longitude_deg: 180.0,
        },
        "weltweit".into(),
    );
    m.layers = vec!["leapseconds".into()];
    m.licence_register_id = LEAP_REGISTER_ID.into();
    // Datenstand = Monat der Ausgabe des Bulletins.
    let issued = table
        .version
        .rsplit('(')
        .next()
        .and_then(|s| s.strip_suffix(')'))
        .map(|ym| format!("{ym}-01T00:00:00Z"))
        .unwrap_or_else(datalog::now_utc);
    m.data_date = issued;
    m.expires_at = Some(iso_day(table.valid_until));
    m.source_url = source_url;
    store.install(&staging, m)?;
    let _ = std::fs::remove_dir_all(&work);
    let message = format!("Übernommen: {}, gültig bis {}.", table.version, table.valid_until_iso());
    leap_seconds::install(table.clone()).map_err(|e| OfflineError::new("E_LEAP_TABLE", e.to_string()))?;
    Ok(LeapUpdate {
        installed: true,
        valid_until: table.valid_until_iso(),
        version: table.version,
        message,
    })
}

/// Lädt die Datei von der IERS (nur nach Bestätigung aufrufen) und übernimmt sie, wenn sie neuer ist.
pub fn update(store: &PackageStore, net: &dyn Net) -> OfflineResult<LeapUpdate> {
    let bytes = net.get(LEAP_URL)?;
    if bytes.len() > 64 * 1024 {
        return Err(OfflineError::new("E_LEAP_TABLE", "Datei unerwartet gross"));
    }
    install_bytes(store, &bytes, Some(LEAP_URL.into()))
}

/// Tabelle eines installierten Pakets.
pub fn load(p: &Installed) -> OfflineResult<LeapTable> {
    let text = std::fs::read_to_string(p.dir.join(LEAP_FILE))?;
    leap_seconds::parse_iers(&text).map_err(|e| OfflineError::new("E_LEAP_TABLE", e.to_string()))
}

/// Übernimmt ein vorhandenes Paket in den Kern (beim Start). Liefert `true`, wenn es länger gilt als die eingebaute
/// Tabelle und übernommen wurde.
pub fn activate(store: &PackageStore) -> OfflineResult<bool> {
    let Some(p) = store.get(LEAP_ID) else {
        return Ok(false);
    };
    let t = load(&p)?;
    leap_seconds::install(t).map_err(|e| OfflineError::new("E_LEAP_TABLE", e.to_string()))
}
