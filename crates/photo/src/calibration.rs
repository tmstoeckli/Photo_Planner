//! Foto-Kalibrierung (VIS-005, P5 Etappe 1, ADR-0037): Aus mindestens drei Landmarken, deren Lage im Foto und deren
//! Richtung vom Standort bekannt sind, werden Blickrichtung (Azimut, Elevation, Roll) und auf Wunsch die Brennweite
//! bestimmt. Die Abweichung jedes Punkts wird in Pixeln und Grad ausgewiesen.
//!
//! Das Verfahren ist eine Ausgleichung nach kleinsten Quadraten der Bildabweichungen (Levenberg–Marquardt mit
//! numerischer Jacobi-Matrix) auf dem Kameramodell von [`crate::projection`], also mit derselben Verzeichnung wie der
//! Sucher. Der Kern kennt keine Geodäsie: Die Richtungen (Azimut, scheinbarer Höhenwinkel) liefert der Aufrufer, in
//! der App mit `pp_viewfinder::direction_to` und dem gewählten Refraktionsmodell.

use crate::camera::ActiveFrame;
use crate::projection::CameraPointing;
use pp_core::units::Angle;
use serde::{Deserialize, Serialize};

/// Kleinste Zahl Landmarken (nicht auf einer Geraden im Bild).
pub const MIN_LANDMARKS: usize = 3;
/// Schwelle der Geradheit: Verhältnis der Standardabweichungen quer und längs zur Punktewolke im Bild.
const COLLINEAR_RATIO: f64 = 0.02;
/// Anzahl Iterationen je Start.
const MAX_ITERATIONS: usize = 200;
/// Startwerte für den Roll [°]; der beste Ausgang zählt.
const ROLL_STARTS: [f64; 7] = [0.0, 8.0, -8.0, 30.0, -30.0, 90.0, -90.0];

/// Fehler der Kalibrierung.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum CalibrationError {
    /// Weniger als drei Landmarken.
    #[error("Für die Kalibrierung braucht es mindestens {MIN_LANDMARKS} Landmarken (angegeben: {0})")]
    TooFewPoints(usize),
    /// Die Landmarken liegen im Bild (fast) auf einer Geraden.
    #[error("Die Landmarken liegen im Foto fast auf einer Geraden; Punkte über das Bild verteilen (mindestens einer deutlich daneben)")]
    Collinear,
    /// Ungültige Angabe (Bildgrösse, Brennweite, nicht endliche Zahl).
    #[error("Ungültige Angabe für die Kalibrierung: {0}")]
    Invalid(String),
    /// Die Ausgleichung hat kein Ergebnis geliefert (Landmarken hinter der Kamera, widersprüchliche Punkte).
    #[error("Die Kalibrierung ist nicht gelungen: die Zuordnung der Landmarken passt nicht zusammen")]
    NotConverged,
}

impl CalibrationError {
    /// Stabiler Fehlercode (siehe `docs/fehlercodes.md`).
    pub fn code(&self) -> &'static str {
        match self {
            CalibrationError::TooFewPoints(_) => "E_CALIBRATION_POINTS",
            CalibrationError::Collinear => "E_CALIBRATION_COLLINEAR",
            CalibrationError::Invalid(_) => "E_CALIBRATION_INPUT",
            CalibrationError::NotConverged => "E_CALIBRATION_FAILED",
        }
    }
}

/// Eine Landmarke: Lage im Foto und Richtung vom Standort.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LandmarkObservation {
    /// Name der Landmarke.
    pub label: String,
    /// Horizontale Lage im Foto [px] ab dem linken Rand.
    pub u_px: f64,
    /// Vertikale Lage im Foto [px] ab dem oberen Rand.
    pub v_px: f64,
    /// Azimut der Landmarke vom Standort [°].
    pub azimuth_deg: f64,
    /// Scheinbarer Höhenwinkel der Landmarke vom Standort [°].
    pub elevation_deg: f64,
}

/// Abweichung einer Landmarke nach der Ausgleichung.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LandmarkResidual {
    /// Name der Landmarke.
    pub label: String,
    /// Berechnete minus gemessene Lage, horizontal [px].
    pub dx_px: f64,
    /// Berechnete minus gemessene Lage, vertikal [px] (nach unten positiv wie im Foto).
    pub dy_px: f64,
    /// Länge der Abweichung [px].
    pub error_px: f64,
    /// Länge der Abweichung als Winkel [°].
    pub error_deg: f64,
    /// Berechnete Lage im Foto [px] (horizontal).
    pub predicted_u_px: f64,
    /// Berechnete Lage im Foto [px] (vertikal).
    pub predicted_v_px: f64,
}

/// Ergebnis der Kalibrierung.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalibrationFit {
    /// Azimut der optischen Achse [°].
    pub azimuth_deg: f64,
    /// Elevation der optischen Achse [°].
    pub elevation_deg: f64,
    /// Roll um die optische Achse [°].
    pub roll_deg: f64,
    /// Verwendete bzw. bestimmte Brennweite [mm].
    pub focal_length_mm: f64,
    /// `true`, wenn die Brennweite mitbestimmt wurde.
    pub focal_fitted: bool,
    /// Abweichung je Landmarke.
    pub residuals: Vec<LandmarkResidual>,
    /// Quadratischer Mittelwert der Abweichungen [px].
    pub rms_px: f64,
    /// Quadratischer Mittelwert der Abweichungen [°].
    pub rms_deg: f64,
    /// Grösste Abweichung [px].
    pub max_px: f64,
    /// Überbestimmung: 2 × Landmarken − Unbekannte. Bei 0 passt jede Lösung genau und der Fehler sagt nichts.
    pub degrees_of_freedom: u32,
    /// Bildwinkel je Pixel in Bildmitte [°/px].
    pub deg_per_px: f64,
    /// Hinweise (deutsch).
    pub notes: Vec<String>,
}

struct Model<'a> {
    frame: ActiveFrame,
    width_px: f64,
    points: &'a [LandmarkObservation],
    /// Messwerte in mm ab Bildmitte (x rechts, y oben).
    measured_mm: Vec<(f64, f64)>,
    fit_focal: bool,
}

impl Model<'_> {
    fn mm_per_px(&self) -> f64 {
        self.frame.width_mm / self.width_px
    }

    fn unknowns(&self) -> usize {
        if self.fit_focal {
            4
        } else {
            3
        }
    }

    /// Berechnete Lage in mm für die Parameter (Azimut, Elevation, Roll [°], optional Brennweite [mm]).
    fn predict(&self, p: &[f64], i: usize) -> Option<(f64, f64)> {
        let mut frame = self.frame;
        if self.fit_focal {
            frame.focal_length_mm = p[3];
        }
        let pointing = CameraPointing {
            azimuth: Angle::from_degrees(p[0]),
            elevation: Angle::from_degrees(p[1]),
            roll: Angle::from_degrees(p[2]),
        };
        let lm = &self.points[i];
        pointing
            .project(
                &frame,
                Angle::from_degrees(lm.azimuth_deg),
                Angle::from_degrees(lm.elevation_deg),
            )
            .map(|ip| (ip.x_mm, ip.y_mm))
    }

    /// Abweichungen in Pixeln (berechnet − gemessen), x und y je Punkt.
    fn residuals(&self, p: &[f64]) -> Vec<f64> {
        let s = self.mm_per_px();
        let mut r = Vec::with_capacity(self.points.len() * 2);
        for i in 0..self.points.len() {
            match self.predict(p, i) {
                Some((x, y)) => {
                    r.push((x - self.measured_mm[i].0) / s);
                    r.push((y - self.measured_mm[i].1) / s);
                }
                // Hinter der Kamera: hohe Strafe, damit die Suche die Richtung verlässt.
                None => {
                    r.push(1.0e4);
                    r.push(1.0e4);
                }
            }
        }
        r
    }

    fn cost(r: &[f64]) -> f64 {
        r.iter().map(|v| v * v).sum()
    }

    fn jacobian(&self, p: &[f64], r0: &[f64]) -> Vec<Vec<f64>> {
        let n = p.len();
        let mut cols = Vec::with_capacity(n);
        for k in 0..n {
            let h = if k < 3 { 1.0e-5 } else { 1.0e-6 * p[k].abs().max(1.0) };
            let mut q = p.to_vec();
            q[k] += h;
            let r1 = self.residuals(&q);
            cols.push(r1.iter().zip(r0).map(|(a, b)| (a - b) / h).collect());
        }
        cols
    }

    /// Levenberg–Marquardt ab dem Startwert; liefert Parameter und Kosten.
    fn solve(&self, start: Vec<f64>) -> (Vec<f64>, f64) {
        let mut p = start;
        let mut r = self.residuals(&p);
        let mut cost = Self::cost(&r);
        let mut lambda = 1.0e-3;
        for _ in 0..MAX_ITERATIONS {
            let j = self.jacobian(&p, &r);
            let n = p.len();
            let mut a = vec![vec![0.0; n]; n];
            let mut g = vec![0.0; n];
            for x in 0..n {
                for y in 0..n {
                    a[x][y] = j[x].iter().zip(&j[y]).map(|(u, v)| u * v).sum();
                }
                g[x] = -j[x].iter().zip(&r).map(|(u, v)| u * v).sum::<f64>();
            }
            let mut improved = false;
            for _ in 0..12 {
                let mut m = a.clone();
                for (k, row) in m.iter_mut().enumerate() {
                    row[k] += lambda * a[k][k].max(1.0e-9);
                }
                let Some(step) = solve_linear(&m, &g) else {
                    lambda *= 10.0;
                    continue;
                };
                let q: Vec<f64> = p.iter().zip(&step).map(|(a, b)| a + b).collect();
                let rq = self.residuals(&q);
                let cq = Self::cost(&rq);
                if cq.is_finite() && cq < cost {
                    let change = step.iter().map(|v| v.abs()).fold(0.0, f64::max);
                    p = q;
                    r = rq;
                    cost = cq;
                    lambda = (lambda / 5.0).max(1.0e-12);
                    improved = true;
                    if change < 1.0e-10 {
                        return (p, cost);
                    }
                    break;
                }
                lambda *= 8.0;
            }
            if !improved {
                break;
            }
        }
        (p, cost)
    }
}

/// Löst `m · x = b` durch Gauss-Elimination mit Spaltenwahl; `None` bei (fast) singulärer Matrix.
fn solve_linear(m: &[Vec<f64>], b: &[f64]) -> Option<Vec<f64>> {
    let n = b.len();
    let mut a: Vec<Vec<f64>> = m
        .iter()
        .zip(b)
        .map(|(row, v)| row.iter().copied().chain([*v]).collect())
        .collect();
    for c in 0..n {
        let piv = (c..n).max_by(|&x, &y| a[x][c].abs().total_cmp(&a[y][c].abs()))?;
        if a[piv][c].abs() < 1.0e-14 {
            return None;
        }
        a.swap(c, piv);
        for r in c + 1..n {
            let f = a[r][c] / a[c][c];
            for k in c..=n {
                a[r][k] -= f * a[c][k];
            }
        }
    }
    let mut x = vec![0.0; n];
    for c in (0..n).rev() {
        let s: f64 = (c + 1..n).map(|k| a[c][k] * x[k]).sum();
        x[c] = (a[c][n] - s) / a[c][c];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

/// Mittelwert von Winkeln [°] auf dem Kreis.
fn circular_mean_deg(values: impl Iterator<Item = f64>) -> f64 {
    let (s, c) = values.fold((0.0, 0.0), |(s, c), v| {
        (s + v.to_radians().sin(), c + v.to_radians().cos())
    });
    s.atan2(c).to_degrees().rem_euclid(360.0)
}

/// Verhältnis der Standardabweichungen quer zu längs der Punktewolke (0 = auf einer Geraden).
fn spread_ratio(points: &[(f64, f64)]) -> f64 {
    let n = points.len() as f64;
    let (mx, my) = points.iter().fold((0.0, 0.0), |(a, b), p| (a + p.0, b + p.1));
    let (mx, my) = (mx / n, my / n);
    let (mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0);
    for p in points {
        let (dx, dy) = (p.0 - mx, p.1 - my);
        sxx += dx * dx;
        syy += dy * dy;
        sxy += dx * dy;
    }
    let tr = sxx + syy;
    let det = sxx * syy - sxy * sxy;
    let disc = (tr * tr / 4.0 - det).max(0.0).sqrt();
    let (l1, l2) = (tr / 2.0 + disc, (tr / 2.0 - disc).max(0.0));
    if l1 <= 0.0 {
        0.0
    } else {
        (l2 / l1).sqrt()
    }
}

/// Bestimmt Blickrichtung (und auf Wunsch die Brennweite) aus den Landmarken.
///
/// `frame` ist das aktive Aufnahmefenster des Fotos (Breite, Höhe, Brennweite, Verzeichnung); das Foto füllt es
/// ganz, `width_px × height_px` ist die Grösse des Fotos. Mit `fit_focal_length` wird die Brennweite mitbestimmt
/// (dann bleibt bei drei Punkten nur noch eine zweifache Überbestimmung).
pub fn calibrate(
    frame: &ActiveFrame,
    width_px: u32,
    height_px: u32,
    landmarks: &[LandmarkObservation],
    fit_focal_length: bool,
) -> Result<CalibrationFit, CalibrationError> {
    if landmarks.len() < MIN_LANDMARKS {
        return Err(CalibrationError::TooFewPoints(landmarks.len()));
    }
    if width_px == 0 || height_px == 0 {
        return Err(CalibrationError::Invalid("Bildgrösse in Pixeln".into()));
    }
    let finite = |v: f64| v.is_finite();
    if !(finite(frame.width_mm) && finite(frame.height_mm) && finite(frame.focal_length_mm))
        || frame.width_mm <= 0.0
        || frame.height_mm <= 0.0
        || frame.focal_length_mm <= 0.0
    {
        return Err(CalibrationError::Invalid(
            "Aufnahmefenster und Brennweite müssen positiv sein".into(),
        ));
    }
    for lm in landmarks {
        if ![lm.u_px, lm.v_px, lm.azimuth_deg, lm.elevation_deg]
            .iter()
            .all(|v| v.is_finite())
        {
            return Err(CalibrationError::Invalid(format!(
                "Landmarke «{}»: Zahl ungültig",
                lm.label
            )));
        }
    }
    let (w, h) = (f64::from(width_px), f64::from(height_px));
    let measured_mm: Vec<(f64, f64)> = landmarks
        .iter()
        .map(|lm| {
            (
                (lm.u_px - w / 2.0) * frame.width_mm / w,
                (h / 2.0 - lm.v_px) * frame.height_mm / h,
            )
        })
        .collect();
    if spread_ratio(&measured_mm) < COLLINEAR_RATIO {
        return Err(CalibrationError::Collinear);
    }
    let model = Model {
        frame: *frame,
        width_px: w,
        points: landmarks,
        measured_mm,
        fit_focal: fit_focal_length,
    };

    // Startwert: Richtung der Landmarken, um ihre Lage im Bild verschoben.
    let f0 = frame.focal_length_mm;
    let az0 = circular_mean_deg(landmarks.iter().zip(&model.measured_mm).map(|(lm, m)| {
        let el = lm.elevation_deg.to_radians().cos().max(0.2);
        lm.azimuth_deg - (m.0 / f0).atan().to_degrees() / el
    }));
    let el0 = (landmarks
        .iter()
        .zip(&model.measured_mm)
        .map(|(lm, m)| lm.elevation_deg - (m.1 / f0).atan().to_degrees())
        .sum::<f64>()
        / landmarks.len() as f64)
        .clamp(-85.0, 85.0);

    let mut best: Option<(Vec<f64>, f64)> = None;
    for roll in ROLL_STARTS {
        let mut start = vec![az0, el0, roll];
        if fit_focal_length {
            start.push(f0);
        }
        let (p, c) = model.solve(start);
        if c.is_finite() && best.as_ref().is_none_or(|(_, bc)| c < *bc) {
            best = Some((p, c));
        }
    }
    let (p, cost) = best.ok_or(CalibrationError::NotConverged)?;
    if cost >= 1.0e3 * landmarks.len() as f64 * w.max(h) {
        return Err(CalibrationError::NotConverged);
    }
    if fit_focal_length && !(p[3].is_finite() && p[3] > 0.0) {
        return Err(CalibrationError::NotConverged);
    }

    let focal = if fit_focal_length { p[3] } else { f0 };
    let s = model.mm_per_px();
    let mut residuals = Vec::with_capacity(landmarks.len());
    for (i, lm) in landmarks.iter().enumerate() {
        let (x, y) = model.predict(&p, i).ok_or(CalibrationError::NotConverged)?;
        let (mx, my) = model.measured_mm[i];
        let (dx_px, dy_px) = ((x - mx) / s, -(y - my) / s);
        let error_px = dx_px.hypot(dy_px);
        residuals.push(LandmarkResidual {
            label: lm.label.clone(),
            dx_px,
            dy_px,
            error_px,
            error_deg: (error_px * s / focal).atan().to_degrees(),
            predicted_u_px: x / s + w / 2.0,
            predicted_v_px: h / 2.0 - y / s,
        });
    }
    let n = residuals.len() as f64;
    let rms_px = (residuals.iter().map(|r| r.error_px * r.error_px).sum::<f64>() / n).sqrt();
    let rms_deg = (residuals.iter().map(|r| r.error_deg * r.error_deg).sum::<f64>() / n).sqrt();
    let max_px = residuals.iter().map(|r| r.error_px).fold(0.0, f64::max);
    let dof = (2 * landmarks.len() - model.unknowns()) as u32;
    let deg_per_px = (s / focal).atan().to_degrees();

    let mut notes = Vec::new();
    if landmarks.len() == MIN_LANDMARKS {
        notes.push(
            "Mit drei Landmarken ist die Ausrichtung nur knapp überbestimmt; ein weiterer Punkt macht den Fehler aussagekräftiger."
                .to_string(),
        );
    }
    let extent = {
        let xs = model.measured_mm.iter().map(|m| m.0);
        let (lo, hi) = xs.fold((f64::MAX, f64::MIN), |(l, hh), v| (l.min(v), hh.max(v)));
        (hi - lo) / frame.width_mm
    };
    if extent < 0.25 {
        notes.push(
            "Die Landmarken liegen eng beieinander (weniger als ein Viertel der Bildbreite); die Roll-Ausrichtung ist dann unsicher."
                .to_string(),
        );
    }
    if fit_focal_length {
        notes.push(format!(
            "Die Brennweite wurde mitbestimmt ({focal:.1} mm statt {f0:.1} mm); sie hängt von der Lage der Punkte ab und gilt nur für dieses Foto."
        ));
    }
    if rms_px > 0.02 * w.max(h) {
        notes.push(
            "Die Abweichung ist gross (über 2 % der längeren Bildseite): Landmarken, Standort oder Brennweite prüfen."
                .to_string(),
        );
    }
    Ok(CalibrationFit {
        azimuth_deg: p[0].rem_euclid(360.0),
        elevation_deg: p[1],
        roll_deg: normalize_roll(p[2]),
        focal_length_mm: focal,
        focal_fitted: fit_focal_length,
        residuals,
        rms_px,
        rms_deg,
        max_px,
        degrees_of_freedom: dof,
        deg_per_px,
        notes,
    })
}

/// Roll in (−180°, 180°].
fn normalize_roll(deg: f64) -> f64 {
    let r = deg.rem_euclid(360.0);
    if r > 180.0 {
        r - 360.0
    } else {
        r
    }
}
