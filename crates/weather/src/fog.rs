//! Nebelobergrenze als Schätzung aus Druckflächen (MET-001: «Temperatur bis Nebelobergrenze», ADR-0034).
//!
//! Kein Modell der Abfrage liefert die Obergrenze von Nebel oder Hochnebel direkt. Die Schätzung nimmt an, dass die
//! Nebel- oder Hochnebeldecke von unten her lückenlos so weit reicht, wie die relative Feuchte auf den Druckflächen
//! über dem Boden mindestens [`SATURATED_RH`] % beträgt. Die Obergrenze liegt dann zwischen der obersten feuchten
//! Fläche und der nächsten, trockeneren. Die Auflösung ist grob (4 bis 8 Flächen, oft mehrere hundert Meter
//! Abstand); das Ergebnis ist eine Spanne und ausdrücklich eine Schätzung.
//!
//! Voraussetzung: Das Modell liefert Druckflächen ([`crate::ModelInfo::pressure_levels`]) und im Modell sind tiefe
//! Wolken ≥ [`FOG_CLOUD_LOW`] % oder die Feuchte am Boden ≥ [`FOG_RH2M`] %. Flächen unter dem Gelände des Modells
//! (extrapoliert) zählen nicht.

use crate::{Forecast, ModelSeries, LEVELS_HPA, MODELS};
use serde::Serialize;

/// Relative Feuchte [%], ab der eine Schicht als nebel- oder wolkengesättigt gilt.
pub const SATURATED_RH: f64 = 90.0;
/// Tiefe Wolken [%], ab denen Nebel oder Hochnebel im Modell vermutet wird.
pub const FOG_CLOUD_LOW: f64 = 60.0;
/// Feuchte am Boden [%], ab der Nebel vermutet wird.
pub const FOG_RH2M: f64 = 95.0;
/// Flächen müssen mindestens so hoch [m] über dem Gelände des Modells liegen.
pub const MIN_ABOVE_GROUND_M: f64 = 30.0;

/// Ein Punkt des Temperaturprofils.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfilePoint {
    /// Beschriftung («Boden 2 m», «925 hPa»).
    pub label: String,
    /// Höhe über Meer [m].
    pub height_m: f64,
    /// Temperatur [°C].
    pub temperature_c: f64,
    /// Relative Feuchte [%].
    pub humidity_pct: Option<f64>,
}

/// Ergebnis der Schätzung.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FogStatus {
    /// Das Modell liefert keine (ausreichenden) Druckflächen: keine Angabe.
    NoData,
    /// Im Modell kein Nebel und kein Hochnebel.
    NoFog,
    /// Nebel oder Hochnebel; die Obergrenze liegt in der Spanne.
    Fog,
}

/// Nebelobergrenze eines Modells zu einem Zeitpunkt.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FogEstimate {
    /// Ergebnis.
    pub status: FogStatus,
    /// Die Obergrenze liegt mindestens hier [m ü. M.] (oberste feuchte Fläche oder Gelände).
    pub lower_m: Option<f64>,
    /// … und höchstens hier [m ü. M.] (nächste trockenere Fläche); `None` = über der obersten Fläche.
    pub upper_m: Option<f64>,
    /// Temperatur vom Boden bis zur ersten Fläche über der Obergrenze.
    pub profile: Vec<ProfilePoint>,
    /// Erklärung für die Oberfläche.
    pub note: String,
}

fn empty(status: FogStatus, note: String) -> FogEstimate {
    FogEstimate {
        status,
        lower_m: None,
        upper_m: None,
        profile: Vec::new(),
        note,
    }
}

/// Schätzt die Nebelobergrenze für `model` in der Stunde von `t`.
pub fn fog_top(forecast: &Forecast, model: &ModelSeries, t: f64) -> FogEstimate {
    let info = &MODELS[model.model];
    if !info.pressure_levels {
        return empty(
            FogStatus::NoData,
            format!(
                "{} liefert keine Druckflächen: keine Angabe zur Nebelobergrenze.",
                info.label
            ),
        );
    }
    let v = |name: &str| forecast.value(model, name, t);
    let (Some(t2m), Some(rh2m)) = (v("temperature_2m"), v("relative_humidity_2m")) else {
        return empty(
            FogStatus::NoData,
            format!("{}: ausserhalb des Prognosehorizonts.", info.label),
        );
    };
    let low = v("cloud_cover_low").unwrap_or(0.0);
    let ground = forecast.elevation_m;
    let mut levels: Vec<ProfilePoint> = LEVELS_HPA
        .iter()
        .filter_map(|l| {
            let z = v(&format!("geopotential_height_{l}hPa"))?;
            let temp = v(&format!("temperature_{l}hPa"))?;
            (z >= ground + MIN_ABOVE_GROUND_M).then(|| ProfilePoint {
                label: format!("{l} hPa"),
                height_m: z,
                temperature_c: temp,
                humidity_pct: v(&format!("relative_humidity_{l}hPa")),
            })
        })
        .collect();
    levels.sort_by(|a, b| a.height_m.total_cmp(&b.height_m));
    if levels.len() < 2 {
        return empty(
            FogStatus::NoData,
            format!(
                "{}: weniger als zwei Druckflächen über dem Gelände: keine Angabe.",
                info.label
            ),
        );
    }
    if low < FOG_CLOUD_LOW && rh2m < FOG_RH2M {
        return empty(
            FogStatus::NoFog,
            format!(
                "{}: kein Nebel oder Hochnebel erwartet (tiefe Wolken {low:.0} %, Feuchte am Boden {rh2m:.0} %).",
                info.label
            ),
        );
    }
    let ground_point = ProfilePoint {
        label: "Boden 2 m".to_owned(),
        height_m: ground,
        temperature_c: t2m,
        humidity_pct: Some(rh2m),
    };
    let mut lower = ground;
    let mut upper = None;
    let mut profile = vec![ground_point];
    for lv in levels {
        let saturated = lv.humidity_pct.is_some_and(|h| h >= SATURATED_RH);
        let height = lv.height_m;
        profile.push(lv);
        if saturated {
            lower = height;
        } else {
            upper = Some(height);
            break;
        }
    }
    let note = match upper {
        Some(u) if (lower - ground).abs() < f64::EPSILON => format!(
            "{}: Nebel oder Hochnebel nur bodennah, Obergrenze (Schätzung) unter {u:.0} m ü. M.",
            info.label
        ),
        Some(u) => format!(
            "{}: Nebelobergrenze (Schätzung aus Druckflächen) zwischen {lower:.0} und {u:.0} m ü. M.",
            info.label
        ),
        None => format!(
            "{}: Nebel oder Hochnebel reicht (Schätzung) mindestens bis {lower:.0} m ü. M.; die oberste Fläche ist noch feucht.",
            info.label
        ),
    };
    FogEstimate {
        status: FogStatus::Fog,
        lower_m: Some(lower),
        upper_m: upper,
        profile,
        note,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn forecast(model: usize, ground: f64, scalars: &[(&str, f64)], levels: &[(u32, f64, f64, f64)]) -> Forecast {
        let mut series = BTreeMap::new();
        for (k, x) in scalars {
            series.insert((*k).to_owned(), vec![Some(*x)]);
        }
        for (l, z, temp, rh) in levels {
            series.insert(format!("geopotential_height_{l}hPa"), vec![Some(*z)]);
            series.insert(format!("temperature_{l}hPa"), vec![Some(*temp)]);
            series.insert(format!("relative_humidity_{l}hPa"), vec![Some(*rh)]);
        }
        Forecast {
            latitude_deg: 46.95,
            longitude_deg: 7.45,
            elevation_m: ground,
            times: vec![0.0],
            models: vec![ModelSeries {
                model,
                series,
                run_init: None,
                resolution_s: None,
                update_interval_s: None,
                horizon_end: Some(0.0),
            }],
        }
    }

    const ECMWF: usize = 2;

    #[test]
    fn the_top_lies_between_the_last_wet_level_and_the_next_dry_one() {
        // Gelände 511 m; 1000 hPa (110 m) liegt unter dem Boden und zählt nicht.
        let f = forecast(
            ECMWF,
            511.0,
            &[
                ("temperature_2m", 2.0),
                ("relative_humidity_2m", 98.0),
                ("cloud_cover_low", 100.0),
            ],
            &[
                (1000, 110.0, 9.0, 80.0),
                (925, 760.0, 3.0, 96.0),
                (850, 1480.0, 6.0, 40.0),
                (700, 3050.0, -4.0, 30.0),
            ],
        );
        let e = fog_top(&f, &f.models[0], 0.0);
        assert_eq!(e.status, FogStatus::Fog);
        assert_eq!((e.lower_m, e.upper_m), (Some(760.0), Some(1480.0)));
        assert_eq!(e.profile.len(), 3); // Boden, 925, 850
        assert_eq!(e.profile[0].label, "Boden 2 m");
        assert!(e.note.contains("zwischen 760 und 1480"));
    }

    #[test]
    fn fog_only_near_the_ground_when_the_first_level_is_dry() {
        let f = forecast(
            ECMWF,
            511.0,
            &[
                ("temperature_2m", 0.5),
                ("relative_humidity_2m", 97.0),
                ("cloud_cover_low", 10.0),
            ],
            &[(925, 760.0, 3.0, 55.0), (850, 1480.0, 6.0, 40.0)],
        );
        let e = fog_top(&f, &f.models[0], 0.0);
        assert_eq!((e.lower_m, e.upper_m), (Some(511.0), Some(760.0)));
        assert!(e.note.contains("bodennah"));
    }

    #[test]
    fn a_fully_wet_column_has_no_upper_bound() {
        let f = forecast(
            ECMWF,
            511.0,
            &[
                ("temperature_2m", 0.5),
                ("relative_humidity_2m", 97.0),
                ("cloud_cover_low", 100.0),
            ],
            &[(925, 760.0, 3.0, 95.0), (850, 1480.0, 6.0, 92.0)],
        );
        let e = fog_top(&f, &f.models[0], 0.0);
        assert_eq!((e.lower_m, e.upper_m), (Some(1480.0), None));
        assert!(e.note.contains("mindestens bis 1480"));
    }

    #[test]
    fn clear_air_gives_no_fog_and_icon_gives_no_data() {
        let f = forecast(
            ECMWF,
            511.0,
            &[
                ("temperature_2m", 5.0),
                ("relative_humidity_2m", 60.0),
                ("cloud_cover_low", 5.0),
            ],
            &[(925, 760.0, 3.0, 95.0), (850, 1480.0, 6.0, 92.0)],
        );
        assert_eq!(fog_top(&f, &f.models[0], 0.0).status, FogStatus::NoFog);
        let icon = forecast(
            0,
            511.0,
            &[("temperature_2m", 5.0), ("relative_humidity_2m", 99.0)],
            &[],
        );
        let e = fog_top(&icon, &icon.models[0], 0.0);
        assert_eq!(e.status, FogStatus::NoData);
        assert!(e.note.contains("keine Druckflächen"));
    }

    #[test]
    fn levels_below_the_terrain_are_not_used() {
        // Nur eine Fläche über dem Boden: keine Angabe statt einer Scheingenauigkeit.
        let f = forecast(
            ECMWF,
            1500.0,
            &[
                ("temperature_2m", 0.0),
                ("relative_humidity_2m", 99.0),
                ("cloud_cover_low", 100.0),
            ],
            &[
                (1000, 110.0, 9.0, 80.0),
                (925, 760.0, 3.0, 96.0),
                (850, 1480.0, 6.0, 90.0),
                (700, 3050.0, -4.0, 30.0),
            ],
        );
        let e = fog_top(&f, &f.models[0], 0.0);
        assert_eq!(e.status, FogStatus::NoData);
        assert!(e.note.contains("weniger als zwei Druckflächen"));
    }
}
