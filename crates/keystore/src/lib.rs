//! # pp-keystore – API-Schlüssel im Schlüsselspeicher des Betriebssystems (EXT-001, SEC-001, P4 Etappe 4)
//!
//! Schlüssel liegen nur in der **Windows-Anmeldeinformationsverwaltung** (generische Anmeldeinformation
//! `PhotoPlannerPro/<dienst>`, Ablage «lokaler Computer», nur für das angemeldete Windows-Konto lesbar). Projekte,
//! Exporte und Einstellungen enthalten nur den Verweis `keychain:photoplannerpro/<dienst>` (Vertrag
//! `ProviderCredential` v1). Die Oberfläche erfährt nie den Schlüssel selbst, nur ob einer hinterlegt ist.
//!
//! Auf anderen Betriebssystemen liefert jede Funktion `E_KEYSTORE` («nicht unterstützt»).

/// Dienstname im Verweis.
pub const SERVICE: &str = "photoplannerpro";
/// Präfix des Eintrags in der Windows-Anmeldeinformationsverwaltung.
pub const TARGET_PREFIX: &str = "PhotoPlannerPro/";
/// Höchste Länge eines Schlüssels [Byte] (Windows erlaubt 2560 Byte je generischem Eintrag).
pub const MAX_SECRET_BYTES: usize = 2048;

/// Fehler der Schlüsselablage.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("{0}")]
pub struct KeystoreError(pub String);

impl KeystoreError {
    /// Stabiler Fehlercode (`docs/fehlercodes.md`).
    pub fn code(&self) -> &'static str {
        "E_KEYSTORE"
    }
}

/// Ergebnis-Alias.
pub type KeystoreResult<T> = Result<T, KeystoreError>;

/// Prüft eine Dienst-ID (`^[a-z0-9][a-z0-9.-]{1,63}$`, wie im Vertrag `ProviderCredential`).
pub fn valid_provider_id(id: &str) -> bool {
    let b = id.as_bytes();
    (2..=64).contains(&b.len())
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'.' || *c == b'-')
}

fn check_id(id: &str) -> KeystoreResult<()> {
    if valid_provider_id(id) {
        Ok(())
    } else {
        Err(KeystoreError(format!("ungültige Dienst-ID '{id}'")))
    }
}

/// Verweis für Projekte und Einstellungen (`keychain:photoplannerpro/<dienst>`).
pub fn reference(provider_id: &str) -> String {
    format!("keychain:{SERVICE}/{provider_id}")
}

/// Name des Eintrags in der Windows-Anmeldeinformationsverwaltung.
pub fn target(provider_id: &str) -> String {
    format!("{TARGET_PREFIX}{provider_id}")
}

/// Speichert (oder ersetzt) den Schlüssel eines Dienstes.
pub fn set_secret(provider_id: &str, secret: &str) -> KeystoreResult<()> {
    check_id(provider_id)?;
    let s = secret.trim();
    if s.is_empty() {
        return Err(KeystoreError("leerer Schlüssel".into()));
    }
    if s.len() > MAX_SECRET_BYTES {
        return Err(KeystoreError(format!("Schlüssel länger als {MAX_SECRET_BYTES} Byte")));
    }
    os::write(&target(provider_id), provider_id, s.as_bytes())
}

/// Liest den Schlüssel eines Dienstes (nur für Abrufe im Kern, nie für die Oberfläche).
pub fn get_secret(provider_id: &str) -> KeystoreResult<Option<String>> {
    check_id(provider_id)?;
    match os::read(&target(provider_id))? {
        Some(b) => String::from_utf8(b)
            .map(Some)
            .map_err(|_| KeystoreError("gespeicherter Schlüssel ist kein Text".into())),
        None => Ok(None),
    }
}

/// `true`, wenn ein Schlüssel hinterlegt ist.
pub fn has_secret(provider_id: &str) -> KeystoreResult<bool> {
    Ok(get_secret(provider_id)?.is_some())
}

/// Löscht den Schlüssel eines Dienstes; `false`, wenn keiner hinterlegt war.
pub fn delete_secret(provider_id: &str) -> KeystoreResult<bool> {
    check_id(provider_id)?;
    os::delete(&target(provider_id))
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod os {
    //! Einzige Stelle mit `unsafe`: Aufrufe der Windows-Anmeldeinformationsverwaltung (advapi32).
    use super::{KeystoreError, KeystoreResult};
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_NOT_FOUND};
    use windows_sys::Win32::Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC,
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn last_error(what: &str) -> KeystoreError {
        // SAFETY: GetLastError liest nur den Fehlerwert des aktuellen Threads.
        let code = unsafe { GetLastError() };
        KeystoreError(format!(
            "Windows-Anmeldeinformationsverwaltung: {what} fehlgeschlagen (Fehler {code})"
        ))
    }

    pub fn write(target: &str, provider_id: &str, secret: &[u8]) -> KeystoreResult<()> {
        let mut t = wide(target);
        let mut comment = wide(&format!("API-Schlüssel für {provider_id} (PhotoPlanner Pro)"));
        let mut user = wide("PhotoPlanner Pro");
        let mut blob = secret.to_vec();
        let cred = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: t.as_mut_ptr(),
            Comment: comment.as_mut_ptr(),
            CredentialBlobSize: u32::try_from(blob.len()).map_err(|_| KeystoreError("Schlüssel zu lang".into()))?,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            UserName: user.as_mut_ptr(),
            ..CREDENTIALW::default()
        };
        // SAFETY: Alle Zeiger zeigen auf lokale, nullterminierte bzw. längenbestimmte Puffer, die bis zum Ende des
        // Aufrufs leben; Windows kopiert die Daten.
        let ok = unsafe { CredWriteW(&cred, 0) };
        blob.fill(0);
        if ok == 0 {
            return Err(last_error("Speichern"));
        }
        Ok(())
    }

    pub fn read(target: &str) -> KeystoreResult<Option<Vec<u8>>> {
        let t = wide(target);
        let mut p: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: `t` ist nullterminiert; bei Erfolg liefert Windows in `p` einen eigenen Puffer, der unten mit
        // CredFree freigegeben wird.
        let ok = unsafe { CredReadW(t.as_ptr(), CRED_TYPE_GENERIC, 0, &mut p) };
        if ok == 0 {
            // SAFETY: siehe last_error.
            if unsafe { GetLastError() } == ERROR_NOT_FOUND {
                return Ok(None);
            }
            return Err(last_error("Lesen"));
        }
        // SAFETY: Bei Erfolg ist `p` gültig; CredentialBlob zeigt auf CredentialBlobSize Bytes (oder ist leer).
        let out = unsafe {
            let c = &*p;
            let bytes = if c.CredentialBlob.is_null() || c.CredentialBlobSize == 0 {
                Vec::new()
            } else {
                std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec()
            };
            CredFree(p as *const core::ffi::c_void);
            bytes
        };
        Ok(Some(out))
    }

    pub fn delete(target: &str) -> KeystoreResult<bool> {
        let t = wide(target);
        // SAFETY: `t` ist nullterminiert.
        let ok = unsafe { CredDeleteW(t.as_ptr(), CRED_TYPE_GENERIC, 0) };
        if ok == 0 {
            // SAFETY: siehe last_error.
            if unsafe { GetLastError() } == ERROR_NOT_FOUND {
                return Ok(false);
            }
            return Err(last_error("Löschen"));
        }
        Ok(true)
    }
}

#[cfg(not(windows))]
mod os {
    use super::{KeystoreError, KeystoreResult};

    fn unsupported<T>() -> KeystoreResult<T> {
        Err(KeystoreError("Schlüsselablage nur unter Windows umgesetzt".into()))
    }
    pub fn write(_: &str, _: &str, _: &[u8]) -> KeystoreResult<()> {
        unsupported()
    }
    pub fn read(_: &str) -> KeystoreResult<Option<Vec<u8>>> {
        unsupported()
    }
    pub fn delete(_: &str) -> KeystoreResult<bool> {
        unsupported()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_references() {
        assert!(valid_provider_id("copernicus-dem"));
        assert!(!valid_provider_id("Copernicus"));
        assert!(!valid_provider_id("a/b"));
        assert_eq!(reference("open-meteo"), "keychain:photoplannerpro/open-meteo");
        assert_eq!(target("open-meteo"), "PhotoPlannerPro/open-meteo");
        assert!(set_secret("x/y", "abc").is_err());
        assert!(set_secret("test.ok", "   ").is_err());
    }

    /// Schreiben, Lesen, Ersetzen, Löschen in der echten Windows-Anmeldeinformationsverwaltung (eigener Testeintrag).
    #[cfg(windows)]
    #[test]
    fn round_trip_in_windows_credential_manager() {
        let id = format!("test.pp-keystore-{}", std::process::id());
        let _ = delete_secret(&id);
        assert_eq!(get_secret(&id), Ok(None));
        set_secret(&id, "geheim-123 äöü").expect("speichern");
        assert_eq!(get_secret(&id), Ok(Some("geheim-123 äöü".into())));
        set_secret(&id, "neu").expect("ersetzen");
        assert_eq!(get_secret(&id), Ok(Some("neu".into())));
        assert_eq!(has_secret(&id), Ok(true));
        assert_eq!(delete_secret(&id), Ok(true));
        assert_eq!(delete_secret(&id), Ok(false));
        assert_eq!(has_secret(&id), Ok(false));
    }
}
