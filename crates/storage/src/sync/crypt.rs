//! Verschlüsselter Sync-Ordner (PRJ-003, ADR-0057).
//!
//! Ein Ordner gilt als verschlüsselt, wenn die Datei [`MARKER`] in ihm liegt. Sie enthält die Parameter der Schlüsselableitung
//! (Argon2id), das Salz und eine **Prüfprobe**, mit der sich eine falsche Passphrase erkennen lässt, bevor etwas gelesen oder
//! geschrieben wird. Jede Datei im Ordner (Projekte, Löschmarken, Sammlung) ist dann ein Umschlag mit XChaCha20-Poly1305; der
//! Dateiname geht als zugeordnete Daten in die Prüfung ein, damit sich zwei Dateien nicht unbemerkt vertauschen lassen.
//!
//! Nicht verborgen bleiben: Dateinamen (die Projekt-IDs), Anzahl und Grösse der Dateien und der Zeitpunkt der Änderungen.
//! Hashes für den Dreiwegevergleich werden wie bisher über den Klartext gebildet und verlassen den Rechner nicht.

use crate::{StorageError, StorageResult};
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::rand_core::RngCore;
use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, OsRng, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Name der Markierungsdatei im Sync-Ordner (mit Punkt: gehört nicht zu den «fremden» Dateien).
pub const MARKER: &str = ".photoplanner-sync.json";

/// Argon2id nach den Empfehlungen von RFC 9106 für Geräte mit begrenztem Speicher: 64 MiB, 3 Durchgänge, eine Bahn.
const KDF_MEMORY_KIB: u32 = 65_536;
const KDF_ITERATIONS: u32 = 3;
const KDF_PARALLELISM: u32 = 1;
const FORMAT_VERSION: u32 = 1;
/// Bekannter Klartext der Prüfprobe.
const CHECK_PLAIN: &str = "photoplanner-sync-check-v1";
/// Zugeordnete Daten der Prüfprobe (kein Dateiname eines Projekts).
const CHECK_NAME: &str = "marker";

fn safety(msg: impl Into<String>) -> StorageError {
    StorageError::Safety(msg.into())
}

/// Umschlag einer verschlüsselten Datei.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Envelope {
    /// Formatversion des Umschlags.
    #[serde(rename = "photoplannerSync")]
    pub version: u32,
    /// Zufälliger Wert (24 Bytes, hexadezimal), nie wiederverwendet.
    pub nonce: String,
    /// Chiffretext mit Prüfwert (hexadezimal).
    pub data: String,
}

/// Inhalt der Markierungsdatei.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Marker {
    /// Formatversion der Markierung.
    pub version: u32,
    /// Verfahren der Schlüsselableitung (immer `argon2id`).
    pub kdf: String,
    /// Speicher der Ableitung [KiB].
    pub memory_kib: u32,
    /// Durchgänge der Ableitung.
    pub iterations: u32,
    /// Bahnen der Ableitung.
    pub parallelism: u32,
    /// Salz (16 Bytes, hexadezimal).
    pub salt: String,
    /// Prüfprobe: verschlüsselter bekannter Text.
    pub check: Envelope,
    /// Nur während eines Schlüsselwechsels: Salz, Parameter und Prüfprobe des neuen Schlüssels. Solange sie fehlt, ist der
    /// Wechsel nicht begonnen; sobald die Markierung ganz ersetzt ist, ist er abgeschlossen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<Box<Marker>>,
}

/// Schlüssel eines verschlüsselten Sync-Ordners.
#[derive(Clone)]
pub struct SyncCipher {
    key: [u8; 32],
    salt: String,
}

impl std::fmt::Debug for SyncCipher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SyncCipher")
            .field("salt", &self.salt)
            .finish_non_exhaustive()
    }
}

impl Drop for SyncCipher {
    fn drop(&mut self) {
        // Schlüssel aus dem Speicher löschen; `black_box` verhindert, dass der Compiler das Überschreiben als überflüssig entfernt.
        self.key.fill(0);
        std::hint::black_box(&self.key);
    }
}

/// Fehler beim Entschlüsseln.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecryptError {
    /// Der Text ist kein Umschlag (Klartext oder fremde Datei).
    NotEnvelope,
    /// Falscher Schlüssel, veränderte oder vertauschte Datei.
    Failed,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok())
        .collect()
}

fn derive(
    passphrase: &str,
    salt: &[u8],
    memory_kib: u32,
    iterations: u32,
    parallelism: u32,
) -> StorageResult<[u8; 32]> {
    let params = Params::new(memory_kib, iterations, parallelism, Some(32))
        .map_err(|e| safety(format!("Parameter der Schlüsselableitung unzulässig: {e}")))?;
    let mut key = [0_u8; 32];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(passphrase.as_bytes(), salt, &mut key)
        .map_err(|e| safety(format!("Schlüsselableitung fehlgeschlagen: {e}")))?;
    Ok(key)
}

impl SyncCipher {
    /// Neuer Schlüssel aus der Passphrase mit frischem Salz; liefert dazu die Markierung für den Ordner.
    pub fn create(passphrase: &str) -> StorageResult<(SyncCipher, Marker)> {
        if passphrase.chars().count() < 12 {
            return Err(safety("Die Passphrase braucht mindestens 12 Zeichen"));
        }
        let mut salt = [0_u8; 16];
        // Das Salz stammt aus demselben Zufallsgenerator des Betriebssystems wie die Nonces.
        OsRng.fill_bytes(&mut salt);
        let key = derive(passphrase, &salt, KDF_MEMORY_KIB, KDF_ITERATIONS, KDF_PARALLELISM)?;
        let cipher = SyncCipher { key, salt: hex(&salt) };
        let check = cipher.encrypt_envelope(CHECK_NAME, CHECK_PLAIN)?;
        let marker = Marker {
            version: FORMAT_VERSION,
            kdf: "argon2id".into(),
            memory_kib: KDF_MEMORY_KIB,
            iterations: KDF_ITERATIONS,
            parallelism: KDF_PARALLELISM,
            salt: cipher.salt.clone(),
            check,
            next: None,
        };
        Ok((cipher, marker))
    }

    /// Schlüssel aus der Passphrase und der Markierung eines vorhandenen Ordners; prüft die Passphrase an der Prüfprobe.
    pub fn unlock(passphrase: &str, marker: &Marker) -> StorageResult<SyncCipher> {
        if marker.version != FORMAT_VERSION || marker.kdf != "argon2id" {
            return Err(safety(
                "Der Sync-Ordner wurde mit einer neueren oder unbekannten Version verschlüsselt",
            ));
        }
        // Obergrenzen, damit eine fremde Markierungsdatei den Rechner nicht mit riesigen Parametern lahmlegt.
        if marker.memory_kib > 1_048_576 || marker.iterations > 20 || marker.parallelism > 16 {
            return Err(safety(
                "Parameter der Schlüsselableitung im Sync-Ordner unzulässig hoch",
            ));
        }
        let salt = unhex(&marker.salt)
            .filter(|s| s.len() == 16)
            .ok_or_else(|| safety("Salz im Sync-Ordner ungültig"))?;
        let key = derive(
            passphrase,
            &salt,
            marker.memory_kib,
            marker.iterations,
            marker.parallelism,
        )?;
        let cipher = SyncCipher {
            key,
            salt: marker.salt.clone(),
        };
        match cipher.decrypt_envelope(CHECK_NAME, &marker.check) {
            Ok(p) if p == CHECK_PLAIN => Ok(cipher),
            _ => Err(safety("Die Passphrase ist falsch")),
        }
    }

    /// Salz des Ordners, zu dem dieser Schlüssel gehört (hexadezimal).
    pub fn salt(&self) -> &str {
        &self.salt
    }

    fn aead(&self) -> XChaCha20Poly1305 {
        XChaCha20Poly1305::new((&self.key).into())
    }

    fn encrypt_envelope(&self, name: &str, plain: &str) -> StorageResult<Envelope> {
        let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
        let data = self
            .aead()
            .encrypt(
                &nonce,
                Payload {
                    msg: plain.as_bytes(),
                    aad: name.as_bytes(),
                },
            )
            .map_err(|_| safety("Verschlüsseln fehlgeschlagen"))?;
        Ok(Envelope {
            version: FORMAT_VERSION,
            nonce: hex(&nonce),
            data: hex(&data),
        })
    }

    fn decrypt_envelope(&self, name: &str, e: &Envelope) -> Result<String, DecryptError> {
        if e.version != FORMAT_VERSION {
            return Err(DecryptError::NotEnvelope);
        }
        let nonce = unhex(&e.nonce).filter(|n| n.len() == 24).ok_or(DecryptError::Failed)?;
        let data = unhex(&e.data).ok_or(DecryptError::Failed)?;
        let plain = self
            .aead()
            .decrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: &data,
                    aad: name.as_bytes(),
                },
            )
            .map_err(|_| DecryptError::Failed)?;
        String::from_utf8(plain).map_err(|_| DecryptError::Failed)
    }

    /// Verschlüsselt den Text einer Datei; `name` ist der Dateiname (geht in die Prüfung ein).
    pub fn encrypt(&self, name: &str, plain: &str) -> StorageResult<String> {
        serde_json::to_string(&self.encrypt_envelope(name, plain)?).map_err(|e| safety(e.to_string()))
    }

    /// Entschlüsselt den Text einer Datei.
    pub fn decrypt(&self, name: &str, text: &str) -> Result<String, DecryptError> {
        let e: Envelope = serde_json::from_str(text).map_err(|_| DecryptError::NotEnvelope)?;
        self.decrypt_envelope(name, &e)
    }
}

/// Ob der Text ein Umschlag ist (unabhängig vom Schlüssel).
pub fn is_envelope(text: &str) -> bool {
    serde_json::from_str::<Envelope>(text).is_ok()
}

/// Liest die Markierung eines Ordners (`None`: Klartext-Ordner).
pub fn read_marker(dir: &Path) -> StorageResult<Option<Marker>> {
    let path = dir.join(MARKER);
    match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).map(Some).map_err(|e| {
            safety(format!(
                "Die Markierung der Verschlüsselung im Sync-Ordner ist nicht lesbar: {e}"
            ))
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(safety(format!("Der Sync-Ordner ist nicht lesbar: {e}"))),
    }
}

/// Schreibt die Markierung (atomar).
pub fn write_marker(dir: &Path, marker: &Marker) -> StorageResult<()> {
    let text = serde_json::to_string_pretty(marker).map_err(|e| safety(e.to_string()))?;
    super::write_raw(&dir.join(MARKER), &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASS: &str = "ein langer Satz als Passphrase";

    #[test]
    fn encrypts_and_decrypts_with_the_file_name_as_bound_data() {
        let (c, marker) = SyncCipher::create(PASS).unwrap();
        let text = c.encrypt("a.json", "{\"title\":\"Eiger\"}").unwrap();
        assert!(!text.contains("Eiger"));
        assert_eq!(c.decrypt("a.json", &text).unwrap(), "{\"title\":\"Eiger\"}");
        // Vertauschte Datei und veränderter Text werden erkannt.
        assert_eq!(c.decrypt("b.json", &text), Err(DecryptError::Failed));
        let mut e: Envelope = serde_json::from_str(&text).unwrap();
        e.data
            .replace_range(..2, if e.data.starts_with("00") { "01" } else { "00" });
        assert_eq!(
            c.decrypt("a.json", &serde_json::to_string(&e).unwrap()),
            Err(DecryptError::Failed)
        );
        // Klartext ist kein Umschlag.
        assert_eq!(c.decrypt("a.json", "{\"id\":\"x\"}"), Err(DecryptError::NotEnvelope));
        assert!(is_envelope(&text) && !is_envelope("{\"id\":\"x\"}"));
        // Jede Verschlüsselung hat eine eigene Nonce.
        assert_ne!(text, c.encrypt("a.json", "{\"title\":\"Eiger\"}").unwrap());
        assert_eq!(marker.kdf, "argon2id");
    }

    #[test]
    fn the_passphrase_is_checked_against_the_marker() {
        let (c, marker) = SyncCipher::create(PASS).unwrap();
        let again = SyncCipher::unlock(PASS, &marker).unwrap();
        assert_eq!(again.salt(), c.salt());
        let text = c.encrypt("x.json", "geheim").unwrap();
        assert_eq!(again.decrypt("x.json", &text).unwrap(), "geheim");
        assert!(SyncCipher::unlock("eine andere Passphrase!", &marker).is_err());
        assert!(SyncCipher::create("kurz").is_err());
    }

    #[test]
    fn foreign_markers_with_extreme_parameters_are_refused() {
        let (_, mut marker) = SyncCipher::create(PASS).unwrap();
        marker.memory_kib = 4_000_000;
        assert!(SyncCipher::unlock(PASS, &marker).is_err());
        marker.memory_kib = 65_536;
        marker.salt = "zz".into();
        assert!(SyncCipher::unlock(PASS, &marker).is_err());
    }

    #[test]
    fn the_key_derivation_keeps_its_reference_value() {
        // Fest vorgegebenes Salz: der abgeleitete Schlüssel darf sich zwischen Versionen nicht ändern, sonst wären alle Ordner unlesbar.
        let salt = [7_u8; 16];
        let a = derive(PASS, &salt, 1024, 1, 1).unwrap();
        let b = derive(PASS, &salt, 1024, 1, 1).unwrap();
        // Mit der verwendeten Bibliothek berechneter Wert, hier festgehalten: Ändert eine neuere Version die Ableitung, schlägt das
        // hier an, bevor ein Ordner unlesbar wird (nicht mit einer zweiten Implementierung gegengerechnet).
        assert_eq!(
            hex(&a),
            "6b3ae8e17429a96254bcd60619076c14a81dd5cab355db2251b2bf055bca6ebc"
        );
        assert_eq!(a, b);
        assert_ne!(a, derive("andere Passphrase", &salt, 1024, 1, 1).unwrap());
        assert_ne!(a, derive(PASS, &[8_u8; 16], 1024, 1, 1).unwrap());
    }
}
