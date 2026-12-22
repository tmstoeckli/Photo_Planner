//! Online-Dienste: Freigabe, Tageskontingent, Warnung und Ersatz (EXT-001, P4 Etappe 4, ADR-0032).
//!
//! Jeder HTTP-Abruf der App läuft durch [`admit`] (in [`crate::fetch`]). Der Server wird einem Dienst aus
//! [`CATALOG`] zugeordnet; unbekannte Server werden abgewiesen (keine ungeprüften Datenquellen, EXT-002). Je Dienst
//! gelten Ein/Aus (Freigabe), ein Tageskontingent (Abrufe je UTC-Tag, leer = ohne Grenze) und eine Warnschwelle.
//! Ist ein Dienst gesperrt oder sein Kontingent erschöpft, liefert der Abruf einen Fehler mit dem Ersatz, den die
//! App ohne diesen Dienst anbietet. Zähler und Einstellungen stehen in `providers.json` im Paketordner.
//!
//! Ohne eingerichtetes Kontingent (Tests, Beispielprogramme) prüft [`admit`] nur, ob der Server bekannt ist.

use crate::{datalog, OfflineError, OfflineResult};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Ein Online-Dienst der App.
#[derive(Debug, Clone, Copy)]
pub struct Provider {
    /// ID (gleich der ID im Daten- und Lizenzregister).
    pub id: &'static str,
    /// Anzeigename.
    pub label: &'static str,
    /// Server (Hostnamen).
    pub hosts: &'static [&'static str],
    /// Wofür die App den Dienst braucht.
    pub purpose: &'static str,
    /// Kosten laut Register.
    pub cost: &'static str,
    /// Was der Dienst vom Standort erfährt.
    pub location: &'static str,
    /// Ersatz, wenn der Dienst gesperrt oder sein Kontingent erschöpft ist.
    pub fallback: &'static str,
    /// `false`: Abrufe laufen nicht über den Kern (z. B. Online-Karte im Browserteil) und werden nicht gezählt.
    pub counted: bool,
    /// Der Dienst braucht einen API-Schlüssel.
    pub needs_key: bool,
    /// Voreingestelltes Tageskontingent (Bitte des Anbieters), solange nichts eingestellt ist.
    pub default_quota: Option<u32>,
}

/// Alle Online-Dienste der App.
pub const CATALOG: &[Provider] = &[
    Provider {
        id: "copernicus-dem",
        label: "Copernicus DEM GLO-30 (AWS Open Data)",
        hosts: &["copernicus-dem-30m.s3.amazonaws.com"],
        purpose: "Höhenkacheln (1°) laden",
        cost: "kostenlos",
        location: "Gebiet als 1°-Kachel (Name der Kachel)",
        fallback: "Bereits geladene Höhenkacheln bleiben nutzbar; weitere Kacheln als Datei importieren \
                   (Einstellungen › Höhenmodell) oder später erneut laden.",
        counted: true,
        needs_key: false,
        default_quota: None,
    },
    Provider {
        id: "protomaps-basemap",
        label: "Protomaps – Grundkarte (tägliche Builds)",
        hosts: &["build-metadata.protomaps.dev", "build.protomaps.com"],
        purpose: "Gebietsauszug der Grundkarte laden",
        cost: "kostenlos",
        location: "Gebiet über die abgerufenen Kachelbereiche",
        fallback: "Bereits geladene Kartenpakete bleiben nutzbar; online zeigt die Karte OpenFreeMap (mit Zustimmung).",
        counted: true,
        needs_key: false,
        default_quota: None,
    },
    Provider {
        id: "protomaps-fonts",
        label: "Protomaps – Schriften der Grundkarte",
        hosts: &["protomaps.github.io"],
        purpose: "Schriften für Beschriftungen laden",
        cost: "kostenlos",
        location: "nichts",
        fallback: "Ohne Schriftenpaket zeigt die Offline-Karte keine Beschriftungen.",
        counted: true,
        needs_key: false,
        default_quota: None,
    },
    Provider {
        id: "hipparcos",
        label: "Hipparcos-Katalog (CDS-Spiegel, Harvard)",
        hosts: &["vizier.cfa.harvard.edu"],
        purpose: "Sternkatalog laden",
        cost: "kostenlos",
        location: "nichts",
        fallback: "Ein vorhandenes Sternpaket bleibt nutzbar; sonst hip_main.dat als Datei importieren.",
        counted: true,
        needs_key: false,
        default_quota: None,
    },
    Provider {
        id: "eth-canopy-height",
        label: "ETH Global Canopy Height (libdrive ETH)",
        hosts: &["libdrive.ethz.ch"],
        purpose: "Vegetationshöhe für ein Gebiet laden",
        cost: "kostenlos",
        location: "Gebiet über die abgerufenen Kachelbereiche (3°)",
        fallback:
            "Bereits geladene Vegetationspakete bleiben nutzbar; ohne Paket rechnet die Sichtlinie nur mit dem Gelände.",
        counted: true,
        needs_key: false,
        default_quota: None,
    },
    Provider {
        id: "iers-leap-seconds",
        label: "IERS – Schaltsekunden (Bulletin C)",
        hosts: &["hpiers.obspm.fr"],
        purpose: "Schaltsekundentabelle aktualisieren",
        cost: "kostenlos",
        location: "nichts",
        fallback: "Die eingebaute Tabelle gilt weiter; nach ihrem Ablauf tragen Zeitrechnungen eine Warnung. \
                   Leap_Second.dat kann auch als Datei importiert werden.",
        counted: true,
        needs_key: false,
        default_quota: None,
    },
    Provider {
        id: "celestrak-gp",
        label: "CelesTrak – Bahnelemente von Satelliten (GP)",
        hosts: &["celestrak.org"],
        purpose: "Bahnelemente (TLE) der Raumstationen und hellen Satelliten laden",
        cost: "kostenlos",
        location: "nichts",
        fallback: "Bereits geladene Bahnelemente bleiben nutzbar (mit Altersangabe und Warnung); eigene TLE-Datei \
                   importieren (Himmel › Satelliten).",
        counted: true,
        needs_key: false,
        // CelesTrak bittet, dieselben Daten höchstens alle 2 h abzurufen (2 Abrufe je Aktualisierung).
        default_quota: Some(12),
    },
    Provider {
        id: "mpc-comet-elements",
        label: "Minor Planet Center – Bahnelemente der Kometen",
        hosts: &["www.minorplanetcenter.net"],
        purpose: "Bahnelemente aller Kometen laden (CometEls.txt)",
        cost: "kostenlos",
        location: "nichts",
        fallback: "Bereits geladene Bahnelemente bleiben nutzbar (Warnung ab 1 Jahr nach der Epoche); CometEls.txt \
                   als Datei importieren (Himmel › Kometen).",
        counted: true,
        needs_key: false,
        default_quota: None,
    },
    Provider {
        id: "open-meteo",
        label: "Open-Meteo – Wetterprognose (ICON-CH, ECMWF, GFS)",
        hosts: &["api.open-meteo.com"],
        purpose: "Wetterprognose mehrerer Modelle für den Standort laden (Wetter)",
        cost: "kostenlos (nichtkommerziell, CC BY 4.0)",
        location: "Breite und Länge, auf 0,01° (rund 1 km) gerundet",
        fallback: "Die zuletzt geladene Prognose bleibt sichtbar (mit Stand und Ablauf); eine gesicherte Antwort kann \
                   als Datei importiert werden (Wetter). Ohne Prognose gilt keine konkrete Wettervorhersage.",
        counted: true,
        needs_key: false,
        // Eine Aktualisierung = 5 Abrufe (Prognose und 4 Modellangaben); der Dienst erlaubt 10 000 Abrufe je Tag.
        default_quota: Some(60),
    },
    Provider {
        id: "openfreemap-tiles",
        label: "OpenFreeMap – Online-Karte",
        hosts: &["tiles.openfreemap.org"],
        purpose: "Online-Karte anzeigen (nur mit Zustimmung)",
        cost: "kostenlos",
        location: "Kartenausschnitt",
        fallback: "Kartenmodus «Offline aus Paketen».",
        counted: false,
        needs_key: false,
        default_quota: None,
    },
    Provider {
        id: "swisstopo-geodata",
        label: "swisstopo – Höhenmodell swissALTI3D",
        hosts: &["data.geo.admin.ch"],
        purpose:
            "Höhenkacheln swissALTI3D (2 m) für ein Gebiet in der Schweiz laden (nur nach Bestätigung des Downloads)",
        cost: "kostenlos (Quellenangabe © swisstopo)",
        location: "Rechteck des gewählten Gebiets",
        fallback: "Höhenmodell Copernicus (30 m).",
        counted: true,
        needs_key: false,
        default_quota: None,
    },
    Provider {
        id: "swisstopo-wmts",
        label: "swisstopo – Landeskarte, Luftbild und Schutzgebiete",
        hosts: &["wmts.geo.admin.ch"],
        purpose: "Landeskarte, Luftbild und Schutzgebiete in der Online-Karte anzeigen (nur mit Zustimmung)",
        cost: "kostenlos (Fair Use)",
        location: "Kartenausschnitt",
        fallback: "Online-Karte ohne diese Ebenen.",
        counted: false,
        needs_key: false,
        default_quota: None,
    },
    Provider {
        id: "nasa-gibs",
        label: "NASA GIBS – Nachtlichter",
        hosts: &["gibs.earthdata.nasa.gov"],
        purpose: "Nachtlichter in der Online-Karte anzeigen (nur mit Zustimmung)",
        cost: "kostenlos",
        location: "Kartenausschnitt",
        fallback: "Online-Karte ohne Nachtlichter.",
        counted: false,
        needs_key: false,
        default_quota: None,
    },
];

/// Dienst eines Servers.
pub fn provider_for_url(url: &str) -> Option<&'static Provider> {
    let rest = url.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next()?.split(':').next()?;
    CATALOG
        .iter()
        .find(|p| p.hosts.iter().any(|h| h.eq_ignore_ascii_case(host)))
}

/// Dienst nach ID.
pub fn provider(id: &str) -> Option<&'static Provider> {
    CATALOG.iter().find(|p| p.id == id)
}

/// Einstellungen eines Dienstes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderSettings {
    /// Freigegeben (Abrufe erlaubt).
    pub enabled: bool,
    /// Höchstzahl Abrufe je UTC-Tag; `None` = ohne Grenze.
    pub daily_quota: Option<u32>,
    /// Warnung ab diesem Anteil des Kontingents (0 < x ≤ 1).
    pub warn_at_fraction: f64,
}

impl Default for ProviderSettings {
    fn default() -> Self {
        ProviderSettings {
            enabled: true,
            daily_quota: None,
            warn_at_fraction: 0.8,
        }
    }
}

/// Zustand eines Dienstes für die Oberfläche.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderStatus {
    /// ID.
    pub id: String,
    /// Anzeigename.
    pub label: String,
    /// Zweck.
    pub purpose: String,
    /// Server.
    pub hosts: Vec<String>,
    /// Kosten.
    pub cost: String,
    /// Was der Dienst vom Standort erfährt.
    pub location: String,
    /// Ersatz.
    pub fallback: String,
    /// Wird gezählt.
    pub counted: bool,
    /// Braucht einen Schlüssel.
    pub needs_key: bool,
    /// Einstellungen.
    pub settings: ProviderSettings,
    /// Abrufe heute (UTC-Tag).
    pub used_today: u32,
    /// UTC-Tag der Zählung.
    pub day: String,
    /// `OK`, `WARN` (Warnschwelle erreicht), `EXHAUSTED` (Kontingent erschöpft) oder `DISABLED`.
    pub state: &'static str,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LedgerFile {
    #[serde(default)]
    providers: BTreeMap<String, ProviderSettings>,
    #[serde(default)]
    day: String,
    #[serde(default)]
    used: BTreeMap<String, u32>,
}

/// Zähler und Einstellungen aller Dienste (Datei `providers.json`).
#[derive(Debug)]
pub struct Ledger {
    path: PathBuf,
    log_root: Option<PathBuf>,
    data: LedgerFile,
}

fn today() -> String {
    datalog::now_utc().get(..10).unwrap_or_default().to_string()
}

impl Ledger {
    /// Öffnet (oder legt an) die Zählerdatei im Ordner `root`; Sperren werden ins Protokoll dieses Ordners geschrieben.
    pub fn open(root: &Path) -> OfflineResult<Self> {
        let path = root.join("providers.json");
        let data = match std::fs::read(&path) {
            Ok(b) => serde_json::from_slice(&b)
                .map_err(|e| OfflineError::new("E_PROVIDER", format!("providers.json unlesbar: {e}")))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => LedgerFile::default(),
            Err(e) => return Err(e.into()),
        };
        Ok(Ledger {
            path,
            log_root: Some(root.to_path_buf()),
            data,
        })
    }

    fn save(&self) -> OfflineResult<()> {
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(
            &tmp,
            serde_json::to_vec_pretty(&self.data).map_err(|e| OfflineError::new("E_PROVIDER", e.to_string()))?,
        )?;
        std::fs::rename(&tmp, &self.path)?;
        Ok(())
    }

    fn roll(&mut self, day: &str) {
        if self.data.day != day {
            self.data.day = day.to_string();
            self.data.used.clear();
        }
    }

    /// Einstellungen eines Dienstes.
    pub fn settings(&self, id: &str) -> ProviderSettings {
        self.data
            .providers
            .get(id)
            .cloned()
            .unwrap_or_else(|| ProviderSettings {
                daily_quota: provider(id).and_then(|p| p.default_quota),
                ..ProviderSettings::default()
            })
    }

    /// Ändert die Einstellungen eines Dienstes.
    pub fn set_settings(&mut self, id: &str, s: ProviderSettings) -> OfflineResult<()> {
        if provider(id).is_none() {
            return Err(OfflineError::new(
                "E_PROVIDER_UNKNOWN",
                format!("Dienst '{id}' unbekannt"),
            ));
        }
        if !(s.warn_at_fraction > 0.0 && s.warn_at_fraction <= 1.0) {
            return Err(OfflineError::new(
                "E_PROVIDER",
                "Warnschwelle muss zwischen 0 und 100 % liegen",
            ));
        }
        self.data.providers.insert(id.to_string(), s);
        self.save()
    }

    /// Erlaubt einen Abruf (zählt ihn) oder weist ihn mit Ersatz ab. `day` = UTC-Tag `JJJJ-MM-TT`.
    pub fn admit_on(&mut self, url: &str, day: &str) -> OfflineResult<()> {
        let p = provider_for_url(url).ok_or_else(|| unknown(url))?;
        self.roll(day);
        let s = self.settings(p.id);
        let used = self.data.used.get(p.id).copied().unwrap_or(0);
        let blocked = if !s.enabled {
            Some(OfflineError::new(
                "E_PROVIDER_DISABLED",
                format!(
                    "{} ist ausgeschaltet (Einstellungen › Online-Dienste). Ersatz: {}",
                    p.label, p.fallback
                ),
            ))
        } else if s.daily_quota.is_some_and(|q| used >= q) {
            Some(OfflineError::new(
                "E_QUOTA_EXHAUSTED",
                format!(
                    "Tageskontingent für {} erschöpft ({used} von {} Abrufen heute, UTC). Ersatz: {} \
                     Das Kontingent lässt sich unter Einstellungen › Online-Dienste ändern.",
                    p.label,
                    s.daily_quota.unwrap_or(0),
                    p.fallback
                ),
            ))
        } else {
            None
        };
        if let Some(e) = blocked {
            if let Some(root) = &self.log_root {
                datalog::append(root, datalog::Action::Blocked, p.id, p.label, &e.message);
            }
            return Err(e);
        }
        self.data.used.insert(p.id.to_string(), used + 1);
        self.save()
    }

    /// Zustand aller Dienste am UTC-Tag `day`.
    pub fn status_on(&mut self, day: &str) -> Vec<ProviderStatus> {
        self.roll(day);
        CATALOG
            .iter()
            .map(|p| {
                let settings = self.settings(p.id);
                let used_today = self.data.used.get(p.id).copied().unwrap_or(0);
                let state = if !settings.enabled {
                    "DISABLED"
                } else {
                    match settings.daily_quota {
                        Some(q) if used_today >= q => "EXHAUSTED",
                        Some(q) if f64::from(used_today) >= settings.warn_at_fraction * f64::from(q) => "WARN",
                        _ => "OK",
                    }
                };
                ProviderStatus {
                    id: p.id.into(),
                    label: p.label.into(),
                    purpose: p.purpose.into(),
                    hosts: p.hosts.iter().map(|h| (*h).to_string()).collect(),
                    cost: p.cost.into(),
                    location: p.location.into(),
                    fallback: p.fallback.into(),
                    counted: p.counted,
                    needs_key: p.needs_key,
                    settings,
                    used_today,
                    day: day.to_string(),
                    state,
                }
            })
            .collect()
    }
}

fn unknown(url: &str) -> OfflineError {
    OfflineError::new(
        "E_PROVIDER_UNKNOWN",
        format!("Server nicht im Daten- und Lizenzregister der App, Abruf abgewiesen: {url}"),
    )
}

static GATE: Mutex<Option<Ledger>> = Mutex::new(None);

/// Richtet die Zählung für die App ein (Ordner mit `providers.json`).
pub fn install_gate(root: &Path) -> OfflineResult<()> {
    let ledger = Ledger::open(root)?;
    if let Ok(mut g) = GATE.lock() {
        *g = Some(ledger);
    }
    Ok(())
}

/// Prüft und zählt einen Abruf (aufgerufen vor jedem HTTP-Abruf).
pub fn admit(url: &str) -> OfflineResult<()> {
    let mut g = GATE
        .lock()
        .map_err(|_| OfflineError::new("E_PROVIDER", "Zählung nicht verfügbar"))?;
    match g.as_mut() {
        Some(l) => l.admit_on(url, &today()),
        None => provider_for_url(url).map(|_| ()).ok_or_else(|| unknown(url)),
    }
}

/// Zustand aller Dienste (leer, wenn die Zählung nicht eingerichtet ist).
pub fn status() -> Vec<ProviderStatus> {
    GATE.lock()
        .ok()
        .and_then(|mut g| g.as_mut().map(|l| l.status_on(&today())))
        .unwrap_or_default()
}

/// Ändert die Einstellungen eines Dienstes.
pub fn set_settings(id: &str, s: ProviderSettings) -> OfflineResult<()> {
    let mut g = GATE
        .lock()
        .map_err(|_| OfflineError::new("E_PROVIDER", "Zählung nicht verfügbar"))?;
    g.as_mut()
        .ok_or_else(|| OfflineError::new("E_PROVIDER", "Zählung nicht eingerichtet"))?
        .set_settings(id, s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pp-providers-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("Ordner");
        d
    }

    #[test]
    fn hosts_map_to_register_ids() {
        assert_eq!(
            provider_for_url("https://copernicus-dem-30m.s3.amazonaws.com/x/y.tif").map(|p| p.id),
            Some("copernicus-dem")
        );
        assert_eq!(
            provider_for_url("https://build.protomaps.com/20261218.pmtiles").map(|p| p.id),
            Some("protomaps-basemap")
        );
        assert_eq!(
            provider_for_url("https://hpiers.obspm.fr/iers/bul/bulc/Leap_Second.dat").map(|p| p.id),
            Some("iers-leap-seconds")
        );
        assert!(provider_for_url("https://example.com/x").is_none());
        assert!(provider_for_url("http://hpiers.obspm.fr/x").is_none(), "nur HTTPS");
        assert!(provider_for_url("https://hpiers.obspm.fr.example.com/x").is_none());
    }

    /// Abnahme EXT-001: erschöpftes Kontingent → verständlicher Ersatz, Sperre im Protokoll, nächster Tag frei.
    #[test]
    fn exhausted_quota_names_the_fallback() {
        let root = tmp("quota");
        let url = "https://copernicus-dem-30m.s3.amazonaws.com/a.tif";
        let mut l = Ledger::open(&root).expect("öffnen");
        l.set_settings(
            "copernicus-dem",
            ProviderSettings {
                enabled: true,
                daily_quota: Some(2),
                warn_at_fraction: 0.5,
            },
        )
        .expect("setzen");
        l.admit_on(url, "2026-12-18").expect("1");
        let st = l.status_on("2026-12-18");
        assert_eq!(
            st.iter().find(|s| s.id == "copernicus-dem").map(|s| s.state),
            Some("WARN")
        );
        l.admit_on(url, "2026-12-18").expect("2");
        let e = l.admit_on(url, "2026-12-18").expect_err("3 gesperrt");
        assert_eq!(e.code, "E_QUOTA_EXHAUSTED");
        assert!(e.message.contains("2 von 2"), "{}", e.message);
        assert!(
            e.message.contains("als Datei importieren"),
            "Ersatz genannt: {}",
            e.message
        );
        // Zähler bleibt über einen Neustart erhalten, der nächste Tag beginnt bei null.
        let mut again = Ledger::open(&root).expect("wieder");
        assert!(again.admit_on(url, "2026-12-18").is_err());
        again.admit_on(url, "2026-12-19").expect("neuer Tag");
        let log = datalog::read(&root, 10);
        assert!(log
            .iter()
            .any(|e| e.action == datalog::Action::Blocked && e.id == "copernicus-dem"));
        // Andere Dienste zählen getrennt; ausgeschaltet → eigener Code.
        again
            .set_settings(
                "iers-leap-seconds",
                ProviderSettings {
                    enabled: false,
                    ..ProviderSettings::default()
                },
            )
            .expect("aus");
        let e = again
            .admit_on("https://hpiers.obspm.fr/iers/bul/bulc/Leap_Second.dat", "2026-12-19")
            .expect_err("aus");
        assert_eq!(e.code, "E_PROVIDER_DISABLED");
        assert_eq!(
            again
                .admit_on("https://example.com/", "2026-12-19")
                .expect_err("unbekannt")
                .code,
            "E_PROVIDER_UNKNOWN"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
