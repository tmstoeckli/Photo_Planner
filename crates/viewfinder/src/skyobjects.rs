//! Satelliten, Kometen und Meteor-Radianten im Sucher (AST-007, P4 Etappe 5, ADR-0033): Lage im Bild mit derselben
//! Projektion wie Sonne, Mond und Planeten.

use crate::{Scene, SceneInput};
use pp_astro::comets::{comet_positions, CometElements};
use pp_astro::meteors::active_radiants;
use pp_astro::satellites::{satellite_position, satellite_track, Satellite};
use pp_astro::SofaEphemeris;
use pp_core::time::UtcInstant;
use pp_core::units::Angle;
use pp_core::CoreResult;
use pp_photo::{CameraPointing, ImagePoint};
use serde::{Deserialize, Serialize};

/// Halbe Länge der Satellitenbahn im Sucher [s].
pub const SATELLITE_TRACK_SPAN_S: f64 = 600.0;
/// Schritt der Satellitenbahn im Sucher [s].
pub const SATELLITE_TRACK_STEP_S: f64 = 10.0;

/// Punkt der Satellitenbahn im Bild.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SatelliteImagePoint {
    /// Zeit.
    pub utc: UtcInstant,
    /// Abstand zur eingestellten Zeit [s].
    pub offset_s: f64,
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Beobachtete Höhe [°].
    pub elevation_deg: f64,
    /// Im Sonnenlicht (sichtbar, wenn der Himmel dunkel genug ist).
    pub sunlit: bool,
    /// Helligkeit [mag] (nur mit Standardhelligkeit).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magnitude: Option<f64>,
    /// Lage im Bild.
    pub image: ImagePoint,
}

/// Bahn eines Satelliten ± 10 min um die eingestellte Zeit (nur über dem Horizont).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SatelliteSceneTrack {
    /// Name.
    pub name: String,
    /// NORAD-Nummer.
    pub norad_id: u64,
    /// Alter der Elemente zur eingestellten Zeit [d].
    pub element_age_days: f64,
    /// Punkte alle 10 s.
    pub points: Vec<SatelliteImagePoint>,
    /// Richtung zur eingestellten Zeit, auch unter dem Horizont oder hinter der Kamera (für «Folgen»).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub now: Option<SkyDirection>,
}

/// Richtung am Himmel.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkyDirection {
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Beobachtete Höhe [°].
    pub elevation_deg: f64,
}

/// Markierung (Komet oder Radiant) im Bild.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkyMarker {
    /// Bezeichnung.
    pub label: String,
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Beobachtete Höhe [°].
    pub elevation_deg: f64,
    /// Helligkeit [mag] (Kometen) bzw. ZHR-Text (Radianten) für die Beschriftung.
    pub detail: String,
    /// Positionswinkel des Schweifs [°] (nur Kometen).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tail_position_angle_deg: Option<f64>,
    /// Lage im Bild (`None`, wenn hinter der Kamera).
    pub image: Option<ImagePoint>,
}

/// Ebene «Satelliten, Kometen, Radianten» des Suchers.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkyObjectsView {
    /// Bahn des gewählten Satelliten.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub satellite: Option<SatelliteSceneTrack>,
    /// Gewählte Kometen.
    pub comets: Vec<SkyMarker>,
    /// Aktive Meteor-Radianten.
    pub radiants: Vec<SkyMarker>,
}

/// Eingaben der Ebene.
pub struct SkyObjectsInput<'a> {
    /// Satellit mit Standardhelligkeit.
    pub satellite: Option<(&'a Satellite, Option<f64>)>,
    /// Gewählte Kometen.
    pub comets: &'a [CometElements],
    /// Aktive Radianten zeigen.
    pub radiants: bool,
}

/// Eine Nachkommastelle mit Dezimalpunkt (wie die übrige Oberfläche).
fn fmt1(v: f64) -> String {
    format!("{v:.1}")
}

/// Ebene für die Szene.
pub fn sky_objects_view(input: &SceneInput, scene: &Scene, objects: &SkyObjectsInput) -> CoreResult<SkyObjectsView> {
    let atm = scene.refraction.atmosphere();
    let pointing = CameraPointing {
        azimuth: Angle::from_degrees(scene.pointing.azimuth_deg),
        elevation: Angle::from_degrees(scene.pointing.elevation_deg),
        roll: Angle::from_degrees(scene.pointing.roll_deg),
    };
    let frame = &scene.field_of_view.frame;
    let project = |az: f64, el: f64| pointing.project(frame, Angle::from_degrees(az), Angle::from_degrees(el));
    let satellite = match objects.satellite {
        Some((sat, std_mag)) => {
            let t0 = input.instant;
            let track = satellite_track(
                &SofaEphemeris,
                sat,
                &input.camera,
                t0.plus_seconds(-SATELLITE_TRACK_SPAN_S)?,
                t0.plus_seconds(SATELLITE_TRACK_SPAN_S)?,
                SATELLITE_TRACK_STEP_S,
                // Auch unter dem Horizont: Der Sucher zeigt verdeckte Körper blass über dem Gelände.
                -90.0,
            )?;
            let at = satellite_position(&SofaEphemeris, sat, &input.camera, t0)?;
            let now = Some(SkyDirection {
                azimuth_deg: at.azimuth_deg,
                elevation_deg: atm.apparent_elevation_deg(at.elevation_airless_deg),
            });
            let points = track
                .into_iter()
                .filter_map(|p| {
                    let e = atm.apparent_elevation_deg(p.elevation_airless_deg);
                    project(p.azimuth_deg, e).map(|image| SatelliteImagePoint {
                        offset_s: (p.utc.unix_seconds() - t0.unix_seconds()).round(),
                        utc: p.utc,
                        azimuth_deg: p.azimuth_deg,
                        elevation_deg: e,
                        sunlit: p.sunlit,
                        magnitude: std_mag.and_then(|m| {
                            pp_astro::satellites::magnitude(
                                m,
                                p.range_km,
                                p.phase_angle_deg,
                                if p.sunlit { 1.0 } else { 0.0 },
                            )
                        }),
                        image,
                    })
                })
                .collect();
            Some(SatelliteSceneTrack {
                name: sat.name.clone(),
                norad_id: sat.norad_id,
                element_age_days: sat.age_days(t0),
                points,
                now,
            })
        }
        None => None,
    };
    let comets = if objects.comets.is_empty() {
        Vec::new()
    } else {
        comet_positions(&SofaEphemeris, objects.comets, &input.camera, input.instant)?
            .into_iter()
            .map(|c| {
                let e = atm.apparent_elevation_deg(c.elevation_airless_deg);
                SkyMarker {
                    image: project(c.azimuth_deg, e),
                    detail: c.magnitude.map(|m| format!("{} mag", fmt1(m))).unwrap_or_default(),
                    label: c.designation,
                    azimuth_deg: c.azimuth_deg,
                    elevation_deg: e,
                    tail_position_angle_deg: Some(c.tail_position_angle_deg),
                }
            })
            .collect()
    };
    let radiants = if objects.radiants {
        active_radiants(&SofaEphemeris, &input.camera, input.instant)?
            .into_iter()
            .map(|r| {
                let e = atm.apparent_elevation_deg(r.elevation_airless_deg);
                SkyMarker {
                    image: project(r.azimuth_deg, e),
                    detail: format!("ZHR {}", r.zhr_text),
                    label: r.name,
                    azimuth_deg: r.azimuth_deg,
                    elevation_deg: e,
                    tail_position_angle_deg: None,
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    Ok(SkyObjectsView {
        satellite,
        comets,
        radiants,
    })
}
