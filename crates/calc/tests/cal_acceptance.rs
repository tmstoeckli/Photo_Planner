//! Abnahmekriterien P3 Etappe 1 (CAL-001…005, CAM-002).
//!
//! Sollwerte unabhängig in Python nachgerechnet (Formeln wie in ADR-0018, siehe Kommentare).

use pp_calc::capture::grid_axis;
use pp_calc::settings::DeclinationMode;
use pp_calc::{
    calculate, CalcContext, CalcSetup, PhotoCalcReport, PhotoCalcRequest, PhotoCalcSettings, Pointing, Section,
};
use pp_photo::camera::field_of_view;
use pp_photo::{builtin_profiles, CameraRigV1, EquipmentProfile};
use serde_json::json;

/// Feste IDs der mitgelieferten Profile.
fn bid(n: u32) -> String {
    format!("5a0e1c00-0000-4000-8000-{n:012}")
}
const SONY: u32 = 10;
const FULL_FRAME: u32 = 1;
const MFT: u32 = 4;
const GENERIC_LENS: u32 = 20;
const SONY_200_600: u32 = 21;
const TC14: u32 = 30;
const ND10: u32 = 42;
const ND6: u32 = 41;
const GND: u32 = 44;
const TRACKER: u32 = 60;

fn rig(body: u32, (w, h): (f64, f64), lens: u32, focal: f64, tc: Option<u32>, accessories: &[u32]) -> CameraRigV1 {
    let mut v = json!({
        "schemaVersion": 1,
        "id": format!("1a2b3c4d-0000-4000-8000-{:012}", body * 10_000 + focal as u32),
        "label": format!("Kamera {body} · {focal} mm"),
        "sensorWidthMm": w,
        "sensorHeightMm": h,
        "focalLengthMm": focal,
        "cropMode": "FULL_SENSOR",
        "orientation": "LANDSCAPE",
        "rollDeg": 0,
        "distortionProfileId": null,
        "cameraBodyId": bid(body),
        "lensId": bid(lens),
    });
    if let Some(t) = tc {
        v["teleconverterId"] = json!(bid(t));
    }
    if !accessories.is_empty() {
        v["accessoryIds"] = json!(accessories.iter().map(|&a| bid(a)).collect::<Vec<_>>());
    }
    serde_json::from_value(v).expect("Rig")
}

fn setup(rig: CameraRigV1) -> CalcSetup {
    CalcSetup {
        rig,
        profiles: builtin_profiles(),
    }
}

fn run(settings: PhotoCalcSettings, context: CalcContext, setups: Vec<CalcSetup>) -> PhotoCalcReport {
    calculate(PhotoCalcRequest {
        settings,
        context,
        setups,
    })
    .expect("Rechnung")
    .value
}

fn ok<T>(s: &Section<T>) -> &T {
    match s {
        Section::Ok { value } => value,
        Section::Unavailable { reason } => panic!("nicht berechenbar: {reason}"),
    }
}

fn close(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} ≠ {b} (± {tol})");
}

const SONY_SENSOR: (f64, f64) = (35.7, 23.8);

#[test]
fn cal002_nd10_turns_1_125_into_8_192_s() {
    let s = PhotoCalcSettings::default(); // 1/125 s, f/8, ISO 100
    let r = run(
        s.clone(),
        CalcContext::default(),
        vec![setup(rig(SONY, SONY_SENSOR, GENERIC_LENS, 24.0, None, &[ND10]))],
    );
    let e = ok(&r.combos[0].exposure);
    close(e.shutter.seconds, 8.192, 1e-12);
    assert_eq!(e.shutter.standard, Some("8"));
    assert!(!e.shutter.bulb);
    close(e.filter_factor, 1024.0, 1e-9);
    // Kombiniert mit ND 6 (16 Stufen) → 524,288 s, Bulb; Grauverlauf zählt nicht.
    let r = run(
        s,
        CalcContext::default(),
        vec![setup(rig(
            SONY,
            SONY_SENSOR,
            GENERIC_LENS,
            24.0,
            None,
            &[ND10, ND6, GND],
        ))],
    );
    let e = ok(&r.combos[0].exposure);
    close(e.filter_stops, 16.0, 1e-12);
    close(e.shutter.seconds, 524.288, 1e-9);
    assert!(e.shutter.bulb);
    assert!(e.notes.iter().any(|n| n.contains("Bulb")));
    assert!(e.notes.iter().any(|n| n.contains("Grauverlauf")));
}

#[test]
fn cal005_lens_change_updates_fov_panorama_and_astro_consistently() {
    let mut s = PhotoCalcSettings::default();
    s.shot.aperture_f = 5.6;
    s.astro.declination = DeclinationMode::Manual { deg: 20.0 };
    s.panorama.horizontal_deg = 360.0;
    let pitch = 35.7 / 9504.0 * 1000.0;
    let mut last_npf = f64::INFINITY;
    for (focal, tc) in [(200.0, None), (400.0, None), (600.0, None), (840.0, Some(TC14))] {
        let rig = rig(SONY, SONY_SENSOR, SONY_200_600, focal, tc, &[]);
        let expected_fov = field_of_view(&rig.clone().validate().expect("Rig")).value;
        let r = run(s.clone(), CalcContext::default(), vec![setup(rig)]);
        let c = &r.combos[0];
        assert_eq!(c.optics.field_of_view, expected_fov, "Bildwinkel {focal} mm");
        let p = ok(&c.panorama);
        assert_eq!(p.frame_deg, (expected_fov.horizontal_deg, expected_fov.vertical_deg));
        assert_eq!(p.columns, grid_axis(360.0, expected_fov.horizontal_deg, 0.3, true).0);
        let a = ok(&c.astro);
        let npf = (16.856 * 5.6 + 0.0997 * focal + 13.713 * pitch) / (focal * 20f64.to_radians().cos());
        close(a.npf_s.expect("NPF"), npf, 1e-9);
        assert!(a.npf_s.expect("NPF") < last_npf, "längere Brennweite → kürzere Zeit");
        last_npf = a.npf_s.expect("NPF");
    }
}

#[test]
fn cal003_sensor_and_focal_comparison_is_reproducible() {
    let mut s = PhotoCalcSettings::default();
    s.shot.aperture_f = 2.8;
    s.astro.declination = DeclinationMode::Manual { deg: 0.0 };
    s.astro.pixel_pitch_um = Some(5.9); // nur für Profile ohne Pixelzahl
    s.panorama.horizontal_deg = 360.0;
    let setups = || {
        vec![
            setup(rig(SONY, SONY_SENSOR, GENERIC_LENS, 20.0, None, &[])),
            setup(rig(SONY, SONY_SENSOR, GENERIC_LENS, 14.0, None, &[])),
            setup(rig(FULL_FRAME, (36.0, 24.0), GENERIC_LENS, 20.0, None, &[])),
            setup(rig(MFT, (17.3, 13.0), GENERIC_LENS, 10.0, None, &[])),
        ]
    };
    let r = run(s.clone(), CalcContext::default(), setups());
    // Sollwerte (Python): NPF, 500er-Regel, Hyperfokaldistanz (c = Diagonale/1500), Spalten 360° (30 %).
    let expected = [
        (5.035_056, 24.791_667, 5.014_299, "PROFILE", 7),
        (7.150_209, 35.416_667, 2.461_207, "PROFILE", 5),
        (6.504_875, 25.000_000, 4.972_680, "SETTINGS", 7),
        (12.910_050, 25.007_745, 2.485_573, "SETTINGS", 7),
    ];
    for (c, (npf, r500, h, src, cols)) in r.combos.iter().zip(expected) {
        let a = ok(&c.astro);
        close(a.npf_s.expect("NPF"), npf, 1e-5);
        close(a.rule_500_s, r500, 1e-5);
        close(ok(&c.dof).hyperfocal_m, h, 1e-5);
        assert_eq!(c.optics.pixel_pitch_source, Some(src));
        assert_eq!(ok(&c.panorama).columns, cols);
    }
    // Reproduzierbar: gleiche Eingabe, gleiches Ergebnis (bit-genau).
    let again = run(s, CalcContext::default(), setups());
    assert_eq!(
        serde_json::to_string(&r).expect("JSON"),
        serde_json::to_string(&again).expect("JSON")
    );
}

#[test]
fn cal004_impossible_interval_and_missing_camera_data_are_reported() {
    // Belichtung 2 s, Intervall 1 s → unmöglich.
    let mut s = PhotoCalcSettings::default();
    s.shot.shutter_s = 2.0;
    s.timelapse.interval_s = 1.0;
    let r = run(
        s.clone(),
        CalcContext::default(),
        vec![setup(rig(FULL_FRAME, (36.0, 24.0), GENERIC_LENS, 24.0, None, &[]))],
    );
    let c = &r.combos[0];
    match &c.timelapse {
        Section::Unavailable { reason } => assert!(reason.contains("Unmögliches Intervall"), "{reason}"),
        Section::Ok { .. } => panic!("Intervall hätte abgelehnt werden müssen"),
    }
    // Generische Vollformatkamera ohne Pixelzahl: Pixelabstand aus 24 MP angenommen (√(36·24/24e6) = 6 µm),
    // gemeldet; NPF und Speicher werden damit gerechnet und als Annahme bzw. Schätzung gekennzeichnet.
    assert_eq!(c.optics.pixel_pitch_source, Some("ASSUMED"));
    close(c.optics.pixel_pitch_um.expect("Annahme"), 6.0, 1e-9);
    let a = ok(&c.astro);
    assert!(a.npf_s.is_some());
    assert!(a
        .notes
        .iter()
        .any(|n| n.contains("Pixelzahl fehlt im Kameraprofil") && n.contains("24 MP")));
    assert!(ok(&c.storage).estimated);
    // Mit Speicherpause im Profil: Intervall < Belichtung + Pause ist unmöglich.
    let mut body = match &builtin_profiles()[5] {
        EquipmentProfile::CameraBody(b) => b.clone(),
        _ => unreachable!("Sony-Profil"),
    };
    body.min_frame_gap_s = Some(0.5);
    let mut profiles = builtin_profiles();
    profiles[5] = EquipmentProfile::CameraBody(body);
    s.timelapse.interval_s = 2.2;
    let r = run(
        s.clone(),
        CalcContext::default(),
        vec![CalcSetup {
            rig: rig(SONY, SONY_SENSOR, GENERIC_LENS, 24.0, None, &[]),
            profiles: profiles.clone(),
        }],
    );
    assert!(matches!(&r.combos[0].timelapse, Section::Unavailable { reason } if reason.contains("Speicherpause")));
    s.timelapse.interval_s = 2.5;
    let r = run(
        s,
        CalcContext::default(),
        vec![CalcSetup {
            rig: rig(SONY, SONY_SENSOR, GENERIC_LENS, 24.0, None, &[]),
            profiles,
        }],
    );
    let t = ok(&r.combos[0].timelapse);
    assert_eq!(t.frames, 250); // 10 s × 25 B/s
    close(t.shooting_s, 249.0 * 2.5 + 2.0, 1e-9);
    // Speicher geschätzt aus 9504 × 6336 px × 1,75 Byte.
    let st = ok(&r.combos[0].storage);
    assert!(st.estimated);
    close(st.file_mb, 9504.0 * 6336.0 * 1.75 / 1e6, 1e-6);
}

#[test]
fn cal003_pointing_tracker_rotation_and_sequence() {
    let mut s = PhotoCalcSettings::default();
    s.shot.shutter_s = 20.0;
    s.shot.aperture_f = 2.8;
    s.astro.sequence_frames = 10;
    s.astro.sequence_gap_s = 1.0;
    let ctx = CalcContext {
        latitude_deg: Some(46.5),
        pointing: Some(Pointing {
            azimuth_deg: 180.0,
            elevation_deg: 20.0,
        }),
        utc: Some("2027-08-01T21:00:00Z".into()),
    };
    let r = run(
        s,
        ctx,
        vec![setup(rig(SONY, SONY_SENSOR, GENERIC_LENS, 20.0, None, &[TRACKER]))],
    );
    let a = ok(&r.combos[0].astro);
    // Süd, h = 20°, φ = 46,5°: δ = h − (90° − φ) = −23,5°.
    close(a.declination_deg, -23.5, 1e-9);
    // Rotation = ω·cos φ·cos 180°/cos 20° (°/min).
    // cos 180° = −1.
    let rate = -(2.0 * std::f64::consts::PI / 86_164.090_5 * 46.5f64.to_radians().cos()) / 20f64.to_radians().cos();
    close(
        a.field_rotation.as_ref().expect("Rotation").deg_per_min,
        rate.to_degrees() * 60.0,
        1e-12,
    );
    // Sequenz: 10·20 + 9·1 = 209 s, Ende 21:03:29.
    close(a.sequence.total_s, 209.0, 1e-12);
    assert_eq!(a.sequence.end_utc.as_deref(), Some("2027-08-01T21:03:29Z"));
    // Tracker ohne periodischen Fehler: gemeldet, keine Zeit.
    assert!(a.tracker.as_ref().expect("Tracker").max_s.is_none());
    assert!(a.exceeds_npf == Some(true));
}

#[test]
fn cam002_load_check_and_lens_aperture() {
    let mut s = PhotoCalcSettings::default();
    s.shot.aperture_f = 4.0;
    let r = run(
        s,
        CalcContext::default(),
        vec![setup(rig(
            SONY,
            SONY_SENSOR,
            SONY_200_600,
            840.0,
            Some(TC14),
            &[TRACKER],
        ))],
    );
    let c = &r.combos[0];
    // FE 200–600 f/5,6 × 1,4 = f/7,84 → f/4 nicht möglich.
    assert!(c.notes.iter().any(|n| n.contains("offener als das Objektiv")));
    // Tracker 3 kg, Gewichte der Profile fehlen → Untergrenze 0 kg mit Liste.
    assert_eq!(c.load.len(), 1);
    assert_eq!(c.load[0].missing_weights.len(), 3);
}
