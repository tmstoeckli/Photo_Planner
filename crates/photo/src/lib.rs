//! # pp-photo – Kameramodell (Masterprompt §4.4, VIS-001)
//!
//! * [`camera`]: Vertrag `CameraRig` v1, aktives Aufnahmefenster (Crop, Hoch-/Querformat)
//!   und Bildwinkel nach dem Lochkameramodell: 2·atan(Sensormass / (2·Brennweite)).
//! * [`projection`]: Ausrichtung der Kamera (Azimut, Elevation, Roll) und Projektion einer
//!   Richtung in das Bildfeld – Grundlage des 2D-Suchers (ADR-0009).
//!
//! * [`exif`]: EXIF aus eigenen Fotos (PRJ-001, CAM-003, P3 Etappe 6) mit Aufnahmezeit in UTC.
//! * [`equipment`]: Kamera-, Objektiv- und Konverterprofile (CAM-001), Zubehör und Aufnahmeprofile
//!   (CAM-002, P3 Etappe 1), Austauschdatei und mitgelieferte Profile.
//!
//! * [`distortion`]: radiale Verzeichnung nach Brown-Conrady (VIS-002, P3 Etappe 9) aus eigenen Werten im
//!   Objektivprofil; wirkt in [`projection`] und im Bildwinkel, wenn sie im `CameraRig` eingeschaltet ist.
//!
//! * [`calibration`]: Kalibrierung eines Fotos aus Landmarken (VIS-005, P5 Etappe 1): Blickrichtung, optional Brennweite,
//!   Abweichung in Pixeln und Grad.
//!
//! Fokus-Breathing wirkt auf den Bildwinkel, wenn das Objektivprofil es angibt.

pub mod calibration;
pub mod camera;
pub mod distortion;
pub mod equipment;
pub mod exif;
pub mod export;
pub mod projection;

pub use camera::{
    field_of_view, ActiveFrame, AspectRatio, CameraRig, CameraRigV1, CropMode, FieldOfView, FocusBreathing,
    Orientation, RigDistortion,
};
pub use distortion::FrameDistortion;
pub use equipment::{builtin_profiles, EquipmentLibrary, EquipmentProfile, FileFormat, ProfileSource, SourceKind};
pub use projection::{aim_for_image_point, CameraPointing, ImagePoint};

/// Version dieses Crates für die Provenienz.
pub const IMPLEMENTATION_VERSION: &str = env!("CARGO_PKG_VERSION");
