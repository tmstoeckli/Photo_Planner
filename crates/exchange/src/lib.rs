//! # pp-exchange – Import und Export (PRJ-002, P4 Etappe 2, ADR-0030)
//!
//! Reine Funktionen ohne Dateizugriff: Die Desktop-Shell liest und schreibt die Dateien, dieser Baustein erzeugt
//! und liest die Formate.
//!
//! | Format | Modul | Inhalt | Raum- und Zeitbezug |
//! |---|---|---|---|
//! | Projekt (`*.ppproj.json`) | [`envelope`] | ganzes Projekt im Vertrag `Project` v1 in einer Hülle mit Format, Exportversion, Programmversion, Zeitpunkt und SHA-256 | wie im Projekt (WGS84, UTC, Zeitzonen-ID) |
//! | GPX 1.1 | [`gpx`] | Standorte und Ziele als Wegpunkte; Import von Wegpunkten | WGS84 (EPSG:4326); `<ele>` nur bei Höhe über Meer, Bezug im Kommentar |
//! | KML 2.2 | [`kml`] | Standorte, Ziele, Sichtlinien, Bildwinkel als Fächer; Import von Punkten | WGS84 (EPSG:4326), am Boden (`clampToGround`) |
//! | CSV | [`csv`] | Tabellen mit Zeit- und Ortsspalten | Zeit als UTC und Ortszeit mit Zeitversatz; Ort als WGS84 und LV95 (EPSG:2056) |
//! | ICS (iCalendar) | [`ics`] | Einsätze und Ereignisse | UTC (`…Z`), Ort als `GEO` (WGS84) |
//! | PDF | [`pdf`] | Bericht (A4, Text, Tabellen, Sucherbild als JPEG) | wie vom Bericht angegeben |
//!
//! Die Bilder (PNG, JPEG) schreibt seit P3 Etappe 8 `pp_photo::export` (VIS-007).

pub mod base64;
pub mod csv;
pub mod envelope;
pub mod geo;
pub mod gpx;
pub mod ics;
pub mod kml;
pub mod pdf;
pub mod xml;

use thiserror::Error;

/// Fehler beim Erzeugen oder Lesen eines Austauschformats.
#[derive(Debug, Error)]
pub enum ExchangeError {
    /// Eingabe für den Export ist ungültig (z. B. Koordinate ausserhalb des Wertebereichs).
    #[error("Ungültige Angabe für den Export: {0}")]
    InvalidInput(String),
    /// Datei hat nicht das erwartete Format.
    #[error("Datei nicht lesbar: {0}")]
    Format(String),
    /// Datei stammt aus einer neueren Programmversion.
    #[error("Exportversion {found} ist neuer als unterstützt ({supported}); bitte Programm aktualisieren")]
    NewerVersion {
        /// Gefundene Version.
        found: u64,
        /// Unterstützte Version.
        supported: u64,
    },
    /// Prüfsumme stimmt nicht: Die Datei wurde nach dem Export verändert oder ist beschädigt.
    #[error("Prüfsumme stimmt nicht (erwartet {expected}, berechnet {actual}): Datei verändert oder beschädigt")]
    Checksum {
        /// Prüfsumme in der Datei.
        expected: String,
        /// Berechnete Prüfsumme.
        actual: String,
    },
}

impl ExchangeError {
    /// Stabiler Fehlercode (siehe `docs/fehlercodes.md`).
    pub fn code(&self) -> &'static str {
        match self {
            ExchangeError::InvalidInput(_) => "E_EXCHANGE_INVALID_INPUT",
            ExchangeError::Format(_) => "E_EXCHANGE_FORMAT",
            ExchangeError::NewerVersion { .. } => "E_EXCHANGE_NEWER_VERSION",
            ExchangeError::Checksum { .. } => "E_EXCHANGE_CHECKSUM",
        }
    }
}

/// Ergebnis-Alias.
pub type ExchangeResult<T> = Result<T, ExchangeError>;

/// Prüft eine geografische Breite/Länge in Grad.
pub(crate) fn check_lat_lon(lat: f64, lon: f64, what: &str) -> ExchangeResult<()> {
    if !(lat.is_finite() && (-90.0..=90.0).contains(&lat)) {
        return Err(ExchangeError::InvalidInput(format!(
            "{what}: Breite {lat} ausserhalb −90…90°"
        )));
    }
    if !(lon.is_finite() && (-180.0..=180.0).contains(&lon)) {
        return Err(ExchangeError::InvalidInput(format!(
            "{what}: Länge {lon} ausserhalb −180…180°"
        )));
    }
    Ok(())
}

/// Liest einen UTC-Zeitpunkt (ISO 8601).
pub(crate) fn parse_utc(s: &str, what: &str) -> ExchangeResult<chrono::DateTime<chrono::Utc>> {
    pp_core::time::UtcInstant::parse_iso8601(s)
        .map(|i| i.as_datetime())
        .map_err(|e| ExchangeError::InvalidInput(format!("{what}: {e}")))
}

/// Formatiert eine Zahl mit fester Zahl Nachkommastellen, ohne «-0».
pub(crate) fn fixed(value: f64, decimals: usize) -> String {
    let s = format!("{value:.decimals$}");
    if s.starts_with('-') && s[1..].chars().all(|c| c == '0' || c == '.') {
        s[1..].to_string()
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_avoids_negative_zero() {
        assert_eq!(fixed(-0.00001, 3), "0.000");
        assert_eq!(fixed(-1.5, 1), "-1.5");
        assert_eq!(fixed(46.9480001, 6), "46.948000");
    }

    #[test]
    fn lat_lon_bounds() {
        assert!(check_lat_lon(46.9, 7.4, "x").is_ok());
        assert!(check_lat_lon(91.0, 7.4, "x").is_err());
        assert!(check_lat_lon(46.9, f64::NAN, "x").is_err());
    }
}
