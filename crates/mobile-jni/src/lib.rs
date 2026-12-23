//! # pp-mobile-jni – JNI-Brücke der Android-App (VIS-006, ADR-0043)
//!
//! Dünne Hülle: Sie nimmt einen Text von Kotlin, ruft `pp_mobile::sky_now`, `camera_pose`, `terrain` oder `project` und gibt den Text zurück. Fehler und
//! Panics werden als Java-`RuntimeException` gemeldet, nie über die Sprachgrenze geworfen. Die Rechnung liegt
//! vollständig in `pp-mobile`; hier steht nichts Fachliches.
//!
//! Das Kotlin-Gegenstück ist `ch.photoplanner.mobile.CoreBridge` (`apps/mobile`).

use jni::objects::{JClass, JString};
use jni::EnvUnowned;
use pp_mobile::MobileError;

/// Fehler der Hülle: Fehler der Java-Seite oder der Anfrage.
#[derive(Debug)]
pub enum BridgeError {
    /// Fehler im Zugriff auf die Java-Maschine.
    Jni(jni::errors::Error),
    /// Ungültige Anfrage oder Fehler des Kerns.
    Core(MobileError),
}

impl std::fmt::Display for BridgeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BridgeError::Jni(e) => write!(f, "E_MOBILE_JNI: {e}"),
            BridgeError::Core(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for BridgeError {}

impl From<jni::errors::Error> for BridgeError {
    fn from(e: jni::errors::Error) -> Self {
        BridgeError::Jni(e)
    }
}

impl From<MobileError> for BridgeError {
    fn from(e: MobileError) -> Self {
        BridgeError::Core(e)
    }
}

/// Gemeinsamer Weg beider Methoden: Text holen, Kern rufen, Text zurückgeben; Fehler als `RuntimeException`.
fn answer<'caller>(
    mut unowned_env: EnvUnowned<'caller>,
    request: JString<'caller>,
    core: fn(&str) -> Result<String, MobileError>,
) -> JString<'caller> {
    let outcome = unowned_env.with_env(|env| -> Result<JString<'caller>, BridgeError> {
        let request: String = request.to_string();
        let answer = core(&request)?;
        Ok(JString::from_str(env, answer)?)
    });
    outcome.resolve::<jni::errors::ThrowRuntimeExAndDefault>()
}

/// `static native String skyNow(String request)` der Klasse `ch.photoplanner.mobile.CoreBridge`.
#[allow(unsafe_code)] // ungemangeltes Exportsymbol der nativen Methode; kein weiterer unsafe-Code in diesem Crate
#[unsafe(no_mangle)]
pub extern "system" fn Java_ch_photoplanner_mobile_CoreBridge_skyNow<'caller>(
    unowned_env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    request: JString<'caller>,
) -> JString<'caller> {
    answer(unowned_env, request, pp_mobile::sky_now)
}

/// `static native String cameraPose(String request)` der Klasse `ch.photoplanner.mobile.CoreBridge`.
#[allow(unsafe_code)] // ungemangeltes Exportsymbol der nativen Methode
#[unsafe(no_mangle)]
pub extern "system" fn Java_ch_photoplanner_mobile_CoreBridge_cameraPose<'caller>(
    unowned_env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    request: JString<'caller>,
) -> JString<'caller> {
    answer(unowned_env, request, pp_mobile::camera_pose)
}

/// `static native String terrain(String request)` der Klasse `ch.photoplanner.mobile.CoreBridge`.
#[allow(unsafe_code)] // ungemangeltes Exportsymbol der nativen Methode
#[unsafe(no_mangle)]
pub extern "system" fn Java_ch_photoplanner_mobile_CoreBridge_terrain<'caller>(
    unowned_env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    request: JString<'caller>,
) -> JString<'caller> {
    answer(unowned_env, request, pp_mobile::terrain)
}

/// `static native String project(String request)` der Klasse `ch.photoplanner.mobile.CoreBridge`.
#[allow(unsafe_code)] // ungemangeltes Exportsymbol der nativen Methode
#[unsafe(no_mangle)]
pub extern "system" fn Java_ch_photoplanner_mobile_CoreBridge_project<'caller>(
    unowned_env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    request: JString<'caller>,
) -> JString<'caller> {
    answer(unowned_env, request, pp_mobile::project)
}

/// `static native String measure(String request)` der Klasse `ch.photoplanner.mobile.CoreBridge`.
#[allow(unsafe_code)] // ungemangeltes Exportsymbol der nativen Methode
#[unsafe(no_mangle)]
pub extern "system" fn Java_ch_photoplanner_mobile_CoreBridge_measure<'caller>(
    unowned_env: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    request: JString<'caller>,
) -> JString<'caller> {
    answer(unowned_env, request, pp_mobile::measure)
}
