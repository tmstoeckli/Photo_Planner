//! Foto-Kalibrierung (VIS-005, P5 Etappe 1, ADR-0037): Foto anzeigen und aus Landmarken die Blickrichtung bestimmen.
//! Gerechnet wird im Kern (`pp_viewfinder::calibration`, `pp_photo::calibration`); hier nur Bildzugriff, Höhenmodell
//! und Umsetzung der Eingaben.

use crate::{dem_read, on_ground, AppState, CmdResult, CommandError, GroundPoint};
use pp_core::atmosphere::RefractionModel;
use pp_core::coords::{GeodeticPosition, Height};
use pp_geo::ElevationModel;
use pp_photo::CameraRigV1;
use pp_viewfinder::calibration::{calibrate_photo, GeoLandmark, PhotoCalibration};
use serde::{Deserialize, Serialize};
use tauri::Manager;

/// Grösste Fotodatei, die angezeigt wird [Byte].
const MAX_IMAGE_BYTES: u64 = 120 * 1024 * 1024;
/// Höchste Zahl Landmarken.
const MAX_LANDMARKS: usize = 40;

/// Liest ein Foto (JPEG, PNG oder WebP) und gibt die Bytes zur Anzeige zurück; die Datei bleibt unverändert.
#[tauri::command]
pub async fn photo_image(path: String) -> CmdResult<tauri::ipc::Response> {
    let lower = path.to_lowercase();
    if ![".jpg", ".jpeg", ".png", ".webp"].iter().any(|e| lower.ends_with(e)) {
        return Err(CommandError::new(
            "E_PHOTO",
            "Zum Anzeigen werden JPEG-, PNG- und WebP-Dateien unterstützt (RAW- und TIFF-Dateien bitte als JPEG exportieren)",
        ));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let meta = std::fs::metadata(&path)
            .map_err(|e| CommandError::new("E_PHOTO", format!("Datei {path} nicht lesbar: {e}")))?;
        if meta.len() > MAX_IMAGE_BYTES {
            return Err(CommandError::new(
                "E_PHOTO",
                format!(
                    "Das Foto ist grösser als {} MB und wird nicht geladen",
                    MAX_IMAGE_BYTES / 1024 / 1024
                ),
            ));
        }
        let bytes = std::fs::read(&path)
            .map_err(|e| CommandError::new("E_PHOTO", format!("Datei {path} nicht lesbar: {e}")))?;
        Ok(tauri::ipc::Response::new(bytes))
    })
    .await
    .map_err(|e| CommandError::new("E_PHOTO", e.to_string()))?
}

/// Landmarke aus der Oberfläche.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LandmarkInput {
    label: String,
    /// Lage im Foto [px] ab dem linken Rand.
    u_px: f64,
    /// Lage im Foto [px] ab dem oberen Rand.
    v_px: f64,
    latitude_deg: f64,
    longitude_deg: f64,
    /// Absolute Höhe [m] im Höhenbezug des Höhenmodells; fehlt sie, gilt die Geländehöhe an der Stelle.
    height_m: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CalibrationRequest {
    camera: GroundPoint,
    camera_rig: CameraRigV1,
    /// Grösse des Fotos in Pixeln (wie angezeigt, nach Drehung durch EXIF).
    width_px: u32,
    height_px: u32,
    /// Brennweite des Fotos [mm]; fehlt sie, gilt die des Kamerasatzes.
    focal_length_mm: Option<f64>,
    /// Brennweite mitbestimmen.
    fit_focal_length: bool,
    #[serde(default)]
    refraction: RefractionModel,
    landmarks: Vec<LandmarkInput>,
}

/// Ergebnis für die Oberfläche.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalibrationReport {
    #[serde(flatten)]
    calibration: PhotoCalibration,
    /// Standortname der Höhe: absolute Kamerahöhe [m].
    camera_height_m: f64,
    /// Hinweise zum Verfahren (deutsch).
    method_notes: Vec<String>,
}

/// Kalibriert ein Foto: Blickrichtung (und auf Wunsch die Brennweite) aus mindestens drei Landmarken.
#[tauri::command]
pub async fn photo_calibrate(app: tauri::AppHandle, request: CalibrationRequest) -> CmdResult<CalibrationReport> {
    tauri::async_runtime::spawn_blocking(move || {
        if request.landmarks.len() > MAX_LANDMARKS {
            return Err(CommandError::new("E_OUT_OF_RANGE", format!("Höchstens {MAX_LANDMARKS} Landmarken")));
        }
        let state = app.state::<AppState>();
        let dem = dem_read(&state)?;
        let set = dem.set();
        let camera = on_ground(set, request.camera)?;
        let rig = request.camera_rig.validate()?;
        let atm = request.refraction.validate()?;
        let k = atm.atmosphere().terrain_k;
        let a = rig.active_frame();

        // Das Foto füllt das Fenster über die lange Seite; die kurze Seite folgt dem Bildformat des Fotos.
        let long = a.width_mm.max(a.height_mm);
        let (w, h) = (f64::from(request.width_px), f64::from(request.height_px));
        if request.width_px == 0 || request.height_px == 0 {
            return Err(CommandError::new("E_CALIBRATION_INPUT", "Bildgrösse des Fotos fehlt"));
        }
        let (width_mm, height_mm) = if w >= h { (long, long * h / w) } else { (long * w / h, long) };
        let focal = request.focal_length_mm.unwrap_or(a.focal_length_mm);
        let frame = pp_photo::ActiveFrame {
            width_mm,
            height_mm,
            focal_length_mm: focal,
            distortion: a.distortion,
        };

        let mut landmarks = Vec::with_capacity(request.landmarks.len());
        for lm in &request.landmarks {
            let ground = set.elevation_m(lm.latitude_deg, lm.longitude_deg)?;
            let height = match (lm.height_m, ground) {
                (Some(m), _) => m,
                (None, Some(g)) => g,
                (None, None) => {
                    return Err(CommandError::new(
                        "E_DEM_NO_DATA",
                        format!("Für die Landmarke «{}» gibt es keine Höhendaten; die Höhe von Hand eingeben", lm.label),
                    ))
                }
            };
            landmarks.push(GeoLandmark {
                label: lm.label.clone(),
                u_px: lm.u_px,
                v_px: lm.v_px,
                position: GeodeticPosition::from_degrees(
                    lm.latitude_deg,
                    lm.longitude_deg,
                    Height::new(height, set.vertical_reference())?,
                )?,
            });
        }
        let calibration = calibrate_photo(
            &camera,
            &frame,
            request.width_px,
            request.height_px,
            &landmarks,
            k,
            request.fit_focal_length,
        )
        .map_err(|e| CommandError::new(e.code(), e.to_string()))?;
        let method_notes = vec![
            format!(
                "Ausgleichung nach kleinsten Quadraten auf dem Kameramodell des Suchers (Lochkamera{}), Richtungen der Landmarken mit Erdkrümmung und Refraktion (k = {k:.2}).",
                if frame.distortion.is_some() { " mit Verzeichnung" } else { "" }
            ),
            "Genauigkeit: Der ausgewiesene Fehler zeigt nur, wie gut die Landmarken zusammenpassen; ein systematischer Fehler (falscher Standort, falsche Brennweite, ungenaue Gipfelkoordinate) kann darin verborgen bleiben.".to_string(),
        ];
        Ok(CalibrationReport {
            calibration,
            camera_height_m: camera.height.meters,
            method_notes,
        })
    })
    .await
    .map_err(|e| CommandError::new("E_CALIBRATION_FAILED", e.to_string()))?
}
