//! # pp-photo – Kameramodell (Masterprompt §4.4, VIS-001)
//!
//! * [`camera`]: Vertrag `CameraRig` v1, aktives Aufnahmefenster (Crop, Hoch-/Querformat)
//!   und Bildwinkel nach dem Lochkameramodell: 2·atan(Sensormass / (2·Brennweite)).
//! * [`projection`]: Ausrichtung der Kamera (Azimut, Elevation, Roll) und Projektion einer
//!   Richtung in das Bildfeld – Grundlage des 2D-Suchers (ADR-0009).
//!
//! Verzeichnung, Fokus-Breathing und Kalibrierprofile sind noch nicht modelliert.

pub mod camera;
pub mod projection;

pub use camera::{field_of_view, ActiveFrame, CameraRig, CameraRigV1, CropMode, FieldOfView, Orientation};
pub use projection::{CameraPointing, ImagePoint};

/// Version dieses Crates für die Provenienz.
pub const IMPLEMENTATION_VERSION: &str = env!("CARGO_PKG_VERSION");
