//! Vertrag `PhotoCalcSettings` v1 (führend: `packages/contracts/src/photo-calc.ts`), gleiche Prüfregeln wie Zod.

use pp_core::{CoreError, CoreResult};
use pp_photo::FileFormat;
use serde::{Deserialize, Serialize};

/// Aktuelle Schemaversion.
pub const PHOTO_CALC_SCHEMA_VERSION: u32 = 1;

/// Grundbelichtung ohne Filter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShotSettings {
    /// ISO.
    pub iso: f64,
    /// Belichtungszeit [s].
    pub shutter_s: f64,
    /// Blendenzahl.
    pub aperture_f: f64,
    /// Weissabgleich [K]; `None` = automatisch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub white_balance_k: Option<u32>,
    /// Dateiformat.
    pub file_format: FileFormat,
}

/// Fokusvorgabe der Schärfentiefe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DofFocus {
    /// Fokusdistanz des Rigs (`None` = Unendlich).
    Camera,
    /// Auf die Hyperfokaldistanz.
    Hyperfocal,
}

/// Schärfentiefe (CAL-001).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DofSettings {
    /// Zerstreuungskreis = Diagonale ÷ Teiler.
    pub coc_divisor: f64,
    /// Fester Zerstreuungskreis [mm].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coc_mm: Option<f64>,
    /// Fokusvorgabe.
    pub focus: DofFocus,
    /// Fokus-Stacking: nächster Punkt [m].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack_near_m: Option<f64>,
    /// Fokus-Stacking: fernster Punkt [m]; `None` = Unendlich.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack_far_m: Option<f64>,
    /// Überlappung 0–0,5.
    pub stack_overlap: f64,
}

/// Belichtung, ND, HDR (CAL-002).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExposureSettings {
    /// Zusätzliche Filterstufen ohne Profil.
    pub extra_filter_stops: f64,
    /// ISO der gleichwertigen Belichtung.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equivalent_iso: Option<f64>,
    /// Blende der gleichwertigen Belichtung.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equivalent_aperture_f: Option<f64>,
    /// HDR: Anzahl Aufnahmen.
    pub hdr_frames: u32,
    /// HDR: Abstand [EV].
    pub hdr_step_ev: f64,
    /// Dynamikumfang der Szene [EV].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene_dynamic_range_ev: Option<f64>,
}

/// Quelle der Deklination.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub enum DeclinationMode {
    /// Aus Sucherausrichtung und Breite des Standorts.
    Pointing,
    /// Fester Wert.
    Manual {
        /// Deklination [°].
        deg: f64,
    },
}

/// Astrobelichtung (CAL-003).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AstroSettings {
    /// NPF-Toleranzfaktor k.
    pub npf_tolerance: f64,
    /// Deklination.
    pub declination: DeclinationMode,
    /// Pixelabstand [µm] als Ersatz.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pixel_pitch_um: Option<f64>,
    /// Sequenz: Anzahl Aufnahmen.
    pub sequence_frames: u32,
    /// Sequenz: Pause [s].
    pub sequence_gap_s: f64,
}

/// Panorama (CAL-004).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PanoramaSettings {
    /// Gesamtbildwinkel horizontal [°].
    pub horizontal_deg: f64,
    /// Gesamtbildwinkel vertikal [°].
    pub vertical_deg: f64,
    /// Überlappung 0,05–0,8.
    pub overlap: f64,
}

/// Zeitraffer (CAL-004).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TimelapseSettings {
    /// Intervall [s].
    pub interval_s: f64,
    /// Videodauer [s].
    pub clip_s: f64,
    /// Bildrate [1/s].
    pub fps: f64,
}

/// Speicherkarte (CAL-004).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StorageSettings {
    /// Kapazität [GB = 10⁹ Byte].
    pub card_gb: f64,
}

/// Vertrag `PhotoCalcSettings` v1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhotoCalcSettings {
    /// Schemaversion (1).
    pub schema_version: u32,
    /// Grundbelichtung.
    pub shot: ShotSettings,
    /// Schärfentiefe.
    pub dof: DofSettings,
    /// Belichtung.
    pub exposure: ExposureSettings,
    /// Astro.
    pub astro: AstroSettings,
    /// Panorama.
    pub panorama: PanoramaSettings,
    /// Zeitraffer.
    pub timelapse: TimelapseSettings,
    /// Speicher.
    pub storage: StorageSettings,
}

fn range(value: f64, field: &'static str, min: f64, max: f64) -> CoreResult<()> {
    if !value.is_finite() {
        return Err(CoreError::NonFiniteValue { field });
    }
    if value < min || value > max {
        return Err(CoreError::ValueOutOfRange {
            field,
            reason: "ausserhalb des Vertragsbereichs (siehe photo-calc.ts)",
        });
    }
    Ok(())
}

fn opt(value: Option<f64>, field: &'static str, min: f64, max: f64) -> CoreResult<()> {
    value.map_or(Ok(()), |v| range(v, field, min, max))
}

fn invalid(reason: &str) -> CoreError {
    CoreError::InvalidContract {
        contract: "PhotoCalcSettings",
        reason: reason.into(),
    }
}

impl PhotoCalcSettings {
    /// Liest und prüft die Einstellungen.
    pub fn from_json(json: &str) -> CoreResult<Self> {
        let s: PhotoCalcSettings = serde_json::from_str(json).map_err(|e| invalid(&e.to_string()))?;
        s.validate()
    }

    /// Prüft die Vertragsregeln (wie Zod).
    pub fn validate(self) -> CoreResult<Self> {
        if self.schema_version != PHOTO_CALC_SCHEMA_VERSION {
            return Err(CoreError::UnsupportedSchemaVersion {
                contract: "PhotoCalcSettings",
                found: self.schema_version,
                supported: PHOTO_CALC_SCHEMA_VERSION,
            });
        }
        let s = &self.shot;
        range(s.iso, "shot.iso", 25.0, 409_600.0)?;
        range(s.shutter_s, "shot.shutterS", 1.0 / 64000.0, 86_400.0)?;
        range(s.aperture_f, "shot.apertureF", 0.5, 64.0)?;
        if s.white_balance_k.is_some_and(|k| !(2000..=12_000).contains(&k)) {
            return Err(CoreError::ValueOutOfRange {
                field: "shot.whiteBalanceK",
                reason: "zulässig: 2000 K bis 12 000 K",
            });
        }
        let d = &self.dof;
        range(d.coc_divisor, "dof.cocDivisor", 500.0, 5000.0)?;
        opt(d.coc_mm, "dof.cocMm", 0.001, 0.2)?;
        opt(d.stack_near_m, "dof.stackNearM", 0.01, 100_000.0)?;
        opt(d.stack_far_m, "dof.stackFarM", 0.01, 1_000_000.0)?;
        range(d.stack_overlap, "dof.stackOverlap", 0.0, 0.5)?;
        if let Some(far) = d.stack_far_m {
            if !d.stack_near_m.is_some_and(|n| n < far) {
                return Err(invalid("stackFarM nur mit stackNearM und grösser als dieser"));
            }
        }
        let e = &self.exposure;
        range(e.extra_filter_stops, "exposure.extraFilterStops", 0.0, 30.0)?;
        opt(e.equivalent_iso, "exposure.equivalentIso", 25.0, 409_600.0)?;
        opt(e.equivalent_aperture_f, "exposure.equivalentApertureF", 0.5, 64.0)?;
        if !(1..=15).contains(&e.hdr_frames) {
            return Err(CoreError::ValueOutOfRange {
                field: "exposure.hdrFrames",
                reason: "zulässig: 1 bis 15",
            });
        }
        range(e.hdr_step_ev, "exposure.hdrStepEv", 0.3, 4.0)?;
        opt(e.scene_dynamic_range_ev, "exposure.sceneDynamicRangeEv", 1.0, 30.0)?;
        let a = &self.astro;
        range(a.npf_tolerance, "astro.npfTolerance", 0.5, 5.0)?;
        if let DeclinationMode::Manual { deg } = a.declination {
            range(deg, "astro.declination.deg", -90.0, 90.0)?;
        }
        opt(a.pixel_pitch_um, "astro.pixelPitchUm", 0.5, 30.0)?;
        if !(1..=100_000).contains(&a.sequence_frames) {
            return Err(CoreError::ValueOutOfRange {
                field: "astro.sequenceFrames",
                reason: "zulässig: 1 bis 100 000",
            });
        }
        range(a.sequence_gap_s, "astro.sequenceGapS", 0.0, 3600.0)?;
        let p = &self.panorama;
        range(p.horizontal_deg, "panorama.horizontalDeg", 1.0, 360.0)?;
        range(p.vertical_deg, "panorama.verticalDeg", 1.0, 180.0)?;
        range(p.overlap, "panorama.overlap", 0.05, 0.8)?;
        let t = &self.timelapse;
        range(t.interval_s, "timelapse.intervalS", 0.1, 86_400.0)?;
        range(t.clip_s, "timelapse.clipS", 1.0, 36_000.0)?;
        range(t.fps, "timelapse.fps", 1.0, 120.0)?;
        range(self.storage.card_gb, "storage.cardGb", 0.1, 100_000.0)?;
        Ok(self)
    }
}

impl Default for PhotoCalcSettings {
    /// Vorgabe der Oberfläche (gleich `defaultPhotoCalc` in `apps/desktop/src/photoCalc.ts`).
    fn default() -> Self {
        PhotoCalcSettings {
            schema_version: PHOTO_CALC_SCHEMA_VERSION,
            shot: ShotSettings {
                iso: 100.0,
                shutter_s: 1.0 / 125.0,
                aperture_f: 8.0,
                white_balance_k: None,
                file_format: FileFormat::Raw,
            },
            dof: DofSettings {
                coc_divisor: 1500.0,
                coc_mm: None,
                focus: DofFocus::Camera,
                stack_near_m: None,
                stack_far_m: None,
                stack_overlap: 0.1,
            },
            exposure: ExposureSettings {
                extra_filter_stops: 0.0,
                equivalent_iso: None,
                equivalent_aperture_f: None,
                hdr_frames: 3,
                hdr_step_ev: 2.0,
                scene_dynamic_range_ev: None,
            },
            astro: AstroSettings {
                npf_tolerance: 1.0,
                declination: DeclinationMode::Pointing,
                pixel_pitch_um: None,
                sequence_frames: 1,
                sequence_gap_s: 1.0,
            },
            panorama: PanoramaSettings {
                horizontal_deg: 120.0,
                vertical_deg: 40.0,
                overlap: 0.3,
            },
            timelapse: TimelapseSettings {
                interval_s: 5.0,
                clip_s: 10.0,
                fps: 25.0,
            },
            storage: StorageSettings { card_gb: 128.0 },
        }
    }
}
