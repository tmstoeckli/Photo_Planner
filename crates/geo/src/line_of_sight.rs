//! Sichtlinie zwischen Kamera und Ziel (TER-002, Referenzfall 4).
//!
//! Verfahren (Konzept §6):
//! 1. Kamera- und Zielpunkt in ECEF (WGS84) umrechnen; die Sehne dazwischen ist der Lichtweg
//!    ohne Refraktion. Die Erdkrümmung steckt damit exakt in der Geometrie.
//! 2. Die Sehne in gleichen Abständen abtasten (Standard: halbe DEM-Rasterweite) und jeden
//!    Abtastpunkt entlang der Ellipsoidnormalen auf Breite/Länge/Höhe abbilden.
//! 3. Refraktion: Der Lichtstrahl ist ein Kreisbogen mit Krümmung k/R. Er liegt bei Abstand s
//!    um k·s·(D−s)/(2R) über der Sehne (D = Gesamtlänge, R = mittlerer Krümmungsradius).
//! 4. Freiheit (Clearance) = Strahlhöhe − Geländehöhe. Negative Freiheit an einem inneren Punkt
//!    bedeutet Abschattung. Die Endpunkte selbst werden nicht geprüft.
//! 5. **Zielzone:** Punkte näher als `target_zone_m` am Ziel zählen nicht als Abschattung. Ein Ziel
//!    auf der Geländeoberfläche (z. B. ein Gipfel) liegt im Rastermodell oft knapp unter seinen
//!    Nachbarzellen; ohne Zone wäre es sich selbst im Weg. Standard: zwei Rasterweiten.

use crate::dem::ElevationModel;
use crate::IMPLEMENTATION_VERSION;
use pp_core::atmosphere::RefractionModel;
use pp_core::coords::ecef::{ecef_to_geodetic, geodetic_to_ecef};
use pp_core::coords::ellipsoid::WGS84;
use pp_core::coords::enu::ecef_delta_to_enu;
use pp_core::coords::GeodeticPosition;
use pp_core::geoid::{geoid_offset_m, is_transformed};
use pp_core::provenance::{
    units_map, CalculationResult, MethodInfo, Uncertainty, Warning, WarningCode, CALCULATION_RESULT_SCHEMA_VERSION,
};
use pp_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

/// Höchstzahl Abtastpunkte; bei längeren Strecken wird die Schrittweite vergrössert.
pub const MAX_SAMPLES: usize = 50_000;

/// Üblicher Refraktionskoeffizient (Gauss) für terrestrische Visuren.
pub const STANDARD_REFRACTION_COEFFICIENT: f64 = 0.13;

/// Einstellungen der Sichtlinienanalyse.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineOfSightSettings {
    /// Refraktionskoeffizient k (0 = ohne Refraktion, 0,13 = Standard). Zulässig −0,5 … 1.
    pub refraction_coefficient: f64,
    /// Abtastabstand [m]. `None` = halbe Rasterweite des Höhenmodells.
    pub sample_spacing_m: Option<f64>,
    /// Zielzone [m]: so nah am Ziel wird Gelände nicht als Hindernis gewertet.
    /// `None` = zwei Rasterweiten des Höhenmodells.
    #[serde(default)]
    pub target_zone_m: Option<f64>,
}

impl Default for LineOfSightSettings {
    fn default() -> Self {
        LineOfSightSettings {
            refraction_coefficient: STANDARD_REFRACTION_COEFFICIENT,
            sample_spacing_m: None,
            target_zone_m: None,
        }
    }
}

/// Kamera- oder Zielpunkt: Position mit **absoluter** Höhe (bei der Kamera: Gelände + Stativhöhe).
pub type SightEndpoint = GeodeticPosition;

/// Ein Punkt des Höhenprofils.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSample {
    /// Abstand von der Kamera entlang der Sehne [m].
    pub distance_m: f64,
    /// Breite [°].
    pub latitude_deg: f64,
    /// Länge [°].
    pub longitude_deg: f64,
    /// Geländehöhe [m].
    pub terrain_m: f64,
    /// Höhe des Lichtstrahls [m] (inkl. Refraktion).
    pub ray_m: f64,
    /// Freiheit = Strahl − Gelände [m]; negativ = Gelände über dem Strahl.
    pub clearance_m: f64,
}

/// Ergebnis der Sichtlinienanalyse.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineOfSight {
    /// `true`, wenn kein innerer Abtastpunkt den Strahl schneidet.
    pub visible: bool,
    /// Länge der Sehne Kamera–Ziel [m].
    pub distance_m: f64,
    /// Azimut Kamera → Ziel [°], von Nord im Uhrzeigersinn.
    pub azimuth_deg: f64,
    /// Höhenwinkel zum Ziel, geometrisch [°].
    pub elevation_geometric_deg: f64,
    /// Höhenwinkel zum Ziel mit Refraktion [°] (scheinbar).
    pub elevation_apparent_deg: f64,
    /// Verwendeter Refraktionskoeffizient.
    pub refraction_coefficient: f64,
    /// Tatsächlicher Abtastabstand [m].
    pub sample_spacing_m: f64,
    /// Verwendete Zielzone [m] (dort wird Gelände nicht als Hindernis gewertet).
    pub target_zone_m: f64,
    /// Kleinste Freiheit an einem inneren Punkt [m].
    pub min_clearance_m: f64,
    /// Abstand des Punkts mit der kleinsten Freiheit [m].
    pub min_clearance_distance_m: f64,
    /// Erster Abschattungspunkt (von der Kamera aus), falls verdeckt.
    pub first_obstruction: Option<ProfileSample>,
    /// Freie Abschnitte als [Start, Ende] in Meter ab Kamera.
    pub visible_segments: Vec<[f64; 2]>,
    /// Höhenprofil inkl. Endpunkte.
    pub profile: Vec<ProfileSample>,
}

/// Gaussscher Krümmungsradius √(M·N) bei Breite φ.
fn gaussian_radius(lat_rad: f64) -> f64 {
    let e2 = WGS84.e2();
    let w2 = 1.0 - e2 * lat_rad.sin().powi(2);
    let n = WGS84.a / w2.sqrt();
    let m = WGS84.a * (1.0 - e2) / (w2 * w2.sqrt());
    (m * n).sqrt()
}

/// Analysiert die Sichtlinie von `camera` nach `target` über dem Höhenmodell `dem`.
///
/// Alle Höhen (Kamera, Ziel, Höhenmodell) müssen denselben Höhenbezug haben.
pub fn line_of_sight(
    camera: &SightEndpoint,
    target: &SightEndpoint,
    dem: &dyn ElevationModel,
    settings: LineOfSightSettings,
) -> CoreResult<CalculationResult<LineOfSight>> {
    let reference = dem.vertical_reference();
    if camera.height.reference != reference || target.height.reference != reference {
        return Err(CoreError::HeightReferenceMismatch {
            reference: camera.height.reference.as_str(),
            reason: "Kamera, Ziel und Höhenmodell müssen denselben Höhenbezug haben",
        });
    }
    let k = settings.refraction_coefficient;
    if !k.is_finite() {
        return Err(CoreError::NonFiniteValue {
            field: "refractionCoefficient",
        });
    }
    if !(-0.5..=1.0).contains(&k) {
        return Err(CoreError::ValueOutOfRange {
            field: "refractionCoefficient",
            reason: "zulässig: −0,5 bis 1",
        });
    }

    let (lat0, lon0) = (camera.latitude().radians(), camera.longitude().radians());
    // Gerechnet wird mit ellipsoidischen Höhen; Profil und Gelände bleiben im Bezug des Höhenmodells.
    let (lat_t, lon_t) = (target.latitude().radians(), target.longitude().radians());
    let offset = |lat: f64, lon: f64| geoid_offset_m(reference, lat.to_degrees(), lon.to_degrees());
    let o = geodetic_to_ecef(lat0, lon0, camera.height.meters + offset(lat0, lon0), &WGS84);
    let t = geodetic_to_ecef(lat_t, lon_t, target.height.meters + offset(lat_t, lon_t), &WGS84);
    let delta = t - o;
    let d = delta.norm();
    if d < 1.0 {
        return Err(CoreError::ValueOutOfRange {
            field: "target",
            reason: "Ziel muss mindestens 1 m von der Kamera entfernt sein",
        });
    }
    let r = gaussian_radius(lat0);

    let wanted = match settings.sample_spacing_m {
        Some(s) if !s.is_finite() || s <= 0.0 => {
            return Err(CoreError::ValueOutOfRange {
                field: "sampleSpacingM",
                reason: "muss > 0 sein",
            })
        }
        Some(s) => s,
        None => (dem.ground_spacing_m() / 2.0).max(1.0),
    };
    let target_zone_m = match settings.target_zone_m {
        Some(z) if !z.is_finite() || z < 0.0 => {
            return Err(CoreError::ValueOutOfRange {
                field: "targetZoneM",
                reason: "muss ≥ 0 sein",
            })
        }
        Some(z) => z,
        None => 2.0 * dem.ground_spacing_m(),
    };
    let n = ((d / wanted).ceil() as usize).clamp(2, MAX_SAMPLES);
    let spacing = d / n as f64;

    let mut profile = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let f = i as f64 / n as f64;
        let p = pp_core::coords::Ecef {
            x: o.x + f * delta.x,
            y: o.y + f * delta.y,
            z: o.z + f * delta.z,
        };
        let (lat, lon, h_chord) = ecef_to_geodetic(p, &WGS84)?;
        let s = f * d;
        let ray_m = h_chord - offset(lat, lon) + k * s * (d - s) / (2.0 * r);
        let (lat_deg, lon_deg) = (lat.to_degrees(), lon.to_degrees());
        let terrain_m = dem
            .elevation_m(lat_deg, lon_deg)?
            .ok_or(CoreError::ElevationDataUnavailable {
                latitude_deg: lat_deg,
                longitude_deg: lon_deg,
            })?;
        profile.push(ProfileSample {
            distance_m: s,
            latitude_deg: lat_deg,
            longitude_deg: lon_deg,
            terrain_m,
            ray_m,
            clearance_m: ray_m - terrain_m,
        });
    }

    let checked_until = d - target_zone_m;
    let inner: Vec<ProfileSample> = profile[1..n]
        .iter()
        .filter(|p| p.distance_m < checked_until)
        .copied()
        .collect();
    let first_obstruction = inner.iter().find(|p| p.clearance_m < 0.0).copied();
    let min = inner
        .iter()
        .min_by(|a, b| a.clearance_m.total_cmp(&b.clearance_m))
        .copied()
        .unwrap_or(profile[0]);

    // Freie Abschnitte: Endpunkte gelten als frei.
    let mut segments: Vec<[f64; 2]> = Vec::new();
    let mut start: Option<f64> = None;
    for (i, p) in profile.iter().enumerate() {
        let free = i == 0 || p.distance_m >= checked_until || p.clearance_m >= 0.0;
        match (free, start) {
            (true, None) => start = Some(p.distance_m),
            (false, Some(s0)) => {
                segments.push([s0, profile[i - 1].distance_m]);
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s0) = start {
        segments.push([s0, d]);
    }

    let enu = ecef_delta_to_enu(delta, lat0, lon0);
    let elevation_geometric_deg = enu.elevation().degrees();
    let elevation_apparent_deg = elevation_geometric_deg + (k * d / (2.0 * r)).to_degrees();

    let mut warnings = Vec::new();
    if k == 0.0 {
        warnings.push(Warning::new(
            WarningCode::NoRefraction,
            "Refraktionskoeffizient 0: Lichtweg als Gerade gerechnet",
        ));
    }
    if !(is_transformed(reference, lat0.to_degrees(), lon0.to_degrees())
        && is_transformed(reference, lat_t.to_degrees(), lon_t.to_degrees()))
    {
        warnings.push(Warning::new(
            WarningCode::HeightNotTransformed,
            format!(
                "Höhen im Bezug {} ohne Geoidmodell als ellipsoidisch behandelt; Geoidneigung entlang der Strecke vernachlässigt",
                reference.as_str()
            ),
        ));
    }

    Ok(CalculationResult {
        schema_version: CALCULATION_RESULT_SCHEMA_VERSION,
        value: LineOfSight {
            visible: first_obstruction.is_none(),
            distance_m: d,
            azimuth_deg: enu.azimuth().degrees(),
            elevation_geometric_deg,
            elevation_apparent_deg,
            refraction_coefficient: k,
            sample_spacing_m: spacing,
            target_zone_m,
            min_clearance_m: min.clearance_m,
            min_clearance_distance_m: min.distance_m,
            first_obstruction,
            visible_segments: segments,
            profile,
        },
        units: units_map(&[
            ("distanceM", "m"),
            ("azimuthDeg", "deg"),
            ("elevationGeometricDeg", "deg"),
            ("elevationApparentDeg", "deg"),
            ("sampleSpacingM", "m"),
            ("minClearanceM", "m"),
            ("profile[].terrainM", "m"),
            ("profile[].rayM", "m"),
        ]),
        method: MethodInfo {
            id: "geo.line-of-sight.chord-sampling".into(),
            description: "Sehne in ECEF, gleichabständig abgetastet, Refraktion als Kreisbogen k/R".into(),
            implementation_version: IMPLEMENTATION_VERSION.into(),
        },
        sources: vec![dem.source()],
        uncertainty: Uncertainty::unknown(
            "Abhängig von Genauigkeit und Rasterweite des Höhenmodells sowie der tatsächlichen Refraktion; \
             Hindernisse schmaler als der Abtastabstand können fehlen",
        ),
        warnings,
        calculated_at: None,
    })
}

/// Sichtbarkeit derselben Sichtlinie mit einem anderen Refraktionskoeffizienten (TER-005 «vergleichbar»).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefractionVariant {
    /// `geometric` (k = 0), `model` (gewähltes Modell), `bandMin` / `bandMax` (Grenzen des Unsicherheitsbands).
    pub id: String,
    /// Refraktionskoeffizient k.
    pub terrain_k: f64,
    /// `true`, wenn kein innerer Punkt den Strahl schneidet.
    pub visible: bool,
    /// Kleinste Freiheit [m].
    pub min_clearance_m: f64,
    /// Erste Abschattung ab Kamera [m].
    pub first_obstruction_distance_m: Option<f64>,
    /// Scheinbarer Höhenwinkel zum Ziel [°].
    pub elevation_apparent_deg: f64,
}

/// Wertet eine berechnete Sichtlinie für weitere Koeffizienten aus. Das Geländeprofil hängt nicht von k ab;
/// der Strahl liegt bei Abstand s um (k − k₀)·s·(D − s)/(2R) höher oder tiefer. Damit entspricht der
/// Vergleich der Rechnung von [`line_of_sight`] mit dem anderen k (Test `variants_equal_full_recomputation`).
pub fn refraction_variants(los: &LineOfSight, model: RefractionModel) -> Vec<RefractionVariant> {
    let mut ks: Vec<(&str, f64)> = vec![("geometric", 0.0), ("model", model.atmosphere().terrain_k)];
    if let Some(b) = model.band() {
        ks.push(("bandMin", b.high.terrain_k));
        ks.push(("bandMax", b.low.terrain_k));
    }
    let r = los
        .profile
        .first()
        .map_or(6_371_000.0, |p| gaussian_radius(p.latitude_deg.to_radians()));
    let d = los.distance_m;
    let n = los.profile.len().saturating_sub(1);
    let checked_until = d - los.target_zone_m;
    ks.into_iter()
        .map(|(id, k)| {
            let lift = |s: f64| (k - los.refraction_coefficient) * s * (d - s) / (2.0 * r);
            let mut min: Option<(f64, f64)> = None;
            let mut first = None;
            for p in los.profile.get(1..n).unwrap_or(&[]) {
                if p.distance_m >= checked_until {
                    continue;
                }
                let c = p.clearance_m + lift(p.distance_m);
                if min.is_none_or(|(m, _)| c < m) {
                    min = Some((c, p.distance_m));
                }
                if c < 0.0 && first.is_none() {
                    first = Some(p.distance_m);
                }
            }
            let fallback = los.profile.first().map_or(0.0, |p| p.clearance_m);
            RefractionVariant {
                id: id.into(),
                terrain_k: k,
                visible: first.is_none(),
                min_clearance_m: min.map_or(fallback, |(m, _)| m),
                first_obstruction_distance_m: first,
                elevation_apparent_deg: los.elevation_geometric_deg + (k * d / (2.0 * r)).to_degrees(),
            }
        })
        .collect()
}
