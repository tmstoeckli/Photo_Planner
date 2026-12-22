//! Hindernis-Ebenen im Sucher (TER-004, ADR-0022): Silhouetten von Gebäuden und Bewuchs im Bild und
//! Sichtbarkeit von Sonne und Mond gegenüber Gelände **und** Hindernissen.
//!
//! Die Silhouetten kommen aus [`pp_geo::obstacles::obstacle_horizon`] (360°, fester Azimutschritt) und
//! werden hier mit derselben Lochkamera wie der Geländehorizont ins Bild projiziert.

use crate::{BodyVisibility, HorizonImagePoint, Scene};
use pp_core::units::Angle;
use pp_geo::obstacles::{Coverage, ObstacleHorizon, ObstacleKind, ObstaclePoint, SightObstacles};
use pp_photo::CameraPointing;
use serde::{Deserialize, Serialize};

/// Was einen Himmelskörper verdeckt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Blocker {
    /// Gelände.
    Terrain,
    /// Gebäude.
    Building,
    /// Bewuchs.
    Vegetation,
    /// Oberfläche (swisstopo: Gebäude und Bäume nicht getrennt).
    Surface,
}

/// Sonne oder Mond gegenüber Gelände und Hindernissen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BodyObstacle {
    /// `sun` oder `moon`.
    pub body: String,
    /// Höhenwinkel der Hinderniskante in Richtung des Körpers [°] (−90 ohne Hindernis).
    pub obstacle_elevation_deg: f64,
    /// Entfernung des Hindernisses [m].
    pub obstacle_distance_m: f64,
    /// Sichtbarkeit gegenüber der höheren Kante (Gelände oder Hindernis).
    pub visibility: BodyVisibility,
    /// Was die Scheibe ganz oder teilweise verdeckt (`None` = frei, soweit bekannt).
    pub blocked_by: Option<Blocker>,
}

/// Hindernisse in der Szene.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObstacleSceneView {
    /// Gebäudekante im Bild (nur Azimute mit Gebäude, von links nach rechts).
    pub buildings: Vec<HorizonImagePoint>,
    /// Bewuchskante im Bild.
    pub vegetation: Vec<HorizonImagePoint>,
    /// Kante der Oberfläche (swisstopo) im Bild.
    #[serde(default)]
    pub surface: Vec<HorizonImagePoint>,
    /// Azimutschritt der Kanten [°] (Lücken grösser als ein Schritt trennen Linienzüge).
    pub step_deg: f64,
    /// Abdeckung der Gebäude-Ebene.
    pub buildings_coverage: Coverage,
    /// Abdeckung der Bewuchs-Ebene.
    pub vegetation_coverage: Coverage,
    /// Abdeckung der Ebene «Oberfläche».
    #[serde(default = "no_coverage")]
    pub surface_coverage: Coverage,
    /// Hinweise der Ebenen.
    pub buildings_note: String,
    /// Hinweis der Bewuchs-Ebene.
    pub vegetation_note: String,
    /// Hinweis der Ebene «Oberfläche».
    #[serde(default)]
    pub surface_note: String,
    /// Aussage zur freien Sicht (nie «garantiert frei»).
    pub statement: String,
    /// Sonne und Mond.
    pub bodies: Vec<BodyObstacle>,
    /// Sichtlinie zum Ziel (falls ein Ziel gesetzt ist).
    pub target: Option<SightObstacles>,
}

fn visibility(apparent_deg: f64, radius_deg: f64, edge_deg: f64) -> BodyVisibility {
    if apparent_deg - radius_deg >= edge_deg {
        BodyVisibility::Visible
    } else if apparent_deg + radius_deg <= edge_deg {
        BodyVisibility::Hidden
    } else {
        BodyVisibility::PartlyHidden
    }
}

fn layer_points(
    scene: &Scene,
    pointing: &CameraPointing,
    points: &[ObstaclePoint],
    step: f64,
) -> Vec<HorizonImagePoint> {
    let az0 = scene.pointing.azimuth_deg;
    let half = (scene.field_of_view.diagonal_deg / 2.0 / scene.pointing.elevation_deg.to_radians().cos().max(0.05))
        .min(179.0)
        * 1.1;
    let n = points.len();
    if n == 0 {
        return Vec::new();
    }
    let first = ((az0 - half) / step).floor() as i64;
    let last = ((az0 + half) / step).ceil() as i64;
    (first..=last)
        .filter_map(|i| {
            let p = points[i.rem_euclid(n as i64) as usize];
            if p.elevation_deg <= -89.0 {
                return None;
            }
            let az = i as f64 * step;
            pointing
                .project(
                    &scene.field_of_view.frame,
                    Angle::from_degrees(az),
                    Angle::from_degrees(p.elevation_deg),
                )
                .map(|image| HorizonImagePoint {
                    azimuth_deg: az.rem_euclid(360.0),
                    elevation_deg: p.elevation_deg,
                    distance_m: p.distance_m,
                    image,
                })
        })
        .collect()
}

fn no_coverage() -> Coverage {
    Coverage::None
}

/// Setzt die Hindernis-Ansicht der Szene zusammen. `target` ist die Prüfung der Sichtlinie zum Ziel.
pub fn obstacle_view(scene: &Scene, h: &ObstacleHorizon, target: Option<SightObstacles>) -> ObstacleSceneView {
    let pointing = CameraPointing {
        azimuth: Angle::from_degrees(scene.pointing.azimuth_deg),
        elevation: Angle::from_degrees(scene.pointing.elevation_deg),
        roll: Angle::from_degrees(scene.pointing.roll_deg),
    };
    let bodies = scene
        .bodies
        .iter()
        .map(|b| {
            let edge = h.edge_at(b.azimuth_deg);
            let (obstacle_el, obstacle_d, kind) = match edge {
                Some((k, p)) => (p.elevation_deg, p.distance_m, Some(k)),
                None => (-90.0, 0.0, None),
            };
            let radius = b.angular_diameter_deg / 2.0;
            let top = obstacle_el.max(b.terrain_elevation_deg);
            let vis = visibility(b.elevation_apparent_deg, radius, top);
            let blocked_by = (vis != BodyVisibility::Visible).then_some({
                if obstacle_el > b.terrain_elevation_deg {
                    match kind {
                        Some(ObstacleKind::Building) => Blocker::Building,
                        Some(ObstacleKind::Surface) => Blocker::Surface,
                        _ => Blocker::Vegetation,
                    }
                } else {
                    Blocker::Terrain
                }
            });
            BodyObstacle {
                body: b.body.clone(),
                obstacle_elevation_deg: obstacle_el,
                obstacle_distance_m: obstacle_d,
                visibility: vis,
                blocked_by,
            }
        })
        .collect();
    ObstacleSceneView {
        buildings: layer_points(scene, &pointing, &h.buildings.points, h.step_deg),
        vegetation: layer_points(scene, &pointing, &h.vegetation.points, h.step_deg),
        surface: layer_points(scene, &pointing, &h.surface.points, h.step_deg),
        step_deg: h.step_deg,
        buildings_coverage: h.buildings.coverage,
        vegetation_coverage: h.vegetation.coverage,
        surface_coverage: h.surface.coverage,
        buildings_note: h.buildings.note.clone(),
        vegetation_note: h.vegetation.note.clone(),
        surface_note: h.surface.note.clone(),
        statement: h.statement.clone(),
        bodies,
        target,
    }
}
