//! # pp-astro – Astronomische Engine (Masterprompt §4.2)
//!
//! * [`ephemeris`]: Port [`ephemeris::Ephemeris`] für geozentrische/baryzentrische Positionen
//!   und Adapter [`ephemeris::SofaEphemeris`] (IAU SOFA `moon98` + `epv00`, ADR-0007).
//! * [`topocentric`]: scheinbare topozentrische Positionen (Azimut/Elevation, RA/Dec des Datums)
//!   mit Lichtlaufzeit, Aberration, Präzession/Nutation IAU 2006/2000A und Erdrotation.
//!
//! * [`events`]: Auf-/Untergang gegen beliebigen Horizont, Kulmination, Mondphasen, Beleuchtung,
//!   Perigäum/Apogäum und Bahn (AST-001, Referenz T-06).
//! * [`twilight`]: Dämmerung, goldene/blaue Stunde, frei gewählte Sonnenhöhen (AST-002, Referenz T-06b).
//! * [`stars`]: scheinbare Örter von Sternen und festen Richtungen (AST-005, ADR-0019).
//! * [`eclipses`]: Sonnenfinsternisse am Standort und Mondfinsternisse (VIS-004, ADR-0024).
//! * [`planets`]: Planeten Merkur bis Neptun – Örter, Helligkeit, Durchmesser (AST-003, ADR-0029).
//! * [`planet_events`]: Ereignisfindung (Opposition, Konjunktionen, Bedeckungen, Transite, Winkelabstände).
//! * [`refraction`]: Näherung der astronomischen Refraktion (Standardatmosphäre) für den Sucher.
//!
//! `apparent_topocentric` liefert «airless»-Elevationen; Refraktion wird separat angewendet.
//! Das vollständige Atmosphärenmodell folgt mit TER-005 (P2).

pub mod eclipses;
pub mod ephemeris;
pub mod events;
pub mod galactic;
pub mod planet_events;
pub mod planets;
pub mod refraction;
pub mod stars;
pub mod topocentric;
pub mod twilight;
mod vector;

pub use ephemeris::{Body, Ephemeris, SofaEphemeris};
pub use events::{
    horizon_crossings, lunar_distance_extremes, lunar_phases, moon_illumination, track, transits, DistanceExtreme,
    DistanceExtremeKind, HorizonCrossing, Illumination, Limb, LunarPhase, PhaseEvent, RefractionMode, TrackPoint,
    Transit,
};
pub use stars::{CatalogStar, StarFrame};
pub use topocentric::{apparent_topocentric, EarthOrientation, TopocentricPosition};
pub use twilight::{elevation_crossings, sun_bands, BandInterval, ElevationCrossing, SunBand};
