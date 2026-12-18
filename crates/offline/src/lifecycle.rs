//! Datenübersicht (OFF-003, P4 Etappe 4): alle Datensätze der App mit Quelle, Stand, Alter, Gültigkeit, Ersatz und
//! Aktualisierung. Bewertet werden Pakete (Manifest `DataPackage` v1), selbst importierte Höhenkacheln und die
//! eingebauten Daten (Schaltsekunden, Zeitzonen, Ephemeriden).
//!
//! Regeln: Ein Ablaufdatum im Manifest (`expiresAt`) gilt zuerst – ab dem Datum «abgelaufen», in den
//! [`Rules::expiring_days`] davor «läuft bald ab». Die Grundkarte gilt nach [`Rules::basemap_stale_days`] als
//! «veraltet» (Strassen, Wege und Gebäude ändern sich). Alle übrigen Datensätze sind feste Ausgaben («unbegrenzt»).

use crate::leapseconds::LEAP_ID;
use crate::store::Manifest;
use pp_core::time::leap_seconds;
use pp_core::time::UtcInstant;
use serde::{Deserialize, Serialize};

/// Regeln für Alter und Ablauf.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rules {
    /// Grundkarte gilt nach so vielen Tagen als veraltet (1–3650).
    pub basemap_stale_days: u32,
    /// «Läuft bald ab» so viele Tage vor dem Ablaufdatum.
    pub expiring_days: u32,
}

impl Default for Rules {
    fn default() -> Self {
        Rules {
            basemap_stale_days: 365,
            expiring_days: 30,
        }
    }
}

impl Rules {
    /// Prüft die Grenzen.
    pub fn validate(&self) -> crate::OfflineResult<()> {
        if !(1..=3650).contains(&self.basemap_stale_days) || self.expiring_days > 365 {
            return Err(crate::OfflineError::new(
                "E_PROVIDER",
                "Grundkarte veraltet nach 1–3650 Tagen; Vorwarnung höchstens 365 Tage",
            ));
        }
        Ok(())
    }
}

const RULES_FILE: &str = "lifecycle.json";

/// Regeln aus dem Paketordner (fehlt die Datei: Standard).
pub fn load_rules(root: &std::path::Path) -> Rules {
    std::fs::read(root.join(RULES_FILE))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Speichert die Regeln im Paketordner.
pub fn save_rules(root: &std::path::Path, rules: &Rules) -> crate::OfflineResult<()> {
    rules.validate()?;
    std::fs::write(
        root.join(RULES_FILE),
        serde_json::to_vec_pretty(rules).map_err(|e| crate::OfflineError::new("E_PROVIDER", e.to_string()))?,
    )?;
    Ok(())
}

/// Zustand eines Datensatzes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum State {
    /// Innerhalb der Gültigkeit.
    Current,
    /// Ablaufdatum in den nächsten Tagen.
    Expiring,
    /// Ablaufdatum überschritten.
    Expired,
    /// Älter als die Regel erlaubt.
    Stale,
    /// Feste Ausgabe ohne Ablauf.
    Unlimited,
}

/// Aktualisierung, die die App anbietet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Update {
    /// Grundkarte für dasselbe Gebiet und denselben Zoom neu laden (Download-Manager).
    Basemap,
    /// Schaltsekundentabelle von der IERS laden.
    LeapSeconds,
    /// Bahnelemente der Satelliten von CelesTrak laden.
    Satellites,
    /// Bahnelemente der Kometen vom MPC laden.
    Comets,
    /// Wetterprognose von Open-Meteo laden.
    Weather,
}

/// Ein Datensatz.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataSet {
    /// ID (Paket-ID, Kachelname oder `builtin.*`).
    pub id: String,
    /// Anzeigename.
    pub label: String,
    /// `PACKAGE`, `DEM_IMPORT` oder `BUILTIN`.
    pub category: &'static str,
    /// Registereintrag.
    pub register_id: String,
    /// Stand/Version.
    pub version: String,
    /// Datenstand (UTC).
    pub data_date: Option<String>,
    /// Alter [Tage].
    pub age_days: Option<i64>,
    /// Gültig bis (UTC).
    pub valid_until: Option<String>,
    /// Zustand.
    pub state: State,
    /// Begründung des Zustands.
    pub reason: String,
    /// Ersatz, solange der Datensatz fehlt oder veraltet ist.
    pub fallback: String,
    /// Angebotene Aktualisierung.
    pub update: Option<Update>,
    /// Grösse [Byte] (Pakete).
    pub size_bytes: Option<u64>,
}

/// Selbst importierte Höhenkachel.
#[derive(Debug, Clone, PartialEq)]
pub struct DemImport {
    /// Kachelname.
    pub name: String,
    /// Quellversion.
    pub version: String,
}

fn secs(iso: &str) -> Option<f64> {
    UtcInstant::parse_iso8601(iso).ok().map(|t| t.unix_seconds())
}

fn day(iso: &str) -> String {
    iso.get(..10).unwrap_or(iso).to_string()
}

fn age_days(date: &str, now: f64) -> Option<i64> {
    secs(date).map(|d| ((now - d) / 86_400.0).floor() as i64)
}

/// Bewertet ein Ablaufdatum.
fn by_expiry(expires: &str, now: f64, rules: &Rules) -> (State, String) {
    match secs(expires) {
        Some(e) if now >= e => (State::Expired, format!("abgelaufen am {}", day(expires))),
        Some(e) if now >= e - f64::from(rules.expiring_days) * 86_400.0 => {
            let left = ((e - now) / 86_400.0).ceil() as i64;
            (
                State::Expiring,
                format!("läuft am {} ab (in {left} Tagen)", day(expires)),
            )
        }
        _ => (State::Current, format!("gültig bis {}", day(expires))),
    }
}

fn package(m: &Manifest, now: f64, rules: &Rules) -> DataSet {
    let layer = m.layers.first().map(String::as_str).unwrap_or("");
    let age = age_days(&m.data_date, now);
    let (state, reason, update, fallback) = if layer == "tle" {
        // Eigene Regel: «veraltet» ab 3 Tagen, «abgelaufen» ab 14 Tagen (kein «läuft bald ab»).
        let (expired, _) = by_expiry(m.expires_at.as_deref().unwrap_or(""), now, rules);
        let stale = pp_astro::satellites::STALE_AFTER_DAYS as i64;
        let expires = day(m.expires_at.as_deref().unwrap_or(""));
        let (s, r) = if expired == State::Expired {
            (
                State::Expired,
                format!("abgelaufen am {expires} (14 Tage nach der jüngsten Epoche) – Überflüge nur mit Warnung"),
            )
        } else if age.is_some_and(|a| a >= stale) {
            (
                State::Stale,
                format!(
                    "jüngste Bahnelemente älter als {stale} Tage – Überflugzeiten können um Sekunden abweichen; \
                     abgelaufen ab {expires}"
                ),
            )
        } else {
            (
                State::Current,
                format!("jünger als {stale} Tage; abgelaufen ab {expires}"),
            )
        };
        (
            s,
            r,
            Some(Update::Satellites),
            String::from("ältere Bahnelemente bleiben nutzbar (mit Warnung); eigene TLE-Datei importieren"),
        )
    } else if layer == "forecast" {
        // Eigene Regel (MET-004): «veraltet» ab 12 h nach dem Modelllauf, «abgelaufen» 48 h danach.
        let (expired, _) = by_expiry(m.expires_at.as_deref().unwrap_or(""), now, rules);
        let age_h = secs(&m.data_date).map(|d| (now - d) / 3600.0);
        let stale = crate::weather::STALE_AFTER_H;
        let expires = m
            .expires_at
            .as_deref()
            .map(|e| e.get(..16).unwrap_or(e).replace('T', " "))
            .unwrap_or_default();
        let (s, r) = if expired == State::Expired {
            (
                State::Expired,
                format!("abgelaufen am {expires} UTC (48 Stunden nach dem Modelllauf) – keine aktuelle Prognose mehr"),
            )
        } else if age_h.is_some_and(|h| h >= stale) {
            (
                State::Stale,
                format!(
                    "Modelllauf älter als {stale:.0} Stunden – neuere Läufe liegen vor; abgelaufen ab {expires} UTC"
                ),
            )
        } else {
            (
                State::Current,
                format!("Modelllauf jünger als {stale:.0} Stunden; abgelaufen ab {expires} UTC"),
            )
        };
        (
            s,
            r,
            Some(Update::Weather),
            String::from(
                "letzte Prognose bleibt sichtbar (mit Stand und Ablauf); danach gilt keine konkrete Vorhersage",
            ),
        )
    } else if layer == "comets" {
        let (s, r) = by_expiry(m.expires_at.as_deref().unwrap_or(""), now, rules);
        (
            s,
            format!("{r} (Bahnelemente ohne Störungsrechnung, 1 Jahr ab Epoche)"),
            Some(Update::Comets),
            String::from("ältere Elemente bleiben nutzbar (mit Warnung); CometEls.txt importieren"),
        )
    } else if let Some(exp) = &m.expires_at {
        let (s, r) = by_expiry(exp, now, rules);
        (s, r, None, String::from("älterer Stand bleibt nutzbar"))
    } else if layer == "basemap" {
        let stale = age.is_some_and(|a| a >= i64::from(rules.basemap_stale_days));
        let reason = if stale {
            format!(
                "älter als {} Tage (Regel für die Grundkarte) – Wege, Strassen und Gebäude können sich geändert haben",
                rules.basemap_stale_days
            )
        } else {
            format!(
                "jünger als {} Tage (Regel für die Grundkarte)",
                rules.basemap_stale_days
            )
        };
        (
            if stale { State::Stale } else { State::Current },
            reason,
            Some(Update::Basemap),
            String::from("bisheriges Kartenpaket bleibt nutzbar; online OpenFreeMap (mit Zustimmung)"),
        )
    } else {
        let fallback = match layer {
            "glyphs" => "ohne Schriften keine Beschriftungen in der Offline-Karte",
            "stars" => "ohne Sternpaket keine Sterne im Sucher",
            "lightpollution" => "ohne Paket keine Himmelshelligkeit aus dem Atlas",
            "canopy" => "ohne Paket rechnet die Sichtlinie nur mit dem Gelände",
            "dem" => "Copernicus-Download oder Import einer Kachel",
            _ => "–",
        };
        (
            State::Unlimited,
            String::from("feste Ausgabe ohne Ablaufdatum"),
            None,
            String::from(fallback),
        )
    };
    DataSet {
        id: m.id.clone(),
        label: m.label.clone(),
        category: "PACKAGE",
        register_id: m.licence_register_id.clone(),
        version: format!("Stand {}", day(&m.data_date)),
        data_date: Some(m.data_date.clone()),
        age_days: age,
        valid_until: m.expires_at.clone(),
        state,
        reason,
        fallback,
        update,
        size_bytes: Some(m.size_bytes),
    }
}

/// Alle Datensätze. `now` = jetzt (UTC, ISO 8601).
pub fn assess(manifests: &[Manifest], dem_imports: &[DemImport], now: &str, rules: &Rules) -> Vec<DataSet> {
    let now_s = secs(now).unwrap_or(0.0);
    let mut out = Vec::new();
    // Schaltsekunden: die verwendete Tabelle (eingebaut oder Paket).
    let t = leap_seconds::current();
    let expires = format!("{}T00:00:00Z", t.valid_until_iso());
    let (state, reason) = by_expiry(&expires, now_s, rules);
    let pkg = manifests.iter().find(|m| m.id == LEAP_ID);
    out.push(DataSet {
        id: LEAP_ID.into(),
        label: String::from("Schaltsekunden TAI−UTC (IERS Bulletin C)"),
        category: if leap_seconds::is_installed() {
            "PACKAGE"
        } else {
            "BUILTIN"
        },
        register_id: String::from("iers-leap-seconds"),
        version: if leap_seconds::is_installed() {
            t.version.clone()
        } else {
            format!("{} (eingebaut)", t.version)
        },
        data_date: pkg.map(|m| m.data_date.clone()),
        age_days: pkg.and_then(|m| age_days(&m.data_date, now_s)),
        valid_until: Some(expires),
        state,
        reason: if state == State::Expired {
            format!("{reason} – Zeitrechnungen danach tragen eine Warnung")
        } else {
            reason
        },
        fallback: String::from("eingebaute Tabelle; nach Ablauf Warnung bei Zeitrechnungen"),
        update: Some(Update::LeapSeconds),
        size_bytes: pkg.map(|m| m.size_bytes),
    });
    out.push(DataSet {
        id: String::from("builtin.tzdb"),
        label: String::from("Zeitzonen (IANA tz database)"),
        category: "BUILTIN",
        register_id: String::from("iana-tzdb"),
        version: format!("{} (eingebaut)", pp_core::time::local::tzdb_version()),
        data_date: None,
        age_days: None,
        valid_until: None,
        state: State::Unlimited,
        reason: String::from("mit der App aktualisiert; künftige Regeländerungen einzelner Länder fehlen"),
        fallback: String::from("–"),
        update: None,
        size_bytes: None,
    });
    out.push(DataSet {
        id: String::from("builtin.sofa"),
        label: String::from("Sonne, Mond und Planeten (SOFA, plan94)"),
        category: "BUILTIN",
        register_id: String::from("sofa-ephemerides"),
        version: String::from("Formeln, eingebaut"),
        data_date: None,
        age_days: None,
        valid_until: None,
        state: State::Unlimited,
        reason: String::from("Formeln ohne Ablauf (Planeten ausgelegt für die Jahre 1000–3000)"),
        fallback: String::from("–"),
        update: None,
        size_bytes: None,
    });
    for m in manifests.iter().filter(|m| m.id != LEAP_ID) {
        out.push(package(m, now_s, rules));
    }
    for d in dem_imports {
        out.push(DataSet {
            id: d.name.clone(),
            label: format!("Höhenkachel {} (importiert)", d.name),
            category: "DEM_IMPORT",
            register_id: String::from("copernicus-dem"),
            version: d.version.clone(),
            data_date: None,
            age_days: None,
            valid_until: None,
            state: State::Unlimited,
            reason: String::from("feste Ausgabe ohne Ablaufdatum"),
            fallback: String::from("Copernicus-Download"),
            update: None,
            size_bytes: None,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(id: &str, layer: &str, date: &str, expires: Option<&str>) -> Manifest {
        let mut m = crate::jobs::base_manifest(
            id,
            id.into(),
            crate::BBox {
                min_latitude_deg: 46.0,
                min_longitude_deg: 7.0,
                max_latitude_deg: 47.0,
                max_longitude_deg: 8.0,
            },
            "Test".into(),
        );
        m.layers = vec![layer.into()];
        m.data_date = date.into();
        m.expires_at = expires.map(String::from);
        m
    }

    #[test]
    fn states_follow_the_rules() {
        let rules = Rules {
            basemap_stale_days: 2,
            expiring_days: 30,
        };
        let now = "2026-12-18T12:00:00Z";
        let list = assess(
            &[
                manifest("protomaps.basemap.a", "basemap", "2026-12-15T00:00:00Z", None),
                manifest("protomaps.basemap.b", "basemap", "2026-12-17T00:00:00Z", None),
                manifest("x.old", "weather", "2026-12-01T00:00:00Z", Some("2026-12-18T00:00:00Z")),
                manifest(
                    "x.soon",
                    "weather",
                    "2026-12-01T00:00:00Z",
                    Some("2027-01-10T00:00:00Z"),
                ),
                manifest("stars.hipparcos", "stars", "2026-12-16T18:41:22Z", None),
            ],
            &[DemImport {
                name: "N46E007".into(),
                version: "GLO-30".into(),
            }],
            now,
            &rules,
        );
        let get = |id: &str| list.iter().find(|d| d.id == id).expect(id);
        let a = get("protomaps.basemap.a");
        assert_eq!(
            (a.state, a.age_days, a.update),
            (State::Stale, Some(3), Some(Update::Basemap))
        );
        assert_eq!(get("protomaps.basemap.b").state, State::Current);
        assert_eq!(get("x.old").state, State::Expired);
        let soon = get("x.soon");
        assert_eq!(soon.state, State::Expiring);
        assert!(soon.reason.contains("in 23 Tagen"), "{}", soon.reason);
        assert_eq!(get("stars.hipparcos").state, State::Unlimited);
        assert_eq!(get("N46E007").category, "DEM_IMPORT");
        // Eingebaute Schaltsekunden (Bulletin C 72): am 2026-12-18 gültig, am 2027-06-01 «läuft bald ab», danach abgelaufen.
        let leap = get(LEAP_ID);
        assert_eq!(leap.update, Some(Update::LeapSeconds));
        if !leap_seconds::is_installed() {
            assert_eq!(leap.state, State::Current);
            let later = assess(&[], &[], "2027-06-01T00:00:00Z", &rules);
            assert_eq!(later[0].state, State::Expiring);
            let expired = assess(&[], &[], "2027-06-28T00:00:00Z", &rules);
            assert_eq!(expired[0].state, State::Expired);
            assert!(expired[0].reason.contains("Warnung"));
        }
        assert!(get("builtin.tzdb").version.len() >= 5);
    }
}
