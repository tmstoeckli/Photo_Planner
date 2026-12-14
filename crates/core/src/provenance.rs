//! Provenienz und Unsicherheit (Masterprompt §8.4, FR-003, NFR-08).
//!
//! Jedes relevante Ergebnis wird in [`CalculationResult`] verpackt. Die Hülle enthält
//! Wert, Einheiten, Methode, Datenquellen samt Version, Unsicherheit und Warnungen.
//! Der Domain Core liest keine Systemuhr; `calculated_at` setzt die Anwendungsschicht.

use serde::{Deserialize, Serialize};

/// Schemaversion des CalculationResult-Vertrags (siehe `packages/contracts`).
pub const CALCULATION_RESULT_SCHEMA_VERSION: u32 = 1;

/// Beschreibung des verwendeten Berechnungsverfahrens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MethodInfo {
    /// Stabiler Bezeichner, z. B. `lv95.rigorous.swisstopo`.
    pub id: String,
    /// Menschenlesbare Beschreibung.
    pub description: String,
    /// Version der Implementierung (Crate-Version).
    pub implementation_version: String,
}

/// Verweis auf eine verwendete Datenquelle bzw. Konstantensammlung.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataSourceRef {
    /// ID im Daten- und Lizenzregister (`docs/register/data-sources.json`).
    pub id: String,
    /// Version / Stand der Quelle.
    pub version: String,
}

/// Status der Unsicherheitsangabe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UncertaintyStatus {
    /// Durch Tests oder Quelle belegte obere Schranke.
    Bounded,
    /// Grobe Abschätzung, nicht durch Referenztests belegt.
    Estimated,
    /// Unbekannt – Ergebnis darf nicht als präzise dargestellt werden.
    Unknown,
}

/// Unsicherheit eines Ergebnisses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Uncertainty {
    /// Status.
    pub status: UncertaintyStatus,
    /// Betrag (nur bei `Bounded`/`Estimated`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub magnitude: Option<f64>,
    /// Einheit des Betrags.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// Erläuterung (Einflussgrössen, Annahmen).
    pub note: String,
}

impl Uncertainty {
    /// Durch Referenztests belegte Schranke.
    pub fn bounded(magnitude: f64, unit: &str, note: &str) -> Self {
        Uncertainty {
            status: UncertaintyStatus::Bounded,
            magnitude: Some(magnitude),
            unit: Some(unit.to_owned()),
            note: note.to_owned(),
        }
    }

    /// Unbekannte Unsicherheit.
    pub fn unknown(note: &str) -> Self {
        Uncertainty {
            status: UncertaintyStatus::Unknown,
            magnitude: None,
            unit: None,
            note: note.to_owned(),
        }
    }
}

/// Stabile Warnungscodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WarningCode {
    /// Höhe wurde nicht transformiert (fehlendes Geoidmodell).
    HeightNotTransformed,
    /// Höhenbezug unbekannt.
    UnknownHeightReference,
    /// Schaltsekundentabelle ist für diesen Zeitpunkt nicht mehr bestätigt.
    LeapSecondTableExpired,
    /// Näherungsformel statt strengem Modell verwendet.
    ApproximateModel,
    /// Koordinate liegt in der Randzone ausserhalb der Schweiz.
    OutsidePrimaryDomain,
    /// UT1−UTC nicht übergeben; UT1 = UTC angenommen.
    Ut1Assumed,
    /// Polbewegung nicht berücksichtigt.
    PolarMotionIgnored,
    /// Keine atmosphärische Refraktion angewendet (Elevation «airless»).
    NoRefraction,
    /// Eingangsdaten (z. B. Höhenmodell) decken den Rechenbereich nicht vollständig ab.
    IncompleteData,
}

/// Warnung zu einem Ergebnis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Warning {
    /// Code.
    pub code: WarningCode,
    /// Meldung (Deutsch).
    pub message: String,
}

impl Warning {
    /// Neue Warnung.
    pub fn new(code: WarningCode, message: impl Into<String>) -> Self {
        Warning {
            code,
            message: message.into(),
        }
    }
}

/// Ergebnis-Hülle mit vollständiger Provenienz.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalculationResult<T> {
    /// Schemaversion des Vertrags.
    pub schema_version: u32,
    /// Berechneter Wert.
    pub value: T,
    /// Einheiten der Felder von `value`, z. B. `{"east": "m"}`.
    pub units: std::collections::BTreeMap<String, String>,
    /// Verfahren.
    pub method: MethodInfo,
    /// Verwendete Datenquellen.
    pub sources: Vec<DataSourceRef>,
    /// Unsicherheit.
    pub uncertainty: Uncertainty,
    /// Warnungen.
    pub warnings: Vec<Warning>,
    /// Berechnungszeitpunkt (UTC, ISO 8601) – wird von der Anwendungsschicht gesetzt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub calculated_at: Option<String>,
}

/// Version dieses Crates, für `MethodInfo::implementation_version`.
pub const IMPLEMENTATION_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Hilfsfunktion zum Aufbau der Einheiten-Tabelle (auch für andere Engine-Crates).
pub fn units_map(pairs: &[(&str, &str)]) -> std::collections::BTreeMap<String, String> {
    pairs.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
}

/// Hilfsfunktion zum Aufbau einer [`MethodInfo`]. `implementation_version` ist die Version von pp-core;
/// andere Crates setzen ihre eigene Version über [`MethodInfo`] direkt.
pub fn method(id: &str, description: &str) -> MethodInfo {
    MethodInfo {
        id: id.to_owned(),
        description: description.to_owned(),
        implementation_version: IMPLEMENTATION_VERSION.to_owned(),
    }
}
