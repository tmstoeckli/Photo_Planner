//! # pp-places – Ortssuche ohne Netz (GEO-002, P2 Etappe 5)
//!
//! * [`index`]: Namensindex (Gipfel, Orte, Hütten, Pässe, Gletscher, Gewässer, Bahnhöfe) aus den
//!   heruntergeladenen Grundkarten-Paketen (Protomaps, © OpenStreetMap). Entscheid Auftraggeber
//!   2026-12-15: offline aus den Paketen, kein Geocoding-Dienst.
//! * [`coords`]: Koordinateneingabe WGS84 dezimal, Grad/Minuten/Sekunden, LV95 und LV03.
//! * [`mvt`]: minimaler Leser für Punkte und Flächen in Vektorkacheln.
//! * [`buildings`]: Gebäude-Ebene (OSM-Grundrisse mit Höhe) für die Hindernisprüfung (TER-004).

pub mod buildings;
pub mod coords;
pub mod index;
pub mod mvt;

pub use coords::{parse_coordinate, CoordinateFormat, ParsedCoordinate};
pub use index::{normalize, Place, PlaceIndex, PlaceKind, Source};
