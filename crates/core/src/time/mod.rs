//! Zeitbasis (FR-002, Masterprompt §8.1/§8.3).
//!
//! * Zeitpunkte werden intern als [`UtcInstant`] geführt.
//! * Lokale Zeit existiert nur an Schnittstellen und wird mit einer IANA-Zeitzone
//!   eindeutig aufgelöst – inklusive nicht existierender und doppelter Lokalzeiten
//!   bei der Sommerzeitumstellung ([`local`]).
//! * [`scales`] rechnet UTC in TAI, TT und TDB um; UT1 nur mit übergebenem UT1−UTC.

pub mod instant;
pub mod julian;
pub mod leap_seconds;
pub mod local;
pub mod scales;

pub use instant::UtcInstant;
pub use julian::JulianDate;
pub use local::{resolve_local_time, AmbiguityPolicy, LocalTimeResolution, TimeZoneId};
pub use scales::{time_scales, TimeScales};
