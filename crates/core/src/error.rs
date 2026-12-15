//! Fehlertypen des Domain Core (Masterprompt §12.2: Fehler werden nie stillschweigend ignoriert).

use thiserror::Error;

/// Ergebnis-Alias für Operationen des Domain Core.
pub type CoreResult<T> = Result<T, CoreError>;

/// Alle dokumentierten Fehlerzustände des Domain Core.
///
/// Jede Variante besitzt einen stabilen maschinenlesbaren Code ([`CoreError::code`]),
/// damit UI und Verträge Fehler unabhängig vom Meldungstext behandeln können.
#[derive(Debug, Error, Clone, PartialEq)]
pub enum CoreError {
    /// Ein Zahlenwert ist NaN oder unendlich.
    #[error("Wert für '{field}' ist keine endliche Zahl")]
    NonFiniteValue {
        /// Name des betroffenen Feldes.
        field: &'static str,
    },

    /// Geografische Breite ausserhalb von [-90°, +90°].
    #[error("Ungültige Breite {value_deg}° (erlaubt: -90° bis +90°)")]
    InvalidLatitude {
        /// Übergebener Wert in Grad.
        value_deg: f64,
    },

    /// Geografische Länge ausserhalb von [-180°, +180°].
    #[error("Ungültige Länge {value_deg}° (erlaubt: -180° bis +180°)")]
    InvalidLongitude {
        /// Übergebener Wert in Grad.
        value_deg: f64,
    },

    /// Ungültige Grad/Minuten/Sekunden-Angabe.
    #[error("Ungültige DMS-Angabe: {reason}")]
    InvalidDms {
        /// Begründung.
        reason: &'static str,
    },

    /// Koordinate liegt ausserhalb des unterstützten Bereichs der LV95-Projektion.
    #[error("Koordinate ausserhalb des LV95-Anwendungsbereichs (Schweiz/Liechtenstein mit Randzone)")]
    OutsideLv95Domain,

    /// Eine Höhenumrechnung zwischen ellipsoidischer und physikalischer (orthometrischer)
    /// Höhe benötigt ein Geoidmodell, das nicht verfügbar ist.
    #[error("Höhenumrechnung von {from} nach {to} benötigt ein Geoidmodell, das nicht geladen ist")]
    GeoidModelUnavailable {
        /// Ausgangsbezug.
        from: &'static str,
        /// Zielbezug.
        to: &'static str,
    },

    /// Höhenbezug passt nicht zum Lagebezug der Koordinate.
    #[error("Höhenbezug {reference} ist für diese Koordinate nicht zulässig: {reason}")]
    HeightReferenceMismatch {
        /// Übergebener Höhenbezug.
        reference: &'static str,
        /// Begründung.
        reason: &'static str,
    },

    /// Iteratives Verfahren ist nicht konvergiert.
    #[error("Iteration in '{method}' ist nicht konvergiert")]
    ConvergenceFailure {
        /// Name des Verfahrens.
        method: &'static str,
    },

    /// Zeitpunkt konnte nicht als ISO-8601-UTC-Zeitstempel gelesen werden.
    #[error("Ungültiger Zeitstempel '{input}': {reason}")]
    InvalidTimestamp {
        /// Eingabetext.
        input: String,
        /// Begründung.
        reason: String,
    },

    /// Unbekannte IANA-Zeitzonen-ID.
    #[error("Unbekannte Zeitzone '{0}'")]
    UnknownTimeZone(String),

    /// Die lokale Zeit existiert wegen einer Sommerzeitumstellung nicht.
    #[error("Lokale Zeit {local} existiert in {zone} nicht (Zeitumstellung)")]
    LocalTimeNonExistent {
        /// Lokale Zeit als Text.
        local: String,
        /// Zeitzone.
        zone: String,
    },

    /// Die lokale Zeit ist wegen einer Zeitumstellung doppeldeutig und die gewählte
    /// Auflösungsstrategie verlangt Eindeutigkeit.
    #[error("Lokale Zeit {local} ist in {zone} doppeldeutig (Zeitumstellung)")]
    LocalTimeAmbiguous {
        /// Lokale Zeit als Text.
        local: String,
        /// Zeitzone.
        zone: String,
    },

    /// Zeitpunkt vor 1972-01-01: UTC hatte damals keine ganzzahligen Schaltsekunden;
    /// das Modell wird nicht unterstützt.
    #[error("Zeitpunkte vor 1972-01-01 UTC werden von der Zeitskalen-Umrechnung nicht unterstützt")]
    UtcBeforeLeapSecondTable,

    /// Wert ist endlich, liegt aber ausserhalb des zulässigen Bereichs.
    #[error("Wert für '{field}' ausserhalb des zulässigen Bereichs: {reason}")]
    ValueOutOfRange {
        /// Name des betroffenen Feldes.
        field: &'static str,
        /// Zulässiger Bereich bzw. Begründung.
        reason: &'static str,
    },

    /// Für Körper oder Zeitpunkt steht keine Ephemeride zur Verfügung.
    #[error("Ephemeride für '{body}' nicht verfügbar: {reason}")]
    EphemerisUnavailable {
        /// Himmelskörper.
        body: &'static str,
        /// Begründung, z. B. Gültigkeitsbereich überschritten.
        reason: &'static str,
    },

    /// Das Höhenmodell hat an dieser Stelle keine Daten (ausserhalb der Abdeckung oder NoData).
    /// Es wird kein Gelände erfunden (GEO-005).
    #[error("Keine Höhendaten bei {latitude_deg:.5}°, {longitude_deg:.5}°")]
    ElevationDataUnavailable {
        /// Breite [°].
        latitude_deg: f64,
        /// Länge [°].
        longitude_deg: f64,
    },

    /// Ein Datenvertrag ist syntaktisch oder inhaltlich ungültig.
    #[error("Ungültiger Vertrag '{contract}': {reason}")]
    InvalidContract {
        /// Vertragsname.
        contract: &'static str,
        /// Begründung.
        reason: String,
    },

    /// Ein Datenvertrag hat eine nicht unterstützte Schemaversion.
    #[error("Nicht unterstützte Schemaversion {found} für '{contract}' (unterstützt: {supported})")]
    UnsupportedSchemaVersion {
        /// Vertragsname.
        contract: &'static str,
        /// Gefundene Version.
        found: u32,
        /// Unterstützte Version.
        supported: u32,
    },

    /// Eine lange Rechnung (z. B. Rückwärtssuche) wurde auf Wunsch abgebrochen.
    #[error("Rechnung abgebrochen")]
    Cancelled,
}

impl CoreError {
    /// Stabiler, maschinenlesbarer Fehlercode (siehe `docs/fehlercodes.md`).
    pub fn code(&self) -> &'static str {
        match self {
            CoreError::NonFiniteValue { .. } => "E_NON_FINITE",
            CoreError::InvalidLatitude { .. } => "E_INVALID_LATITUDE",
            CoreError::InvalidLongitude { .. } => "E_INVALID_LONGITUDE",
            CoreError::InvalidDms { .. } => "E_INVALID_DMS",
            CoreError::OutsideLv95Domain => "E_OUTSIDE_LV95_DOMAIN",
            CoreError::GeoidModelUnavailable { .. } => "E_GEOID_UNAVAILABLE",
            CoreError::HeightReferenceMismatch { .. } => "E_HEIGHT_REFERENCE_MISMATCH",
            CoreError::ConvergenceFailure { .. } => "E_NO_CONVERGENCE",
            CoreError::InvalidTimestamp { .. } => "E_INVALID_TIMESTAMP",
            CoreError::UnknownTimeZone(_) => "E_UNKNOWN_TIMEZONE",
            CoreError::LocalTimeNonExistent { .. } => "E_LOCAL_TIME_NONEXISTENT",
            CoreError::LocalTimeAmbiguous { .. } => "E_LOCAL_TIME_AMBIGUOUS",
            CoreError::UtcBeforeLeapSecondTable => "E_UTC_BEFORE_1972",
            CoreError::ValueOutOfRange { .. } => "E_OUT_OF_RANGE",
            CoreError::EphemerisUnavailable { .. } => "E_EPHEMERIS_UNAVAILABLE",
            CoreError::ElevationDataUnavailable { .. } => "E_DEM_NO_DATA",
            CoreError::InvalidContract { .. } => "E_INVALID_CONTRACT",
            CoreError::UnsupportedSchemaVersion { .. } => "E_UNSUPPORTED_SCHEMA_VERSION",
            CoreError::Cancelled => "E_CANCELLED",
        }
    }
}

/// Prüft, dass ein Wert endlich ist.
pub(crate) fn ensure_finite(value: f64, field: &'static str) -> CoreResult<f64> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(CoreError::NonFiniteValue { field })
    }
}
