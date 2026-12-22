//! Sternhimmel im Sucher (AST-005, ADR-0019): Sterne bis zur Grenzhelligkeit, Sternbildlinien, Grenzen,
//! Beschriftungen und ein gesuchtes Ziel – mit derselben Refraktion und Projektion wie Sonne und Mond.
//! Seit P3 Etappe 3 zusätzlich die schematische Milchstrasse (AST-004, ADR-0020): galaktischer Äquator, Band ±10°
//! und galaktisches Zentrum.
//! Seit P3 Etappe 4 Deep-Sky-Objekte aus OpenNGC (AST-006, ADR-0021): Umriss als Ellipse aus grosser/kleiner Achse und
//! Positionswinkel, Objektbahn des gewählten Ziels und Bildausschnitt aus dem Kameraprofil (UC-03).

use crate::{edge, Scene, SceneInput};
use pp_astro::galactic::{galactic_to_icrs, BAND_HALF_WIDTH_DEG, SGR_A_STAR_DEC_DEG, SGR_A_STAR_RA_DEG};
use pp_astro::stars::StarFrame;
use pp_astro::{EarthOrientation, SofaEphemeris};
use pp_core::time::UtcInstant;
use pp_core::units::Angle;
use pp_core::{CoreError, CoreResult};
use pp_geo::ElevationModel;
use pp_photo::{CameraPointing, ImagePoint};
use pp_sky::{DeepSkyObject, HitKind, SkyData, StarCatalog};
use serde::{Deserialize, Serialize};

/// Höchstens so viele Sterne im Bild (hellste zuerst); darüber Hinweis.
pub const MAX_STARS_IN_VIEW: usize = 6000;
/// Rand um das Bild, in dem Sterne noch geliefert werden (Anteil der halben Bildbreite).
const FRAME_MARGIN: f64 = 0.03;
/// Standard-Grenzhelligkeit [mag] (dunkler Himmel, blosses Auge).
pub const DEFAULT_LIMITING_MAGNITUDE: f64 = 6.0;
/// Standard-Grenzhelligkeit der Deep-Sky-Objekte [mag] (Messier und helle NGC/IC).
pub const DEFAULT_DEEP_SKY_MAGNITUDE: f64 = 10.0;
/// Höchstens so viele Deep-Sky-Objekte im Bild (hellste zuerst).
pub const MAX_DEEP_SKY_IN_VIEW: usize = 1500;
/// Punkte eines Ellipsenumrisses.
pub const OUTLINE_POINTS: usize = 48;
/// Objektbahn des Ziels: Zeitraum vor und nach dem Zeitpunkt [s] und Schritt [s].
pub const PATH_HALF_SPAN_S: f64 = 6.0 * 3600.0;
/// Schritt der Objektbahn [s].
pub const PATH_STEP_S: f64 = 600.0;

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
    /// Deep-Sky-Objekte (OpenNGC); fehlt das Feld, gilt «ja».
    #[serde(default = "yes")]
    pub deep_sky: bool,
    /// Grenzhelligkeit der Deep-Sky-Objekte [mag], −2 … 16; fehlt das Feld, gilt 10.
    #[serde(default = "default_deep_sky_magnitude")]
    pub deep_sky_magnitude: f64,
    /// Sternspuren: Belichtungsdauer ab dem Zeitpunkt [min], 0 … 720; 0 = keine (VIS-004, seit P3 Etappe 7).
    #[serde(default)]
    pub trail_minutes: f64,
}

fn yes() -> bool {
    true
}

fn default_deep_sky_magnitude() -> f64 {
    DEFAULT_DEEP_SKY_MAGNITUDE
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
            deep_sky: true,
            deep_sky_magnitude: DEFAULT_DEEP_SKY_MAGNITUDE,
            trail_minutes: 0.0,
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
    /// Sternspur über die eingestellte Dauer (erster Punkt = `image`); leer ohne Spuren.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trail: Vec<ImagePoint>,
    /// Lage am Ende der Spur: Azimut und beobachtete Höhe [°] (auch wenn die Spur das Bild verlässt).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trail_end_deg: Option<[f64; 2]>,
}

/// Höchstens so viele Sterne erhalten eine Spur (hellste zuerst).
pub const MAX_TRAIL_STARS: usize = 1500;
/// Längste Sternspur [min].
pub const MAX_TRAIL_MINUTES: f64 = 720.0;
/// Siderische Rotationsrate der Erde [rad/s].
const SIDEREAL_RATE_RAD_S: f64 = 7.292_115e-5;

/// Lage eines Sterns nach `dt` Sekunden: Drehung um die Himmelsachse in Horizontkoordinaten (Azimut von Nord
/// über Ost, Höhe ohne Refraktion) [°]. Präzession, Nutation und Aberration ändern sich in Stunden um weniger als
/// 0,1″ und bleiben weg.
pub fn rotate_sky(latitude_deg: f64, azimuth_deg: f64, elevation_deg: f64, dt_s: f64) -> (f64, f64) {
    let (sp, cp) = latitude_deg.to_radians().sin_cos();
    let (sa, ca) = azimuth_deg.to_radians().sin_cos();
    let (se, ce) = elevation_deg.to_radians().sin_cos();
    let sd = sp * se + cp * ce * ca;
    let cd_sh = -ce * sa;
    let cd_ch = cp * se - sp * ce * ca;
    let h = cd_sh.atan2(cd_ch) + SIDEREAL_RATE_RAD_S * dt_s;
    let cd = cd_sh.hypot(cd_ch);
    let (sh, ch) = h.sin_cos();
    let se2 = sp * sd + cp * cd * ch;
    let ce_sa = -cd * sh;
    let ce_ca = cp * sd - sp * cd * ch;
    (
        ce_sa.atan2(ce_ca).to_degrees().rem_euclid(360.0),
        se2.clamp(-1.0, 1.0).asin().to_degrees(),
    )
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

/// Deep-Sky-Objekt im Bild.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeepSkyView {
    /// Kennung wie in der Suche (`DSO NGC0224`).
    pub id: String,
    /// Kurzbezeichnung (`M 31`, `NGC 7000`).
    pub designation: String,
    /// Name (deutsch oder englisch), falls vorhanden.
    pub name: Option<String>,
    /// Typ-Code von OpenNGC (`G`, `OCl`, `GCl`, `PN`, …).
    pub kind: String,
    /// Messier-Objekt.
    pub messier: bool,
    /// Helligkeit [mag] (V, sonst B).
    pub mag: Option<f64>,
    /// Grosse Achse [′].
    pub major_arcmin: Option<f64>,
    /// Mittelpunkt im Bild.
    pub image: ImagePoint,
    /// Umriss (Ellipse, 48 Punkte); leer ohne Grössenangabe.
    pub outline: Vec<ImagePoint>,
    /// Echte Umrisse (OpenNGC `outlines`, mehrere Helligkeitsstufen und Teile); leer, wenn es keine gibt oder ein Punkt hinter der Kamera liegt.
    /// Die Zeichnung nimmt sie anstelle der Ellipse.
    #[serde(default)]
    pub contours: Vec<Vec<ImagePoint>>,
}

/// Bildausschnitt eines Deep-Sky-Objekts aus dem Kameraprofil (Sucher auf das Objekt ausgerichtet).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Framing {
    /// Bildwinkel horizontal [°].
    pub frame_width_deg: f64,
    /// Bildwinkel vertikal [°].
    pub frame_height_deg: f64,
    /// Grosse Achse [°].
    pub major_deg: f64,
    /// Kleine Achse [°] (ohne Angabe = grosse Achse).
    pub minor_deg: f64,
    /// Anteil der Bildbreite, den der Umriss einnimmt (1 = ganze Breite).
    pub width_fraction: f64,
    /// Anteil der Bildhöhe.
    pub height_fraction: f64,
    /// Umriss passt ganz ins Bild.
    pub fits: bool,
    /// Lage der grossen Achse im Bild, gegen die Bildwaagrechte, Gegenuhrzeigersinn [°] (−90 … 90).
    pub orientation_deg: f64,
    /// Brennweite, bei der die grosse Achse die halbe Bildhöhe füllt [mm] (gleiches Aufnahmefenster).
    pub focal_for_half_height_mm: f64,
}

/// Zusatzangaben eines Deep-Sky-Ziels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeepSkyTargetView {
    /// Katalogdaten (OpenNGC).
    pub object: DeepSkyObject,
    /// Typ auf Deutsch.
    pub kind_de: String,
    /// Umriss in der aktuellen Ausrichtung (leer ohne Grösse oder wenn ein Punkt hinter der Kamera liegt).
    pub outline: Vec<ImagePoint>,
    /// Echte Umrisse in der aktuellen Ausrichtung (siehe [`DeepSkyView::contours`]).
    #[serde(default)]
    pub contours: Vec<Vec<ImagePoint>>,
    /// Bildausschnitt bei Ausrichtung auf das Objekt (ohne Grösse: keiner).
    pub framing: Option<Framing>,
}

/// Punkt der Objektbahn im Sucher.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PathPoint {
    /// Zeitpunkt.
    pub utc: UtcInstant,
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Beobachtete Höhe [°].
    pub elevation_deg: f64,
    /// Lage im Bild (`None` = hinter der Kamera).
    pub image: Option<ImagePoint>,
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
    /// Deep-Sky-Angaben (Umriss, Bildausschnitt), nur bei Deep-Sky-Zielen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deep_sky: Option<DeepSkyTargetView>,
    /// Objektbahn ± 6 h in 10-Minuten-Schritten.
    #[serde(default)]
    pub path: Vec<PathPoint>,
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
    /// Deep-Sky-Objekte im Bild (hellste zuerst; nur wenn eingeschaltet).
    #[serde(default)]
    pub deep_sky: Vec<DeepSkyView>,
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
/// Zwischenpunkte je Strecke einer Linie, wenn das Bild eine Verzeichnung hat (VIS-002).
const DISTORTION_SUBDIVISIONS: usize = 8;

/// Linie aus [RA, Dec] in Grad mit `n − 1` Zwischenpunkten je Strecke auf dem Grosskreis.
fn densify(line: &[[f64; 2]], n: usize) -> Vec<[f64; 2]> {
    let unit = |p: &[f64; 2]| {
        let (ra, dec) = (p[0].to_radians(), p[1].to_radians());
        [dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin()]
    };
    let mut out = Vec::with_capacity(line.len() * n);
    for w in line.windows(2) {
        let (a, b) = (unit(&w[0]), unit(&w[1]));
        out.push(w[0]);
        for i in 1..n {
            let t = i as f64 / n as f64;
            let v: [f64; 3] = std::array::from_fn(|k| a[k] * (1.0 - t) + b[k] * t);
            let r = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            if r < 1e-9 {
                continue;
            }
            out.push([
                v[1].atan2(v[0]).to_degrees().rem_euclid(360.0),
                (v[2] / r).asin().to_degrees(),
            ]);
        }
    }
    if let Some(last) = line.last() {
        out.push(*last);
    }
    out
}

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

/// Punkt im Abstand `rho` und Positionswinkel `theta` (von Nord über Ost) um einen Mittelpunkt [rad].
fn offset_point(ra0: f64, dec0: f64, rho: f64, theta: f64) -> (f64, f64) {
    let (sd0, cd0) = dec0.sin_cos();
    let (sr, cr) = rho.sin_cos();
    let sd = (sd0 * cr + cd0 * sr * theta.cos()).clamp(-1.0, 1.0);
    let dec = sd.asin();
    let dra = (theta.sin() * sr * cd0).atan2(cr - sd0 * sd);
    (ra0 + dra, dec)
}

/// Umriss eines Deep-Sky-Objekts als Ellipse (J2000-Örter [rad]); `None` ohne Grössenangabe.
/// Punkt 0 und Punkt `OUTLINE_POINTS / 2` sind die Enden der grossen Achse.
pub fn ellipse_outline(o: &DeepSkyObject) -> Option<Vec<(f64, f64)>> {
    let maj = o.major_arcmin?;
    let min = o.minor_arcmin.unwrap_or(maj).min(maj);
    let (a, b) = ((maj / 120.0).to_radians(), (min / 120.0).to_radians());
    let pa = o.position_angle_deg.unwrap_or(0.0).to_radians();
    let (ra0, dec0) = (o.ra_deg.to_radians(), o.dec_deg.to_radians());
    Some(
        (0..OUTLINE_POINTS)
            .map(|k| {
                let t = std::f64::consts::TAU * k as f64 / OUTLINE_POINTS as f64;
                let (x, y) = (a * t.cos(), b * t.sin());
                let north = x * pa.cos() - y * pa.sin();
                let east = x * pa.sin() + y * pa.cos();
                offset_point(ra0, dec0, north.hypot(east), east.atan2(north))
            })
            .collect(),
    )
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
    if !o.trail_minutes.is_finite() || !(0.0..=MAX_TRAIL_MINUTES).contains(&o.trail_minutes) {
        return Err(CoreError::ValueOutOfRange {
            field: "sky.trailMinutes",
            reason: "zulässig: 0 bis 720 min",
        });
    }
    if !o.deep_sky_magnitude.is_finite() || !(-2.0..=16.0).contains(&o.deep_sky_magnitude) {
        return Err(CoreError::ValueOutOfRange {
            field: "sky.deepSkyMagnitude",
            reason: "zulässig: −2 bis 16 mag",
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
        let latitude_deg = input.camera.latitude().degrees();
        let trail_s = o.trail_minutes * 60.0;
        let trail_steps = ((o.trail_minutes / 2.0).ceil() as usize).clamp(8, 64);
        let mut trails = 0usize;
        let mut push = |hip: u32, mag: f64, bv: Option<f64>, star: &pp_astro::CatalogStar, name: Option<String>| {
            let (az_true, el_true) = frame.horizontal(star);
            let (az, el) = observed(az_true, el_true);
            if el < -1.0 {
                return;
            }
            let Some(image) = project(az, el) else { return };
            if !near_frame(&image) || el < terrain_at(scene, az) {
                return;
            }
            let mut trail = Vec::new();
            let mut trail_end_deg = None;
            if trail_s > 0.0 && trails < MAX_TRAIL_STARS {
                trails += 1;
                let (a, e) = rotate_sky(latitude_deg, az_true.degrees(), el_true.degrees(), trail_s);
                trail_end_deg = Some([a, atm.apparent_elevation_deg(e)]);
                trail.push(image);
                for i in 1..=trail_steps {
                    let dt = trail_s * i as f64 / trail_steps as f64;
                    let (a, e) = rotate_sky(latitude_deg, az_true.degrees(), el_true.degrees(), dt);
                    let e = atm.apparent_elevation_deg(e);
                    match project(a, e) {
                        Some(p) => trail.push(p),
                        None => break,
                    }
                }
            }
            stars.push(StarView {
                hip,
                mag,
                bv,
                name,
                azimuth_deg: az,
                elevation_deg: el,
                image,
                trail,
                trail_end_deg,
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
            // Mit Verzeichnung ist eine Grosskreis-Strecke im Bild gebogen: Zwischenpunkte einfügen (VIS-002).
            let dense;
            let line = if fov.distortion.is_some() {
                dense = densify(line, DISTORTION_SUBDIVISIONS);
                &dense
            } else {
                line
            };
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

    // Deep-Sky-Objekte
    let outline_in = |o: &DeepSkyObject, p: &CameraPointing| -> Vec<ImagePoint> {
        let Some(points) = ellipse_outline(o) else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(points.len());
        for (ra, dec) in points {
            let (az, el) = frame.horizontal_fixed(ra, dec);
            let (az, el) = observed(az, el);
            match p.project(fov, Angle::from_degrees(az), Angle::from_degrees(el)) {
                Some(q) if q.u.abs() < 50.0 && q.v.abs() < 50.0 => out.push(q),
                _ => return Vec::new(),
            }
        }
        out
    };
    // Echte Umrisse: nur die, die ganz vor der Kamera liegen (wie bei der Ellipse).
    let contours_in = |o: &DeepSkyObject, p: &CameraPointing| -> Vec<Vec<ImagePoint>> {
        sky.data
            .deep_sky
            .contours(o)
            .iter()
            .filter_map(|contour| {
                contour
                    .points
                    .iter()
                    .map(|&(ra, dec)| {
                        let (az, el) = frame.horizontal_fixed(ra, dec);
                        let (az, el) = observed(az, el);
                        p.project(fov, Angle::from_degrees(az), Angle::from_degrees(el))
                            .filter(|q| q.u.abs() < 50.0 && q.v.abs() < 50.0)
                    })
                    .collect::<Option<Vec<_>>>()
            })
            .collect()
    };
    let mut deep_sky = Vec::new();
    if o.deep_sky {
        let mut candidates: Vec<&DeepSkyObject> = sky
            .data
            .deep_sky
            .objects
            .iter()
            .filter(|d| !d.is_star_like())
            .filter(|d| match d.mag() {
                Some(m) => m <= o.deep_sky_magnitude,
                None => d.messier.is_some() || d.display_name().is_some(),
            })
            .collect();
        candidates.sort_by(|a, b| a.mag().unwrap_or(99.0).total_cmp(&b.mag().unwrap_or(99.0)));
        for d in candidates {
            if deep_sky.len() >= MAX_DEEP_SKY_IN_VIEW {
                notes.push(format!(
                    "Mehr als {MAX_DEEP_SKY_IN_VIEW} Deep-Sky-Objekte im Bild – gezeigt werden die hellsten; \
                     Grenzhelligkeit Deep-Sky senken."
                ));
                break;
            }
            let (az, el) = frame.horizontal_fixed(d.ra_deg.to_radians(), d.dec_deg.to_radians());
            let (az, el) = observed(az, el);
            if el < -1.0 || el < terrain_at(scene, az) {
                continue;
            }
            let Some(image) = project(az, el) else { continue };
            // Mittelpunkt im Bild oder Objekt reicht hinein (Radius der grossen Achse, grob in Bildeinheiten)
            let radius_u = d
                .major_arcmin
                .map_or(0.0, |m| m / 120.0 / scene.field_of_view.horizontal_deg * 2.0);
            let reach = 1.0 + FRAME_MARGIN + 2.0 * radius_u;
            if image.u.abs() > reach || image.v.abs() > reach * 1.5 {
                continue;
            }
            deep_sky.push(DeepSkyView {
                id: format!("DSO {}", d.id),
                designation: d.primary(),
                name: d.display_name().map(String::from),
                kind: d.kind.clone(),
                messier: d.messier.is_some(),
                mag: d.mag(),
                major_arcmin: d.major_arcmin,
                image,
                outline: outline_in(d, &pointing),
                contours: contours_in(d, &pointing),
            });
        }
    }

    // Ziel
    // Ein im Projekt gespeichertes Objekt kann hier fehlen (z. B. Stern ohne Hipparcos-Paket): Hinweis statt Fehler,
    // damit der Sucher bedienbar bleibt und sich das Objekt entfernen lässt.
    let resolved = sky.target_id.as_ref().and_then(|id| {
        sky.data
            .resolve(sky.catalog, id)
            .map_err(|_| {
                notes.push(format!(
                    "Himmelsobjekt «{id}» nicht gefunden (fehlt der Sternkatalog?)."
                ))
            })
            .ok()
    });
    let target = match resolved {
        Some(t) => {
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
            let deep = t.deep_sky.as_ref().map(|d| {
                let centred = CameraPointing {
                    azimuth: Angle::from_degrees(az),
                    elevation: Angle::from_degrees(el.clamp(-89.0, 89.0)),
                    roll: pointing.roll,
                };
                let framing = d.major_arcmin.and_then(|maj| {
                    let outline = outline_in(d, &centred);
                    if outline.is_empty() {
                        return None;
                    }
                    let (mut umin, mut umax, mut vmin, mut vmax) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
                    for p in &outline {
                        umin = umin.min(p.u);
                        umax = umax.max(p.u);
                        vmin = vmin.min(p.v);
                        vmax = vmax.max(p.v);
                    }
                    let (a, b) = (outline[0], outline[OUTLINE_POINTS / 2]);
                    let mut orientation = (a.y_mm - b.y_mm).atan2(a.x_mm - b.x_mm).to_degrees();
                    if orientation > 90.0 {
                        orientation -= 180.0;
                    } else if orientation <= -90.0 {
                        orientation += 180.0;
                    }
                    let (w, h) = ((umax - umin) / 2.0, (vmax - vmin) / 2.0);
                    Some(Framing {
                        frame_width_deg: scene.field_of_view.horizontal_deg,
                        frame_height_deg: scene.field_of_view.vertical_deg,
                        major_deg: maj / 60.0,
                        minor_deg: d.minor_arcmin.unwrap_or(maj).min(maj) / 60.0,
                        width_fraction: w,
                        height_fraction: h,
                        fits: w <= 1.0 && h <= 1.0,
                        orientation_deg: orientation,
                        focal_for_half_height_mm: fov.height_mm / (4.0 * (maj / 120.0).to_radians().tan()),
                    })
                });
                DeepSkyTargetView {
                    object: d.clone(),
                    kind_de: d.kind_de().to_string(),
                    outline: outline_in(d, &pointing),
                    contours: contours_in(d, &pointing),
                    framing,
                }
            });
            // Objektbahn ± 6 h (Schritte auf volle 10 Minuten)
            let t0 = input.instant.unix_seconds();
            let first = ((t0 - PATH_HALF_SPAN_S) / PATH_STEP_S).ceil() * PATH_STEP_S;
            let mut path = Vec::new();
            let mut ts = first;
            while ts <= t0 + PATH_HALF_SPAN_S {
                let utc = UtcInstant::from_unix_seconds(ts)?;
                let (f, _) = StarFrame::topocentric(&SofaEphemeris, &input.camera, utc, EarthOrientation::default())?;
                let (paz, pel) = f.horizontal(&t.star);
                let (paz, pel) = observed(paz, pel);
                path.push(PathPoint {
                    utc,
                    azimuth_deg: paz,
                    elevation_deg: pel,
                    image: project(paz, pel),
                });
                ts += PATH_STEP_S;
            }
            Some(SkyTargetView {
                deep_sky: deep,
                path,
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
        deep_sky,
        notes,
    })
}
