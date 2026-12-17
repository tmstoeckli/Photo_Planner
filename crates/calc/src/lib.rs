//! # pp-calc – Fotorechner (CAL-001…005, CAM-002; P3 Etappe 1)
//!
//! Gemeinsame Rechenbasis (CAL-005): [`calculate`] liest je Kamera-Objektiv-Kombination das
//! `CameraRig` samt Profilen (Kamera, Objektiv, Konverter, Zubehör), die Rechner-Einstellungen
//! ([`PhotoCalcSettings`]) sowie Standort, Sucherausrichtung und Zeit der aktiven Variante und rechnet
//! alle Rechner in einem Durchgang. Ein Objektivwechsel ändert damit Bildwinkel, Schärfentiefe,
//! Panorama und Astrozeit gemeinsam; mehrere Kombinationen ergeben eine vergleichbare Tabelle.
//!
//! * [`dof`]: Schärfentiefe, Hyperfokaldistanz, Fokus-Stacking (CAL-001)
//! * [`exposure`]: Lichtwert, ND-Filter, Bulb, HDR, Dynamikumfang (CAL-002)
//! * [`astro`]: NPF- und 500er-Regel, Sternspuren, Sequenzen, Startracker, Bildfeldrotation (CAL-003)
//! * [`capture`]: Panorama, Zeitraffer, Speicher (CAL-004)
//! * [`sky_grid`]: Panorama-Raster am Himmel mit Umrissen der Aufnahmen (CAL-004, UC-02)
//!
//! Formeln, Einheiten, Grenzfälle und Annahmen: ADR-0018. Fehlen Daten, wird der betroffene Rechner
//! als «nicht berechenbar» mit Grund gemeldet ([`Section::Unavailable`]); die übrigen rechnen weiter.

pub mod astro;
pub mod capture;
pub mod dof;
pub mod exposure;
pub mod settings;
pub mod sky_grid;

use astro::{Astro, DeclinationSource, FieldRotation, Sequence, TrackerResult, SIDEREAL_RATE_RAD_S};
use capture::{Panorama, Storage, StorageNeed, Timelapse};
use dof::{DepthOfField, FocusStack};
use exposure::{Equivalent, Exposure, FilterUse, HdrSeries, ShutterValue};
use pp_core::provenance::{
    CalculationResult, MethodInfo, Uncertainty, UncertaintyStatus, CALCULATION_RESULT_SCHEMA_VERSION,
};
use pp_core::time::UtcInstant;
use pp_core::{CoreError, CoreResult};
use pp_photo::camera::field_of_view;
use pp_photo::equipment::{CameraBodyProfile, FilterForm, FilterType, LensProfile, SupportType, TeleconverterProfile};
use pp_photo::{CameraRig, CameraRigV1, EquipmentProfile, FieldOfView, FileFormat};
use serde::{Deserialize, Serialize};
pub use settings::{DeclinationMode, DofFocus, PhotoCalcSettings};
use uuid::Uuid;

/// Version dieses Crates für die Provenienz.
pub const IMPLEMENTATION_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Höchstzahl der Kombinationen je Anfrage.
pub const MAX_SETUPS: usize = 20;

/// Blickrichtung der Kamera.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Pointing {
    /// Azimut ab Nord [°].
    pub azimuth_deg: f64,
    /// Höhe [°].
    pub elevation_deg: f64,
}

/// Standort und Zeit der aktiven Variante (alles optional).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CalcContext {
    /// Geografische Breite des Standorts [°].
    #[serde(default)]
    pub latitude_deg: Option<f64>,
    /// Sucherausrichtung.
    #[serde(default)]
    pub pointing: Option<Pointing>,
    /// Startzeit (UTC, ISO 8601).
    #[serde(default)]
    pub utc: Option<String>,
}

/// Eine Kamera-Objektiv-Kombination mit den Profilen, auf die sie verweist.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CalcSetup {
    /// Rig (Vertrag `CameraRig` v1).
    pub rig: CameraRigV1,
    /// Profile (Kopien aus Projekt oder Bibliothek).
    #[serde(default)]
    pub profiles: Vec<EquipmentProfile>,
}

/// Anfrage an die Rechner.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhotoCalcRequest {
    /// Einstellungen.
    pub settings: PhotoCalcSettings,
    /// Standort und Zeit.
    #[serde(default)]
    pub context: CalcContext,
    /// Kombinationen (die erste ist die aktive).
    pub setups: Vec<CalcSetup>,
}

/// Ergebnis eines einzelnen Rechners: berechnet oder mit Grund nicht berechenbar.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Section<T> {
    /// Berechnet.
    Ok {
        /// Wert.
        value: T,
    },
    /// Nicht berechenbar (fehlende Daten oder unmögliche Eingabe).
    Unavailable {
        /// Grund.
        reason: String,
    },
}

impl<T> Section<T> {
    fn from(r: CoreResult<T>) -> Self {
        match r {
            Ok(value) => Section::Ok { value },
            Err(e) => Section::Unavailable { reason: e.to_string() },
        }
    }

    fn unavailable(reason: impl Into<String>) -> Self {
        Section::Unavailable { reason: reason.into() }
    }

    /// Wert, falls berechnet.
    pub fn value(&self) -> Option<&T> {
        match self {
            Section::Ok { value } => Some(value),
            Section::Unavailable { .. } => None,
        }
    }
}

/// Optik und Sensor der Kombination.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Optics {
    /// Bildwinkel (wie `field_of_view`).
    pub field_of_view: FieldOfView,
    /// Wirksame Brennweite [mm] (inkl. Konverter/Adapter und Fokus-Breathing).
    pub focal_mm: f64,
    /// Kleinbildäquivalente Brennweite [mm].
    pub focal_eq_mm: f64,
    /// Formatfaktor gegenüber Kleinbild (43,27 mm ÷ Diagonale).
    pub format_factor: f64,
    /// Diagonale des Aufnahmefensters (Sensor ÷ Crop) [mm].
    pub diagonal_mm: f64,
    /// Blende aus den Einstellungen.
    pub aperture_f: f64,
    /// Pixelabstand [µm], falls bekannt.
    pub pixel_pitch_um: Option<f64>,
    /// Herkunft des Pixelabstands: `PROFILE`, `SETTINGS` oder `ASSUMED` (angenommene Pixelzahl, ADR-0018).
    pub pixel_pitch_source: Option<&'static str>,
    /// Pixel des Aufnahmefensters (B × H), falls bekannt.
    pub active_pixels: Option<(f64, f64)>,
    /// Megapixel des Aufnahmefensters.
    pub megapixels: Option<f64>,
}

/// Traglastprüfung für ein Stativ, einen Kopf oder einen Startracker.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadCheck {
    /// Tragendes Teil.
    pub label: String,
    /// Last [kg] (Summe der bekannten Gewichte).
    pub payload_kg: f64,
    /// Traglast [kg].
    pub max_load_kg: f64,
    /// Last ≤ Traglast.
    pub ok: bool,
    /// Teile ohne Gewichtsangabe (Last ist dann eine Untergrenze).
    pub missing_weights: Vec<String>,
}

/// Alle Rechner für eine Kombination.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComboReport {
    /// ID des Rigs.
    pub rig_id: Uuid,
    /// Anzeigename des Rigs.
    pub label: String,
    /// Optik und Sensor.
    pub optics: Optics,
    /// Schärfentiefe (CAL-001).
    pub dof: Section<DepthOfField>,
    /// Fokus-Stacking; `None`, wenn kein Bereich eingestellt ist.
    pub stack: Option<Section<FocusStack>>,
    /// Belichtung (CAL-002).
    pub exposure: Section<Exposure>,
    /// Astro (CAL-003).
    pub astro: Section<Astro>,
    /// Panorama (CAL-004).
    pub panorama: Section<Panorama>,
    /// Zeitraffer (CAL-004).
    pub timelapse: Section<Timelapse>,
    /// Speicher (CAL-004).
    pub storage: Section<Storage>,
    /// Traglast (CAM-002).
    pub load: Vec<LoadCheck>,
    /// Hinweise zur Kombination (fehlende Profile, Blende, Zubehör).
    pub notes: Vec<String>,
}

/// Ergebnis aller Rechner.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotoCalcReport {
    /// Je Kombination, in der Reihenfolge der Anfrage.
    pub combos: Vec<ComboReport>,
}

fn invalid(reason: impl Into<String>) -> CoreError {
    CoreError::InvalidContract {
        contract: "PhotoCalcRequest",
        reason: reason.into(),
    }
}

/// Aufgelöste Profile einer Kombination.
struct Resolved<'a> {
    body: Option<&'a CameraBodyProfile>,
    lens: Option<&'a LensProfile>,
    tc: Option<&'a TeleconverterProfile>,
    accessories: Vec<&'a EquipmentProfile>,
    notes: Vec<String>,
}

fn resolve<'a>(rig: &CameraRig, profiles: &'a [EquipmentProfile]) -> Resolved<'a> {
    let find = |id: Uuid| profiles.iter().find(|p| p.id() == id);
    let mut notes = Vec::new();
    let mut missing = |what: &str, id: Uuid| {
        notes.push(format!(
            "{what} {id} nicht gefunden: Es gelten die Zahlen aus der Kombination."
        ))
    };
    let body = rig.camera_body_id.and_then(|id| match find(id) {
        Some(EquipmentProfile::CameraBody(b)) => Some(b),
        _ => {
            missing("Kameraprofil", id);
            None
        }
    });
    let lens = rig.lens_id.and_then(|id| match find(id) {
        Some(EquipmentProfile::Lens(l)) => Some(l),
        _ => {
            missing("Objektivprofil", id);
            None
        }
    });
    let tc = rig.teleconverter_id.and_then(|id| match find(id) {
        Some(EquipmentProfile::Teleconverter(t)) => Some(t),
        _ => {
            missing("Telekonverter", id);
            None
        }
    });
    let mut accessories = Vec::new();
    for &id in &rig.accessory_ids {
        match find(id) {
            Some(
                p @ (EquipmentProfile::Filter(_)
                | EquipmentProfile::FilterHolder(_)
                | EquipmentProfile::Support(_)
                | EquipmentProfile::StarTracker(_)
                | EquipmentProfile::Adapter(_)),
            ) => accessories.push(p),
            _ => missing("Zubehör", id),
        }
    }
    Resolved {
        body,
        lens,
        tc,
        accessories,
        notes,
    }
}

fn fmt_s(t: f64) -> String {
    if t >= 1.0 {
        format!("{t:.1} s")
    } else {
        format!("1/{:.0} s", 1.0 / t)
    }
}

/// Rechnet alle Rechner für alle Kombinationen (CAL-005).
pub fn calculate(request: PhotoCalcRequest) -> CoreResult<CalculationResult<PhotoCalcReport>> {
    let settings = request.settings.validate()?;
    let ctx = request.context;
    if request.setups.is_empty() || request.setups.len() > MAX_SETUPS {
        return Err(invalid(format!("1 bis {MAX_SETUPS} Kombinationen")));
    }
    if let Some(lat) = ctx.latitude_deg {
        if !lat.is_finite() || !(-90.0..=90.0).contains(&lat) {
            return Err(CoreError::InvalidLatitude { value_deg: lat });
        }
    }
    if let Some(p) = ctx.pointing {
        if !p.azimuth_deg.is_finite() || !p.elevation_deg.is_finite() || !(-90.0..=90.0).contains(&p.elevation_deg) {
            return Err(invalid("pointing: Azimut endlich, Höhe −90° bis 90°"));
        }
    }
    let start = ctx.utc.as_deref().map(UtcInstant::parse_iso8601).transpose()?;
    let mut combos = Vec::with_capacity(request.setups.len());
    for setup in request.setups {
        let rig = setup.rig.validate()?;
        let profiles: Vec<EquipmentProfile> = setup
            .profiles
            .into_iter()
            .map(EquipmentProfile::validate)
            .collect::<CoreResult<_>>()?;
        combos.push(combo(&rig, &profiles, &settings, &ctx, start)?);
    }
    Ok(CalculationResult {
        schema_version: CALCULATION_RESULT_SCHEMA_VERSION,
        value: PhotoCalcReport { combos },
        units: pp_core::provenance::units_map(&[
            ("*.focalMm", "mm"),
            ("*.diagonalMm", "mm"),
            ("*.cocMm", "mm"),
            ("*.pixelPitchUm", "µm"),
            ("*.airyDiskUm", "µm"),
            ("*_m / *M", "m"),
            ("*_s / *S", "s"),
            ("*Deg", "deg"),
            ("*Gb", "GB (10⁹ Byte)"),
            ("*Mb", "MB (10⁶ Byte)"),
            ("*Kg", "kg"),
        ]),
        method: MethodInfo {
            id: "photo.calc".into(),
            description: "Fotorechner (ADR-0018): Schärfentiefe dünne Linse; EV/ND 2^Stufen; NPF vollständig \
                          (Michaud) und 500er-Regel; Bildfeldrotation ω·cosφ·cosA/cosh; Panorama-Raster; \
                          Zeitraffer; Speicher"
                .into(),
            implementation_version: IMPLEMENTATION_VERSION.into(),
        },
        sources: Vec::new(),
        uncertainty: Uncertainty {
            status: UncertaintyStatus::Estimated,
            magnitude: None,
            unit: None,
            note: "Rechnung exakt nach den genannten Formeln; Faustregeln (NPF, 500er-Regel, Zerstreuungskreis) \
                   und Nennwerte von Brennweite, Blende und Filter weichen in der Praxis um einige Prozent ab. \
                   Geschätzte Werte sind gekennzeichnet."
                .into(),
        },
        warnings: Vec::new(),
        calculated_at: None,
    })
}

fn combo(
    rig: &CameraRig,
    profiles: &[EquipmentProfile],
    settings: &PhotoCalcSettings,
    ctx: &CalcContext,
    start: Option<UtcInstant>,
) -> CoreResult<ComboReport> {
    let r = resolve(rig, profiles);
    let mut notes = r.notes.clone();
    let fov = field_of_view(rig).value;
    let f = fov.frame.focal_length_mm;
    let n = settings.shot.aperture_f;
    let diag = (rig.sensor_width_mm / rig.crop_factor).hypot(rig.sensor_height_mm / rig.crop_factor);

    // Pixelabstand: Kameraprofil vor Einstellung.
    let (pitch, pitch_source) = match r
        .body
        .and_then(|b| b.pixels_wide.map(|w| b.sensor_width_mm / w as f64 * 1000.0))
    {
        Some(p) => (Some(p), Some("PROFILE")),
        None => match settings.astro.pixel_pitch_um {
            Some(p) => (Some(p), Some("SETTINGS")),
            // Annahme (ADR-0018): typische Pixelzahl, damit NPF und Speicher auch für generische Profile rechnen.
            None => (
                Some((rig.sensor_width_mm * rig.sensor_height_mm / (astro::ASSUMED_MEGAPIXELS * 1e6)).sqrt() * 1000.0),
                Some("ASSUMED"),
            ),
        },
    };
    let active_pixels = pitch.map(|p| (fov.frame.width_mm * 1000.0 / p, fov.frame.height_mm * 1000.0 / p));

    // Blende gegen das Objektiv prüfen (Konverter und Adapter verändern die Lichtstärke).
    let adapter_factor: f64 = r
        .accessories
        .iter()
        .filter_map(|p| match p {
            EquipmentProfile::Adapter(a) => Some(a.factor),
            _ => None,
        })
        .product();
    if r.accessories
        .iter()
        .filter(|p| matches!(p, EquipmentProfile::Adapter(_)))
        .count()
        > 1
    {
        notes.push("Mehr als ein Adapter gewählt: Faktoren werden multipliziert.".into());
    }
    if let Some(max_f) = r.lens.and_then(|l| l.max_aperture_f) {
        let eff = max_f * r.tc.map_or(1.0, |t| t.factor) * adapter_factor;
        if n < eff * 0.999 {
            notes.push(format!(
                "Blende f/{n} ist offener als das Objektiv erlaubt (f/{eff:.1} mit Konverter/Adapter): Rechnung mit f/{n}, \
                 an der Kamera nicht einstellbar."
            ));
        }
    }

    let optics = Optics {
        field_of_view: fov,
        focal_mm: f,
        focal_eq_mm: f * astro::FULL_FRAME_DIAGONAL_MM / diag,
        format_factor: astro::FULL_FRAME_DIAGONAL_MM / diag,
        diagonal_mm: diag,
        aperture_f: n,
        pixel_pitch_um: pitch,
        pixel_pitch_source: pitch_source,
        active_pixels,
        megapixels: active_pixels.map(|(w, h)| w * h / 1e6),
    };

    // ---- CAL-001 ----
    let c = settings.dof.coc_mm.unwrap_or(diag / settings.dof.coc_divisor);
    let focus_m = match settings.dof.focus {
        DofFocus::Camera => rig.focus_distance_m,
        DofFocus::Hyperfocal => Some(dof::hyperfocal_mm(f, n, c) / 1000.0),
    };
    let dof_section = Section::from(dof::depth_of_field(f, n, c, focus_m));
    let stack = settings.dof.stack_near_m.map(|near| {
        Section::from(dof::focus_stack(
            f,
            n,
            c,
            near,
            settings.dof.stack_far_m,
            settings.dof.stack_overlap,
        ))
    });

    // ---- CAL-002 ----
    let (smin, smax) = (
        r.body
            .and_then(|b| b.shutter_min_s)
            .unwrap_or(exposure::DEFAULT_SHUTTER_MIN_S),
        r.body
            .and_then(|b| b.shutter_max_s)
            .unwrap_or(exposure::DEFAULT_SHUTTER_MAX_S),
    );
    let range_from_profile = r
        .body
        .is_some_and(|b| b.shutter_min_s.is_some() && b.shutter_max_s.is_some());
    let exp = exposure_section(&r, settings, smin, smax, range_from_profile);
    let shutter_s = exp.shutter.seconds;

    // ---- CAL-003 ----
    let astro = astro_section(
        &r,
        settings,
        ctx,
        start,
        f,
        n,
        pitch,
        pitch_source == Some("ASSUMED"),
        diag,
        shutter_s,
        optics.focal_eq_mm,
    )?;

    // ---- CAL-004 ----
    let pano = panorama(settings, &optics);
    let tl = timelapse(&r, settings, shutter_s, smax, start)?;
    let storage = storage(&r, settings, &optics, &pano, astro.sequence.frames);

    let load = load_checks(&r);

    Ok(ComboReport {
        rig_id: rig.id,
        label: rig.label.clone(),
        optics,
        dof: dof_section,
        stack,
        exposure: Section::Ok { value: exp },
        astro: Section::Ok { value: astro },
        panorama: Section::Ok { value: pano },
        timelapse: tl,
        storage,
        load,
        notes,
    })
}

fn exposure_section(r: &Resolved<'_>, s: &PhotoCalcSettings, smin: f64, smax: f64, from_profile: bool) -> Exposure {
    let shot = &s.shot;
    let mut notes = Vec::new();
    let mut filters: Vec<FilterUse> = r
        .accessories
        .iter()
        .filter_map(|p| match p {
            EquipmentProfile::Filter(fp) => Some(FilterUse {
                label: fp.label.clone(),
                stops: fp.stops,
                counted: fp.filter_type != FilterType::GraduatedNd,
            }),
            _ => None,
        })
        .collect();
    if s.exposure.extra_filter_stops > 0.0 {
        filters.push(FilterUse {
            label: "Zusätzlich (ohne Profil)".into(),
            stops: s.exposure.extra_filter_stops,
            counted: true,
        });
    }
    if filters.iter().any(|f| !f.counted) {
        notes.push(
            "Grauverlaufsfilter dunkeln nur einen Bildteil ab und gehen nicht in die Belichtungszeit ein.".into(),
        );
    }
    // Steckfilter und Halter.
    let square: Vec<_> = r
        .accessories
        .iter()
        .filter_map(|p| match p {
            EquipmentProfile::Filter(f) if f.form == Some(FilterForm::Square) => Some(f),
            _ => None,
        })
        .collect::<Vec<_>>();
    let holder = r.accessories.iter().find_map(|p| match p {
        EquipmentProfile::FilterHolder(h) => Some(h),
        _ => None,
    });
    match holder {
        None if !square.is_empty() => notes.push("Steckfilter ohne Filterhalter gewählt.".into()),
        Some(h) => {
            if square.len() > h.slots as usize {
                notes.push(format!(
                    "{} Steckfilter, aber «{}» hat nur {} Steckplätze.",
                    square.len(),
                    h.label,
                    h.slots
                ));
            }
            for f in square
                .iter()
                .filter(|f| f.size_mm.is_some_and(|w| (w - h.size_mm).abs() > 0.5))
            {
                notes.push(format!("«{}» passt nicht in den {} mm-Halter.", f.label, h.size_mm));
            }
        }
        None => {}
    }
    let stops: f64 = filters.iter().filter(|f| f.counted).map(|f| f.stops).sum();
    let t = exposure::with_filter_stops(shot.shutter_s, stops);
    let shutter = ShutterValue::new(t, smin, smax);
    if shutter.bulb {
        notes.push(format!(
            "{} ist länger als die längste Kamerazeit ({}): Bulb mit Fernauslöser oder Intervallsteuerung.",
            fmt_s(t),
            fmt_s(smax)
        ));
    }
    if shutter.too_short {
        notes.push(format!(
            "{} ist kürzer als die kürzeste Kamerazeit ({}).",
            fmt_s(t),
            fmt_s(smin)
        ));
    }
    if !from_profile {
        notes.push("Zeitbereich der Kamera nicht im Profil: 1/8000 s bis 30 s angenommen.".into());
    }
    let equivalent = (s.exposure.equivalent_iso.is_some() || s.exposure.equivalent_aperture_f.is_some()).then(|| {
        let iso = s.exposure.equivalent_iso.unwrap_or(shot.iso);
        let f = s.exposure.equivalent_aperture_f.unwrap_or(shot.aperture_f);
        Equivalent {
            iso,
            aperture_f: f,
            shutter: ShutterValue::new(
                exposure::equivalent_shutter(t, shot.aperture_f, shot.iso, f, iso),
                smin,
                smax,
            ),
        }
    });
    let cam_dr = r.body.and_then(|b| b.dynamic_range_ev);
    let e = &s.exposure;
    if e.scene_dynamic_range_ev.is_some() && cam_dr.is_none() {
        notes.push("Dynamikumfang der Kamera fehlt im Profil: keine Empfehlung für die HDR-Reihe.".into());
    }
    let hdr = HdrSeries {
        step_ev: e.hdr_step_ev,
        frames: exposure::hdr_times(t, e.hdr_frames, e.hdr_step_ev)
            .into_iter()
            .map(|v| ShutterValue::new(v, smin, smax))
            .collect(),
        covered_dynamic_range_ev: cam_dr.map(|d| d + (e.hdr_frames as f64 - 1.0) * e.hdr_step_ev),
        recommended_frames: match (e.scene_dynamic_range_ev, cam_dr) {
            (Some(scene), Some(cam)) => Some(exposure::recommended_hdr_frames(scene, cam, e.hdr_step_ev)),
            _ => None,
        },
    };
    if hdr.frames.iter().any(|v| v.bulb || v.too_short) {
        notes.push("Ein Teil der HDR-Reihe liegt ausserhalb des Zeitbereichs der Kamera.".into());
    }
    Exposure {
        ev100: exposure::ev100(shot.aperture_f, shot.shutter_s, shot.iso),
        base: ShutterValue::new(shot.shutter_s, smin, smax),
        filters,
        filter_stops: stops,
        filter_factor: 2f64.powf(stops),
        shutter,
        equivalent,
        hdr,
        shutter_range_s: (smin, smax),
        shutter_range_from_profile: from_profile,
        notes,
    }
}

#[allow(clippy::too_many_arguments)]
fn astro_section(
    r: &Resolved<'_>,
    s: &PhotoCalcSettings,
    ctx: &CalcContext,
    start: Option<UtcInstant>,
    f: f64,
    n: f64,
    pitch: Option<f64>,
    pitch_assumed: bool,
    diag: f64,
    shutter_s: f64,
    focal_eq: f64,
) -> CoreResult<Astro> {
    let a = &s.astro;
    let mut notes = Vec::new();
    let (dec, dec_source) = match (a.declination, ctx.latitude_deg, ctx.pointing) {
        (DeclinationMode::Manual { deg }, _, _) => (deg, DeclinationSource::Manual),
        (DeclinationMode::Pointing, Some(lat), Some(p)) => (
            astro::declination_from_pointing(lat, p.azimuth_deg, p.elevation_deg),
            DeclinationSource::Pointing,
        ),
        _ => {
            notes.push(
                "Standort oder Sucherausrichtung fehlt: Deklination 0° (Himmelsäquator, kürzeste Zeit) angenommen."
                    .into(),
            );
            (0.0, DeclinationSource::Assumed)
        }
    };
    if dec.abs() > astro::MAX_ABS_DECLINATION_DEG {
        notes.push(format!(
            "Nahe am Himmelspol (δ = {dec:.1}°): cos δ auf {}° begrenzt.",
            astro::MAX_ABS_DECLINATION_DEG
        ));
    }
    let npf = pitch.map(|p| astro::npf_full_s(n, f, p, dec, a.npf_tolerance));
    if let (Some(p), true) = (pitch, pitch_assumed) {
        notes.push(format!(
            "Pixelzahl fehlt im Kameraprofil: Pixelabstand {p:.2} µm aus angenommenen {} MP geschätzt (NPF ist eine \
             Annahme). Für die genaue Zeit Pixelzahl im Profil oder Pixelabstand unter «Astro» eintragen.",
            astro::ASSUMED_MEGAPIXELS
        ));
    } else if pitch.is_none() {
        notes.push(
            "Pixelabstand unbekannt: NPF-Regel nicht berechenbar; die 500er-Regel ist nur eine grobe Näherung.".into(),
        );
    }
    let trail_px = pitch.map(|p| astro::trail_mm(f, shutter_s, dec) * 1000.0 / p);
    let exceeds = npf.map(|t| shutter_s > t * 1.0001);
    if exceeds == Some(true) {
        notes.push(format!(
            "Die eingestellte Zeit ({}) ist länger als die NPF-Zeit: Sterne werden zu Strichen.",
            fmt_s(shutter_s)
        ));
    }
    let tracker = r.accessories.iter().find_map(|p| match p {
        EquipmentProfile::StarTracker(t) => Some(t),
        _ => None,
    });
    let tracker = tracker.map(|t| {
        let drift = match (t.periodic_error_arcsec, t.worm_period_s) {
            (Some(pe), Some(period)) => Some(std::f64::consts::PI * pe / period),
            _ => None,
        };
        // Zulässige Drift = Sternbewegung, die die NPF-Regel ohne Nachführung zulässt.
        let allowed_arcsec = npf.map(|t| SIDEREAL_RATE_RAD_S * t * dec.to_radians().cos().max(1e-6) * 206_264.806);
        let max_s = match (drift, allowed_arcsec) {
            (Some(d), Some(al)) => Some(al / d),
            _ => None,
        };
        if drift.is_none() {
            notes.push(format!(
                "«{}»: periodischer Fehler unbekannt; längste nachgeführte Zeit nicht berechenbar.",
                t.label
            ));
        }
        notes.push("Mit Nachführung bleiben die Sterne punktförmig, der Vordergrund verwischt ab der NPF-Zeit.".into());
        TrackerResult {
            label: t.label.clone(),
            max_s,
            drift_arcsec_s: drift,
        }
    });
    let q = &s.astro;
    let total = q.sequence_frames as f64 * shutter_s + (q.sequence_frames as f64 - 1.0) * q.sequence_gap_s;
    let rotation_deg = 360.0 * total / 86_164.090_5;
    let field_rotation = match (ctx.latitude_deg, ctx.pointing) {
        (Some(lat), Some(p)) if p.elevation_deg.abs() <= 88.0 => {
            let rate = astro::field_rotation_rad_s(lat, p.azimuth_deg, p.elevation_deg);
            let per = (rate * shutter_s).to_degrees();
            Some(FieldRotation {
                deg_per_min: rate.to_degrees() * 60.0,
                per_exposure_deg: per,
                corner_px: pitch.map(|pp| per.to_radians().abs() * diag / 2.0 * 1000.0 / pp),
                sequence_deg: (rate * total).to_degrees(),
            })
        }
        (Some(_), Some(_)) => {
            notes.push("Blick nahe am Zenit: Bildfeldrotation nicht definiert (cos h → 0).".into());
            None
        }
        _ => None,
    };
    if field_rotation.is_some() && q.sequence_frames > 1 {
        notes.push("Bildfeldrotation über die Sequenz mit der Rate zum Startzeitpunkt gerechnet (Näherung).".into());
    }
    Ok(Astro {
        declination_deg: dec,
        declination_source: dec_source,
        pixel_pitch_um: pitch,
        npf_s: npf,
        npf_simple_s: pitch.map(|p| astro::npf_simple_s(n, f, p)),
        rule_500_s: astro::rule_500_s(focal_eq),
        tolerance: a.npf_tolerance,
        trail_px_at_shutter: trail_px,
        shutter_s,
        exceeds_npf: exceeds,
        tracker,
        field_rotation,
        sequence: Sequence {
            frames: q.sequence_frames,
            exposure_s: shutter_s,
            total_s: total,
            integration_s: q.sequence_frames as f64 * shutter_s,
            rotation_deg,
            trail_arc_deg: rotation_deg * dec.to_radians().cos(),
            end_utc: start
                .map(|t| t.plus_seconds(total).map(|e| e.to_iso8601()))
                .transpose()?,
        },
        notes,
    })
}

fn panorama(s: &PhotoCalcSettings, o: &Optics) -> Panorama {
    let p = &s.panorama;
    let (h, v) = (o.field_of_view.horizontal_deg, o.field_of_view.vertical_deg);
    let ring = p.horizontal_deg >= 360.0;
    let (cols, step_h) = capture::grid_axis(p.horizontal_deg, h, p.overlap, ring);
    let (rows, step_v) = capture::grid_axis(p.vertical_deg, v, p.overlap, false);
    let mut notes = Vec::new();
    if p.vertical_deg >= 150.0 {
        notes.push("Kugelpanorama: Zenit und Nadir nicht gesondert geplant (Raster gleichmässig).".into());
    }
    if h > 90.0 {
        notes.push("Weitwinkel über 90°: Rechnung für rechtwinklige Abbildung; Fisheye nicht abgebildet.".into());
    }
    if rows > 1 && p.vertical_deg > 60.0 {
        notes.push(
            "Oben und unten liegen die Bilder dichter; dort genügen oft weniger Spalten (nicht gerechnet).".into(),
        );
    }
    let frames = cols * rows;
    if frames > 500 {
        notes.push(format!(
            "{frames} Aufnahmen: Brennweite verkürzen oder Bereich verkleinern."
        ));
    }
    let actual = |step: f64, frame: f64, n: u32| if n > 1 { 1.0 - step / frame } else { 1.0 };
    Panorama {
        frame_deg: (h, v),
        columns: cols,
        rows,
        frames,
        frames_with_hdr: frames * s.exposure.hdr_frames,
        step_deg: (step_h, step_v),
        actual_overlap: (actual(step_h, h, cols), actual(step_v, v, rows)),
        full_circle: ring,
        result_px: o.pixel_pitch_um.map(|pp| {
            let per_deg = o.focal_mm * std::f64::consts::PI / 180.0 * 1000.0 / pp;
            (p.horizontal_deg * per_deg, p.vertical_deg.max(v) * per_deg)
        }),
        notes,
    }
}

fn timelapse(
    r: &Resolved<'_>,
    s: &PhotoCalcSettings,
    exposure_s: f64,
    smax: f64,
    start: Option<UtcInstant>,
) -> CoreResult<Section<Timelapse>> {
    let t = &s.timelapse;
    let gap = r.body.and_then(|b| b.min_frame_gap_s);
    if t.interval_s < exposure_s {
        return Ok(Section::unavailable(format!(
            "Unmögliches Intervall: {} ist kürzer als die Belichtung ({}).",
            fmt_s(t.interval_s),
            fmt_s(exposure_s)
        )));
    }
    if let Some(g) = gap {
        if t.interval_s < exposure_s + g {
            return Ok(Section::unavailable(format!(
                "Unmögliches Intervall: {} ist kürzer als Belichtung ({}) plus Speicherpause der Kamera ({}).",
                fmt_s(t.interval_s),
                fmt_s(exposure_s),
                fmt_s(g)
            )));
        }
    }
    let mut notes = Vec::new();
    if gap.is_none() {
        notes.push(if t.interval_s - exposure_s < 1.0 {
            "Speicherpause der Kamera unbekannt und weniger als 1 s Reserve: Intervall möglicherweise zu kurz.".into()
        } else {
            "Speicherpause der Kamera unbekannt (im Kameraprofil eintragen).".to_string()
        });
    }
    if exposure_s > smax {
        notes.push("Belichtung länger als die längste Kamerazeit: Intervallauslöser mit Bulb nötig.".into());
    }
    let frames = (t.clip_s * t.fps - 1e-9).ceil().max(1.0) as u32;
    let shooting = (frames as f64 - 1.0) * t.interval_s + exposure_s;
    Ok(Section::Ok {
        value: Timelapse {
            interval_s: t.interval_s,
            exposure_s,
            min_gap_s: gap,
            frames,
            clip_s: frames as f64 / t.fps,
            fps: t.fps,
            shooting_s: shooting,
            speedup: t.interval_s * t.fps,
            end_utc: start
                .map(|st| st.plus_seconds(shooting).map(|e| e.to_iso8601()))
                .transpose()?,
            notes,
        },
    })
}

fn storage(r: &Resolved<'_>, s: &PhotoCalcSettings, o: &Optics, pano: &Panorama, seq_frames: u32) -> Section<Storage> {
    let pixels = o.active_pixels.map(|(w, h)| w * h);
    let raw = r
        .body
        .and_then(|b| b.raw_file_mb)
        .map(|v| (v, false))
        .or_else(|| pixels.map(|p| (p * capture::RAW_BYTES_PER_PIXEL / 1e6, true)));
    let jpeg = r
        .body
        .and_then(|b| b.jpeg_file_mb)
        .map(|v| (v, false))
        .or_else(|| pixels.map(|p| (p * capture::JPEG_BYTES_PER_PIXEL / 1e6, true)));
    let size = match s.shot.file_format {
        FileFormat::Raw => raw,
        FileFormat::Jpeg => jpeg,
        FileFormat::RawJpeg => raw.zip(jpeg).map(|(a, b)| (a.0 + b.0, a.1 || b.1)),
    };
    let Some((file_mb, estimated)) = size else {
        return Section::unavailable(
            "Dateigrösse und Pixelzahl fehlen im Kameraprofil (oder Pixelabstand unter «Astro»): Speicherbedarf \
             nicht berechenbar.",
        );
    };
    let card = s.storage.card_gb;
    let tl_frames = (s.timelapse.clip_s * s.timelapse.fps - 1e-9).ceil().max(1.0) as u32;
    let need = |label: &str, frames: u32| {
        let gb = frames as f64 * file_mb / 1000.0;
        StorageNeed {
            label: label.into(),
            frames,
            gb,
            fits: gb <= card,
        }
    };
    let needs = vec![
        need("Zeitraffer", tl_frames),
        need("Panorama (mit HDR-Reihe)", pano.frames_with_hdr),
        need("Astro-Sequenz", seq_frames),
        need("HDR-Reihe", s.exposure.hdr_frames),
    ];
    let mut notes = Vec::new();
    if estimated && o.pixel_pitch_source == Some("ASSUMED") {
        notes.push(format!(
            "Pixelzahl fehlt im Kameraprofil: Speicher mit angenommenen {} MP geschätzt.",
            astro::ASSUMED_MEGAPIXELS
        ));
    }
    if estimated {
        notes.push(
            "Dateigrösse geschätzt aus der Pixelzahl (RAW 14 bit unkomprimiert = obere Grenze; JPEG 0,4 Byte/Pixel)."
                .into(),
        );
    }
    for n in needs.iter().filter(|n| !n.fits) {
        notes.push(format!(
            "{}: {:.1} GB passen nicht auf die Karte ({card} GB).",
            n.label, n.gb
        ));
    }
    Section::Ok {
        value: Storage {
            file_mb,
            estimated,
            frames_on_card: (card * 1000.0 / file_mb).floor() as u64,
            card_gb: card,
            needs,
            notes,
        },
    }
}

/// Traglast: Kamera-Paket (Kamera, Objektiv, Konverter, Adapter, Filterhalter); ein Stativ trägt
/// zusätzlich Köpfe und Startracker. Teile ohne Gewicht werden aufgeführt.
fn load_checks(r: &Resolved<'_>) -> Vec<LoadCheck> {
    let mut package: Vec<(String, Option<f64>)> = Vec::new();
    if let Some(b) = r.body {
        package.push((b.label.clone(), b.weight_kg));
    }
    if let Some(l) = r.lens {
        package.push((l.label.clone(), l.weight_kg));
    }
    if let Some(t) = r.tc {
        package.push((t.label.clone(), t.weight_kg));
    }
    for p in &r.accessories {
        if matches!(p, EquipmentProfile::Adapter(_) | EquipmentProfile::FilterHolder(_)) {
            package.push((p.label().into(), p.weight_kg()));
        }
    }
    let mut out = Vec::new();
    for p in &r.accessories {
        let (max, carries_mounts) = match p {
            EquipmentProfile::StarTracker(t) => (Some(t.max_load_kg), false),
            EquipmentProfile::Support(s) => (
                s.max_load_kg,
                matches!(s.support_type, SupportType::Tripod | SupportType::TripodWithHead),
            ),
            _ => (None, false),
        };
        let Some(max) = max else { continue };
        let mut items = package.clone();
        if carries_mounts {
            for q in &r.accessories {
                let mount = match q {
                    EquipmentProfile::StarTracker(_) => true,
                    EquipmentProfile::Support(s) => {
                        matches!(s.support_type, SupportType::Head | SupportType::PanoramaHead)
                    }
                    _ => false,
                };
                if mount && q.id() != p.id() {
                    items.push((q.label().into(), q.weight_kg()));
                }
            }
        }
        let payload: f64 = items.iter().filter_map(|i| i.1).sum();
        out.push(LoadCheck {
            label: p.label().into(),
            payload_kg: payload,
            max_load_kg: max,
            ok: payload <= max,
            missing_weights: items.into_iter().filter(|i| i.1.is_none()).map(|i| i.0).collect(),
        });
    }
    out
}
