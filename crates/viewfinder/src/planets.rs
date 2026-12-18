//! Planeten im Sucher (AST-003, P4 Etappe 1, ADR-0029): Merkur bis Neptun mit derselben Refraktion, Projektion
//! (samt Verzeichnung) und Geländeprüfung wie Sonne und Mond; dazu auf Wunsch die Bahn eines Planeten ± 3 h.

use crate::{
    edge, visibility, BodyTrack, BodyVisibility, Scene, SceneInput, TrackImagePoint, TRACK_SPAN_MIN, TRACK_STEP_MIN,
};
use pp_astro::planets::{planet_position, planet_positions};
use pp_astro::{Body, EarthOrientation, SofaEphemeris};
use pp_core::units::Angle;
use pp_core::CoreResult;
use pp_geo::ElevationModel;
use pp_photo::projection::image_size_mm;
use pp_photo::{CameraPointing, ImagePoint};
use serde::{Deserialize, Serialize};

/// Ein Planet in der Szene.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanetView {
    /// Stabiler Bezeichner (`mercury` … `neptune`).
    pub body: String,
    /// Deutscher Name.
    pub name: String,
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Höhe ohne Refraktion [°].
    pub elevation_airless_deg: f64,
    /// Beobachtete Höhe (gewähltes Refraktionsmodell) [°].
    pub elevation_apparent_deg: f64,
    /// Helligkeit V [mag] (Mallama & Hilton 2018).
    pub magnitude: Option<f64>,
    /// Scheinbarer Äquatordurchmesser [″].
    pub angular_diameter_arcsec: f64,
    /// Beleuchteter Anteil (0 … 1).
    pub illuminated_fraction: f64,
    /// Höhenwinkel der Geländekante in Richtung des Planeten [°].
    pub terrain_elevation_deg: f64,
    /// Sichtbarkeit gegenüber dem Gelände.
    pub visibility: BodyVisibility,
    /// Lage im Bild (`None`, wenn hinter der Kamera).
    pub image: Option<ImagePoint>,
    /// Radius der Scheibe auf dem Sensor [mm].
    pub radius_mm: f64,
}

/// Planeten-Ebene des Suchers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanetSceneView {
    /// Alle sieben Planeten (auch ausserhalb des Bildes; `image` sagt, wo sie liegen).
    pub planets: Vec<PlanetView>,
    /// Bahn des gewählten Planeten ± 3 h (Punkte alle 10 min).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track: Option<BodyTrack>,
}

/// Planeten für die Szene; `track` = Planet, dessen Bahn gezeigt wird.
pub fn planet_view(
    input: &SceneInput,
    scene: &Scene,
    dem: &dyn ElevationModel,
    track: Option<Body>,
) -> CoreResult<PlanetSceneView> {
    let atm = scene.refraction.atmosphere();
    let k = atm.terrain_k;
    let pointing = CameraPointing {
        azimuth: Angle::from_degrees(scene.pointing.azimuth_deg),
        elevation: Angle::from_degrees(scene.pointing.elevation_deg),
        roll: Angle::from_degrees(scene.pointing.roll_deg),
    };
    let frame = &scene.field_of_view.frame;
    let positions = planet_positions(
        &SofaEphemeris,
        &input.camera,
        input.instant,
        EarthOrientation::default(),
    )?;
    let mut planets = Vec::new();
    for p in positions.value {
        let e = atm.apparent_elevation_deg(p.elevation_airless_deg);
        let terrain = edge(input, dem, p.azimuth_deg, k)?.value;
        let diameter = Angle::from_degrees(p.angular_diameter_arcsec / 3600.0);
        planets.push(PlanetView {
            body: p.body.as_str().to_owned(),
            name: p.body.name_de().to_owned(),
            azimuth_deg: p.azimuth_deg,
            elevation_airless_deg: p.elevation_airless_deg,
            elevation_apparent_deg: e,
            magnitude: p.magnitude,
            angular_diameter_arcsec: p.angular_diameter_arcsec,
            illuminated_fraction: p.illuminated_fraction,
            terrain_elevation_deg: terrain,
            visibility: visibility(e, diameter.degrees() / 2.0, terrain),
            image: pointing.project(frame, Angle::from_degrees(p.azimuth_deg), Angle::from_degrees(e)),
            radius_mm: image_size_mm(frame, diameter) / 2.0,
        });
    }
    let track = match track.filter(|b| b.is_planet()) {
        Some(body) => {
            let t0 = input.instant.unix_seconds();
            let n = (2.0 * TRACK_SPAN_MIN / TRACK_STEP_MIN).round() as i32;
            let mut points = Vec::new();
            for i in 0..=n {
                let offset = -TRACK_SPAN_MIN + f64::from(i) * TRACK_STEP_MIN;
                let utc = input.instant.plus_seconds(offset * 60.0)?;
                let p = planet_position(&SofaEphemeris, body, &input.camera, utc, EarthOrientation::default())?;
                let e = atm.apparent_elevation_deg(p.elevation_airless_deg);
                if let Some(image) = pointing.project(frame, Angle::from_degrees(p.azimuth_deg), Angle::from_degrees(e))
                {
                    points.push(TrackImagePoint {
                        offset_min: ((utc.unix_seconds() - t0) / 60.0).round(),
                        utc,
                        azimuth_deg: p.azimuth_deg,
                        elevation_deg: e,
                        image,
                    });
                }
            }
            Some(BodyTrack {
                body: body.as_str().to_owned(),
                points,
            })
        }
        None => None,
    };
    Ok(PlanetSceneView { planets, track })
}
