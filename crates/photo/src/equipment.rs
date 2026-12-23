//! Kamera- und Objektivprofile (CAM-001, P2 Etappe 2).
//!
//! Spiegel der Verträge `EquipmentProfile` v1 und `EquipmentLibrary` v1
//! (führend: `packages/contracts/src/equipment.ts`), dieselben Prüfregeln wie Zod, dazu die
//! mitgelieferten Profile ([`builtin_profiles`]). Ein Profil beschreibt Ausrüstung; welche
//! Kombination gerechnet wird, steht als Kopie der Zahlen im `CameraRig`.

use crate::camera::{AspectRatio, FocusBreathing};
use pp_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use uuid::Uuid;

/// Aktuelle Schemaversion der Profilverträge.
pub const EQUIPMENT_SCHEMA_VERSION: u32 = 1;

/// Kennung der Austauschdatei.
pub const EQUIPMENT_FORMAT: &str = "PHOTOPLANNER_EQUIPMENT";

/// Herkunftsart eines Profils.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SourceKind {
    /// Mitgeliefert, schreibgeschützt.
    Builtin,
    /// Vom Benutzer angelegt.
    User,
    /// Aus einer Austauschdatei übernommen.
    Imported,
}

/// Herkunft eines Profils.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfileSource {
    /// Art.
    pub kind: SourceKind,
    /// Quelle der Werte.
    pub note: String,
    /// Gemessen oder gegen eine Quelle geprüft.
    pub verified: bool,
}

/// Radiale Verzeichnung bei einer Brennweite (Brown-Conrady, eigene Werte; VIS-002, gerechnet seit P3 Etappe 9,
/// siehe [`crate::distortion`]). Normiert mit der halben Sensordiagonale der Kamera.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RadialDistortion {
    /// Brennweite [mm].
    pub focal_length_mm: f64,
    /// Koeffizient k1.
    pub k1: f64,
    /// Koeffizient k2.
    pub k2: f64,
    /// Koeffizient k3.
    pub k3: f64,
}

/// Kameragehäuse.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CameraBodyProfile {
    /// Schemaversion (1).
    pub schema_version: u32,
    /// ID.
    pub id: Uuid,
    /// Anzeigename.
    pub label: String,
    /// Hersteller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
    /// Sensorbreite [mm].
    pub sensor_width_mm: f64,
    /// Sensorhöhe [mm].
    pub sensor_height_mm: f64,
    /// Pixel horizontal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pixels_wide: Option<u32>,
    /// Pixel vertikal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pixels_high: Option<u32>,
    /// Crop-Faktor des Crop-Modus; `None` = kein Crop-Modus.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crop_mode_factor: Option<f64>,
    /// Wählbare Bildformate.
    pub aspect_ratios: Vec<AspectRatio>,
    /// Gewicht [kg] (seit P3 Etappe 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight_kg: Option<f64>,
    /// Längste Belichtungszeit ohne Bulb [s]; `None` = 30 s angenommen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shutter_max_s: Option<f64>,
    /// Kürzeste Belichtungszeit [s]; `None` = 1/8000 s angenommen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shutter_min_s: Option<f64>,
    /// Dynamikumfang bei Basis-ISO [EV].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dynamic_range_ev: Option<f64>,
    /// RAW-Dateigrösse [MB].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_file_mb: Option<f64>,
    /// JPEG-Dateigrösse [MB].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jpeg_file_mb: Option<f64>,
    /// Kürzeste Pause zwischen zwei Aufnahmen [s].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_frame_gap_s: Option<f64>,
    /// Herkunft.
    pub source: ProfileSource,
}

/// Objektiv.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LensProfile {
    /// Schemaversion (1).
    pub schema_version: u32,
    /// ID.
    pub id: Uuid,
    /// Anzeigename.
    pub label: String,
    /// Hersteller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
    /// Kürzeste Brennweite [mm].
    pub focal_length_min_mm: f64,
    /// Längste Brennweite [mm].
    pub focal_length_max_mm: f64,
    /// Grösste Öffnung am kurzen Ende.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_aperture_f: Option<f64>,
    /// Naheinstellgrenze [m].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_focus_distance_m: Option<f64>,
    /// Bildkreis [mm]; `None` = keine Angabe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_circle_mm: Option<f64>,
    /// Fokus-Breathing (`None` = unbekannt).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus_breathing: Option<FocusBreathing>,
    /// Verzeichnung je Brennweite.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distortion: Option<Vec<RadialDistortion>>,
    /// Telekonverter verwendbar.
    pub teleconverter_compatible: bool,
    /// Gewicht [kg].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight_kg: Option<f64>,
    /// Herkunft.
    pub source: ProfileSource,
}

/// Telekonverter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeleconverterProfile {
    /// Schemaversion (1).
    pub schema_version: u32,
    /// ID.
    pub id: Uuid,
    /// Anzeigename.
    pub label: String,
    /// Hersteller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
    /// Verlängerungsfaktor.
    pub factor: f64,
    /// Gewicht [kg].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight_kg: Option<f64>,
    /// Herkunft.
    pub source: ProfileSource,
}

/// Art eines Filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FilterType {
    /// Graufilter.
    Nd,
    /// Polfilter.
    Polarizer,
    /// Grauverlaufsfilter (geht nicht in die Belichtungszeit ein).
    GraduatedNd,
    /// Anderer Filter.
    Other,
}

/// Bauform eines Filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FilterForm {
    /// Schraubfilter.
    Screw,
    /// Steckfilter für einen Filterhalter.
    Square,
}

/// Filter (CAM-002).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FilterProfile {
    /// Schemaversion (1).
    pub schema_version: u32,
    /// ID.
    pub id: Uuid,
    /// Anzeigename.
    pub label: String,
    /// Hersteller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
    /// Art.
    pub filter_type: FilterType,
    /// Lichtverlust [Blendenstufen].
    pub stops: f64,
    /// Bauform.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<FilterForm>,
    /// Durchmesser bzw. Breite [mm].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_mm: Option<f64>,
    /// Herkunft.
    pub source: ProfileSource,
}

/// Filterhalter (CAM-002).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FilterHolderProfile {
    /// Schemaversion (1).
    pub schema_version: u32,
    /// ID.
    pub id: Uuid,
    /// Anzeigename.
    pub label: String,
    /// Hersteller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
    /// Breite der Steckfilter [mm].
    pub size_mm: f64,
    /// Steckplätze.
    pub slots: u32,
    /// Gewicht [kg].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight_kg: Option<f64>,
    /// Herkunft.
    pub source: ProfileSource,
}

/// Art einer Auflage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SupportType {
    /// Stativ ohne Kopf.
    Tripod,
    /// Kopf.
    Head,
    /// Stativ mit Kopf.
    TripodWithHead,
    /// Panoramakopf.
    PanoramaHead,
}

/// Stativ und/oder Kopf (CAM-002).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SupportProfile {
    /// Schemaversion (1).
    pub schema_version: u32,
    /// ID.
    pub id: Uuid,
    /// Anzeigename.
    pub label: String,
    /// Hersteller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
    /// Art.
    pub support_type: SupportType,
    /// Traglast [kg].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_load_kg: Option<f64>,
    /// Gewicht [kg].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight_kg: Option<f64>,
    /// Herkunft.
    pub source: ProfileSource,
}

/// Startracker (CAM-002).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StarTrackerProfile {
    /// Schemaversion (1).
    pub schema_version: u32,
    /// ID.
    pub id: Uuid,
    /// Anzeigename.
    pub label: String,
    /// Hersteller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
    /// Traglast [kg].
    pub max_load_kg: f64,
    /// Gewicht [kg].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight_kg: Option<f64>,
    /// Periodischer Fehler Spitze–Spitze [″].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub periodic_error_arcsec: Option<f64>,
    /// Schneckenperiode [s].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worm_period_s: Option<f64>,
    /// Herkunft.
    pub source: ProfileSource,
}

/// Bajonettadapter (CAM-002).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdapterProfile {
    /// Schemaversion (1).
    pub schema_version: u32,
    /// ID.
    pub id: Uuid,
    /// Anzeigename.
    pub label: String,
    /// Hersteller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
    /// Bajonett des Objektivs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mount_from: Option<String>,
    /// Bajonett der Kamera.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mount_to: Option<String>,
    /// Brennweitenfaktor (< 1 = Speedbooster, 1 = ohne Optik).
    pub factor: f64,
    /// Gewicht [kg].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight_kg: Option<f64>,
    /// Herkunft.
    pub source: ProfileSource,
}

/// Fotoart eines Aufnahmeprofils.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Genre {
    /// Landschaft.
    Landscape,
    /// Mond.
    Moon,
    /// Milchstrasse.
    MilkyWay,
    /// Sternspuren.
    StarTrails,
    /// Zeitraffer.
    Timelapse,
    /// Andere.
    Other,
}

/// Fokusvorgabe eines Aufnahmeprofils.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FocusMode {
    /// Unendlich.
    Infinity,
    /// Hyperfokaldistanz.
    Hyperfocal,
    /// Feste Distanz.
    Distance,
    /// Autofokus.
    Auto,
}

/// Dateiformat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FileFormat {
    /// Nur RAW.
    Raw,
    /// Nur JPEG.
    Jpeg,
    /// RAW und JPEG.
    RawJpeg,
}

/// Aufnahmeprofil je Fotoart (CAM-002).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShootingProfile {
    /// Schemaversion (1).
    pub schema_version: u32,
    /// ID.
    pub id: Uuid,
    /// Anzeigename.
    pub label: String,
    /// Hersteller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
    /// Fotoart.
    pub genre: Genre,
    /// ISO.
    pub iso: f64,
    /// Belichtungszeit [s].
    pub shutter_s: f64,
    /// Blende (Blendenzahl).
    pub aperture_f: f64,
    /// Fokusvorgabe.
    pub focus: FocusMode,
    /// Fokusdistanz [m] (nur `DISTANCE`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus_distance_m: Option<f64>,
    /// Weissabgleich [K]; `None` = automatisch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub white_balance_k: Option<u32>,
    /// Dateiformat.
    pub file_format: FileFormat,
    /// Intervall [s].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interval_s: Option<f64>,
    /// Anzahl Aufnahmen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frames: Option<u32>,
    /// Notizen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    /// Herkunft.
    pub source: ProfileSource,
}

/// Vertrag `EquipmentProfile` v1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EquipmentProfile {
    /// Kameragehäuse.
    CameraBody(CameraBodyProfile),
    /// Objektiv.
    Lens(LensProfile),
    /// Telekonverter.
    Teleconverter(TeleconverterProfile),
    /// Filter (seit P3 Etappe 1).
    Filter(FilterProfile),
    /// Filterhalter.
    FilterHolder(FilterHolderProfile),
    /// Stativ/Kopf.
    Support(SupportProfile),
    /// Startracker.
    StarTracker(StarTrackerProfile),
    /// Adapter.
    Adapter(AdapterProfile),
    /// Aufnahmeprofil.
    ShootingProfile(ShootingProfile),
}

/// Ruft `$body` mit dem inneren Profil auf (alle Arten haben `id`, `label`, `source`).
macro_rules! each {
    ($self:expr, $p:ident => $body:expr) => {
        match $self {
            EquipmentProfile::CameraBody($p) => $body,
            EquipmentProfile::Lens($p) => $body,
            EquipmentProfile::Teleconverter($p) => $body,
            EquipmentProfile::Filter($p) => $body,
            EquipmentProfile::FilterHolder($p) => $body,
            EquipmentProfile::Support($p) => $body,
            EquipmentProfile::StarTracker($p) => $body,
            EquipmentProfile::Adapter($p) => $body,
            EquipmentProfile::ShootingProfile($p) => $body,
        }
    };
}

/// Vertrag `EquipmentLibrary` v1 (Austauschdatei).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EquipmentLibrary {
    /// Schemaversion (1).
    pub schema_version: u32,
    /// Muss [`EQUIPMENT_FORMAT`] sein.
    pub format: String,
    /// Zeitpunkt des Exports (UTC, ISO 8601).
    pub exported_at: String,
    /// Profile.
    pub profiles: Vec<EquipmentProfile>,
}

fn invalid(contract: &'static str, reason: impl Into<String>) -> CoreError {
    CoreError::InvalidContract {
        contract,
        reason: reason.into(),
    }
}

fn range(value: f64, field: &'static str, min: f64, max: f64, min_exclusive: bool) -> CoreResult<()> {
    if !value.is_finite() {
        return Err(CoreError::NonFiniteValue { field });
    }
    let low_ok = if min_exclusive { value > min } else { value >= min };
    if !low_ok || value > max {
        return Err(CoreError::ValueOutOfRange {
            field,
            reason: "ausserhalb des Vertragsbereichs (siehe equipment.ts)",
        });
    }
    Ok(())
}

fn opt(value: Option<f64>, field: &'static str, min: f64, max: f64, min_exclusive: bool) -> CoreResult<()> {
    value.map_or(Ok(()), |v| range(v, field, min, max, min_exclusive))
}

fn weight(value: Option<f64>) -> CoreResult<()> {
    opt(value, "weightKg", 0.0, 100.0, true)
}

fn check_common(
    contract: &'static str,
    schema_version: u32,
    label: &str,
    manufacturer: Option<&String>,
    source: &ProfileSource,
) -> CoreResult<()> {
    if schema_version != EQUIPMENT_SCHEMA_VERSION {
        return Err(CoreError::UnsupportedSchemaVersion {
            contract,
            found: schema_version,
            supported: EQUIPMENT_SCHEMA_VERSION,
        });
    }
    let n = label.trim().chars().count();
    if n == 0 || n > 200 {
        return Err(invalid(contract, "label muss 1–200 Zeichen enthalten"));
    }
    if let Some(m) = manufacturer {
        let n = m.trim().chars().count();
        if n == 0 || n > 100 {
            return Err(invalid(contract, "manufacturer muss 1–100 Zeichen enthalten"));
        }
    }
    if source.note.chars().count() > 2000 {
        return Err(invalid(contract, "source.note höchstens 2000 Zeichen"));
    }
    Ok(())
}

impl EquipmentProfile {
    /// ID des Profils.
    pub fn id(&self) -> Uuid {
        each!(self, p => p.id)
    }

    /// Anzeigename.
    pub fn label(&self) -> &str {
        each!(self, p => &p.label)
    }

    /// Art als Vertragswert (`CAMERA_BODY`, `LENS`, `TELECONVERTER`).
    pub fn kind(&self) -> &'static str {
        match self {
            EquipmentProfile::CameraBody(_) => "CAMERA_BODY",
            EquipmentProfile::Lens(_) => "LENS",
            EquipmentProfile::Teleconverter(_) => "TELECONVERTER",
            EquipmentProfile::Filter(_) => "FILTER",
            EquipmentProfile::FilterHolder(_) => "FILTER_HOLDER",
            EquipmentProfile::Support(_) => "SUPPORT",
            EquipmentProfile::StarTracker(_) => "STAR_TRACKER",
            EquipmentProfile::Adapter(_) => "ADAPTER",
            EquipmentProfile::ShootingProfile(_) => "SHOOTING_PROFILE",
        }
    }

    /// Gewicht [kg], falls angegeben.
    pub fn weight_kg(&self) -> Option<f64> {
        match self {
            EquipmentProfile::CameraBody(p) => p.weight_kg,
            EquipmentProfile::Lens(p) => p.weight_kg,
            EquipmentProfile::Teleconverter(p) => p.weight_kg,
            EquipmentProfile::FilterHolder(p) => p.weight_kg,
            EquipmentProfile::Support(p) => p.weight_kg,
            EquipmentProfile::StarTracker(p) => p.weight_kg,
            EquipmentProfile::Adapter(p) => p.weight_kg,
            EquipmentProfile::Filter(_) | EquipmentProfile::ShootingProfile(_) => None,
        }
    }

    /// Herkunft.
    pub fn source(&self) -> &ProfileSource {
        each!(self, p => &p.source)
    }

    /// Herkunft ändern (z. B. beim Import).
    pub fn source_mut(&mut self) -> &mut ProfileSource {
        each!(self, p => &mut p.source)
    }

    /// Liest ein Profil aus JSON und prüft es.
    pub fn from_json(json: &str) -> CoreResult<Self> {
        let p: EquipmentProfile = serde_json::from_str(json).map_err(|e| invalid("EquipmentProfile", e.to_string()))?;
        p.validate()
    }

    /// Prüft die Vertragsregeln (wie Zod).
    pub fn validate(self) -> CoreResult<Self> {
        match &self {
            EquipmentProfile::CameraBody(c) => {
                const C: &str = "CameraBodyProfile";
                check_common(C, c.schema_version, &c.label, c.manufacturer.as_ref(), &c.source)?;
                range(c.sensor_width_mm, "sensorWidthMm", 0.0, 100.0, true)?;
                range(c.sensor_height_mm, "sensorHeightMm", 0.0, 100.0, true)?;
                if let Some(f) = c.crop_mode_factor {
                    range(f, "cropModeFactor", 1.0, 10.0, false)?;
                }
                match (c.pixels_wide, c.pixels_high) {
                    (Some(w), Some(h)) => {
                        if !(1..=1_000_000).contains(&w) || !(1..=1_000_000).contains(&h) {
                            return Err(CoreError::ValueOutOfRange {
                                field: "pixelsWide",
                                reason: "zulässig: 1 bis 1 000 000",
                            });
                        }
                    }
                    (None, None) => {}
                    _ => return Err(invalid(C, "pixelsWide und pixelsHigh nur zusammen")),
                }
                if c.aspect_ratios.is_empty() || c.aspect_ratios.len() > 5 {
                    return Err(invalid(C, "aspectRatios: 1 bis 5 Einträge"));
                }
                if !c.aspect_ratios.contains(&AspectRatio::Native) {
                    return Err(invalid(C, "aspectRatios muss NATIVE enthalten"));
                }
                let unique: HashSet<_> = c.aspect_ratios.iter().map(|a| format!("{a:?}")).collect();
                if unique.len() != c.aspect_ratios.len() {
                    return Err(invalid(C, "aspectRatios ohne Wiederholungen"));
                }
                weight(c.weight_kg)?;
                opt(c.shutter_max_s, "shutterMaxS", 1.0, 3600.0, false)?;
                opt(c.shutter_min_s, "shutterMinS", 1.0 / 64000.0, 1.0, false)?;
                if let (Some(a), Some(b)) = (c.shutter_min_s, c.shutter_max_s) {
                    if a >= b {
                        return Err(invalid(C, "shutterMinS < shutterMaxS"));
                    }
                }
                opt(c.dynamic_range_ev, "dynamicRangeEv", 1.0, 25.0, false)?;
                opt(c.raw_file_mb, "rawFileMb", 0.0, 2000.0, true)?;
                opt(c.jpeg_file_mb, "jpegFileMb", 0.0, 500.0, true)?;
                opt(c.min_frame_gap_s, "minFrameGapS", 0.0, 60.0, false)?;
            }
            EquipmentProfile::Lens(l) => {
                const C: &str = "LensProfile";
                check_common(C, l.schema_version, &l.label, l.manufacturer.as_ref(), &l.source)?;
                range(l.focal_length_min_mm, "focalLengthMinMm", 0.0, 5000.0, true)?;
                range(l.focal_length_max_mm, "focalLengthMaxMm", 0.0, 5000.0, true)?;
                if l.focal_length_min_mm > l.focal_length_max_mm {
                    return Err(invalid(C, "focalLengthMinMm ≤ focalLengthMaxMm"));
                }
                if let Some(f) = l.max_aperture_f {
                    range(f, "maxApertureF", 0.5, 64.0, false)?;
                }
                if let Some(d) = l.min_focus_distance_m {
                    range(d, "minFocusDistanceM", 0.01, 100.0, false)?;
                }
                if let Some(d) = l.image_circle_mm {
                    range(d, "imageCircleMm", 0.0, 300.0, true)?;
                }
                if let Some(b) = l.focus_breathing {
                    b.validate()?;
                }
                if let Some(list) = &l.distortion {
                    if list.len() > 50 {
                        return Err(invalid(C, "distortion: höchstens 50 Einträge"));
                    }
                    for d in list {
                        range(d.focal_length_mm, "distortion.focalLengthMm", 0.0, 5000.0, true)?;
                        for (k, name) in [
                            (d.k1, "distortion.k1"),
                            (d.k2, "distortion.k2"),
                            (d.k3, "distortion.k3"),
                        ] {
                            range(k, name, -1.0, 1.0, false)?;
                        }
                        crate::distortion::check_coefficients(d.k1, d.k2, d.k3, "distortion")?;
                    }
                    let mut focals: Vec<f64> = list.iter().map(|d| d.focal_length_mm).collect();
                    focals.sort_by(f64::total_cmp);
                    if focals.windows(2).any(|w| w[0] == w[1]) {
                        return Err(invalid(C, "distortion: jede Brennweite höchstens einmal"));
                    }
                }
            }
            EquipmentProfile::Teleconverter(t) => {
                const C: &str = "TeleconverterProfile";
                check_common(C, t.schema_version, &t.label, t.manufacturer.as_ref(), &t.source)?;
                range(t.factor, "factor", 1.0, 4.0, false)?;
                weight(t.weight_kg)?;
            }
            EquipmentProfile::Filter(f) => {
                check_common(
                    "FilterProfile",
                    f.schema_version,
                    &f.label,
                    f.manufacturer.as_ref(),
                    &f.source,
                )?;
                range(f.stops, "stops", 0.0, 30.0, false)?;
                opt(f.size_mm, "sizeMm", 0.0, 300.0, true)?;
            }
            EquipmentProfile::FilterHolder(h) => {
                check_common(
                    "FilterHolderProfile",
                    h.schema_version,
                    &h.label,
                    h.manufacturer.as_ref(),
                    &h.source,
                )?;
                range(h.size_mm, "sizeMm", 0.0, 300.0, true)?;
                if !(1..=6).contains(&h.slots) {
                    return Err(CoreError::ValueOutOfRange {
                        field: "slots",
                        reason: "zulässig: 1 bis 6",
                    });
                }
                weight(h.weight_kg)?;
            }
            EquipmentProfile::Support(s) => {
                check_common(
                    "SupportProfile",
                    s.schema_version,
                    &s.label,
                    s.manufacturer.as_ref(),
                    &s.source,
                )?;
                opt(s.max_load_kg, "maxLoadKg", 0.0, 500.0, true)?;
                weight(s.weight_kg)?;
            }
            EquipmentProfile::StarTracker(t) => {
                const C: &str = "StarTrackerProfile";
                check_common(C, t.schema_version, &t.label, t.manufacturer.as_ref(), &t.source)?;
                range(t.max_load_kg, "maxLoadKg", 0.0, 500.0, true)?;
                weight(t.weight_kg)?;
                opt(t.periodic_error_arcsec, "periodicErrorArcsec", 0.0, 600.0, true)?;
                opt(t.worm_period_s, "wormPeriodS", 10.0, 10_000.0, false)?;
                if t.periodic_error_arcsec.is_some() != t.worm_period_s.is_some() {
                    return Err(invalid(C, "periodicErrorArcsec und wormPeriodS nur zusammen"));
                }
            }
            EquipmentProfile::Adapter(a) => {
                const C: &str = "AdapterProfile";
                check_common(C, a.schema_version, &a.label, a.manufacturer.as_ref(), &a.source)?;
                for m in [&a.mount_from, &a.mount_to].into_iter().flatten() {
                    let n = m.trim().chars().count();
                    if n == 0 || n > 50 {
                        return Err(invalid(C, "mountFrom/mountTo: 1–50 Zeichen"));
                    }
                }
                range(a.factor, "factor", 0.3, 2.0, false)?;
                weight(a.weight_kg)?;
            }
            EquipmentProfile::ShootingProfile(s) => {
                const C: &str = "ShootingProfile";
                check_common(C, s.schema_version, &s.label, s.manufacturer.as_ref(), &s.source)?;
                range(s.iso, "iso", 25.0, 409_600.0, false)?;
                range(s.shutter_s, "shutterS", 1.0 / 64000.0, 86_400.0, false)?;
                range(s.aperture_f, "apertureF", 0.5, 64.0, false)?;
                opt(s.focus_distance_m, "focusDistanceM", 0.01, 1_000_000.0, false)?;
                if (s.focus == FocusMode::Distance) != s.focus_distance_m.is_some() {
                    return Err(invalid(C, "focusDistanceM genau dann, wenn focus = DISTANCE"));
                }
                if let Some(k) = s.white_balance_k {
                    if !(2000..=12_000).contains(&k) {
                        return Err(CoreError::ValueOutOfRange {
                            field: "whiteBalanceK",
                            reason: "zulässig: 2000 K bis 12 000 K",
                        });
                    }
                }
                opt(s.interval_s, "intervalS", 0.1, 86_400.0, false)?;
                if let Some(n) = s.frames {
                    if !(1..=100_000).contains(&n) {
                        return Err(CoreError::ValueOutOfRange {
                            field: "frames",
                            reason: "zulässig: 1 bis 100 000",
                        });
                    }
                }
                if s.notes.as_ref().is_some_and(|n| n.chars().count() > 2000) {
                    return Err(invalid(C, "notes höchstens 2000 Zeichen"));
                }
            }
        }
        Ok(self)
    }
}

impl EquipmentLibrary {
    /// Liest eine Austauschdatei und prüft alle Profile.
    pub fn from_json(json: &str) -> CoreResult<Self> {
        const C: &str = "EquipmentLibrary";
        let lib: EquipmentLibrary = serde_json::from_str(json).map_err(|e| invalid(C, e.to_string()))?;
        if lib.schema_version != EQUIPMENT_SCHEMA_VERSION {
            return Err(CoreError::UnsupportedSchemaVersion {
                contract: C,
                found: lib.schema_version,
                supported: EQUIPMENT_SCHEMA_VERSION,
            });
        }
        if lib.format != EQUIPMENT_FORMAT {
            return Err(invalid(C, format!("format muss {EQUIPMENT_FORMAT} sein")));
        }
        if lib.profiles.len() > 1000 {
            return Err(invalid(C, "höchstens 1000 Profile"));
        }
        let mut ids = HashSet::new();
        let mut profiles = Vec::with_capacity(lib.profiles.len());
        for p in lib.profiles {
            if !ids.insert(p.id()) {
                return Err(invalid(C, format!("Doppelte Profil-ID {}", p.id())));
            }
            profiles.push(p.validate()?);
        }
        Ok(EquipmentLibrary { profiles, ..lib })
    }
}

const NOMINAL: &str = "Nennformat der Sensorklasse; reale Sensoren weichen um einige Zehntelmillimeter ab.";
/// Sony-Beispielprofile: Die Werte hat der Auftraggeber am 23.12.2026 als korrekt bestätigt (Sonys Seiten lassen keinen
/// automatischen Abruf zu); `builtin_source` kennzeichnet sie deshalb als geprüft.
const SONY: &str = "Herstellerangabe (Sony-Datenblatt), vom Auftraggeber am 2026-12-23 als korrekt bestätigt.";

fn id(n: u32) -> Uuid {
    // Feste IDs der mitgelieferten Profile; nie ändern (Projekte verweisen darauf).
    Uuid::parse_str(&format!("5a0e1c00-0000-4000-8000-{n:012}")).expect("gültige UUID")
}

fn builtin_source(note: &str) -> ProfileSource {
    ProfileSource {
        kind: SourceKind::Builtin,
        note: note.into(),
        // Nur die bestätigten Sony-Beispielprofile gelten als geprüft; generische Profile sind Richtwerte.
        verified: note.starts_with(SONY),
    }
}

fn body(
    n: u32,
    label: &str,
    manufacturer: Option<&str>,
    (w, h): (f64, f64),
    pixels: Option<(u32, u32)>,
    crop: Option<f64>,
    note: &str,
) -> EquipmentProfile {
    use AspectRatio::*;
    EquipmentProfile::CameraBody(CameraBodyProfile {
        schema_version: EQUIPMENT_SCHEMA_VERSION,
        id: id(n),
        label: label.into(),
        manufacturer: manufacturer.map(Into::into),
        sensor_width_mm: w,
        sensor_height_mm: h,
        pixels_wide: pixels.map(|p| p.0),
        pixels_high: pixels.map(|p| p.1),
        crop_mode_factor: crop,
        aspect_ratios: vec![Native, R4x3, R16x9, R1x1],
        weight_kg: None,
        shutter_max_s: None,
        shutter_min_s: None,
        dynamic_range_ev: None,
        raw_file_mb: None,
        jpeg_file_mb: None,
        min_frame_gap_s: None,
        source: builtin_source(note),
    })
}

fn converter(n: u32, label: &str, factor: f64) -> EquipmentProfile {
    EquipmentProfile::Teleconverter(TeleconverterProfile {
        schema_version: EQUIPMENT_SCHEMA_VERSION,
        id: id(n),
        label: label.into(),
        manufacturer: Some("Sony".into()),
        factor,
        weight_kg: None,
        source: builtin_source(SONY),
    })
}

/// Mitgelieferte Profile (schreibgeschützt; Entscheid Auftraggeber 2026-12-15: generisch + Sony-Beispiel UC-01).
pub fn builtin_profiles() -> Vec<EquipmentProfile> {
    let mut v = vec![
        body(
            1,
            "Vollformat generisch (36 × 24 mm)",
            None,
            (36.0, 24.0),
            None,
            Some(1.5),
            NOMINAL,
        ),
        body(
            2,
            "APS-C generisch, Faktor 1,5 (23,5 × 15,6 mm)",
            None,
            (23.5, 15.6),
            None,
            None,
            NOMINAL,
        ),
        body(
            3,
            "APS-C generisch, Faktor 1,6 (22,3 × 14,9 mm)",
            None,
            (22.3, 14.9),
            None,
            None,
            NOMINAL,
        ),
        body(
            4,
            "Micro Four Thirds generisch (17,3 × 13,0 mm)",
            None,
            (17.3, 13.0),
            None,
            None,
            NOMINAL,
        ),
        body(
            5,
            "1-Zoll-Sensor generisch (13,2 × 8,8 mm)",
            None,
            (13.2, 8.8),
            None,
            None,
            NOMINAL,
        ),
        body(
            10,
            "Sony α7R V (ILCE-7RM5)",
            Some("Sony"),
            (35.7, 23.8),
            Some((9504, 6336)),
            Some(1.5),
            SONY,
        ),
        EquipmentProfile::Lens(LensProfile {
            schema_version: EQUIPMENT_SCHEMA_VERSION,
            id: id(20),
            label: "Objektiv generisch (1–5000 mm)".into(),
            manufacturer: None,
            focal_length_min_mm: 1.0,
            focal_length_max_mm: 5000.0,
            max_aperture_f: None,
            min_focus_distance_m: None,
            image_circle_mm: None,
            focus_breathing: None,
            distortion: None,
            teleconverter_compatible: true,
            weight_kg: None,
            source: builtin_source("Platzhalter für eine beliebige Brennweite; Breathing unbekannt."),
        }),
        EquipmentProfile::Lens(LensProfile {
            schema_version: EQUIPMENT_SCHEMA_VERSION,
            id: id(21),
            label: "Sony FE 200–600 mm F5.6–6.3 G OSS (SEL200600G)".into(),
            manufacturer: Some("Sony".into()),
            focal_length_min_mm: 200.0,
            focal_length_max_mm: 600.0,
            max_aperture_f: Some(5.6),
            min_focus_distance_m: Some(2.4),
            image_circle_mm: None,
            focus_breathing: None,
            distortion: None,
            teleconverter_compatible: true,
            weight_kg: None,
            source: builtin_source(
                "Herstellerangabe (Sony-Datenblatt), vom Auftraggeber am 2026-12-23 als korrekt bestätigt. Fokus-Breathing nicht veröffentlicht: \
                 Bildwinkel gilt für Fokus auf Unendlich.",
            ),
        }),
        converter(30, "Sony Telekonverter 1,4× (SEL14TC)", 1.4),
        converter(31, "Sony Telekonverter 2,0× (SEL20TC)", 2.0),
    ];
    v.extend(builtin_accessories());
    // MFT ist nativ 4:3: dort 3:2 statt 4:3 anbieten.
    if let EquipmentProfile::CameraBody(c) = &mut v[3] {
        c.aspect_ratios = vec![
            AspectRatio::Native,
            AspectRatio::R3x2,
            AspectRatio::R16x9,
            AspectRatio::R1x1,
        ];
    }
    v
}

const GENERIC: &str = "Generischer Richtwert, kein bestimmtes Produkt; vor Gebrauch an die eigene Ausrüstung anpassen.";

fn filter(n: u32, label: &str, filter_type: FilterType, stops: f64, note: &str) -> EquipmentProfile {
    EquipmentProfile::Filter(FilterProfile {
        schema_version: EQUIPMENT_SCHEMA_VERSION,
        id: id(n),
        label: label.into(),
        manufacturer: None,
        filter_type,
        stops,
        form: None,
        size_mm: None,
        source: builtin_source(note),
    })
}

#[allow(clippy::too_many_arguments)]
fn shooting(
    n: u32,
    label: &str,
    genre: Genre,
    (iso, shutter_s, aperture_f): (f64, f64, f64),
    focus: FocusMode,
    white_balance_k: Option<u32>,
    series: Option<(f64, u32)>,
    notes: &str,
) -> EquipmentProfile {
    EquipmentProfile::ShootingProfile(ShootingProfile {
        schema_version: EQUIPMENT_SCHEMA_VERSION,
        id: id(n),
        label: label.into(),
        manufacturer: None,
        genre,
        iso,
        shutter_s,
        aperture_f,
        focus,
        focus_distance_m: None,
        white_balance_k,
        file_format: FileFormat::Raw,
        interval_s: series.map(|s| s.0),
        frames: series.map(|s| s.1),
        notes: Some(notes.into()),
        source: builtin_source(GENERIC),
    })
}

/// Mitgeliefertes Zubehör und Aufnahmeprofile (CAM-002, P3 Etappe 1): generisch, ohne Marken.
fn builtin_accessories() -> Vec<EquipmentProfile> {
    use FilterType::*;
    vec![
        filter(40, "ND 3 Blenden (ND8, 0,9)", Nd, 3.0, GENERIC),
        filter(41, "ND 6 Blenden (ND64, 1,8)", Nd, 6.0, GENERIC),
        filter(
            42,
            "ND 10 Blenden (ND1000, 3,0)",
            Nd,
            10.0,
            "Nennwert 10 Blenden; ND1000 entspricht genau 9,97 Blenden. Generischer Richtwert.",
        ),
        filter(
            43,
            "Polfilter zirkular (ca. 1,5 Blenden)",
            Polarizer,
            1.5,
            "Lichtverlust typisch 1–2 Blenden je nach Filter. Generischer Richtwert.",
        ),
        filter(
            44,
            "Grauverlauf 3 Blenden (GND 0,9)",
            GraduatedNd,
            3.0,
            "Dunkelt nur den Himmel ab; geht nicht in die Belichtungszeit ein. Generischer Richtwert.",
        ),
        EquipmentProfile::FilterHolder(FilterHolderProfile {
            schema_version: EQUIPMENT_SCHEMA_VERSION,
            id: id(50),
            label: "Filterhalter 100 mm (3 Steckplätze)".into(),
            manufacturer: None,
            size_mm: 100.0,
            slots: 3,
            weight_kg: None,
            source: builtin_source(GENERIC),
        }),
        EquipmentProfile::Support(SupportProfile {
            schema_version: EQUIPMENT_SCHEMA_VERSION,
            id: id(55),
            label: "Stativ mit Kugelkopf".into(),
            manufacturer: None,
            support_type: SupportType::TripodWithHead,
            max_load_kg: None,
            weight_kg: None,
            source: builtin_source("Traglast und Gewicht bitte im eigenen Profil eintragen."),
        }),
        EquipmentProfile::Support(SupportProfile {
            schema_version: EQUIPMENT_SCHEMA_VERSION,
            id: id(56),
            label: "Panoramakopf".into(),
            manufacturer: None,
            support_type: SupportType::PanoramaHead,
            max_load_kg: None,
            weight_kg: None,
            source: builtin_source("Traglast und Gewicht bitte im eigenen Profil eintragen."),
        }),
        EquipmentProfile::StarTracker(StarTrackerProfile {
            schema_version: EQUIPMENT_SCHEMA_VERSION,
            id: id(60),
            label: "Startracker generisch".into(),
            manufacturer: None,
            max_load_kg: 3.0,
            weight_kg: None,
            periodic_error_arcsec: None,
            worm_period_s: None,
            source: builtin_source(
                "Traglast 3 kg als Richtwert; periodischer Fehler unbekannt (im eigenen Profil eintragen).",
            ),
        }),
        EquipmentProfile::Adapter(AdapterProfile {
            schema_version: EQUIPMENT_SCHEMA_VERSION,
            id: id(65),
            label: "Adapter ohne Optik (1,0×)".into(),
            manufacturer: None,
            mount_from: None,
            mount_to: None,
            factor: 1.0,
            weight_kg: None,
            source: builtin_source(GENERIC),
        }),
        EquipmentProfile::Adapter(AdapterProfile {
            schema_version: EQUIPMENT_SCHEMA_VERSION,
            id: id(66),
            label: "Speedbooster 0,71×".into(),
            manufacturer: None,
            mount_from: None,
            mount_to: None,
            factor: 0.71,
            weight_kg: None,
            source: builtin_source(GENERIC),
        }),
        shooting(
            70,
            "Landschaft",
            Genre::Landscape,
            (100.0, 1.0 / 125.0, 8.0),
            FocusMode::Hyperfocal,
            Some(5500),
            None,
            "Tageslicht, Stativ; Fokus auf die Hyperfokaldistanz.",
        ),
        shooting(
            71,
            "Mond (Vollmond, Looney-11-Regel)",
            Genre::Moon,
            (100.0, 1.0 / 125.0, 11.0),
            FocusMode::Infinity,
            Some(5500),
            None,
            "Sonnenbeschienene Mondoberfläche: f/11, Zeit ≈ 1/ISO. Bei Sichel 1–2 Blenden länger.",
        ),
        shooting(
            72,
            "Milchstrasse",
            Genre::MilkyWay,
            (3200.0, 15.0, 2.8),
            FocusMode::Infinity,
            Some(4000),
            None,
            "Zeit nach der NPF-Regel anpassen; Fokus von Hand auf einen hellen Stern.",
        ),
        shooting(
            73,
            "Sternspuren",
            Genre::StarTrails,
            (800.0, 30.0, 4.0),
            FocusMode::Infinity,
            Some(4000),
            Some((31.0, 240)),
            "Viele Einzelaufnahmen ohne Pause, später addiert (2 h bei 30 s).",
        ),
        shooting(
            74,
            "Zeitraffer",
            Genre::Timelapse,
            (100.0, 1.0 / 60.0, 8.0),
            FocusMode::Infinity,
            Some(5500),
            Some((5.0, 300)),
            "Fester Weissabgleich gegen Flackern; 300 Bilder ergeben bei 25 B/s 12 s Video.",
        ),
    ]
}

/// `true`, wenn die ID zu einem mitgelieferten Profil gehört.
pub fn is_builtin(id: Uuid) -> bool {
    builtin_profiles().iter().any(|p| p.id() == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtins_are_valid_and_unique() {
        let all = builtin_profiles();
        let ids: HashSet<_> = all.iter().map(EquipmentProfile::id).collect();
        assert_eq!(ids.len(), all.len());
        for p in all {
            let json = serde_json::to_string(&p).expect("JSON");
            let back = EquipmentProfile::from_json(&json).unwrap_or_else(|e| panic!("{}: {e}", p.label()));
            assert_eq!(back, p);
            assert_eq!(back.source().kind, SourceKind::Builtin);
        }
    }

    #[test]
    fn rejects_unknown_fields_and_bad_ranges() {
        let lens = serde_json::to_value(&builtin_profiles()[7]).expect("JSON");
        let mut extra = lens.clone();
        extra["foo"] = 1.into();
        assert!(EquipmentProfile::from_json(&extra.to_string()).is_err());
        let mut reversed = lens.clone();
        reversed["focalLengthMinMm"] = 700.into();
        assert!(EquipmentProfile::from_json(&reversed.to_string()).is_err());
        let mut breathing = lens;
        breathing["focusBreathing"] =
            serde_json::json!({"kind": "MEASURED", "scaleAtMinFocus": 3, "minFocusDistanceM": 2});
        assert!(EquipmentProfile::from_json(&breathing.to_string()).is_err());
    }

    #[test]
    fn library_rejects_duplicate_ids() {
        let p = builtin_profiles().remove(0);
        let lib = EquipmentLibrary {
            schema_version: 1,
            format: EQUIPMENT_FORMAT.into(),
            exported_at: "2026-12-15T10:00:00Z".into(),
            profiles: vec![p.clone(), p],
        };
        let json = serde_json::to_string(&lib).expect("JSON");
        assert!(EquipmentLibrary::from_json(&json).is_err());
    }
}
