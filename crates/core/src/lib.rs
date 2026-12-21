//! # pp-core – Domain Core von PhotoPlanner Pro
//!
//! Dieser Crate enthält die UI-unabhängigen Grundlagen (Masterprompt §4.1, Phase P0):
//!
//! * [`units`]: Winkel und Längen mit expliziten Einheiten (intern Radiant / Meter).
//! * [`time`]: UTC-Zeitbasis, lokale Zeitzonen inkl. Sommerzeit, Julianisches Datum,
//!   Zeitskalen UTC/TAI/TT/TDB (UT1 nur mit externen Erdrotationsdaten).
//! * [`coords`]: Ellipsoide, geodätische und kartesische Koordinaten (ECEF/ENU),
//!   Schweizer Landeskoordinaten LV95, Höhenbezüge.
//! * [`provenance`]: Ergebnis-Hülle mit Methode, Quelle, Version, Unsicherheit und Warnungen.
//! * [`atmosphere`]: Refraktionsmodell (geometrisch, Standardatmosphäre, manuell) mit Unsicherheitsband.
//! * [`contracts`]: versionierte JSON-Datenverträge, die die Engine konsumiert/liefert.
//!
//! Der Crate hat keine Netzwerk-, Dateisystem- oder UI-Abhängigkeiten und liest keine Uhr:
//! gleiche Eingaben ergeben gleiche Ausgaben (NFR-02).

pub mod atmosphere;
pub mod contracts;
pub mod coords;
pub mod error;
pub mod geoid;
pub mod provenance;
pub mod time;
pub mod units;

pub use error::{CoreError, CoreResult};
