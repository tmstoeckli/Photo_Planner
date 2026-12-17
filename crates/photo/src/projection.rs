//! Projektion einer Richtung (Azimut/Elevation) in das Bildfeld einer ausgerichteten Kamera.
//!
//! Konventionen:
//! * Azimut von Nord im Uhrzeigersinn, Elevation über dem lokalen Horizont (ENU).
//! * Bildkoordinaten in mm auf dem aktiven Aufnahmefenster, Ursprung in der Bildmitte,
//!   `x` nach rechts, `y` nach oben (wie im Sucher gesehen).
//! * Lochkamera; hat das Aufnahmefenster eine Verzeichnung ([`ActiveFrame::distortion`], VIS-002), wird der
//!   Bildpunkt danach radial verschoben (Brown-Conrady, [`crate::distortion`]). `unproject` rechnet zurück.
//! * **Roll positiv** = Kamera im Uhrzeigersinn gedreht, von hinten durch den Sucher gesehen
//!   (rechte Bildseite sinkt). Der Horizont erscheint im Bild dann gegen den Uhrzeigersinn geneigt.

use crate::camera::ActiveFrame;
use pp_core::units::Angle;
use serde::{Deserialize, Serialize};

/// Ausrichtung der Kamera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraPointing {
    /// Azimut der optischen Achse.
    pub azimuth: Angle,
    /// Elevation der optischen Achse.
    pub elevation: Angle,
    /// Roll um die optische Achse.
    pub roll: Angle,
}

/// Lage einer Richtung im Bild.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImagePoint {
    /// Horizontal [mm] ab Bildmitte, rechts positiv.
    pub x_mm: f64,
    /// Vertikal [mm] ab Bildmitte, oben positiv.
    pub y_mm: f64,
    /// Normiert: −1 = linker Rand, +1 = rechter Rand.
    pub u: f64,
    /// Normiert: −1 = unterer Rand, +1 = oberer Rand.
    pub v: f64,
    /// `true`, wenn die Richtung innerhalb des Aufnahmefensters liegt.
    pub in_frame: bool,
}

type V3 = [f64; 3];

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Einheitsvektor in ENU für Azimut/Elevation.
fn direction(azimuth: Angle, elevation: Angle) -> V3 {
    let (sa, ca) = azimuth.radians().sin_cos();
    let (se, ce) = elevation.radians().sin_cos();
    [sa * ce, ca * ce, se]
}

impl CameraPointing {
    /// Achsen der Kamera in ENU: (vorne, rechts, oben).
    fn axes(&self) -> (V3, V3, V3) {
        let forward = direction(self.azimuth, self.elevation);
        let (sa, ca) = self.azimuth.radians().sin_cos();
        let (se, ce) = self.elevation.radians().sin_cos();
        let right = [ca, -sa, 0.0];
        // up = right × forward
        let up = [-sa * se, -ca * se, ce];
        let (sr, cr) = self.roll.radians().sin_cos();
        let right_r = [
            right[0] * cr - up[0] * sr,
            right[1] * cr - up[1] * sr,
            right[2] * cr - up[2] * sr,
        ];
        let up_r = [
            up[0] * cr + right[0] * sr,
            up[1] * cr + right[1] * sr,
            up[2] * cr + right[2] * sr,
        ];
        (forward, right_r, up_r)
    }

    /// Projiziert eine Richtung in das Bild. `None`, wenn die Richtung hinter der Kamera liegt.
    pub fn project(&self, frame: &ActiveFrame, azimuth: Angle, elevation: Angle) -> Option<ImagePoint> {
        let d = direction(azimuth, elevation);
        let (forward, right, up) = self.axes();
        let z = dot(d, forward);
        if z <= 1e-12 {
            return None;
        }
        let (x_mm, y_mm) = frame.distort(
            frame.focal_length_mm * dot(d, right) / z,
            frame.focal_length_mm * dot(d, up) / z,
        );
        let u = x_mm / (frame.width_mm / 2.0);
        let v = y_mm / (frame.height_mm / 2.0);
        Some(ImagePoint {
            x_mm,
            y_mm,
            u,
            v,
            in_frame: u.abs() <= 1.0 && v.abs() <= 1.0,
        })
    }
}

impl CameraPointing {
    /// Richtung (Azimut, Elevation) zum Bildpunkt (`x_mm`, `y_mm`); Umkehrung von [`CameraPointing::project`].
    pub fn unproject(&self, frame: &ActiveFrame, x_mm: f64, y_mm: f64) -> (Angle, Angle) {
        let (forward, right, up) = self.axes();
        let f = frame.focal_length_mm;
        let (x_mm, y_mm) = frame.undistort(x_mm, y_mm);
        let d: V3 = std::array::from_fn(|i| f * forward[i] + x_mm * right[i] + y_mm * up[i]);
        let n = dot(d, d).sqrt();
        let (e, nn, z) = (d[0] / n, d[1] / n, d[2] / n);
        (
            Angle::from_degrees(e.atan2(nn).to_degrees().rem_euclid(360.0)),
            Angle::from_degrees(z.clamp(-1.0, 1.0).asin().to_degrees()),
        )
    }
}

/// Ausrichtung (Roll bleibt), bei der die Richtung (`azimuth`, `elevation`) im Bild bei (`x_mm`, `y_mm`) liegt
/// (VIS-007, «Ziel auf Bildpunkt legen»). Newton-Verfahren auf die Lage im Bild; `None`, wenn es nicht auf
/// 10⁻⁹ mm konvergiert oder die Achse steiler als ±89° stünde.
pub fn aim_for_image_point(
    frame: &ActiveFrame,
    roll: Angle,
    azimuth: Angle,
    elevation: Angle,
    x_mm: f64,
    y_mm: f64,
) -> Option<CameraPointing> {
    let at = |a: f64, e: f64| CameraPointing {
        azimuth: Angle::from_degrees(a),
        elevation: Angle::from_degrees(e),
        roll,
    };
    let err = |a: f64, e: f64| -> Option<(f64, f64)> {
        let p = at(a, e).project(frame, azimuth, elevation)?;
        Some((p.x_mm - x_mm, p.y_mm - y_mm))
    };
    let (mut a, mut e) = (azimuth.degrees(), elevation.degrees().clamp(-89.0, 89.0));
    const H: f64 = 1e-5;
    for _ in 0..50 {
        let (fx, fy) = err(a, e)?;
        if fx.hypot(fy) < 1e-9 {
            return (e.abs() <= 89.0).then(|| at(a.rem_euclid(360.0), e));
        }
        let (ax, ay) = err(a + H, e)?;
        let (ex, ey) = err(a, e + H)?;
        let (j11, j21, j12, j22) = ((ax - fx) / H, (ay - fy) / H, (ex - fx) / H, (ey - fy) / H);
        let det = j11 * j22 - j12 * j21;
        if det.abs() < 1e-12 {
            return None;
        }
        let da = (j22 * fx - j12 * fy) / det;
        let de = (-j21 * fx + j11 * fy) / det;
        // Schritt begrenzen (stabil auch weit vom Ziel)
        let s = (20.0 / da.hypot(de)).min(1.0);
        a -= s * da;
        e = (e - s * de).clamp(-89.5, 89.5);
    }
    None
}

/// Grösse eines Objekts mit Winkeldurchmesser `diameter` auf dem Sensor (in Bildmitte, Lochkamera) [mm].
/// Eine Verzeichnung ändert den Massstab in der Bildmitte nicht (Steigung 1); am Rand weicht die Grösse um
/// höchstens den Anteil der Verzeichnung ab.
pub fn image_size_mm(frame: &ActiveFrame, diameter: Angle) -> f64 {
    2.0 * frame.focal_length_mm * (diameter.radians() / 2.0).tan()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> ActiveFrame {
        ActiveFrame {
            width_mm: 36.0,
            height_mm: 24.0,
            focal_length_mm: 600.0,
            distortion: None,
        }
    }

    fn pointing(az: f64, el: f64, roll: f64) -> CameraPointing {
        CameraPointing {
            azimuth: Angle::from_degrees(az),
            elevation: Angle::from_degrees(el),
            roll: Angle::from_degrees(roll),
        }
    }

    #[test]
    fn optical_axis_maps_to_center() {
        let p = pointing(123.0, 4.0, 17.0);
        let ip = p
            .project(&frame(), Angle::from_degrees(123.0), Angle::from_degrees(4.0))
            .expect("vor der Kamera");
        assert!(ip.x_mm.abs() < 1e-9 && ip.y_mm.abs() < 1e-9);
        assert!(ip.in_frame);
    }

    #[test]
    fn half_fov_lands_on_frame_edge() {
        // Rechte Bildkante bei halbem horizontalem Bildwinkel (Horizont, ohne Roll).
        let half_h = (18.0_f64 / 600.0).atan().to_degrees();
        let ip = pointing(90.0, 0.0, 0.0)
            .project(&frame(), Angle::from_degrees(90.0 + half_h), Angle::from_degrees(0.0))
            .expect("vor der Kamera");
        assert!((ip.u - 1.0).abs() < 1e-9, "u = {}", ip.u);
        assert!(ip.v.abs() < 1e-12);
    }

    #[test]
    fn positive_roll_lowers_right_side() {
        // Kamera 90° im Uhrzeigersinn gerollt: die Kameraoberseite zeigt nach rechts in der Welt,
        // ein Punkt *über* der Achse erscheint daher am linken Bildrand.
        let ip = pointing(0.0, 0.0, 90.0)
            .project(&frame(), Angle::from_degrees(0.0), Angle::from_degrees(0.5))
            .expect("vor der Kamera");
        assert!(ip.x_mm < 0.0 && ip.y_mm.abs() < 1e-9, "{ip:?}");
    }

    #[test]
    fn behind_camera_is_none() {
        assert!(pointing(0.0, 0.0, 0.0)
            .project(&frame(), Angle::from_degrees(180.0), Angle::from_degrees(0.0))
            .is_none());
    }

    #[test]
    fn moon_size_on_sensor() {
        // Mond 0,5° bei 600 mm ≈ 5,24 mm auf dem Sensor.
        let s = image_size_mm(&frame(), Angle::from_degrees(0.5));
        assert!((s - 5.236).abs() < 0.001, "{s}");
    }
}
