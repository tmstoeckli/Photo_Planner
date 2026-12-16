//! Schärfentiefe, Hyperfokaldistanz und Fokus-Stacking (CAL-001).
//!
//! Modell: dünne Linse, Distanzen ab der Sensorebene, Pupillenmassstab 1. Einheiten intern mm.
//! * Hyperfokaldistanz H = f²/(N·c) + f
//! * Nahpunkt Dn = s·(H − f)/(H + s − 2f), Fernpunkt Df = s·(H − f)/(H − s) für s < H, sonst ∞
//! * Fokus auf ∞: Dn = H − f
//!
//! Herleitung und Grenzfälle: ADR-0018.

use pp_core::{CoreError, CoreResult};
use serde::Serialize;

/// Wellenlänge für die Beugungsabschätzung [mm] (grün, 550 nm).
pub const WAVELENGTH_MM: f64 = 0.000_55;

/// Hyperfokaldistanz [mm] aus Brennweite f [mm], Blendenzahl N und Zerstreuungskreis c [mm].
pub fn hyperfocal_mm(f: f64, n: f64, c: f64) -> f64 {
    f * f / (n * c) + f
}

/// Nahpunkt [mm] bei Fokusdistanz `s` [mm] (`None` = Unendlich).
pub fn near_mm(f: f64, h: f64, s: Option<f64>) -> f64 {
    match s {
        None => h - f,
        Some(s) => s * (h - f) / (h + s - 2.0 * f),
    }
}

/// Fernpunkt [mm]; `None` = Unendlich.
pub fn far_mm(f: f64, h: f64, s: Option<f64>) -> Option<f64> {
    match s {
        Some(s) if s < h => Some(s * (h - f) / (h - s)),
        _ => None,
    }
}

/// Durchmesser der Airy-Scheibe (bis zum ersten Minimum) [mm]: 2,44·λ·N.
pub fn airy_disk_mm(n: f64) -> f64 {
    2.44 * WAVELENGTH_MM * n
}

/// Ergebnis der Schärfentiefe.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DepthOfField {
    /// Zerstreuungskreis [mm].
    pub coc_mm: f64,
    /// Hyperfokaldistanz [m].
    pub hyperfocal_m: f64,
    /// Fokusdistanz [m]; `None` = Unendlich.
    pub focus_m: Option<f64>,
    /// Nahpunkt [m].
    pub near_m: f64,
    /// Fernpunkt [m]; `None` = Unendlich.
    pub far_m: Option<f64>,
    /// Schärfentiefe [m]; `None` = unendlich.
    pub depth_m: Option<f64>,
    /// Schärfe vor dem Fokus [m].
    pub in_front_m: Option<f64>,
    /// Schärfe hinter dem Fokus [m]; `None` = unendlich.
    pub behind_m: Option<f64>,
    /// Abbildungsmassstab f/(s − f); 0 bei Unendlich.
    pub magnification: f64,
    /// Airy-Scheibe [µm].
    pub airy_disk_um: f64,
    /// Hinweise (Nahbereich, Beugung).
    pub notes: Vec<String>,
}

/// Schärfentiefe für Brennweite `f` [mm], Blendenzahl `n`, Zerstreuungskreis `c` [mm] und Fokus `s_m` [m].
pub fn depth_of_field(f: f64, n: f64, c: f64, s_m: Option<f64>) -> CoreResult<DepthOfField> {
    let h = hyperfocal_mm(f, n, c);
    let s = s_m.map(|v| v * 1000.0);
    if let Some(s) = s {
        if !s.is_finite() || s <= 1.05 * f {
            return Err(CoreError::ValueOutOfRange {
                field: "focusDistanceM",
                reason: "Fokusdistanz muss grösser als die Brennweite sein",
            });
        }
    }
    let near = near_mm(f, h, s);
    let far = far_mm(f, h, s);
    let magnification = s.map_or(0.0, |s| f / (s - f));
    let mut notes = Vec::new();
    if magnification > 0.1 {
        notes.push(format!(
            "Nahbereich (Abbildungsmassstab 1:{:.1}): Formeln der dünnen Linse, Pupillenmassstab und Abstand \
             Sensor–Hauptebene nicht berücksichtigt; Werte nur als Richtwert.",
            1.0 / magnification
        ));
    }
    let airy = airy_disk_mm(n);
    if airy > c {
        notes.push(format!(
            "Beugung: Die Airy-Scheibe ({:.1} µm) ist grösser als der Zerstreuungskreis ({:.1} µm); \
             bei Blende {n} wird das ganze Bild weicher.",
            airy * 1000.0,
            c * 1000.0
        ));
    }
    Ok(DepthOfField {
        coc_mm: c,
        hyperfocal_m: h / 1000.0,
        focus_m: s_m,
        near_m: near / 1000.0,
        far_m: far.map(|v| v / 1000.0),
        depth_m: far.map(|v| (v - near) / 1000.0),
        in_front_m: s.map(|s| (s - near) / 1000.0),
        behind_m: match (s, far) {
            (Some(s), Some(v)) => Some((v - s) / 1000.0),
            _ => None,
        },
        magnification,
        airy_disk_um: airy * 1000.0,
        notes,
    })
}

/// Eine Fokusposition des Stacks.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StackPosition {
    /// Fokusdistanz [m].
    pub focus_m: f64,
    /// Nahpunkt [m].
    pub near_m: f64,
    /// Fernpunkt [m]; `None` = Unendlich.
    pub far_m: Option<f64>,
}

/// Fokus-Stacking.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusStack {
    /// Positionen von nah nach fern.
    pub positions: Vec<StackPosition>,
    /// Nächster Punkt [m].
    pub near_m: f64,
    /// Fernster Punkt [m]; `None` = Unendlich.
    pub far_m: Option<f64>,
    /// Überlappung.
    pub overlap: f64,
}

/// Höchstzahl der Fokuspositionen.
pub const MAX_STACK_POSITIONS: usize = 500;

/// Fokuspositionen, deren Schärfebereiche lückenlos von `near_m` bis `far_m` (`None` = ∞) reichen.
///
/// Jede Position wird so gewählt, dass ihr Nahpunkt auf dem Fernpunkt der vorigen liegt, abzüglich
/// `overlap` × Tiefe der vorigen Position. Aus Dn(s) = d folgt s = d·(H − 2f)/(H − f − d).
/// Ist d ≥ H − f, deckt die Hyperfokaldistanz den Rest bis Unendlich.
pub fn focus_stack(f: f64, n: f64, c: f64, near_m: f64, far_m: Option<f64>, overlap: f64) -> CoreResult<FocusStack> {
    let h = hyperfocal_mm(f, n, c);
    let d0 = near_m * 1000.0;
    if d0 <= 1.1 * f {
        return Err(CoreError::ValueOutOfRange {
            field: "stackNearM",
            reason: "nächster Punkt muss deutlich weiter als die Brennweite entfernt sein",
        });
    }
    let far_target = far_m.map(|v| v * 1000.0);
    let mut positions = Vec::new();
    let mut target = d0;
    loop {
        if positions.len() >= MAX_STACK_POSITIONS {
            return Err(CoreError::ValueOutOfRange {
                field: "stackNearM",
                reason: "mehr als 500 Fokuspositionen nötig (Blende schliessen oder Bereich verkleinern)",
            });
        }
        let s = if target >= h - f {
            h
        } else {
            target * (h - 2.0 * f) / (h - f - target)
        };
        let s = if s >= h { h } else { s };
        let near = near_mm(f, h, Some(s));
        let far = far_mm(f, h, Some(s));
        positions.push(StackPosition {
            focus_m: s / 1000.0,
            near_m: near / 1000.0,
            far_m: far.map(|v| v / 1000.0),
        });
        match (far, far_target) {
            (None, _) => break,
            (Some(fr), Some(t)) if fr >= t => break,
            (Some(fr), _) => {
                let next = fr - overlap * (fr - near);
                // Fortschritt erzwingen (numerische Sicherheit).
                target = next.max(target * (1.0 + 1e-9));
            }
        }
    }
    Ok(FocusStack {
        positions,
        near_m,
        far_m,
        overlap,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hyperfocal_and_limits() {
        // 50 mm, f/8, c = 0,03 mm: H = 2500/0,24 + 50 = 10 466,67 mm.
        let h = hyperfocal_mm(50.0, 8.0, 0.03);
        assert!((h - 10_466.666_667).abs() < 1e-3);
        // Fokus auf H: Nahpunkt ≈ H/2, Fernpunkt ∞.
        let d = depth_of_field(50.0, 8.0, 0.03, Some(h / 1000.0)).expect("ok");
        assert!((d.near_m - (h * (h - 50.0) / (2.0 * h - 100.0)) / 1000.0).abs() < 1e-9);
        assert!(d.far_m.is_none());
        // Fokus 3 m: Dn = 3000·10416,67/13366,67 = 2337,91 mm; Df = 3000·10416,67/7466,67 = 4185,27 mm.
        let d = depth_of_field(50.0, 8.0, 0.03, Some(3.0)).expect("ok");
        assert!((d.near_m - 2.337_905).abs() < 1e-5, "{}", d.near_m);
        assert!((d.far_m.expect("endlich") - 4.185_268).abs() < 1e-5);
        // Unendlich: Dn = H − f.
        let d = depth_of_field(50.0, 8.0, 0.03, None).expect("ok");
        assert!((d.near_m - 10.416_667).abs() < 1e-5);
        assert!(depth_of_field(50.0, 8.0, 0.03, Some(0.05)).is_err());
    }

    #[test]
    fn stack_is_contiguous() {
        let st = focus_stack(100.0, 8.0, 0.03, 1.0, Some(20.0), 0.1).expect("ok");
        assert!(st.positions.len() > 2);
        assert!((st.positions[0].near_m - 1.0).abs() < 1e-9);
        for w in st.positions.windows(2) {
            let prev_far = w[0].far_m.expect("endlich");
            assert!(w[1].near_m <= prev_far + 1e-12);
        }
        let last = st.positions.last().expect("eine");
        assert!(last.far_m.is_none_or(|v| v >= 20.0));
        // Bis Unendlich: letzte Position = Hyperfokaldistanz.
        let st = focus_stack(24.0, 11.0, 0.029, 0.5, None, 0.0).expect("ok");
        assert!(st.positions.last().expect("eine").far_m.is_none());
    }
}
