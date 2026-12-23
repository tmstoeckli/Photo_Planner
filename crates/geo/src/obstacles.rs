//! Hindernis-Ebenen Gebäude und Bewuchs (TER-004, ADR-0022).
//!
//! Zwei getrennte, optionale Ebenen über dem Gelände:
//! * **Gebäude**: Grundrisse mit Höhe (OpenStreetMap aus der Grundkarte); fehlt die Höhe, gilt
//!   [`DEFAULT_BUILDING_HEIGHT_M`] und das Gebäude ist als «geschätzt» markiert.
//! * **Bewuchs**: Raster der Vegetationshöhe ([`CanopyGrid`], ETH Global Canopy Height 2020, 10 m).
//!
//! Für jede Ebene liefert [`obstacle_horizon`] je Azimut den höchsten Höhenwinkel einer Hinderniskante
//! (Fusspunkt = Gelände aus dem Höhenmodell, Oberkante = Fusspunkt + Hindernishöhe) und die **Abdeckung**
//! ([`Coverage`]). [`obstacles_on_line`] prüft eine Sichtlinie. Ohne Daten heisst die Abdeckung `NONE`;
//! eine freie Sicht wird dann nie behauptet (Abnahme TER-004).
//!
//! Geometrie: lokale Tangentialebene um den Beobachter (Meridian- und Querkrümmungsradius), Höhenwinkel
//! `atan2(Δh − d²/(2R), d) + k·d/(2R)` – bis 2 km Entfernung weicht das um weniger als 0,001° von der
//! exakten Ellipsoid-Rechnung ab (Test gegen ECEF/ENU).

use crate::dem::{ElevationModel, GridDem};
use crate::geotiff::GridWindow;
use crate::IMPLEMENTATION_VERSION;
use pp_core::atmosphere::RefractionModel;
use pp_core::coords::ellipsoid::WGS84;
use pp_core::coords::GeodeticPosition;
use pp_core::provenance::{
    units_map, CalculationResult, DataSourceRef, MethodInfo, Uncertainty, Warning, WarningCode,
    CALCULATION_RESULT_SCHEMA_VERSION,
};
use pp_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

/// Reichweite der Gebäude-Ebene [m] (Entscheid Auftraggeber 2026-12-17).
pub const BUILDING_RADIUS_M: f64 = 2_000.0;
/// Reichweite der Bewuchs-Ebene [m] (Entscheid Auftraggeber 2026-12-17).
pub const VEGETATION_RADIUS_M: f64 = 1_000.0;
/// Bewuchs unter dieser Höhe zählt nicht als Hindernis [m]: Gebüsch und Modellfehler. Die ETH-Daten zeigen auf
/// offenen Wiesen flächig 5–8 m (Interlaken, Höhematte), Baumreihen am Rand dagegen 11–22 m; der mittlere
/// Fehler liegt laut Lang et al. 2023 bei einigen Metern, niedriger Bewuchs wird eher überschätzt.
pub const VEGETATION_MIN_HEIGHT_M: f64 = 10.0;
/// Rasterzellen näher als diese Entfernung bleiben unberücksichtigt [m]: Der Standort selbst liegt
/// meist in einer Lichtung oder am Waldrand, die das 10-m-Raster nicht auflöst.
pub const NEAR_EXCLUSION_M: f64 = 15.0;
/// Innerhalb dieser Entfernung ist die Lage einzelner Bäume unsicher (Rasterweite, Lagefehler) [m].
pub const NEAR_UNCERTAIN_M: f64 = 50.0;
/// Angenommene Gebäudehöhe, wenn die Daten keine Höhe haben [m].
pub const DEFAULT_BUILDING_HEIGHT_M: f64 = 10.0;
/// Reichweite der Ebene «Oberfläche» (swissSURFACE3D, 2-m-Raster) [m]. Vor einer Messung im Entwicklungsbau gewählt.
pub const SURFACE_RADIUS_M: f64 = 1_500.0;
/// Oberfläche unter dieser Höhe über Grund zählt nicht als Hindernis [m] (Mauern, Fahrzeuge, Gebüsch).
pub const SURFACE_MIN_HEIGHT_M: f64 = 3.0;
/// Zellen der Oberfläche näher als diese Entfernung bleiben unberücksichtigt [m] (Standort selbst).
pub const SURFACE_NEAR_EXCLUSION_M: f64 = 5.0;
/// Innerhalb dieser Entfernung ist die Lage einer Oberflächenzelle unsicher [m] (2-m-Raster, Lagefehler).
pub const SURFACE_NEAR_UNCERTAIN_M: f64 = 20.0;
/// Anteil bekannter Rasterzellen, ab dem die Bewuchs-Ebene als vollständig gilt.
pub const COMPLETE_FRACTION: f64 = 0.98;
/// Kennung «keine Daten» im Bewuchsraster.
pub const CANOPY_NO_DATA: u8 = 255;
/// Abtastschritt entlang einer Sichtlinie [m].
pub const LINE_STEP_M: f64 = 2.0;

/// Ebene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ObstacleKind {
    /// Gebäude.
    Building,
    /// Bewuchs (Bäume, Wald).
    Vegetation,
    /// Oberfläche (swissSURFACE3D: Gebäude, Bäume, Brücken in einem Raster).
    Surface,
}

/// Abdeckung einer Ebene im Umkreis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Coverage {
    /// Keine Daten: Hindernisse dieser Art sind unbekannt.
    None,
    /// Daten nur für einen Teil des Umkreises.
    Partial,
    /// Daten für den ganzen Umkreis.
    Complete,
}

/// Gebäudegrundriss (äusserer Ring, Punkte als (Breite, Länge) in Grad).
#[derive(Debug, Clone, PartialEq)]
pub struct Footprint {
    /// Ring (geschlossen gedacht; der letzte Punkt muss nicht dem ersten entsprechen).
    pub ring: Vec<(f64, f64)>,
    /// Höhe über Grund [m].
    pub height_m: f64,
    /// `true`, wenn die Höhe angenommen ist ([`DEFAULT_BUILDING_HEIGHT_M`]).
    pub estimated: bool,
}

/// Gebäude-Ebene: Grundrisse und das Gebiet, für das Daten vorliegen.
#[derive(Debug, Clone, PartialEq)]
pub struct BuildingLayer {
    /// Grundrisse.
    pub footprints: Vec<Footprint>,
    /// Gebiete mit Daten als [Süd, West, Nord, Ost] in Grad.
    pub covered: Vec<[f64; 4]>,
    /// Datenquelle.
    pub source: DataSourceRef,
}

/// Raster der Vegetationshöhe (Zellmitten, Zeile 0 = Süden), Höhen in ganzen Metern, 255 = keine Daten.
#[derive(Debug, Clone, PartialEq)]
pub struct CanopyGrid {
    /// Breite der südlichsten Zellmitte [°].
    pub south_deg: f64,
    /// Länge der westlichsten Zellmitte [°].
    pub west_deg: f64,
    /// Zellgrösse in Breite [°].
    pub step_lat_deg: f64,
    /// Zellgrösse in Länge [°].
    pub step_lon_deg: f64,
    /// Zeilen.
    pub rows: usize,
    /// Spalten.
    pub cols: usize,
    /// Höhen [m], zeilenweise von Süd nach Nord; [`CANOPY_NO_DATA`] = keine Daten.
    pub heights: Vec<u8>,
    /// Datenquelle.
    pub source: DataSourceRef,
}

const CANOPY_MAGIC: &[u8; 8] = b"PPCANOP1";

fn invalid(reason: impl Into<String>) -> CoreError {
    CoreError::InvalidContract {
        contract: "CanopyGrid",
        reason: reason.into(),
    }
}

impl CanopyGrid {
    /// Aus einem gelesenen GeoTIFF-Ausschnitt (Werte in Metern, NaN = keine Daten).
    pub fn from_window(w: GridWindow, source: DataSourceRef) -> CoreResult<CanopyGrid> {
        if w.rows == 0 || w.cols == 0 || w.values.len() != w.rows * w.cols {
            return Err(invalid("Ausschnitt leer oder Grösse stimmt nicht"));
        }
        let heights = w
            .values
            .iter()
            .map(|v| {
                if v.is_finite() && *v >= 0.0 && *v < 254.5 {
                    v.round() as u8
                } else {
                    CANOPY_NO_DATA
                }
            })
            .collect();
        Ok(CanopyGrid {
            south_deg: w.south_deg,
            west_deg: w.west_deg,
            step_lat_deg: w.step_lat_deg,
            step_lon_deg: w.step_lon_deg,
            rows: w.rows,
            cols: w.cols,
            heights,
            source,
        })
    }

    /// Höhe über Grund auf dem Gitter des Geländemodells `ground` (z. B. swissALTI3D, 2 m): Das Oberflächenmodell
    /// `surface` (z. B. swissSURFACE3D) wird an den Zellmitten abgelesen (bilinear) und das Gelände abgezogen. Beide
    /// brauchen denselben Höhenbezug. Negative Unterschiede (Rauschen, Gewässer) werden 0 m; Zellen ohne Wert in
    /// einem der beiden Modelle (oder ausserhalb des Oberflächenmodells) bleiben ohne Daten, ebenso Höhen über 254 m.
    pub fn above_ground(surface: &GridDem, ground: &GridDem, source: DataSourceRef) -> CoreResult<CanopyGrid> {
        if surface.vertical_reference() != ground.vertical_reference() {
            return Err(invalid("Oberflächen- und Geländemodell haben verschiedene Höhenbezüge"));
        }
        let (rows, cols) = ground.shape();
        let (sl, so) = ground.steps_deg();
        let (south, west, _, _) = ground.bounds();
        let mut heights = Vec::with_capacity(rows * cols);
        for r in 0..rows {
            let lat = south + r as f64 * sl;
            for c in 0..cols {
                let lon = west + c as f64 * so;
                let g = f64::from(ground.values()[r * cols + c]);
                // 0,01 Zelle Toleranz: Zellen auf dem Rand fallen sonst durch Rundung hinaus
                let h = match surface.elevation_clamped(lat, lon, 0.01) {
                    Some(s) if g.is_finite() && s - g < 254.5 => (s - g).max(0.0).round() as u8,
                    _ => CANOPY_NO_DATA,
                };
                heights.push(h);
            }
        }
        Ok(CanopyGrid {
            south_deg: south,
            west_deg: west,
            step_lat_deg: sl,
            step_lon_deg: so,
            rows,
            cols,
            heights,
            source,
        })
    }

    /// Gebiet als [Süd, West, Nord, Ost] (Zellränder) in Grad.
    pub fn bounds(&self) -> [f64; 4] {
        [
            self.south_deg - self.step_lat_deg / 2.0,
            self.west_deg - self.step_lon_deg / 2.0,
            self.south_deg + (self.rows as f64 - 0.5) * self.step_lat_deg,
            self.west_deg + (self.cols as f64 - 0.5) * self.step_lon_deg,
        ]
    }

    /// Wert der Zelle, in der der Punkt liegt: `None` ausserhalb, `Some(None)` ohne Daten.
    pub fn height_at(&self, latitude_deg: f64, longitude_deg: f64) -> Option<Option<f64>> {
        let r = ((latitude_deg - self.south_deg) / self.step_lat_deg).round();
        let c = ((longitude_deg - self.west_deg) / self.step_lon_deg).round();
        if r < 0.0 || c < 0.0 || r >= self.rows as f64 || c >= self.cols as f64 {
            return None;
        }
        let v = self.heights[r as usize * self.cols + c as usize];
        Some((v != CANOPY_NO_DATA).then_some(f64::from(v)))
    }

    /// Binärformat des Pakets (`canopy.bin`): Kennung, Georeferenz, Grösse, Höhen.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(56 + self.heights.len());
        b.extend_from_slice(CANOPY_MAGIC);
        for v in [self.south_deg, self.west_deg, self.step_lat_deg, self.step_lon_deg] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&(self.rows as u64).to_le_bytes());
        b.extend_from_slice(&(self.cols as u64).to_le_bytes());
        b.extend_from_slice(&self.heights);
        b
    }

    /// Liest das Binärformat.
    pub fn from_bytes(b: &[u8], source: DataSourceRef) -> CoreResult<CanopyGrid> {
        if b.len() < 56 || &b[..8] != CANOPY_MAGIC {
            return Err(invalid("keine Bewuchsdatei (Kennung fehlt)"));
        }
        let f = |i: usize| f64::from_le_bytes(b[8 + 8 * i..16 + 8 * i].try_into().unwrap_or([0; 8]));
        let u = |i: usize| u64::from_le_bytes(b[8 + 8 * i..16 + 8 * i].try_into().unwrap_or([0; 8]));
        let (rows, cols) = (u(4) as usize, u(5) as usize);
        if rows == 0 || cols == 0 || rows.checked_mul(cols) != Some(b.len() - 56) {
            return Err(invalid("Grösse stimmt nicht"));
        }
        let g = CanopyGrid {
            south_deg: f(0),
            west_deg: f(1),
            step_lat_deg: f(2),
            step_lon_deg: f(3),
            rows,
            cols,
            heights: b[56..].to_vec(),
            source,
        };
        if !(g.step_lat_deg > 0.0 && g.step_lon_deg > 0.0 && g.south_deg.is_finite() && g.west_deg.is_finite()) {
            return Err(invalid("Georeferenz ungültig"));
        }
        Ok(g)
    }
}

/// Lokale Tangentialebene um den Beobachter.
#[derive(Debug, Clone, Copy)]
struct Plane {
    lat0: f64,
    lon0: f64,
    /// Meter je Grad Breite.
    m_lat: f64,
    /// Meter je Grad Länge.
    m_lon: f64,
    /// Gaussscher Krümmungsradius [m].
    r: f64,
}

impl Plane {
    fn new(lat_deg: f64, lon_deg: f64) -> Plane {
        let e2 = WGS84.e2();
        let lat = lat_deg.to_radians();
        let w2 = 1.0 - e2 * lat.sin().powi(2);
        let n = WGS84.a / w2.sqrt();
        let m = WGS84.a * (1.0 - e2) / (w2 * w2.sqrt());
        Plane {
            lat0: lat_deg,
            lon0: lon_deg,
            m_lat: m.to_radians(),
            m_lon: (n * lat.cos()).to_radians(),
            r: (m * n).sqrt(),
        }
    }
    /// (Ost, Nord) [m].
    fn xy(&self, lat: f64, lon: f64) -> (f64, f64) {
        ((lon - self.lon0) * self.m_lon, (lat - self.lat0) * self.m_lat)
    }
    fn latlon(&self, x: f64, y: f64) -> (f64, f64) {
        (self.lat0 + y / self.m_lat, self.lon0 + x / self.m_lon)
    }
    /// Scheinbarer Höhenwinkel [°] eines Punkts in Entfernung `d` mit Höhenunterschied `dh`.
    fn elevation_deg(&self, d: f64, dh: f64, k: f64) -> f64 {
        ((dh - d * d / (2.0 * self.r)).atan2(d) + k * d / (2.0 * self.r)).to_degrees()
    }
}

fn azimuth_deg(x: f64, y: f64) -> f64 {
    x.atan2(y).to_degrees().rem_euclid(360.0)
}

/// Punkt einer Hinderniskante.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObstaclePoint {
    /// Azimut [°].
    pub azimuth_deg: f64,
    /// Höhenwinkel der Oberkante [°]; −90°, wenn in dieser Richtung kein Hindernis bekannt ist.
    pub elevation_deg: f64,
    /// Entfernung des kantenbildenden Hindernisses [m] (0 ohne Hindernis).
    pub distance_m: f64,
    /// Höhe des Hindernisses über Grund [m] (0 ohne Hindernis).
    pub height_m: f64,
    /// Unsicher: Gebäudehöhe angenommen (keine Höhenangabe) bzw. Bewuchs näher als [`NEAR_UNCERTAIN_M`]
    /// (Lage im 10-m-Raster unsicher).
    pub estimated: bool,
}

/// Eine Ebene der Hindernis-Silhouette.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObstacleLayer {
    /// Ebene.
    pub kind: ObstacleKind,
    /// Abdeckung im Umkreis.
    pub coverage: Coverage,
    /// Anteil des Umkreises mit Daten (0…1).
    pub covered_fraction: f64,
    /// Umkreis [m].
    pub radius_m: f64,
    /// Kante je Azimut (alle Azimute, 0° bis 360° − Schritt).
    pub points: Vec<ObstaclePoint>,
    /// Berücksichtigte Objekte (Gebäude bzw. Rasterzellen mit Bewuchs).
    pub objects: usize,
    /// Davon unsicher: Gebäude mit angenommener Höhe bzw. Bewuchszellen näher als [`NEAR_UNCERTAIN_M`].
    pub estimated: usize,
    /// Datenquelle (fehlt ohne Daten).
    pub source: Option<DataSourceRef>,
    /// Hinweis zur Ebene (deutsch).
    pub note: String,
}

/// Hindernis-Silhouetten rund um den Beobachter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObstacleHorizon {
    /// Azimutschritt [°].
    pub step_deg: f64,
    /// Gebäude.
    pub buildings: ObstacleLayer,
    /// Bewuchs.
    pub vegetation: ObstacleLayer,
    /// Oberfläche (swisstopo); ohne Paket «keine Daten».
    #[serde(default = "no_surface_layer")]
    pub surface: ObstacleLayer,
    /// Aussage zur freien Sicht (deutsch); behauptet nie eine garantiert freie Sicht.
    pub statement: String,
}

/// Ebene «Oberfläche» ohne Daten (auch Vorgabe beim Lesen älterer Ergebnisse).
pub fn no_surface_layer() -> ObstacleLayer {
    ObstacleLayer {
        kind: ObstacleKind::Surface,
        coverage: Coverage::None,
        covered_fraction: 0.0,
        radius_m: SURFACE_RADIUS_M,
        points: Vec::new(),
        objects: 0,
        estimated: 0,
        source: None,
        note: "Kein Paket «Oberfläche (swisstopo)» für diesen Ort.".into(),
    }
}

impl ObstacleHorizon {
    /// Höchste Hinderniskante in Richtung `azimuth_deg` (nächster Azimut des Rasters): Ebene und Punkt.
    pub fn edge_at(&self, azimuth_deg: f64) -> Option<(ObstacleKind, ObstaclePoint)> {
        let n = self.buildings.points.len();
        if n == 0 {
            return None;
        }
        let i = ((azimuth_deg.rem_euclid(360.0) / self.step_deg).round() as usize) % n;
        let mut best: Option<(ObstacleKind, ObstaclePoint)> = None;
        for (kind, points) in [
            (ObstacleKind::Building, &self.buildings.points),
            (ObstacleKind::Vegetation, &self.vegetation.points),
            (ObstacleKind::Surface, &self.surface.points),
        ] {
            if let Some(p) = points.get(i) {
                if p.elevation_deg > -89.0 && best.is_none_or(|(_, b)| p.elevation_deg > b.elevation_deg) {
                    best = Some((kind, *p));
                }
            }
        }
        best
    }
}

/// Aussage zur freien Sicht aus der Abdeckung beider Ebenen.
pub fn view_statement(buildings: Coverage, vegetation: Coverage) -> String {
    match (buildings, vegetation) {
        (Coverage::Complete, Coverage::Complete) => "Gebäude und Bewuchs sind im Umkreis erfasst. Die Sicht ist frei, \
             soweit die Daten reichen (OSM-Gebäude können fehlen, Vegetationsstand 2020)."
            .into(),
        (Coverage::None, Coverage::None) => "Gebäude und Bewuchs: keine Daten. Freie Sicht nicht garantiert – \
             nur das Gelände ist geprüft."
            .into(),
        (b, v) => {
            let part = |c: Coverage, name: &str| match c {
                Coverage::Complete => None,
                Coverage::Partial => Some(format!("{name} nur teilweise erfasst")),
                Coverage::None => Some(format!("{name}: keine Daten")),
            };
            let missing: Vec<String> = [part(b, "Gebäude"), part(v, "Bewuchs")].into_iter().flatten().collect();
            format!("{}. Freie Sicht nicht garantiert.", missing.join(", "))
        }
    }
}

struct Bins {
    step: f64,
    points: Vec<ObstaclePoint>,
}

impl Bins {
    fn new(step: f64) -> Bins {
        let n = (360.0 / step).round() as usize;
        Bins {
            step: 360.0 / n as f64,
            points: (0..n)
                .map(|i| ObstaclePoint {
                    azimuth_deg: i as f64 * 360.0 / n as f64,
                    elevation_deg: -90.0,
                    distance_m: 0.0,
                    height_m: 0.0,
                    estimated: false,
                })
                .collect(),
        }
    }
    fn update(&mut self, i: usize, el: f64, d: f64, h: f64, est: bool) {
        let n = self.points.len();
        let p = &mut self.points[i % n];
        if el > p.elevation_deg {
            p.elevation_deg = el;
            p.distance_m = d;
            p.height_m = h;
            p.estimated = est;
        }
    }
    /// Bin-Indizes, deren Mitte im Bogen [a, a + span] liegt (span ≥ 0).
    fn range(&self, a: f64, span: f64) -> impl Iterator<Item = usize> {
        let n = self.points.len() as i64;
        let first = (a / self.step).ceil() as i64;
        let last = ((a + span) / self.step).floor() as i64;
        (first..=last).map(move |i| i.rem_euclid(n) as usize)
    }
    fn nearest(&self, az: f64) -> usize {
        (az / self.step).round() as usize % self.points.len()
    }
}

fn point_in_ring(ring: &[(f64, f64)], x: f64, y: f64) -> bool {
    let mut inside = false;
    let n = ring.len();
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        let (xi, yi) = ring[i];
        let (xj, yj) = ring[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Gebäude in lokalen Koordinaten (Ring in m, Oberkante absolut).
struct LocalBuilding {
    ring: Vec<(f64, f64)>,
    min: (f64, f64),
    max: (f64, f64),
    top_m: f64,
    height_m: f64,
    estimated: bool,
}

/// Bereitet die Gebäude im Umkreis vor. Zweiter Wert: Gebäude ohne Geländehöhe; dritter: enthält den Beobachter.
fn local_buildings(
    plane: &Plane,
    layer: &BuildingLayer,
    dem: &dyn ElevationModel,
    radius: f64,
) -> CoreResult<(Vec<LocalBuilding>, usize, usize)> {
    let mut out = Vec::new();
    let (mut no_ground, mut containing) = (0, 0);
    for f in &layer.footprints {
        if f.ring.len() < 3 || f.height_m.is_nan() || f.height_m <= 0.0 {
            continue;
        }
        let ring: Vec<(f64, f64)> = f.ring.iter().map(|(la, lo)| plane.xy(*la, *lo)).collect();
        if ring.iter().all(|(x, y)| x.hypot(*y) > radius) {
            continue;
        }
        if point_in_ring(&ring, 0.0, 0.0) {
            containing += 1;
            continue;
        }
        let n = ring.len() as f64;
        let (cx, cy) = ring.iter().fold((0.0, 0.0), |(a, b), (x, y)| (a + x / n, b + y / n));
        let (clat, clon) = plane.latlon(cx, cy);
        let Some(ground) = dem.elevation_m(clat, clon)? else {
            no_ground += 1;
            continue;
        };
        let min = ring
            .iter()
            .fold((f64::MAX, f64::MAX), |(a, b), (x, y)| (a.min(*x), b.min(*y)));
        let max = ring
            .iter()
            .fold((f64::MIN, f64::MIN), |(a, b), (x, y)| (a.max(*x), b.max(*y)));
        out.push(LocalBuilding {
            ring,
            min,
            max,
            top_m: ground + f.height_m,
            height_m: f.height_m,
            estimated: f.estimated,
        });
    }
    Ok((out, no_ground, containing))
}

/// Anteil des Kreises (Radius `r`, Mitte (0, 0)) innerhalb eines der Rechtecke (lokale Koordinaten), auf 1 % genau.
fn disc_fraction(plane: &Plane, rects: &[[f64; 4]], r: f64) -> f64 {
    if rects.is_empty() {
        return 0.0;
    }
    let local: Vec<[f64; 4]> = rects
        .iter()
        .map(|b| {
            let (x0, y0) = plane.xy(b[0], b[1]);
            let (x1, y1) = plane.xy(b[2], b[3]);
            [x0, y0, x1, y1]
        })
        .collect();
    let n = 40;
    let (mut inside, mut total) = (0usize, 0usize);
    for i in 0..n {
        for j in 0..n {
            let x = -r + (i as f64 + 0.5) * 2.0 * r / n as f64;
            let y = -r + (j as f64 + 0.5) * 2.0 * r / n as f64;
            if x.hypot(y) > r {
                continue;
            }
            total += 1;
            if local.iter().any(|b| x >= b[0] && x <= b[2] && y >= b[1] && y <= b[3]) {
                inside += 1;
            }
        }
    }
    inside as f64 / total.max(1) as f64
}

fn coverage_of(fraction: f64) -> Coverage {
    if fraction >= COMPLETE_FRACTION {
        Coverage::Complete
    } else if fraction > 0.0 {
        Coverage::Partial
    } else {
        Coverage::None
    }
}

fn building_layer(
    plane: &Plane,
    camera_h: f64,
    layer: Option<&BuildingLayer>,
    dem: &dyn ElevationModel,
    step: f64,
    k: f64,
) -> CoreResult<ObstacleLayer> {
    let mut bins = Bins::new(step);
    let Some(layer) = layer else {
        return Ok(ObstacleLayer {
            kind: ObstacleKind::Building,
            coverage: Coverage::None,
            covered_fraction: 0.0,
            radius_m: BUILDING_RADIUS_M,
            points: bins.points,
            objects: 0,
            estimated: 0,
            source: None,
            note: "Keine Grundkarte mit Gebäuden für diesen Ort.".into(),
        });
    };
    let (buildings, no_ground, containing) = local_buildings(plane, layer, dem, BUILDING_RADIUS_M)?;
    for b in &buildings {
        let dh = b.top_m - camera_h;
        let n = b.ring.len();
        for i in 0..n {
            let (x0, y0) = b.ring[i];
            let (x1, y1) = b.ring[(i + 1) % n];
            let (d0, d1) = (x0.hypot(y0), x1.hypot(y1));
            if d0 > BUILDING_RADIUS_M && d1 > BUILDING_RADIUS_M {
                continue;
            }
            for (x, y, d) in [(x0, y0, d0), (x1, y1, d1)] {
                if d <= BUILDING_RADIUS_M {
                    let el = plane.elevation_deg(d, dh, k);
                    bins.update(bins.nearest(azimuth_deg(x, y)), el, d, b.height_m, b.estimated);
                }
            }
            // Azimute zwischen den Eckpunkten: Strahl schneidet die Kante.
            let (a0, a1) = (azimuth_deg(x0, y0), azimuth_deg(x1, y1));
            let mut span = (a1 - a0).rem_euclid(360.0);
            let start = if span <= 180.0 {
                a0
            } else {
                span = 360.0 - span;
                a1
            };
            let (ex, ey) = (x1 - x0, y1 - y0);
            for bin in bins.range(start, span) {
                let (s, c) = bins.points[bin].azimuth_deg.to_radians().sin_cos();
                // Strahl t·(s, c) = (x0, y0) + u·(ex, ey)
                let det = ex * c - ey * s;
                if det.abs() < 1e-12 {
                    continue;
                }
                let t = (ex * y0 - ey * x0) / det;
                if t <= 0.0 || t > BUILDING_RADIUS_M {
                    continue;
                }
                let el = plane.elevation_deg(t, dh, k);
                bins.update(bin, el, t, b.height_m, b.estimated);
            }
        }
    }
    let fraction = disc_fraction(plane, &layer.covered, BUILDING_RADIUS_M);
    let estimated = buildings.iter().filter(|b| b.estimated).count();
    let mut note = format!(
        "{} Gebäude im Umkreis von {:.0} km, davon {} mit angenommener Höhe ({:.0} m).",
        buildings.len(),
        BUILDING_RADIUS_M / 1000.0,
        estimated,
        DEFAULT_BUILDING_HEIGHT_M
    );
    if containing > 0 {
        note.push_str(" Der Standort liegt in einem Gebäudegrundriss; dieses Gebäude ist nicht berücksichtigt.");
    }
    if no_ground > 0 {
        note.push_str(&format!(" {no_ground} Gebäude ohne Geländehöhe ausgelassen."));
    }
    Ok(ObstacleLayer {
        kind: ObstacleKind::Building,
        coverage: coverage_of(fraction),
        covered_fraction: fraction,
        radius_m: BUILDING_RADIUS_M,
        points: bins.points,
        objects: buildings.len(),
        estimated,
        source: Some(layer.source.clone()),
        note,
    })
}

fn vegetation_layer(
    plane: &Plane,
    camera_h: f64,
    grid: Option<&CanopyGrid>,
    dem: &dyn ElevationModel,
    step: f64,
    k: f64,
) -> CoreResult<ObstacleLayer> {
    let grids: Vec<&CanopyGrid> = grid.into_iter().collect();
    raster_layer(
        ObstacleKind::Vegetation,
        plane,
        camera_h,
        &grids,
        dem,
        step,
        k,
        &RasterParams {
            radius_m: VEGETATION_RADIUS_M,
            min_height_m: VEGETATION_MIN_HEIGHT_M,
            near_exclusion_m: NEAR_EXCLUSION_M,
            near_uncertain_m: NEAR_UNCERTAIN_M,
        },
    )
}

/// Kenngrössen einer Rasterebene.
struct RasterParams {
    radius_m: f64,
    min_height_m: f64,
    near_exclusion_m: f64,
    near_uncertain_m: f64,
}

/// Rasterebene aus einer oder mehreren Kacheln (Mosaik): Bewuchs (ETH, ein Paket) oder Oberfläche (swisstopo, viele
/// Kacheln). Jede Zelle über der Mindesthöhe schiebt die Kante ihres Azimutbereichs nach oben; Zellen ohne Wert zählen
/// nicht als bekannt. Liegen Kacheln überlappend, zählen sie doppelt, was die Kanten nicht verändert.
#[allow(clippy::too_many_arguments)]
fn raster_layer(
    kind: ObstacleKind,
    plane: &Plane,
    camera_h: f64,
    grids: &[&CanopyGrid],
    dem: &dyn ElevationModel,
    step: f64,
    k: f64,
    p: &RasterParams,
) -> CoreResult<ObstacleLayer> {
    let mut bins = Bins::new(step);
    let surface = kind == ObstacleKind::Surface;
    let Some(first) = grids.first() else {
        return Ok(ObstacleLayer {
            kind,
            coverage: Coverage::None,
            covered_fraction: 0.0,
            radius_m: p.radius_m,
            points: bins.points,
            objects: 0,
            estimated: 0,
            source: None,
            note: if surface {
                "Kein Paket «Oberfläche (swisstopo)» für diesen Ort.".into()
            } else {
                "Kein Paket mit Vegetationshöhe für diesen Ort.".into()
            },
        });
    };
    let r = p.radius_m;
    let dlat = r / plane.m_lat;
    let dlon = r / plane.m_lon;
    let cell_area = first.step_lat_deg * plane.m_lat * first.step_lon_deg * plane.m_lon;
    let disc_cells = (std::f64::consts::PI * (r * r - p.near_exclusion_m * p.near_exclusion_m) / cell_area).max(1.0);
    let (mut known, mut objects, mut no_ground, mut near) = (0usize, 0usize, 0usize, 0usize);
    for g in grids {
        let row0 = (((plane.lat0 - dlat) - g.south_deg) / g.step_lat_deg).floor().max(0.0) as usize;
        let row1 = ((((plane.lat0 + dlat) - g.south_deg) / g.step_lat_deg).ceil() as i64).min(g.rows as i64 - 1);
        let col0 = (((plane.lon0 - dlon) - g.west_deg) / g.step_lon_deg).floor().max(0.0) as usize;
        let col1 = ((((plane.lon0 + dlon) - g.west_deg) / g.step_lon_deg).ceil() as i64).min(g.cols as i64 - 1);
        let half_cell = (g.step_lat_deg * plane.m_lat).max(g.step_lon_deg * plane.m_lon) / 2.0;
        if row1 < row0 as i64 || col1 < col0 as i64 {
            continue;
        }
        for row in row0..=row1 as usize {
            let lat = g.south_deg + row as f64 * g.step_lat_deg;
            for col in col0..=col1 as usize {
                let v = g.heights[row * g.cols + col];
                if v == CANOPY_NO_DATA {
                    continue;
                }
                let lon = g.west_deg + col as f64 * g.step_lon_deg;
                let (x, y) = plane.xy(lat, lon);
                let d = x.hypot(y);
                if !(p.near_exclusion_m..=r).contains(&d) {
                    continue;
                }
                known += 1;
                let h = f64::from(v);
                if h < p.min_height_m {
                    continue;
                }
                let Some(ground) = dem.elevation_m(lat, lon)? else {
                    no_ground += 1;
                    continue;
                };
                objects += 1;
                let unsure = d < p.near_uncertain_m;
                near += usize::from(unsure);
                let el = plane.elevation_deg(d, ground + h - camera_h, k);
                let az = azimuth_deg(x, y);
                let w = (half_cell / d).atan().to_degrees();
                bins.update(bins.nearest(az), el, d, h, unsure);
                for bin in bins.range(az - w, 2.0 * w) {
                    bins.update(bin, el, d, h, unsure);
                }
            }
        }
    }
    let fraction = (known as f64 / disc_cells).min(1.0);
    let mut note = String::new();
    if fraction < COMPLETE_FRACTION {
        note.push_str(&if surface {
            format!(
                "{:.0} % der Zellen im Umkreis ohne Wert oder ausserhalb der geladenen Kacheln. ",
                (1.0 - fraction) * 100.0
            )
        } else {
            format!(
                "{:.0} % der Zellen im Umkreis ohne Wert (in den ETH-Daten u. a. Seen und Ortskerne) oder ausserhalb \
                 des Pakets. ",
                (1.0 - fraction) * 100.0
            )
        });
    }
    note.push_str(&if surface {
        format!(
            "{objects} Rasterzellen (2 m) ab {:.0} m über Grund im Umkreis von {:.1} km, davon {near} näher als {:.0} m \
             (Lage unsicher); Zellen näher als {:.0} m ausgelassen. Gebäude, Bäume und Brücken sind nicht getrennt.",
            p.min_height_m,
            r / 1000.0,
            p.near_uncertain_m,
            p.near_exclusion_m
        )
    } else {
        format!(
            "{objects} Rasterzellen mit Bewuchs ab {:.0} m im Umkreis von {:.0} km, davon {near} näher als {:.0} m \
             (Lage unsicher); Zellen näher als {:.0} m ausgelassen.",
            p.min_height_m,
            r / 1000.0,
            p.near_uncertain_m,
            p.near_exclusion_m
        )
    });
    if no_ground > 0 {
        note.push_str(&format!(" {no_ground} Zellen ohne Geländehöhe ausgelassen."));
    }
    Ok(ObstacleLayer {
        kind,
        coverage: coverage_of(fraction),
        covered_fraction: fraction,
        radius_m: r,
        points: bins.points,
        objects,
        estimated: near,
        source: Some(first.source.clone()),
        note,
    })
}

fn check_step(step_deg: f64) -> CoreResult<()> {
    if !step_deg.is_finite() {
        return Err(CoreError::NonFiniteValue { field: "stepDeg" });
    }
    if !(0.05..=5.0).contains(&step_deg) {
        return Err(CoreError::ValueOutOfRange {
            field: "stepDeg",
            reason: "Schritt 0,05° bis 5°",
        });
    }
    Ok(())
}

/// Hindernis-Silhouetten (Gebäude, Bewuchs) rund um `camera` (absolute Höhe im Bezug von `dem`).
pub fn obstacle_horizon(
    camera: &GeodeticPosition,
    dem: &dyn ElevationModel,
    buildings: Option<&BuildingLayer>,
    canopy: Option<&CanopyGrid>,
    step_deg: f64,
    model: RefractionModel,
) -> CoreResult<CalculationResult<ObstacleHorizon>> {
    obstacle_horizon_with_surface(camera, dem, buildings, canopy, &[], step_deg, model)
}

/// Wie [`obstacle_horizon`], zusätzlich mit der Ebene «Oberfläche» (swissSURFACE3D) aus mehreren Kacheln (Mosaik;
/// leer = keine Daten).
pub fn obstacle_horizon_with_surface(
    camera: &GeodeticPosition,
    dem: &dyn ElevationModel,
    buildings: Option<&BuildingLayer>,
    canopy: Option<&CanopyGrid>,
    surface: &[&CanopyGrid],
    step_deg: f64,
    model: RefractionModel,
) -> CoreResult<CalculationResult<ObstacleHorizon>> {
    let model = model.validate()?;
    check_step(step_deg)?;
    if camera.height.reference != dem.vertical_reference() {
        return Err(CoreError::HeightReferenceMismatch {
            reference: camera.height.reference.as_str(),
            reason: "Kamera und Höhenmodell müssen denselben Höhenbezug haben",
        });
    }
    let k = model.atmosphere().terrain_k;
    let plane = Plane::new(camera.latitude().degrees(), camera.longitude().degrees());
    let h = camera.height.meters;
    let b = building_layer(&plane, h, buildings, dem, step_deg, k)?;
    let v = vegetation_layer(&plane, h, canopy, dem, step_deg, k)?;
    let sf = if surface.is_empty() {
        no_surface_layer()
    } else {
        raster_layer(
            ObstacleKind::Surface,
            &plane,
            h,
            surface,
            dem,
            step_deg,
            k,
            &RasterParams {
                radius_m: SURFACE_RADIUS_M,
                min_height_m: SURFACE_MIN_HEIGHT_M,
                near_exclusion_m: SURFACE_NEAR_EXCLUSION_M,
                near_uncertain_m: SURFACE_NEAR_UNCERTAIN_M,
            },
        )?
    };
    let mut statement = view_statement(b.coverage, v.coverage);
    if !surface.is_empty() {
        statement.push_str(&format!(
            " Oberfläche (swisstopo, {:.1} km): {}.",
            SURFACE_RADIUS_M / 1000.0,
            match sf.coverage {
                Coverage::Complete => "im Umkreis erfasst, Gebäude und Bäume nicht getrennt",
                Coverage::Partial => "nur teilweise erfasst",
                Coverage::None => "keine Daten",
            }
        ));
    }
    let mut warnings = Vec::new();
    if b.coverage != Coverage::Complete || v.coverage != Coverage::Complete {
        warnings.push(Warning::new(WarningCode::IncompleteData, statement.clone()));
    }
    if b.estimated > 0 {
        warnings.push(Warning::new(
            WarningCode::ApproximateModel,
            format!(
                "{} Gebäude ohne Höhenangabe mit {:.0} m angenommen.",
                b.estimated, DEFAULT_BUILDING_HEIGHT_M
            ),
        ));
    }
    let mut sources = vec![dem.source()];
    sources.extend(b.source.clone());
    sources.extend(v.source.clone());
    sources.extend(sf.source.clone());
    Ok(CalculationResult {
        schema_version: CALCULATION_RESULT_SCHEMA_VERSION,
        value: ObstacleHorizon {
            step_deg: 360.0 / b.points.len() as f64,
            buildings: b,
            vegetation: v,
            surface: sf,
            statement,
        },
        units: units_map(&[
            ("*.points[].azimuthDeg", "deg"),
            ("*.points[].elevationDeg", "deg"),
            ("*.points[].distanceM", "m"),
            ("*.points[].heightM", "m"),
            ("*.radiusM", "m"),
        ]),
        method: MethodInfo {
            id: "geo.obstacles.footprint-canopy".into(),
            description: format!(
                "Gebäudekanten (Grundriss + Höhe) und Bewuchsraster über dem Höhenmodell, Tangentialebene mit \
                 Erdkrümmung, Refraktion k·d/(2R); Modell {}",
                model.describe()
            ),
            implementation_version: IMPLEMENTATION_VERSION.into(),
        },
        sources,
        uncertainty: Uncertainty::unknown(
            "Gebäudehöhen aus OpenStreetMap lückenhaft; Vegetationshöhe Stand 2020 mit einigen Metern Unsicherheit; \
             Fusspunkt aus dem Oberflächenmodell (enthält Wald und Gebäude teilweise, Hindernisse eher zu hoch)",
        ),
        warnings,
        calculated_at: None,
    })
}

/// Erstes Hindernis einer Ebene auf der Sichtlinie.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObstacleHit {
    /// Entfernung vom Beobachter [m].
    pub distance_m: f64,
    /// Höhe des Hindernisses über Grund [m].
    pub height_m: f64,
    /// Um so viel ragt das Hindernis über die Sichtlinie [m].
    pub above_line_m: f64,
    /// Unsicher: Gebäudehöhe angenommen bzw. Bewuchs näher als [`NEAR_UNCERTAIN_M`].
    pub estimated: bool,
}

/// Prüfung einer Ebene entlang der Sichtlinie.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineCheck {
    /// Ebene.
    pub kind: ObstacleKind,
    /// Abdeckung entlang der geprüften Strecke.
    pub coverage: Coverage,
    /// Bis zu dieser Entfernung geprüft [m] (Umkreis der Ebene oder Zielentfernung).
    pub checked_to_m: f64,
    /// Erstes Hindernis über der Sichtlinie; `None` = keines gefunden (nur aussagekräftig bei voller Abdeckung).
    pub blocked: Option<ObstacleHit>,
    /// Kleinster Abstand der Sichtlinie über einem Hindernis dieser Ebene [m] (`None` ohne Hindernis).
    pub min_clearance_m: Option<f64>,
}

/// Prüfung der Sichtlinie gegen die Ebene «Oberfläche» ohne Daten (auch Vorgabe beim Lesen älterer Ergebnisse).
pub fn no_surface_check() -> LineCheck {
    LineCheck {
        kind: ObstacleKind::Surface,
        coverage: Coverage::None,
        checked_to_m: 0.0,
        blocked: None,
        min_clearance_m: None,
    }
}

/// Prüfung der Sichtlinie gegen die Ebenen Gebäude, Bewuchs und Oberfläche.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SightObstacles {
    /// Gebäude.
    pub buildings: LineCheck,
    /// Bewuchs.
    pub vegetation: LineCheck,
    /// Oberfläche (swisstopo); ohne Kacheln «keine Daten».
    #[serde(default = "no_surface_check")]
    pub surface: LineCheck,
    /// `true`, wenn eine Ebene ein Hindernis über der Sichtlinie meldet.
    pub blocked: bool,
    /// Aussage (deutsch); behauptet nie eine garantiert freie Sicht.
    pub statement: String,
}

/// Prüft die Sichtlinie `camera` → `target` (beide absolut im Bezug von `dem`) gegen Gebäude und Bewuchs.
/// Geprüft wird je Ebene bis zu ihrem Umkreis bzw. bis zum Ziel; Hindernisse in den letzten 15 m vor dem
/// Ziel zählen nicht (das Ziel selbst kann ein Gebäude sein).
pub fn obstacles_on_line(
    camera: &GeodeticPosition,
    target: &GeodeticPosition,
    dem: &dyn ElevationModel,
    buildings: Option<&BuildingLayer>,
    canopy: Option<&CanopyGrid>,
    model: RefractionModel,
) -> CoreResult<SightObstacles> {
    obstacles_on_line_with_surface(camera, target, dem, buildings, canopy, &[], model)
}

/// Wie [`obstacles_on_line`], zusätzlich gegen die Ebene «Oberfläche» (swissSURFACE3D, Kacheln als Mosaik; leer =
/// keine Daten).
pub fn obstacles_on_line_with_surface(
    camera: &GeodeticPosition,
    target: &GeodeticPosition,
    dem: &dyn ElevationModel,
    buildings: Option<&BuildingLayer>,
    canopy: Option<&CanopyGrid>,
    surface: &[&CanopyGrid],
    model: RefractionModel,
) -> CoreResult<SightObstacles> {
    let model = model.validate()?;
    let k = model.atmosphere().terrain_k;
    let plane = Plane::new(camera.latitude().degrees(), camera.longitude().degrees());
    let g = crate::geodesic::geodesic_inverse(
        camera.latitude().degrees(),
        camera.longitude().degrees(),
        target.latitude().degrees(),
        target.longitude().degrees(),
    )?;
    let total = g.distance_m;
    let (sa, ca) = g.azimuth_deg.to_radians().sin_cos();
    let h0 = camera.height.meters;
    // Höhenwinkel des Ziels in der gleichen Näherung (für die Strecke bis 2 km ausreichend genau).
    let target_el = plane.elevation_deg(total.max(1e-6), target.height.meters - h0, k);
    let end_margin = NEAR_EXCLUSION_M;

    // Gebäude entlang des Korridors vorfiltern.
    let b_check = {
        let to = BUILDING_RADIUS_M.min((total - end_margin).max(0.0));
        let mut check = LineCheck {
            kind: ObstacleKind::Building,
            coverage: Coverage::None,
            checked_to_m: to,
            blocked: None,
            min_clearance_m: None,
        };
        if let Some(layer) = buildings {
            let (list, _, _) = local_buildings(&plane, layer, dem, BUILDING_RADIUS_M)?;
            let (ex, ey) = (sa * to, ca * to);
            let near: Vec<&LocalBuilding> = list
                .iter()
                .filter(|b| {
                    b.max.0 >= ex.min(0.0) && b.min.0 <= ex.max(0.0) && b.max.1 >= ey.min(0.0) && b.min.1 <= ey.max(0.0)
                })
                .collect();
            let mut s = LINE_STEP_M;
            while s <= to {
                let (x, y) = (sa * s, ca * s);
                for b in &near {
                    if x < b.min.0 || x > b.max.0 || y < b.min.1 || y > b.max.1 || !point_in_ring(&b.ring, x, y) {
                        continue;
                    }
                    let el = plane.elevation_deg(s, b.top_m - h0, k);
                    let above = (el - target_el).to_radians() * s;
                    check.min_clearance_m = Some(check.min_clearance_m.map_or(-above, |c: f64| c.min(-above)));
                    if above > 0.0 && check.blocked.is_none() {
                        check.blocked = Some(ObstacleHit {
                            distance_m: s,
                            height_m: b.height_m,
                            above_line_m: above,
                            estimated: b.estimated,
                        });
                    }
                }
                s += LINE_STEP_M;
            }
            let rects: Vec<[f64; 4]> = layer.covered.clone();
            let (lat_e, lon_e) = plane.latlon(ex, ey);
            let inside = |lat: f64, lon: f64| {
                rects
                    .iter()
                    .any(|b| lat >= b[0] && lat <= b[2] && lon >= b[1] && lon <= b[3])
            };
            check.coverage = match (inside(plane.lat0, plane.lon0), inside(lat_e, lon_e)) {
                (true, true) => Coverage::Complete,
                (false, false) => Coverage::None,
                _ => Coverage::Partial,
            };
        }
        check
    };

    let v_check = {
        let to = VEGETATION_RADIUS_M.min((total - end_margin).max(0.0));
        let mut check = LineCheck {
            kind: ObstacleKind::Vegetation,
            coverage: Coverage::None,
            checked_to_m: to,
            blocked: None,
            min_clearance_m: None,
        };
        if let Some(grid) = canopy {
            let (mut samples, mut known) = (0usize, 0usize);
            let mut s = NEAR_EXCLUSION_M;
            while s <= to {
                samples += 1;
                let (lat, lon) = plane.latlon(sa * s, ca * s);
                if let Some(Some(h)) = grid.height_at(lat, lon) {
                    known += 1;
                    if h >= VEGETATION_MIN_HEIGHT_M {
                        if let Some(ground) = dem.elevation_m(lat, lon)? {
                            let el = plane.elevation_deg(s, ground + h - h0, k);
                            let above = (el - target_el).to_radians() * s;
                            check.min_clearance_m = Some(check.min_clearance_m.map_or(-above, |c: f64| c.min(-above)));
                            if above > 0.0 && check.blocked.is_none() {
                                check.blocked = Some(ObstacleHit {
                                    distance_m: s,
                                    height_m: h,
                                    above_line_m: above,
                                    estimated: s < NEAR_UNCERTAIN_M,
                                });
                            }
                        }
                    }
                }
                s += LINE_STEP_M;
            }
            check.coverage = if samples == 0 {
                Coverage::Complete
            } else {
                coverage_of(known as f64 / samples as f64)
            };
        }
        check
    };
    let s_check = {
        let to = SURFACE_RADIUS_M.min((total - end_margin).max(0.0));
        let mut check = no_surface_check();
        check.checked_to_m = to;
        if !surface.is_empty() {
            let (mut samples, mut known) = (0usize, 0usize);
            let mut s = SURFACE_NEAR_EXCLUSION_M;
            while s <= to {
                samples += 1;
                let (lat, lon) = plane.latlon(sa * s, ca * s);
                // Mosaik: die erste Kachel, die den Punkt enthält
                if let Some(Some(h)) = surface.iter().find_map(|g| g.height_at(lat, lon)) {
                    known += 1;
                    if h >= SURFACE_MIN_HEIGHT_M {
                        if let Some(ground) = dem.elevation_m(lat, lon)? {
                            let el = plane.elevation_deg(s, ground + h - h0, k);
                            let above = (el - target_el).to_radians() * s;
                            check.min_clearance_m = Some(check.min_clearance_m.map_or(-above, |c: f64| c.min(-above)));
                            if above > 0.0 && check.blocked.is_none() {
                                check.blocked = Some(ObstacleHit {
                                    distance_m: s,
                                    height_m: h,
                                    above_line_m: above,
                                    estimated: s < SURFACE_NEAR_UNCERTAIN_M,
                                });
                            }
                        }
                    }
                }
                s += LINE_STEP_M;
            }
            check.coverage = if samples == 0 {
                Coverage::Complete
            } else {
                coverage_of(known as f64 / samples as f64)
            };
        }
        check
    };
    let blocked = b_check.blocked.is_some() || v_check.blocked.is_some() || s_check.blocked.is_some();
    let statement = if blocked {
        let what: Vec<String> = [&b_check, &v_check, &s_check]
            .iter()
            .filter_map(|c| {
                c.blocked.map(|h| {
                    let (name, unsure) = match c.kind {
                        ObstacleKind::Building => ("Gebäude", ", Höhe geschätzt"),
                        ObstacleKind::Vegetation => ("Bewuchs", ", Lage unsicher"),
                        ObstacleKind::Surface => ("Oberfläche", ", Lage unsicher"),
                    };
                    format!(
                        "{name} in {:.0} m Entfernung ({:.0} m über der Sichtlinie{})",
                        h.distance_m,
                        h.above_line_m,
                        if h.estimated { unsure } else { "" }
                    )
                })
            })
            .collect();
        format!("Verdeckt durch {}.", what.join(" und "))
    } else {
        let mut t = view_statement(b_check.coverage, v_check.coverage);
        if !surface.is_empty() {
            t.push_str(&format!(
                " Oberfläche (swisstopo, {:.1} km): {}.",
                SURFACE_RADIUS_M / 1000.0,
                match s_check.coverage {
                    Coverage::Complete => "entlang der Sichtlinie erfasst, Gebäude und Bäume nicht getrennt",
                    Coverage::Partial => "nur teilweise erfasst",
                    Coverage::None => "keine Daten",
                }
            ));
        }
        t
    };
    Ok(SightObstacles {
        buildings: b_check,
        vegetation: v_check,
        surface: s_check,
        blocked,
        statement,
    })
}

#[cfg(test)]
mod tests {

    fn grid(values: Vec<f32>, reference: pp_core::coords::VerticalReference) -> GridDem {
        GridDem::new(
            46.0,
            8.0,
            2.0 / 111_000.0,
            2.0 / 77_000.0,
            2,
            3,
            values,
            reference,
            DataSourceRef {
                id: "swisstopo-geodata".into(),
                version: "1".into(),
            },
        )
        .expect("Gitter")
    }

    #[test]
    fn above_ground_is_surface_minus_ground_with_clear_limits() {
        use pp_core::coords::VerticalReference::Ln02;
        let src = || DataSourceRef {
            id: "swisstopo-geodata".into(),
            version: "1".into(),
        };
        let ground = grid(vec![1000.0, 1000.0, 1000.0, 1000.0, 1000.0, 1000.0], Ln02);
        // Gebäude 12,4 m; Rauschen -0,8 m → 0; Wert fehlt; 300 m (unsinnig) → keine Daten; 0 m; 25,6 m
        let surface = grid(vec![1012.4, 999.2, f32::NAN, 1300.0, 1000.0, 1025.6], Ln02);
        let g = CanopyGrid::above_ground(&surface, &ground, src()).expect("Höhe über Grund");
        // Die Ablesung ist bilinear: ein fehlender Wert nimmt auch Nachbarzellen die Daten (hier Zelle 1, 2)
        assert_eq!(
            g.heights,
            vec![12, 0, CANOPY_NO_DATA, CANOPY_NO_DATA, 0, CANOPY_NO_DATA]
        );
        assert_eq!((g.rows, g.cols), (2, 3));
        assert!((g.south_deg - 46.0).abs() < 1e-12 && (g.west_deg - 8.0).abs() < 1e-12);
        assert_eq!(g.height_at(46.0, 8.0), Some(Some(12.0)));
        // fehlendes Gelände → keine Daten
        let hole = grid(vec![1000.0, f32::NAN, 1000.0, 1000.0, 1000.0, 1000.0], Ln02);
        let g2 = CanopyGrid::above_ground(&surface, &hole, src()).expect("mit Loch");
        assert_eq!(g2.heights[1], CANOPY_NO_DATA);
    }

    #[test]
    fn above_ground_reads_the_surface_between_cells_and_refuses_other_references() {
        use pp_core::coords::VerticalReference::{EllipsoidWgs84, Ln02};
        let src = || DataSourceRef {
            id: "swisstopo-geodata".into(),
            version: "1".into(),
        };
        let ground = grid(vec![1000.0; 6], Ln02);
        // Oberfläche um eine halbe Zelle (in Länge) versetzt: 1010 | 1030 → Mitte 1020 → 20 m
        let surface = GridDem::new(
            46.0,
            8.0 + 1.0 / 77_000.0,
            2.0 / 111_000.0,
            2.0 / 77_000.0,
            2,
            3,
            vec![1010.0, 1030.0, 1030.0, 1010.0, 1030.0, 1030.0],
            Ln02,
            src(),
        )
        .expect("Gitter");
        let g = CanopyGrid::above_ground(&surface, &ground, src()).expect("versetzt");
        // Westrand der Oberfläche liegt eine halbe Zelle östlich → dort keine Daten
        assert_eq!(g.heights, vec![CANOPY_NO_DATA, 20, 30, CANOPY_NO_DATA, 20, 30]);
        let other_ref = grid(vec![0.0; 6], EllipsoidWgs84);
        assert!(CanopyGrid::above_ground(&other_ref, &ground, src()).is_err());
    }
    use super::*;

    #[test]
    fn canopy_bytes_round_trip_and_lookup() {
        let w = GridWindow {
            south_deg: 46.0,
            west_deg: 7.0,
            step_lat_deg: 0.001,
            step_lon_deg: 0.002,
            rows: 2,
            cols: 3,
            values: vec![0.0, 12.4, f32::NAN, 300.0, 25.0, 1.0],
        };
        let src = DataSourceRef {
            id: "synthetic-test-data".into(),
            version: "obstacles".into(),
        };
        let g = CanopyGrid::from_window(w, src.clone()).expect("Raster");
        assert_eq!(g.heights, vec![0, 12, 255, 255, 25, 1]);
        let back = CanopyGrid::from_bytes(&g.to_bytes(), src.clone()).expect("lesbar");
        assert_eq!(back, g);
        assert_eq!(g.height_at(46.0, 7.002), Some(Some(12.0)));
        assert_eq!(g.height_at(46.0004, 7.0041), Some(None));
        assert_eq!(g.height_at(46.001, 7.002), Some(Some(25.0)));
        assert_eq!(g.height_at(45.9, 7.0), None);
        assert!(CanopyGrid::from_bytes(b"PPCANOP1", src).is_err());
    }

    #[test]
    fn statement_never_claims_free_view_without_data() {
        for (b, v) in [
            (Coverage::None, Coverage::None),
            (Coverage::Complete, Coverage::None),
            (Coverage::Partial, Coverage::Complete),
        ] {
            assert!(view_statement(b, v).contains("nicht garantiert"), "{b:?} {v:?}");
        }
        assert!(!view_statement(Coverage::Complete, Coverage::Complete).contains("garantiert"));
    }

    #[test]
    fn point_in_ring_square() {
        let sq = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        assert!(point_in_ring(&sq, 5.0, 5.0));
        assert!(!point_in_ring(&sq, 15.0, 5.0));
    }
}
