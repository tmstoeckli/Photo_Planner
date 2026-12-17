//! Himmelsqualität (AST-008) und Fenster des galaktischen Zentrums (AST-004), ADR-0020.
//!
//! * [`light`]: Lichtverschmutzung aus dem Falchi-Atlas (künstliche Zenit-Leuchtdichte, mcd/m²) als regionales
//!   Paket `lightpollution.bin`; Umrechnung in Himmelshelligkeit (mag/″²) und eine **geschätzte** Bortle-Klasse.
//! * [`quality`]: Einzelkriterien Dunkelheit (Sonnenhöhe), Mondstörung, Lichtverschmutzung und galaktisches Zentrum
//!   zu einem Zeitpunkt, dazu die Fenster der Nacht (astronomische Nacht, Zentrum sichtbar, ohne Mond).
//! * [`arch`]: Milchstrassenbogen im 360°-Horizont (Scheitel, Fusspunkte, Neigung, Verlauf; UC-02).
//! * [`object`]: Objektbahn und Sichtbarkeitsfenster eines beliebigen Himmelsobjekts (Deep-Sky, AST-006).

pub mod arch;
pub mod light;
pub mod object;
pub mod quality;

pub use arch::{
    arch_timeline, milky_way_arch, proposed_extent, ArchExtent, ArchInput, ArchStep, MilkyWayArch, TerrainEdge,
};
pub use light::{LightGrid, LightPollution};
pub use object::{object_window, ObjectWindow, ObjectWindowInput};
pub use quality::{assess, Criterion, NightWindow, QualityInput, Rating, SkyQualityReport};
