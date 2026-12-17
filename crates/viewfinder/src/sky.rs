//! Sternhimmel im Sucher (AST-005, ADR-0019): Sterne bis zur Grenzhelligkeit, Sternbildlinien, Grenzen,
//! Beschriftungen und ein gesuchtes Ziel – mit derselben Refraktion und Projektion wie Sonne und Mond.
//! Seit P3 Etappe 3 zusätzlich die schematische Milchstrasse (AST-004, ADR-0020): galaktischer Äquator, Band ±10°
//! und galaktisches Zentrum.

use crate::{edge, Scene, SceneInput};
use pp_astro::galactic::{galactic_to_icrs, BAND_HALF_WIDTH_DEG, SGR_A_STAR_DEC_DEG, SGR_A_STAR_RA_DEG};
use pp_astro::stars::StarFrame;
use pp_astro::{EarthOrientation, SofaEphemeris};
use pp_core::units::Angle;
use pp_core::{CoreError, CoreResult};
use pp_geo::ElevationModel;
use pp_photo::{CameraPointing, ImagePoint};
use pp_sky::{HitKind, SkyData, StarCatalog};
use serde::{Deserialize, Serialize};

/// Höchstens so viele Sterne im Bild (hellste zuerst); darüber Hinweis.
pub const MAX_STARS_IN_VIEW: usize = 6000;
/// Rand um das Bild, in dem Sterne noch geliefert werden (Anteil der halben Bildbreite).
const FRAME_MARGIN: f64 = 0.03;
/// Standard-Grenzhelligkeit [mag] (dunkler Himmel, blosses Auge).
pub const DEFAULT_LIMITING_MAGNITUDE: f64 = 6.0;

/// Einstellungen der Himmelsdarstellung.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SkyOptions {
    /// Sterne zeigen.
    pub stars: bool,
    /// Grenzhelligkeit [mag], −2 … 12.
    pub limiting_magnitude: f64,
    /// Sternbildlinien.
    pub lines: bool,
    /// Sternbildgrenzen.
    pub borders: bool,
    /// Namen (Sternbilder und helle Sterne).
    pub labels: bool,
    /// Schematische Milchstrasse (Band, Äquator, Zentrum); fehlt das Feld, gilt «ja».
    #[serde(default = "yes")]
    pub milky_way: bool,
}

fn yes() -> bool {
    true
}

impl Default for SkyOptions {
    fn default() -> Self {
        SkyOptions {
            stars: true,
            limiting_magnitude: DEFAULT_LIMITING_MAGNITUDE,
            lines: true,
            borders: false,
            labels: true,
            milky_way: true,
        }
    }
}

/// Stern im Bild.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StarView {
    /// HIP-Nummer (0 = nur aus der IAU-Liste ohne HIP).
    pub hip: u32,
    /// Helligkeit V [mag].
    pub mag: f64,
    /// Farbindex B−V [mag].
    pub bv: Option<f64>,
    /// IAU-Name, falls vorhanden.
    pub name: Option<String>,
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Beobachtete Höhe (mit Refraktion) [°].
    pub elevation_deg: f64,
    /// Lage im Bild.
    pub image: ImagePoint,
}

/// Beschriftung eines Sternbilds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConstellationLabel {
    /// Abkürzung.
    pub id: String,
    /// Deutscher Name.
    pub name: String,
    /// Rang 1–3.
    pub rank: u8,
    /// Lage im Bild.
    pub image: ImagePoint,
}

/// Gesuchtes Himmelsobjekt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkyTargetView {
    /// Kennung (`HIP 32349`, `CON Ori`).
    pub id: String,
    /// Anzeigetext.
    pub label: String,
    /// Art.
    pub kind: HitKind,
    /// Helligkeit [mag].
    pub mag: Option<f64>,
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Höhe ohne Refraktion [°].
    pub elevation_airless_deg: f64,
    /// Beobachtete Höhe (gewähltes Refraktionsmodell) [°].
    pub elevation_deg: f64,
    /// Rektaszension des Datums (scheinbar) [h].
    pub ra_of_date_h: f64,
    /// Deklination des Datums (scheinbar) [°].
    pub dec_of_date_deg: f64,
    /// Höhenwinkel der Geländekante in Richtung des Ziels [°].
    pub terrain_elevation_deg: f64,
    /// Über der Geländekante.
    pub visible: bool,
    /// Lage im Bild (`None` = hinter der Kamera).
    pub image: Option<ImagePoint>,
    /// `true`, wenn der Ort aus dem Hipparcos-Paket stammt (mit Eigenbewegung).
    pub from_catalog: bool,
}

/// Galaktisches Zentrum (Sgr A*) im Sucher.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GalacticCenterView {
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Beobachtete Höhe [°].
    pub elevation_deg: f64,
    /// Geländekante in dieser Richtung [°].
    pub terrain_elevation_deg: f64,
    /// Über der Geländekante.
    pub visible: bool,
    /// Bildpunkt (None = hinter der Kamera).
    pub image: Option<ImagePoint>,
}

/// Schematische Milchstrasse im Sucher.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MilkyWayView {
    /// Band ±10° als Vierecke (Nordrand i, Nordrand i+1, Südrand i+1, Südrand i), 2° Schritt in galaktischer Länge.
    pub band: Vec<[ImagePoint; 4]>,
    /// Galaktischer Äquator (Polylinien, an Gelände und Kamerarückseite aufgetrennt).
    pub equator: Vec<Vec<ImagePoint>>,
    /// Galaktisches Zentrum.
    pub center: GalacticCenterView,
}

/// Himmel im Sucher.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkyView {
    /// Verwendete Einstellungen.
    pub options: SkyOptions,
    /// Hipparcos-Paket geladen.
    pub catalog_loaded: bool,
    /// Sterne im Paket.
    pub catalog_stars: usize,
    /// Sterne im Bild (hellste zuerst).
    pub stars: Vec<StarView>,
    /// Sternbildlinien im Bild (Polylinien).
    pub lines: Vec<Vec<ImagePoint>>,
    /// Sternbildgrenzen im Bild (Polylinien).
    pub borders: Vec<Vec<ImagePoint>>,
    /// Sternbildnamen im Bild.
    pub labels: Vec<ConstellationLabel>,
    /// Gesuchtes Objekt.
    pub target: Option<SkyTargetView>,
    /// Schematische Milchstrasse (nur wenn eingeschaltet).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub milky_way: Option<MilkyWayView>,
    /// Hinweise.
    pub notes: Vec<String>,
}

/// Eingaben der Himmelsdarstellung.
pub struct SkyInput<'a> {
    /// Mitgelieferte Daten (Sternbilder, Namen).
    pub data: &'a SkyData,
    /// Sternpaket, falls installiert.
    pub catalog: Option<&'a StarCatalog>,
    /// Einstellungen.
    pub options: SkyOptions,
    /// Gesuchtes Objekt (Kennung aus der Suche).
    pub target_id: Option<String>,
}

/// Geländekante je Azimut aus den Horizontpunkten der Szene (nächster Punkt; −90°, wenn unbekannt).
fn terrain_at(scene: &Scene, az: f64) -> f64 {
    let mut best = (f64::INFINITY, -90.0);
    for p in &scene.horizon {
        let d = ((p.azimuth_deg - az + 540.0).rem_euclid(360.0) - 180.0).abs();
        if d < best.0 {
            best = (d, p.elevation_deg);
        }
    }
    let step = scene.field_of_view.horizontal_deg / 200.0;
    if best.0 <= step.max(0.05) {
        best.1
    } else {
        -90.0
    }
}

/// Ergänzt die Szene um den Sternhimmel.
pub fn compose_sky(input: &SceneInput, scene: &Scene, dem: &dyn ElevationModel, sky: &SkyInput) -> CoreResult<SkyView> {
    let o = sky.options;
    if !o.limiting_magnitude.is_finite() || !(-2.0..=12.0).contains(&o.limiting_magnitude) {
        return Err(CoreError::ValueOutOfRange {
            field: "sky.limitingMagnitude",
            reason: "zulässig: −2 bis 12 mag",
        });
    }
    let atm = scene.refraction.atmosphere();
    let (frame, _) = StarFrame::topocentric(
        &SofaEphemeris,
        &input.camera,
        input.instant,
        EarthOrientation::default(),
    )?;
    let pointing = CameraPointing {
        azimuth: Angle::from_degrees(scene.pointing.azimuth_deg),
        elevation: Angle::from_degrees(scene.pointing.elevation_deg),
        roll: Angle::from_degrees(scene.pointing.roll_deg),
    };
    let fov = &scene.field_of_view.frame;
    let observed = |az: Angle, el: Angle| (az.degrees(), atm.apparent_elevation_deg(el.degrees()));
    let project = |az: f64, el: f64| pointing.project(fov, Angle::from_degrees(az), Angle::from_degrees(el));
    let near_frame = |p: &ImagePoint| p.u.abs() <= 1.0 + FRAME_MARGIN && p.v.abs() <= 1.0 + FRAME_MARGIN;
    let mut notes = Vec::new();

    // Sterne
    let mut stars = Vec::new();
    if o.stars {
        let mut push = |hip: u32, mag: f64, bv: Option<f64>, star: &pp_astro::CatalogStar, name: Option<String>| {
            let (az, el) = frame.horizontal(star);
            let (az, el) = observed(az, el);
            if el < -1.0 {
                return;
            }
            let Some(image) = project(az, el) else { return };
            if !near_frame(&image) || el < terrain_at(scene, az) {
                return;
            }
            stars.push(StarView {
                hip,
                mag,
                bv,
                name,
                azimuth_deg: az,
                elevation_deg: el,
                image,
            });
        };
        match sky.catalog {
            Some(cat) => {
                for s in cat.brighter_than(o.limiting_magnitude) {
                    let name = sky.data.name_of(s.hip).map(|n| n.name.clone());
                    push(
                        s.hip,
                        f64::from(s.vmag),
                        s.bv.is_finite().then_some(f64::from(s.bv)),
                        &s.catalog_star(),
                        name,
                    );
                }
            }
            None => {
                notes.push(
                    "Sternkatalog nicht installiert: nur die benannten Sterne der IAU-Liste. Den Hipparcos-Katalog unter \
                     «Offline-Pakete» laden oder importieren."
                        .into(),
                );
                for n in sky
                    .data
                    .names
                    .iter()
                    .filter(|n| n.mag.is_some_and(|m| m <= o.limiting_magnitude))
                {
                    if let Some(r) = sky.data.star(None, None, Some(n)) {
                        push(
                            n.hip.unwrap_or(0),
                            n.mag.unwrap_or(99.0),
                            None,
                            &r.star,
                            Some(n.name.clone()),
                        );
                    }
                }
                stars.sort_by(|a, b| a.mag.total_cmp(&b.mag));
            }
        }
        if stars.len() > MAX_STARS_IN_VIEW {
            notes.push(format!(
                "{} Sterne im Bild – gezeigt werden die hellsten {MAX_STARS_IN_VIEW}; Grenzhelligkeit senken.",
                stars.len()
            ));
            stars.truncate(MAX_STARS_IN_VIEW);
        }
    }

    // Linien und Grenzen: Polylinien an Punkten hinter der Kamera oder unter der Geländekante auftrennen.
    let polylines = |lines: &mut dyn Iterator<Item = &Vec<[f64; 2]>>| -> Vec<Vec<ImagePoint>> {
        let mut out = Vec::new();
        for line in lines {
            let mut cur: Vec<ImagePoint> = Vec::new();
            for p in line {
                let (az, el) = frame.horizontal_fixed(p[0].to_radians(), p[1].to_radians());
                let (az, el) = observed(az, el);
                let visible = el >= terrain_at(scene, az) && el > -1.0;
                match project(az, el).filter(|q| visible && q.u.abs() < 20.0 && q.v.abs() < 20.0) {
                    Some(q) => cur.push(q),
                    None => {
                        if cur.len() > 1 {
                            out.push(std::mem::take(&mut cur));
                        }
                        cur.clear();
                    }
                }
            }
            if cur.len() > 1 {
                out.push(cur);
            }
        }
        out.retain(|l| {
            let (mut umin, mut umax, mut vmin, mut vmax) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
            for p in l {
                umin = umin.min(p.u);
                umax = umax.max(p.u);
                vmin = vmin.min(p.v);
                vmax = vmax.max(p.v);
            }
            umax >= -1.0 && umin <= 1.0 && vmax >= -1.0 && vmin <= 1.0
        });
        out
    };
    let lines = if o.lines {
        polylines(&mut sky.data.constellations.list.iter().flat_map(|c| c.lines.iter()))
    } else {
        Vec::new()
    };
    let borders = if o.borders {
        polylines(&mut sky.data.constellations.borders.iter())
    } else {
        Vec::new()
    };
    let labels = if o.labels {
        sky.data
            .constellations
            .list
            .iter()
            .filter_map(|c| {
                let (az, el) = frame.horizontal_fixed(c.label[0].to_radians(), c.label[1].to_radians());
                let (az, el) = observed(az, el);
                let image = project(az, el).filter(|q| q.in_frame && el >= terrain_at(scene, az))?;
                Some(ConstellationLabel {
                    id: c.id.clone(),
                    name: c.name_de.clone(),
                    rank: c.rank,
                    image,
                })
            })
            .collect()
    } else {
        Vec::new()
    };

    // Milchstrasse (schematisch)
    let milky_way = if o.milky_way {
        let corner = |l: f64, b: f64| {
            let (ra, dec) = galactic_to_icrs(l, b);
            let (az, el) = frame.horizontal_fixed(ra, dec);
            let (az, el) = observed(az, el);
            (el, project(az, el).filter(|q| q.u.abs() < 20.0 && q.v.abs() < 20.0))
        };
        let step = 2.0;
        let edges: Vec<_> = (0..=180)
            .map(|i| {
                let l = f64::from(i) * step;
                (corner(l, BAND_HALF_WIDTH_DEG), corner(l, -BAND_HALF_WIDTH_DEG))
            })
            .collect();
        let mut band = Vec::new();
        for w in edges.windows(2) {
            let ((n0el, n0), (s0el, s0)) = w[0];
            let ((n1el, n1), (s1el, s1)) = w[1];
            if [n0el, s0el, n1el, s1el].iter().all(|&e| e < -1.0) {
                continue;
            }
            if let (Some(a), Some(b), Some(c), Some(d)) = (n0, n1, s1, s0) {
                let us = [a.u, b.u, c.u, d.u];
                let vs = [a.v, b.v, c.v, d.v];
                let overlaps = us.iter().cloned().fold(f64::MAX, f64::min) <= 1.0
                    && us.iter().cloned().fold(f64::MIN, f64::max) >= -1.0
                    && vs.iter().cloned().fold(f64::MAX, f64::min) <= 1.0
                    && vs.iter().cloned().fold(f64::MIN, f64::max) >= -1.0;
                if overlaps {
                    band.push([a, b, c, d]);
                }
            }
        }
        let line: Vec<[f64; 2]> = (0..=360)
            .map(|l| {
                let (ra, dec) = galactic_to_icrs(f64::from(l), 0.0);
                [ra.to_degrees(), dec.to_degrees()]
            })
            .collect();
        let equator = polylines(&mut std::iter::once(&line));
        let (az, el) = frame.horizontal_fixed(SGR_A_STAR_RA_DEG.to_radians(), SGR_A_STAR_DEC_DEG.to_radians());
        let (az, el) = observed(az, el);
        let terrain = edge(input, dem, az, atm.terrain_k)?.value;
        Some(MilkyWayView {
            band,
            equator,
            center: GalacticCenterView {
                azimuth_deg: az,
                elevation_deg: el,
                terrain_elevation_deg: terrain,
                visible: el >= terrain,
                image: project(az, el),
            },
        })
    } else {
        None
    };

    // Ziel
    let target = match &sky.target_id {
        Some(id) => {
            let t = sky
                .data
                .resolve(sky.catalog, id)
                .map_err(|_| CoreError::ValueOutOfRange {
                    field: "sky.targetId",
                    reason: "Himmelsobjekt nicht gefunden",
                })?;
            let (az, el_airless) = frame.horizontal(&t.star);
            let (ra, dec) = frame.of_date(&t.star);
            let (az, el) = observed(az, el_airless);
            let terrain = edge(input, dem, az, atm.terrain_k)?.value;
            let from_catalog = t.kind == HitKind::Star
                && t.id.starts_with("HIP ")
                && sky
                    .catalog
                    .is_some_and(|c| t.id[4..].trim().parse().ok().and_then(|h| c.by_hip(h)).is_some());
            if t.kind == HitKind::Star && !from_catalog {
                notes.push(format!(
                    "{}: Ort aus der IAU-Namensliste (J2000, ohne Eigenbewegung); mit dem Hipparcos-Paket genauer.",
                    t.label
                ));
            }
            Some(SkyTargetView {
                id: t.id,
                label: t.label,
                kind: t.kind,
                mag: t.mag,
                azimuth_deg: az,
                elevation_airless_deg: el_airless.degrees(),
                elevation_deg: el,
                ra_of_date_h: ra.degrees() / 15.0,
                dec_of_date_deg: dec.degrees(),
                terrain_elevation_deg: terrain,
                visible: el >= terrain,
                image: project(az, el),
                from_catalog,
            })
        }
        None => None,
    };

    Ok(SkyView {
        options: o,
        catalog_loaded: sky.catalog.is_some(),
        catalog_stars: sky.catalog.map_or(0, StarCatalog::len),
        stars,
        lines,
        borders,
        labels,
        target,
        milky_way,
        notes,
    })
}
