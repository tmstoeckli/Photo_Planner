//! Kamerapose aus dem Lagesensor (VIS-006, P6 Etappe 2): Rotationsmatrix des Telefons und Missweisung hinein,
//! Blickrichtung der Rückkamera heraus. Die Werte sind eine **Startschätzung** (Konzept): Kompass und Lagesensor
//! können um viele Grad danebenliegen; die Nachkalibrierung folgt in Etappe 5.
//!
//! **Bezüge.** Die Matrix ist die von `SensorManager.getRotationMatrixFromVector`: zeilenweise, Welt = R · Gerät, mit
//! Welt = (Ost, **magnetisch** Nord, oben) und Gerät = (rechts, oben, zum Benutzer) im Hochformat. Die Rückkamera
//! blickt entlang −Z des Geräts. Azimut wird auf geografisch Nord bezogen (magnetisch + Missweisung, Ost positiv).
//! Roll wie am Desktop (`pp_photo::CameraPointing`): positiv, wenn die Oberkante nach rechts kippt.

use crate::{MobileError, INTERFACE_VERSION};
use serde::{Deserialize, Serialize};

/// Ab dieser Neigung sind Azimut und Roll kaum noch bestimmt [°].
pub const NEAR_VERTICAL_DEG: f64 = 85.0;
/// Zulässige Abweichung der Matrix von einer reinen Drehung.
const ORTHONORMAL_TOLERANCE: f64 = 0.01;

/// Ziel, dessen Lage zur Kamera gesucht ist (z. B. Sonne, Mond).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Target {
    /// Name, wird unverändert zurückgegeben.
    pub name: String,
    /// Azimut bezüglich geografisch Nord [°].
    pub azimuth_deg: f64,
    /// Elevation [°].
    pub elevation_deg: f64,
}

/// Kamera, deren Bild überlagert wird. Gerechnet wird mit dem auf 4:3 beschnittenen Sensor im Hochformat.
#[derive(Debug, Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct View {
    /// Lange Seite der genutzten Sensorfläche [mm].
    pub sensor_long_mm: f64,
    /// Kurze Seite [mm].
    pub sensor_short_mm: f64,
    /// Brennweite [mm].
    pub focal_mm: f64,
}

/// Linienzug am Himmel (z. B. Horizont, Milchstrasse): Punkte `[Azimut, Elevation]` [°].
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Line {
    /// Name, wird unverändert zurückgegeben.
    pub name: String,
    /// Punkte.
    pub points: Vec<[f64; 2]>,
}

/// Höchstzahl der Punkte aller Linienzüge zusammen.
pub const MAX_LINE_POINTS: usize = 2000;
/// Punkte, deren Richtung weiter als rund 87° von der Achse liegt, werden nicht abgebildet.
const MIN_FORWARD: f64 = 0.05;

/// Projizierter Linienzug: je Punkt `[x, y]` oder `null` (hinter der Kamera).
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectedLine {
    /// Name aus der Anfrage.
    pub name: String,
    /// Bildkoordinaten: x nach rechts, y nach oben, ±1 sind die Bildränder.
    pub points: Vec<Option<[f64; 2]>>,
    /// Je Punkt: unter dem Gelände bzw. dem Horizont.
    pub hidden: Vec<bool>,
}

/// Anfrage «Kamerapose».
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PoseRequest {
    /// Rotationsmatrix 3×3, zeilenweise.
    pub rotation: [f64; 9],
    /// Missweisung am Standort [°], Ost positiv (Android: `GeomagneticField.declination`).
    pub declination_deg: f64,
    /// Ziele.
    #[serde(default)]
    pub targets: Vec<Target>,
    /// Kamera; nur dann werden Bildkoordinaten gerechnet.
    #[serde(default)]
    pub view: Option<View>,
    /// Linienzüge (abgebildet nur mit `view`).
    #[serde(default)]
    pub lines: Vec<Line>,
    /// Geländehorizont `[Azimut, Höhenwinkel]`, Azimut aufsteigend von 0° bis 360°. Damit wird er als Linie
    /// «Gelände» abgebildet, und alles darunter gilt als verdeckt (ohne ihn: unter 0°).
    #[serde(default)]
    pub skyline: Vec<[f64; 2]>,
}

/// Lage eines Ziels relativ zur Blickrichtung.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Offset {
    /// Name des Ziels.
    pub name: String,
    /// Azimutunterschied Ziel − Kamera in (−180, 180] [°]; positiv = nach rechts drehen.
    pub azimuth_difference_deg: f64,
    /// Höhenunterschied Ziel − Kamera [°]; positiv = höher zielen.
    pub elevation_difference_deg: f64,
    /// Winkelabstand zwischen Blickrichtung und Ziel [°].
    pub separation_deg: f64,
    /// Lage im Kamerabild (`[x, y]`, ±1 sind die Ränder), `null` ohne Kamera oder hinter ihr.
    pub image: Option<[f64; 2]>,
    /// Unter dem Gelände bzw. dem Horizont.
    pub hidden: bool,
}

/// Antwort «Kamerapose».
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PoseResponse {
    /// Version der Schnittstelle.
    pub interface_version: u32,
    /// Azimut der optischen Achse in [0, 360) [°], geografisch.
    pub azimuth_deg: f64,
    /// Elevation der optischen Achse [°].
    pub elevation_deg: f64,
    /// Roll um die optische Achse in (−180, 180] [°].
    pub roll_deg: f64,
    /// Kamera fast senkrecht: Azimut und Roll sind dann unzuverlässig.
    pub near_vertical: bool,
    /// Lage der Ziele.
    pub targets: Vec<Offset>,
    /// Bildwinkel `[waagrecht, senkrecht]` [°], `null` ohne Kamera.
    pub field_of_view_deg: Option<[f64; 2]>,
    /// Projizierte Linienzüge.
    pub lines: Vec<ProjectedLine>,
}

fn invalid(message: impl Into<String>) -> MobileError {
    MobileError {
        code: "E_MOBILE_REQUEST",
        message: message.into(),
    }
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Richtungsvektor (Ost, Nord, oben) zu Azimut und Elevation [°].
fn direction(azimuth_deg: f64, elevation_deg: f64) -> [f64; 3] {
    let (sa, ca) = azimuth_deg.to_radians().sin_cos();
    let (se, ce) = elevation_deg.to_radians().sin_cos();
    [ce * sa, ce * ca, se]
}

/// Differenz zweier Winkel in (−180, 180] [°].
fn wrap180(deg: f64) -> f64 {
    let w = deg.rem_euclid(360.0);
    if w > 180.0 {
        w - 360.0
    } else {
        w
    }
}

fn check_rotation(r: &[f64; 9]) -> Result<(), MobileError> {
    if r.iter().any(|v| !v.is_finite()) {
        return Err(invalid("Matrix enthält ungültige Zahlen"));
    }
    let cols = [[r[0], r[3], r[6]], [r[1], r[4], r[7]], [r[2], r[5], r[8]]];
    for i in 0..3 {
        for j in i..3 {
            let expected = if i == j { 1.0 } else { 0.0 };
            if (dot(cols[i], cols[j]) - expected).abs() > ORTHONORMAL_TOLERANCE {
                return Err(invalid("Matrix ist keine Drehung"));
            }
        }
    }
    // Spiegelung ausschliessen: Spalte 1 × Spalte 2 muss Spalte 3 ergeben.
    if dot(cross(cols[0], cols[1]), cols[2]) < 0.0 {
        return Err(invalid("Matrix ist eine Spiegelung"));
    }
    Ok(())
}

/// Halbe Bildbreite und -höhe als Tangens, aus der auf 4:3 beschnittenen Sensorfläche (Hochformat).
fn half_tangents(view: &View) -> Result<(f64, f64), MobileError> {
    let values = [view.sensor_long_mm, view.sensor_short_mm, view.focal_mm];
    if values.iter().any(|v| !v.is_finite() || *v <= 0.0 || *v > 1000.0) || view.sensor_long_mm < view.sensor_short_mm {
        return Err(invalid("Kameradaten ungültig"));
    }
    let long = view.sensor_long_mm.min(view.sensor_short_mm * 4.0 / 3.0);
    let short = view.sensor_short_mm.min(view.sensor_long_mm * 3.0 / 4.0);
    Ok((short / 2.0 / view.focal_mm, long / 2.0 / view.focal_mm))
}

/// Höhenwinkel des Horizonts in Richtung `azimuth`, zwischen den Stützstellen geradlinig.
fn skyline_at(skyline: &[[f64; 2]], azimuth: f64) -> f64 {
    let a = azimuth.rem_euclid(360.0);
    let next = skyline.partition_point(|p| p[0] <= a);
    match (next.checked_sub(1).and_then(|i| skyline.get(i)), skyline.get(next)) {
        (Some(p), Some(q)) if q[0] > p[0] => p[1] + (q[1] - p[1]) * (a - p[0]) / (q[0] - p[0]),
        (Some(p), _) => p[1],
        (None, Some(q)) => q[1],
        (None, None) => 0.0,
    }
}

/// Rechnet Blickrichtung und Lage der Ziele.
pub fn pose(request: &PoseRequest) -> Result<PoseResponse, MobileError> {
    check_rotation(&request.rotation)?;
    if !request.declination_deg.is_finite() || request.declination_deg.abs() > 180.0 {
        return Err(invalid("Missweisung ausserhalb ±180°"));
    }
    let r = &request.rotation;
    let forward = [-r[2], -r[5], -r[8]];
    let up = [r[1], r[4], r[7]];
    let elevation_deg = forward[2].clamp(-1.0, 1.0).asin().to_degrees();
    let magnetic_deg = forward[0].atan2(forward[1]).to_degrees();
    let azimuth_deg = (magnetic_deg + request.declination_deg).rem_euclid(360.0);
    // Waagrechtes «rechts» und dazu senkrechtes «oben» ohne Roll, im selben (magnetischen) System.
    let (sa, ca) = magnetic_deg.to_radians().sin_cos();
    let right0 = [ca, -sa, 0.0];
    let up0 = cross(right0, forward);
    let roll_deg = dot(up, right0).atan2(dot(up, up0)).to_degrees();

    let axis = direction(azimuth_deg, elevation_deg);
    let skyline = &request.skyline;
    if skyline.len() > MAX_LINE_POINTS || skyline.iter().flatten().any(|v| !v.is_finite()) {
        return Err(invalid("Geländehorizont ungültig"));
    }
    let is_hidden = |azimuth: f64, elevation: f64| elevation < skyline_at(skyline, azimuth);
    let half = request.view.as_ref().map(half_tangents).transpose()?;
    let device_right = [r[0], r[3], r[6]];
    // Abbildung einer Richtung (geografischer Azimut) ins Kamerabild; die Matrix rechnet magnetisch.
    let image = |azimuth: f64, elevation: f64| -> Option<[f64; 2]> {
        let (tan_w, tan_h) = half?;
        let d = direction(azimuth - request.declination_deg, elevation);
        let z = dot(d, forward);
        (z > MIN_FORWARD).then(|| [dot(d, device_right) / z / tan_w, dot(d, up) / z / tan_h])
    };
    let targets = request
        .targets
        .iter()
        .map(|t| {
            if !t.azimuth_deg.is_finite() || !t.elevation_deg.is_finite() || t.elevation_deg.abs() > 90.0 {
                return Err(invalid(format!("Ziel «{}» hat ungültige Winkel", t.name)));
            }
            let d = direction(t.azimuth_deg, t.elevation_deg);
            let n = cross(axis, d);
            Ok(Offset {
                name: t.name.clone(),
                azimuth_difference_deg: wrap180(t.azimuth_deg - azimuth_deg),
                elevation_difference_deg: t.elevation_deg - elevation_deg,
                separation_deg: dot(n, n).sqrt().atan2(dot(axis, d)).to_degrees(),
                image: image(t.azimuth_deg, t.elevation_deg),
                hidden: is_hidden(t.azimuth_deg, t.elevation_deg),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;

    if request.lines.iter().map(|l| l.points.len()).sum::<usize>() > MAX_LINE_POINTS {
        return Err(invalid("zu viele Linienpunkte"));
    }
    let mut lines = request
        .lines
        .iter()
        .map(|l| {
            if l.points.iter().flatten().any(|v| !v.is_finite()) {
                return Err(invalid(format!("Linie «{}» enthält ungültige Winkel", l.name)));
            }
            Ok(ProjectedLine {
                name: l.name.clone(),
                points: l.points.iter().map(|p| image(p[0], p[1])).collect(),
                hidden: l.points.iter().map(|p| is_hidden(p[0], p[1])).collect(),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;

    if !skyline.is_empty() {
        lines.push(ProjectedLine {
            name: "Gelände".into(),
            points: skyline.iter().map(|p| image(p[0], p[1])).collect(),
            hidden: vec![false; skyline.len()],
        });
    }

    Ok(PoseResponse {
        interface_version: INTERFACE_VERSION,
        azimuth_deg,
        elevation_deg,
        roll_deg,
        near_vertical: elevation_deg.abs() > NEAR_VERTICAL_DEG,
        targets,
        field_of_view_deg: half.map(|(w, h)| [2.0 * w.atan().to_degrees(), 2.0 * h.atan().to_degrees()]),
        lines,
    })
}

/// Wie [`pose`], mit JSON-Text hinein und heraus.
pub fn camera_pose(request_json: &str) -> Result<String, MobileError> {
    let request: PoseRequest =
        serde_json::from_str(request_json).map_err(|e| invalid(format!("Anfrage ungültig: {e}")))?;
    serde_json::to_string(&pose(&request)?).map_err(|e| MobileError {
        code: "E_MOBILE_CORE",
        message: e.to_string(),
    })
}
