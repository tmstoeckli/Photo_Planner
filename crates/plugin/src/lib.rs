//! Plugins (SEC-002, P5 Etappe 3, ADR-0039).
//!
//! Ein Plugin ist eine WebAssembly-Datei mit Manifest. Es läuft in einer Sandbox ([`sandbox`]) ohne Zugriff auf Dateien,
//! Projekte, Netz oder Uhr; was es darf, entscheiden die Berechtigungen im Manifest **und** die Freigabe des
//! Benutzers ([`store`]). Rechenzeit und Speicher sind begrenzt, jeder Aufruf läuft in einer frischen Instanz: Ein
//! fehlerhaftes Plugin kann sich selbst abbrechen, aber nichts im Projekt verändern, weil es dorthin keinen Weg hat.
//!
//! Schnittstelle Version 1 ([`API_VERSION`]), Providerarten Katalog und Wetter ([`provider`]); die Ergebnisse
//! prüft der Host auf Form und Wertebereich, bevor die App sie anzeigt.
//!
//! Dieses Crate führt keinen Netzzugriff selbst aus: Verbindungen macht ein vom Aufrufer übergebener [`sandbox::Fetcher`].

pub mod manifest;
pub mod provider;
pub mod sandbox;
pub mod store;

/// Version der Plugin-Schnittstelle. Ein Plugin mit anderer Version wird abgewiesen.
pub const API_VERSION: u32 = 1;

/// Fehler mit stabilem Code (siehe `docs/fehlercodes.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginError {
    /// Manifest fehlt, ist unlesbar oder ungültig.
    Manifest(String),
    /// Schnittstellenversion passt nicht.
    Api(String),
    /// Modul ungültig, unlesbar oder zu gross.
    Module(String),
    /// Modul verlangt etwas, das die Sandbox nicht anbietet (z. B. Dateizugriff).
    Import(String),
    /// Das Plugin ist abgestürzt (Trap).
    Trapped(String),
    /// Rechenzeit oder Speicher des Plugins sind ausgeschöpft.
    Limit(String),
    /// Antwort des Plugins ist keine gültige Antwort der Schnittstelle.
    Response(String),
    /// Das Plugin meldet selbst einen Fehler.
    Reported {
        /// Code des Plugins.
        code: String,
        /// Text des Plugins.
        message: String,
    },
    /// Aktion ohne die nötige Berechtigung.
    Permission(String),
    /// Das Plugin ist nicht aktiviert.
    Disabled(String),
    /// Kein Plugin mit dieser Kennung.
    NotFound(String),
    /// Ablage nicht les- oder schreibbar.
    Store(String),
}

impl PluginError {
    /// Stabiler Fehlercode.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Manifest(_) => "E_PLUGIN_MANIFEST",
            Self::Api(_) => "E_PLUGIN_API",
            Self::Module(_) => "E_PLUGIN_MODULE",
            Self::Import(_) => "E_PLUGIN_IMPORT",
            Self::Trapped(_) => "E_PLUGIN_TRAPPED",
            Self::Limit(_) => "E_PLUGIN_LIMIT",
            Self::Response(_) => "E_PLUGIN_RESPONSE",
            Self::Reported { .. } => "E_PLUGIN_ERROR",
            Self::Permission(_) => "E_PLUGIN_PERMISSION",
            Self::Disabled(_) => "E_PLUGIN_DISABLED",
            Self::NotFound(_) => "E_PLUGIN_NOT_FOUND",
            Self::Store(_) => "E_PLUGIN_STORE",
        }
    }
}

impl std::fmt::Display for PluginError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Reported { code, message } => write!(f, "Das Plugin meldet einen Fehler ({code}): {message}"),
            Self::Manifest(m)
            | Self::Api(m)
            | Self::Module(m)
            | Self::Import(m)
            | Self::Trapped(m)
            | Self::Limit(m)
            | Self::Response(m)
            | Self::Permission(m)
            | Self::Disabled(m)
            | Self::NotFound(m)
            | Self::Store(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for PluginError {}

/// Ergebnis der Plugin-Funktionen.
pub type PluginResult<T> = Result<T, PluginError>;
