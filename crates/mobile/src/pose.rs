//! Kamerapose aus dem Lagesensor (VIS-006, P6 Etappe 2): Rotationsmatrix des Telefons und Missweisung hinein,
//! Blickrichtung der Rückkamera heraus. Die Werte sind eine **Startschätzung** (Konzept): Kompass und Lagesensor
//! können um viele Grad danebenliegen; die Nachkalibrierung folgt in Etappe 5.
//!
//! **Bezüge.** Die Matrix ist die von `SensorManager.getRotationMatrixFromVector`: zeilenweise, Welt = R · Gerät, mit
//! Welt = (Ost, **magnetisch** Nord, oben) und Gerät = (rechts, oben, zum Benutzer) im Hochformat. Die Rückkamera
//! blickt entlang −Z des Geräts. Azimut wird auf geografisch Nord bezogen (magnetisch + Missweisung, Ost positiv).
//! Roll wie am Desktop (`pp_photo::CameraPointing`): positiv, wenn die Oberkante nach rechts kippt.

use crate::lens::Lens;
use crate::trust::{assess, Quality, Trust};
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

/// Kamera, deren Bild überlagert wird. Gerechnet wird mit dem auf 4:3 beschnittenen Sensor, hoch oder quer.
#[derive(Debug, Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct View {
    /// Lange Seite der genutzten Sensorfläche [mm].
    pub sensor_long_mm: f64,
    /// Kurze Seite [mm].
    pub sensor_short_mm: f64,
    /// Brennweite [mm].
    pub focal_mm: f64,
    /// Bild im Querformat (lange Sensorseite waagrecht).
    #[serde(default)]
    pub landscape: bool,
    /// Radiale Verzeichnung des Kamerabilds; ohne Angabe gilt das Bild als entzerrt (Lochkamera).
    #[serde(default)]
    pub distortion: Option<Lens>,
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

/// Grösste Neigung, auf die die Nachkalibrierung die Kamera stellen kann [°].
const MAX_CORRECTED_ELEVATION_DEG: f64 = 89.0;

/// Nachkalibrierung von Hand: wird zur Messung addiert.
#[derive(Debug, Default, Deserialize, Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Correction {
    /// Drehung um die Senkrechte [°] (vor allem der Kompassfehler).
    pub azimuth_deg: f64,
    /// Kippen [°].
    pub elevation_deg: f64,
}

/// Verschieben mit dem Finger: Der Himmelspunkt unter `from` soll nach `to` (Bildkoordinaten, ±1 = Rand).
#[derive(Debug, Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Drag {
    /// Ausgangspunkt `[x, y]`.
    pub from: [f64; 2],
    /// Zielpunkt `[x, y]`.
    pub to: [f64; 2],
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
    /// Oberkante von Gebäuden und Bäumen (aus der Projektdatei, [`crate::project`]); verdeckt zusätzlich zum
    /// Gelände und wird als Linie «Gebäude und Bäume» abgebildet, wo sie darüber ragt.
    #[serde(default)]
    pub obstacles: Vec<[f64; 2]>,
    /// Bisherige Nachkalibrierung.
    #[serde(default)]
    pub correction: Correction,
    /// Verschieben seit der letzten Anfrage (nur mit `view`); die Antwort nennt die neue Nachkalibrierung.
    #[serde(default)]
    pub drag: Option<Drag>,
    /// Zustand der Sensoren; damit enthält die Antwort eine Vertrauensstufe.
    #[serde(default)]
    pub quality: Option<Quality>,
    /// Drehung des Bildschirms gegenüber der natürlichen Lage des Geräts: 0, 90, 180 oder 270
    /// (Android `Display.getRotation`). Die Matrix bezieht sich auf das Gerät, Bild und Roll auf den Bildschirm.
    #[serde(default)]
    pub screen_rotation_deg: u16,
    /// Messpunkt (Messmodus): Bildpunkt `[x, y]` (±1 = Ränder); die Antwort nennt die Himmelsrichtung darunter.
    #[serde(default)]
    pub probe: Option<[f64; 2]>,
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
    /// Angewandte Nachkalibrierung.
    pub correction: Correction,
    /// Vertrauensstufe, falls `quality` mitgegeben wurde.
    pub trust: Option<Trust>,
    /// Lage der Ziele.
    pub targets: Vec<Offset>,
    /// Bildwinkel `[waagrecht, senkrecht]` [°], `null` ohne Kamera.
    pub field_of_view_deg: Option<[f64; 2]>,
    /// Projizierte Linienzüge.
    pub lines: Vec<ProjectedLine>,
    /// Himmelsrichtung unter dem Messpunkt, falls `probe` und `view` angegeben waren.
    pub probe: Option<Probe>,
}

/// Himmelsrichtung unter einem Bildpunkt, ohne und mit Nachkalibrierung (`[Azimut geografisch, Höhe]` [°]).
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Probe {
    /// Nur nach den Sensoren und der Missweisung.
    pub raw: [f64; 2],
    /// Mit der angewandten Nachkalibrierung.
    pub corrected: [f64; 2],
}

pub(crate) fn invalid(message: impl Into<String>) -> MobileError {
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

/// Halbe Bildbreite und -höhe als Tangens, aus der auf 4:3 beschnittenen Sensorfläche.
fn half_tangents(view: &View) -> Result<(f64, f64), MobileError> {
    let values = [view.sensor_long_mm, view.sensor_short_mm, view.focal_mm];
    if values.iter().any(|v| !v.is_finite() || *v <= 0.0 || *v > 1000.0) || view.sensor_long_mm < view.sensor_short_mm {
        return Err(invalid("Kameradaten ungültig"));
    }
    let long = view.sensor_long_mm.min(view.sensor_short_mm * 4.0 / 3.0);
    let short = view.sensor_short_mm.min(view.sensor_long_mm * 3.0 / 4.0);
    let (width, height) = if view.landscape { (long, short) } else { (short, long) };
    Ok((width / 2.0 / view.focal_mm, height / 2.0 / view.focal_mm))
}

/// Bildfeld: halbe Breite und Höhe als Tangens und die Verzeichnung. Bildkoordinaten: ±1 sind die Ränder.
#[derive(Clone, Copy)]
struct Frame {
    half: (f64, f64),
    lens: Option<Lens>,
}

impl Frame {
    fn new(view: &View) -> Result<Self, MobileError> {
        Ok(Self {
            half: half_tangents(view)?,
            lens: view.distortion.map(Lens::checked).transpose()?,
        })
    }

    fn norm(&self) -> f64 {
        self.half.0.hypot(self.half.1)
    }

    /// Punkt der Tangensebene (rechts, oben) → Bildkoordinaten, mit Verzeichnung.
    fn to_image(self, x: f64, y: f64) -> [f64; 2] {
        let (x, y) = self.lens.map_or((x, y), |l| l.distort(x, y, self.norm()));
        [x / self.half.0, y / self.half.1]
    }

    /// Bildkoordinaten → Punkt der Tangensebene, ohne Verzeichnung.
    fn to_plane(self, point: [f64; 2]) -> (f64, f64) {
        let (x, y) = (point[0] * self.half.0, point[1] * self.half.1);
        self.lens.map_or((x, y), |l| l.undistort(x, y, self.norm()))
    }
}

/// Kameraachsen (vorne, rechts, oben) im System (Ost, Nord, oben) zu Azimut, Höhe und Roll [°].
fn axes(azimuth_deg: f64, elevation_deg: f64, roll_deg: f64) -> [[f64; 3]; 3] {
    let (sa, ca) = azimuth_deg.to_radians().sin_cos();
    let (se, ce) = elevation_deg.to_radians().sin_cos();
    let (sr, cr) = roll_deg.to_radians().sin_cos();
    let forward = [ce * sa, ce * ca, se];
    let right = [ca, -sa, 0.0];
    let up = [-sa * se, -ca * se, ce];
    let rolled_right = std::array::from_fn(|i| right[i] * cr - up[i] * sr);
    let rolled_up = std::array::from_fn(|i| up[i] * cr + right[i] * sr);
    [forward, rolled_right, rolled_up]
}

/// Kamera nach der Messung, vor der Nachkalibrierung.
#[derive(Clone, Copy)]
struct Measured {
    azimuth_deg: f64,
    elevation_deg: f64,
    roll_deg: f64,
}

impl Measured {
    fn corrected_axes(&self, c: Correction) -> [[f64; 3]; 3] {
        let elevation =
            (self.elevation_deg + c.elevation_deg).clamp(-MAX_CORRECTED_ELEVATION_DEG, MAX_CORRECTED_ELEVATION_DEG);
        axes(self.azimuth_deg + c.azimuth_deg, elevation, self.roll_deg)
    }

    /// Himmelsrichtung `(Azimut, Höhe)` unter einem Bildpunkt.
    fn unproject(&self, c: Correction, point: [f64; 2], frame: Frame) -> (f64, f64) {
        let [f, r, u] = self.corrected_axes(c);
        let (x, y) = frame.to_plane(point);
        let v: [f64; 3] = std::array::from_fn(|i| f[i] + r[i] * x + u[i] * y);
        let length = dot(v, v).sqrt();
        (
            (v[0].atan2(v[1])).to_degrees(),
            (v[2] / length).clamp(-1.0, 1.0).asin().to_degrees(),
        )
    }

    /// Nachkalibrierung, mit der die Richtung unter `drag.from` unter `drag.to` erscheint.
    fn dragged(&self, c: Correction, drag: Drag, frame: Frame) -> Correction {
        let (azimuth, elevation) = self.unproject(c, drag.from, frame);
        let mut next = c;
        // Azimut und Höhe sind bei gekippter Kamera gekoppelt; wenige Schritte genügen.
        for _ in 0..20 {
            let (a, e) = self.unproject(next, drag.to, frame);
            next.azimuth_deg = wrap180(next.azimuth_deg + wrap180(azimuth - a));
            next.elevation_deg = (next.elevation_deg + elevation - e).clamp(
                -MAX_CORRECTED_ELEVATION_DEG - self.elevation_deg,
                MAX_CORRECTED_ELEVATION_DEG - self.elevation_deg,
            );
        }
        next
    }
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
    // Bildschirmachsen aus den Geräteachsen. Bei 90° ist das Gerät gegen den Uhrzeigersinn gedreht (Oberkante
    // links): oben liegt die Geräteachse +x. Entspricht Android `remapCoordinateSystem(AXIS_Y, AXIS_MINUS_X)`.
    let x = [r[0], r[3], r[6]];
    let y = [r[1], r[4], r[7]];
    let negate = |v: [f64; 3]| v.map(|c| -c);
    let (screen_right, up) = match request.screen_rotation_deg {
        0 => (x, y),
        90 => (negate(y), x),
        180 => (negate(x), negate(y)),
        270 => (y, negate(x)),
        _ => return Err(invalid("Bildschirmdrehung muss 0, 90, 180 oder 270 sein")),
    };
    let measured_elevation = forward[2].clamp(-1.0, 1.0).asin().to_degrees();
    let magnetic_deg = forward[0].atan2(forward[1]).to_degrees();
    // Waagrechtes «rechts» und dazu senkrechtes «oben» ohne Roll, im selben (magnetischen) System.
    let (sa, ca) = magnetic_deg.to_radians().sin_cos();
    let right0 = [ca, -sa, 0.0];
    let up0 = cross(right0, forward);
    let roll_deg = dot(up, right0).atan2(dot(up, up0)).to_degrees();

    let frame = request.view.as_ref().map(Frame::new).transpose()?;
    let measured = Measured {
        azimuth_deg: (magnetic_deg + request.declination_deg).rem_euclid(360.0),
        elevation_deg: measured_elevation,
        roll_deg,
    };
    let mut correction = request.correction;
    let drag_values = request.drag.iter().flat_map(|d| d.from.into_iter().chain(d.to));
    if ![correction.azimuth_deg, correction.elevation_deg]
        .into_iter()
        .chain(drag_values)
        .all(f64::is_finite)
    {
        return Err(invalid("Nachkalibrierung enthält ungültige Zahlen"));
    }
    if let (Some(drag), Some(frame)) = (request.drag, frame) {
        correction = measured.dragged(correction, drag, frame);
    }
    let probe = match (request.probe, frame) {
        (Some(p), Some(frame)) => {
            if !p.iter().all(|v| v.is_finite() && v.abs() <= 2.0) {
                return Err(invalid("Messpunkt ungültig"));
            }
            let direction = |c: Correction| {
                let (azimuth, elevation) = measured.unproject(c, p, frame);
                [azimuth.rem_euclid(360.0), elevation]
            };
            Some((direction(Correction::default()), direction(correction)))
        }
        _ => None,
    };
    // Ohne Nachkalibrierung gilt die Messung unverändert (auch senkrecht nach unten oder oben).
    let (azimuth_deg, elevation_deg, [forward, device_right, up]) = if correction == Correction::default() {
        (
            measured.azimuth_deg,
            measured.elevation_deg,
            [forward, screen_right, up],
        )
    } else {
        let axes = measured.corrected_axes(correction);
        let az = (measured.azimuth_deg + correction.azimuth_deg).rem_euclid(360.0);
        let el = axes[0][2].clamp(-1.0, 1.0).asin().to_degrees();
        (az, el, axes)
    };
    // Die Messung liegt im magnetischen System; korrigierte Achsen sind schon geografisch.
    let offset = if correction == Correction::default() {
        request.declination_deg
    } else {
        0.0
    };
    let axis = direction(azimuth_deg, elevation_deg);
    let skyline = &request.skyline;
    if skyline.len() > MAX_LINE_POINTS || skyline.iter().flatten().any(|v| !v.is_finite()) {
        return Err(invalid("Geländehorizont ungültig"));
    }
    let obstacles = &request.obstacles;
    if obstacles.len() > MAX_LINE_POINTS || obstacles.iter().flatten().any(|v| !v.is_finite()) {
        return Err(invalid("Umriss der Hindernisse ungültig"));
    }
    let is_hidden = |azimuth: f64, elevation: f64| {
        elevation < skyline_at(skyline, azimuth)
            || (!obstacles.is_empty() && elevation < skyline_at(obstacles, azimuth))
    };
    // Abbildung einer Richtung (geografischer Azimut) ins Kamerabild.
    let image = |azimuth: f64, elevation: f64| -> Option<[f64; 2]> {
        let frame = frame?;
        let d = direction(azimuth - offset, elevation);
        let z = dot(d, forward);
        (z > MIN_FORWARD).then(|| frame.to_image(dot(d, device_right) / z, dot(d, up) / z))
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

    if !obstacles.is_empty() {
        let above = |p: &[f64; 2]| p[1] > -89.0 && (skyline.is_empty() || p[1] > skyline_at(skyline, p[0]));
        lines.push(ProjectedLine {
            name: "Gebäude und Bäume".into(),
            points: obstacles
                .iter()
                .map(|p| if above(p) { image(p[0], p[1]) } else { None })
                .collect(),
            hidden: vec![false; obstacles.len()],
        });
    }

    Ok(PoseResponse {
        interface_version: INTERFACE_VERSION,
        azimuth_deg,
        elevation_deg,
        roll_deg,
        near_vertical: elevation_deg.abs() > NEAR_VERTICAL_DEG,
        correction,
        trust: request
            .quality
            .as_ref()
            .map(|q| assess(q, elevation_deg.abs() > NEAR_VERTICAL_DEG)),
        targets,
        field_of_view_deg: frame.map(|f| [2.0 * f.half.0.atan().to_degrees(), 2.0 * f.half.1.atan().to_degrees()]),
        lines,
        probe: probe.map(|(raw, corrected)| Probe { raw, corrected }),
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
