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

/// Radiale Verzeichnung bei einer Brennweite (gespeichert, noch nicht gerechnet).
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
    /// Fokus-Breathing (`None` = unbekannt).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus_breathing: Option<FocusBreathing>,
    /// Verzeichnung je Brennweite.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distortion: Option<Vec<RadialDistortion>>,
    /// Telekonverter verwendbar.
    pub teleconverter_compatible: bool,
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
        match self {
            EquipmentProfile::CameraBody(p) => p.id,
            EquipmentProfile::Lens(p) => p.id,
            EquipmentProfile::Teleconverter(p) => p.id,
        }
    }

    /// Anzeigename.
    pub fn label(&self) -> &str {
        match self {
            EquipmentProfile::CameraBody(p) => &p.label,
            EquipmentProfile::Lens(p) => &p.label,
            EquipmentProfile::Teleconverter(p) => &p.label,
        }
    }

    /// Art als Vertragswert (`CAMERA_BODY`, `LENS`, `TELECONVERTER`).
    pub fn kind(&self) -> &'static str {
        match self {
            EquipmentProfile::CameraBody(_) => "CAMERA_BODY",
            EquipmentProfile::Lens(_) => "LENS",
            EquipmentProfile::Teleconverter(_) => "TELECONVERTER",
        }
    }

    /// Herkunft.
    pub fn source(&self) -> &ProfileSource {
        match self {
            EquipmentProfile::CameraBody(p) => &p.source,
            EquipmentProfile::Lens(p) => &p.source,
            EquipmentProfile::Teleconverter(p) => &p.source,
        }
    }

    /// Herkunft ändern (z. B. beim Import).
    pub fn source_mut(&mut self) -> &mut ProfileSource {
        match self {
            EquipmentProfile::CameraBody(p) => &mut p.source,
            EquipmentProfile::Lens(p) => &mut p.source,
            EquipmentProfile::Teleconverter(p) => &mut p.source,
        }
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
                    }
                }
            }
            EquipmentProfile::Teleconverter(t) => {
                const C: &str = "TeleconverterProfile";
                check_common(C, t.schema_version, &t.label, t.manufacturer.as_ref(), &t.source)?;
                range(t.factor, "factor", 1.0, 4.0, false)?;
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
const SONY: &str = "Herstellerangabe (Sony-Datenblatt), ungeprüft.";

fn id(n: u32) -> Uuid {
    // Feste IDs der mitgelieferten Profile; nie ändern (Projekte verweisen darauf).
    Uuid::parse_str(&format!("5a0e1c00-0000-4000-8000-{n:012}")).expect("gültige UUID")
}

fn builtin_source(note: &str) -> ProfileSource {
    ProfileSource {
        kind: SourceKind::Builtin,
        note: note.into(),
        verified: false,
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
            focus_breathing: None,
            distortion: None,
            teleconverter_compatible: true,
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
            focus_breathing: None,
            distortion: None,
            teleconverter_compatible: true,
            source: builtin_source(
                "Herstellerangabe (Sony-Datenblatt), ungeprüft. Fokus-Breathing nicht veröffentlicht: \
                 Bildwinkel gilt für Fokus auf Unendlich.",
            ),
        }),
        converter(30, "Sony Telekonverter 1,4× (SEL14TC)", 1.4),
        converter(31, "Sony Telekonverter 2,0× (SEL20TC)", 2.0),
    ];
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
