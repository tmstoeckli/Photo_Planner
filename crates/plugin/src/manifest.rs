//! Manifest eines Plugins (`plugin.json`): Kennung, Version, Art, Berechtigungen und Prüfsumme des Moduls.

use crate::{PluginError, PluginResult, API_VERSION};
use serde::{Deserialize, Serialize};

/// Grösste Manifestdatei [Byte].
pub const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
/// Höchste Zahl freigebbarer Hosts.
pub const MAX_HOSTS: usize = 8;

/// Art des Providers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// Objektkatalog (Suche nach Namen).
    Catalog,
    /// Wetterprognose für einen Ort.
    Weather,
}

/// Berechtigungen, die ein Plugin anfragt. Ohne Freigabe des Benutzers gilt keine davon.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Permissions {
    /// Hosts, zu denen das Plugin HTTPS-Verbindungen aufbauen möchte (genauer Name, keine Muster).
    /// Dabei können Angaben der Anfrage (z. B. Koordinaten) an diese Hosts gehen.
    #[serde(default)]
    pub network: Vec<String>,
}

/// Manifest Version 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    /// Version des Manifestformats (1).
    pub schema_version: u32,
    /// Kennung: Kleinbuchstaben, Ziffern, `.` und `-`.
    pub id: String,
    /// Anzeigename.
    pub name: String,
    /// Version des Plugins (`1.2.3`).
    pub version: String,
    /// Plugin-Schnittstelle, für die das Plugin gebaut ist (1).
    pub api_version: u32,
    /// Art des Providers.
    pub kind: Kind,
    /// Kurze Beschreibung.
    #[serde(default)]
    pub description: String,
    /// Urheber.
    #[serde(default)]
    pub author: String,
    /// Lizenz des Plugins.
    #[serde(default)]
    pub licence: String,
    /// Angefragte Berechtigungen.
    #[serde(default)]
    pub permissions: Permissions,
    /// Dateiname des Moduls im Plugin-Ordner.
    pub wasm: String,
    /// SHA-256 des Moduls (hexadezimal, 64 Zeichen).
    pub wasm_sha256: String,
}

fn bad(m: impl Into<String>) -> PluginError {
    PluginError::Manifest(m.into())
}

/// Gültige Kennung eines Plugins oder Hostnamen-Teil: `[a-z0-9][a-z0-9.-]*`, 2 bis 64 Zeichen.
pub fn valid_id(id: &str) -> bool {
    let b = id.as_bytes();
    (2..=64).contains(&b.len())
        && b[0].is_ascii_alphanumeric()
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'.' || *c == b'-')
}

/// Gültiger Hostname (kleingeschrieben, mit mindestens einem Punkt, keine Zahlenadresse, kein Muster).
pub fn valid_host(host: &str) -> bool {
    valid_id(host)
        && host.contains('.')
        && !host.ends_with('.')
        && !host.contains("..")
        && host
            .split('.')
            .all(|l| !l.is_empty() && !l.starts_with('-') && !l.ends_with('-'))
        && !host.split('.').all(|l| l.chars().all(|c| c.is_ascii_digit()))
        && host
            .rsplit('.')
            .next()
            .is_some_and(|tld| tld.chars().any(|c| c.is_ascii_lowercase()))
}

impl Manifest {
    /// Liest und prüft ein Manifest aus JSON.
    pub fn parse(json: &[u8]) -> PluginResult<Self> {
        if json.len() as u64 > MAX_MANIFEST_BYTES {
            return Err(bad("Das Manifest ist grösser als 64 kB"));
        }
        let m: Self = serde_json::from_slice(json).map_err(|e| bad(format!("Manifest nicht lesbar: {e}")))?;
        m.validate()?;
        Ok(m)
    }

    /// Prüft alle Felder.
    pub fn validate(&self) -> PluginResult<()> {
        if self.schema_version != 1 {
            return Err(bad("schemaVersion muss 1 sein"));
        }
        if self.api_version != API_VERSION {
            return Err(PluginError::Api(format!(
                "Das Plugin ist für die Schnittstelle {} gebaut, diese App bietet {API_VERSION}",
                self.api_version
            )));
        }
        if !valid_id(&self.id) {
            return Err(bad("id: 2 bis 64 Zeichen aus Kleinbuchstaben, Ziffern, «.» und «-»"));
        }
        let version_ok = {
            let parts: Vec<&str> = self.version.split('.').collect();
            parts.len() == 3
                && parts
                    .iter()
                    .all(|p| !p.is_empty() && p.len() <= 6 && p.bytes().all(|c| c.is_ascii_digit()))
        };
        if !version_ok {
            return Err(bad("version: Form «1.2.3»"));
        }
        for (field, value, max) in [
            ("name", &self.name, 80),
            ("description", &self.description, 400),
            ("author", &self.author, 80),
            ("licence", &self.licence, 60),
        ] {
            if value.chars().count() > max || value.chars().any(char::is_control) {
                return Err(bad(format!("{field}: höchstens {max} Zeichen, keine Steuerzeichen")));
            }
        }
        if self.name.trim().is_empty() {
            return Err(bad("name fehlt"));
        }
        let wasm_ok = self.wasm.len() <= 64
            && self.wasm.ends_with(".wasm")
            && self.wasm.len() > 5
            && self
                .wasm
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_'))
            && !self.wasm.starts_with('.');
        if !wasm_ok {
            return Err(bad("wasm: einfacher Dateiname mit Endung .wasm, ohne Ordner"));
        }
        if self.wasm_sha256.len() != 64
            || !self
                .wasm_sha256
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        {
            return Err(bad("wasmSha256: 64 Hexzeichen in Kleinbuchstaben"));
        }
        if self.permissions.network.len() > MAX_HOSTS {
            return Err(bad(format!("permissions.network: höchstens {MAX_HOSTS} Hosts")));
        }
        for h in &self.permissions.network {
            if !valid_host(h) {
                return Err(bad(format!("permissions.network: «{h}» ist kein gültiger Hostname (kleingeschrieben, ohne Muster und Zahlenadressen)")));
            }
        }
        Ok(())
    }
}
