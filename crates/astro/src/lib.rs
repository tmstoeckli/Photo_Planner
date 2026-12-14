//! # pp-astro – Astronomische Engine (Masterprompt §4.2)
//!
//! * [`ephemeris`]: Port [`ephemeris::Ephemeris`] für geozentrische/baryzentrische Positionen
//!   und Adapter [`ephemeris::SofaEphemeris`] (IAU SOFA `moon98` + `epv00`, ADR-0007).
//! * [`topocentric`]: scheinbare topozentrische Positionen (Azimut/Elevation, RA/Dec des Datums)
//!   mit Lichtlaufzeit, Aberration, Präzession/Nutation IAU 2006/2000A und Erdrotation.
//!
//! * [`refraction`]: Näherung der astronomischen Refraktion (Standardatmosphäre) für den Sucher.
//!
//! `apparent_topocentric` liefert «airless»-Elevationen; Refraktion wird separat angewendet.
//! Das vollständige Atmosphärenmodell folgt mit TER-005 (P2).

pub mod ephemeris;
pub mod refraction;
pub mod topocentric;
mod vector;

pub use ephemeris::{Body, Ephemeris, SofaEphemeris};
pub use topocentric::{apparent_topocentric, EarthOrientation, TopocentricPosition};
