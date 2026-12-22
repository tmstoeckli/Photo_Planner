//! Gehzeit über das Wegnetz der Grundkarte (SRCH-002 «Erreichbarkeit»).
//!
//! Aus den Kacheln der Grundkarte (Protomaps, OpenStreetMap, ODbL) wird die Ebene `roads` gelesen und zu einem
//! Netz verbunden; Autobahnen, Bahnen und Seilbahnen zählen nicht. Die Gehzeit folgt der Wanderfunktion von Tobler
//! (1993): `v = 6 · exp(−3,5 · |s + 0,05|)` km/h mit der Steigung `s` entlang der Kante; Treppen gehen halb so
//! schnell. Höhen liefert das Höhenmodell. Nicht berücksichtigt sind Pausen, Gepäck, Schnee und der Zustand
//! der Wege. Vom Ausgangspunkt zum nächsten Weg und vom letzten Weg zum Ziel gilt Gehen im freien Gelände mit
//! 4 km/h (Luftlinie).
//!
//! Die Kacheln benachbarter Ausschnitte überlappen sich leicht und sind auf etwa 0,4 m gerundet; Punkte, die
//! näher als 1,5 m beieinanderliegen, gelten als derselbe Knoten.

use crate::fetch::RangeSource;
use crate::mvt::{self, GeomType};
use crate::pmtiles::{self, Reader};
use crate::{BBox, OfflineError, OfflineResult};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

/// Zoomstufe, auf der die Wege gelesen werden (die feinste der Grundkarte).
pub const ROAD_ZOOM: u8 = 14;
/// Grösster Umkreis um den Ausgangspunkt [m].
pub const MAX_RADIUS_M: f64 = 25_000.0;
/// Höchstzahl gelesener Kacheln.
pub const MAX_TILES: usize = 2500;
/// Geschwindigkeit im freien Gelände [km/h].
pub const OFF_PATH_KMH: f64 = 4.0;
/// Weiteste Entfernung vom Ausgangspunkt zum nächsten Weg [m].
pub const SNAP_START_M: f64 = 300.0;
/// Weiteste Entfernung eines Ziels zum nächsten erreichten Weg [m].
pub const SNAP_TARGET_M: f64 = 200.0;
const MERGE_M: f64 = 1.5;
const M_PER_DEG: f64 = 111_320.0;

/// Gehgeschwindigkeit nach Tobler [km/h] bei Steigung `slope` (Höhe pro Strecke, begrenzt auf ±0,6).
pub fn tobler_kmh(slope: f64) -> f64 {
    6.0 * (-3.5 * (slope.clamp(-0.6, 0.6) + 0.05).abs()).exp()
}

/// Faktor auf der Geschwindigkeit je Wegart oder `None`, wenn man dort nicht geht.
fn walk_factor(kind: &str, detail: &str) -> Option<f64> {
    match kind {
        "path" => Some(if detail == "steps" { 0.5 } else { 1.0 }),
        "minor_road" => Some(1.0),
        "major_road" => (!detail.starts_with("motorway") && !detail.starts_with("trunk")).then_some(1.0),
        "other" => matches!(detail, "living_street" | "pedestrian").then_some(1.0),
        _ => None,
    }
}

/// Rechenstand und Umfang des Netzes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Stats {
    /// Gelesene Kacheln.
    pub tiles: usize,
    /// Kacheln des Gebiets, die in keinem Paket liegen.
    pub tiles_missing: usize,
    /// Knoten im Netz.
    pub nodes: usize,
    /// Knoten, die innerhalb der Höchstzeit erreichbar sind.
    pub reached: usize,
}

/// Gehzeit [min] vom Ausgangspunkt zu jedem erreichten Knoten.
pub struct WalkingField {
    pts: Vec<(f64, f64)>,
    minutes: Vec<f32>,
    grid: HashMap<(i32, i32), Vec<u32>>,
    lat0: f64,
    /// Umfang des Netzes.
    pub stats: Stats,
}

const COARSE_M: f64 = 100.0;

impl WalkingField {
    /// Gehzeit [min] zum Punkt: bis zum nächsten erreichten Knoten im Umkreis `SNAP_TARGET_M`, dann im freien Gelände.
    /// `None`, wenn kein erreichter Weg nahe genug liegt.
    pub fn minutes_at(&self, lat: f64, lon: f64) -> Option<f64> {
        let (cy, cx) = coarse_cell(lat, lon, self.lat0);
        let mut best: Option<f64> = None;
        for dy in -2..=2 {
            for dx in -2..=2 {
                for &i in self.grid.get(&(cy + dy, cx + dx)).into_iter().flatten() {
                    let (la, lo) = self.pts[i as usize];
                    let d = dist_m(lat, lon, la, lo, self.lat0);
                    if d <= SNAP_TARGET_M {
                        let t = f64::from(self.minutes[i as usize]) + d / (OFF_PATH_KMH * 1000.0 / 60.0);
                        best = Some(best.map_or(t, |b| b.min(t)));
                    }
                }
            }
        }
        best
    }
}

fn dist_m(lat1: f64, lon1: f64, lat2: f64, lon2: f64, lat0: f64) -> f64 {
    let dy = (lat2 - lat1) * M_PER_DEG;
    let dx = (lon2 - lon1) * M_PER_DEG * lat0.to_radians().cos();
    dx.hypot(dy)
}

fn cell(lat: f64, lon: f64, lat0: f64, size_m: f64) -> (i32, i32) {
    (
        (lat * M_PER_DEG / size_m).floor() as i32,
        (lon * M_PER_DEG * lat0.to_radians().cos() / size_m).floor() as i32,
    )
}

fn coarse_cell(lat: f64, lon: f64, lat0: f64) -> (i32, i32) {
    cell(lat, lon, lat0, COARSE_M)
}

#[derive(PartialEq)]
struct State(f32, u32);
impl Eq for State {}
impl Ord for State {
    fn cmp(&self, o: &Self) -> Ordering {
        o.0.total_cmp(&self.0).then_with(|| o.1.cmp(&self.1))
    }
}
impl PartialOrd for State {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

struct Net {
    pts: Vec<(f64, f64)>,
    adj: Vec<Vec<(u32, f32, f32)>>,
    fine: HashMap<(i32, i32), Vec<u32>>,
    lat0: f64,
}

impl Net {
    fn node(&mut self, lat: f64, lon: f64) -> u32 {
        let (cy, cx) = cell(lat, lon, self.lat0, MERGE_M * 2.0);
        for dy in -1..=1 {
            for dx in -1..=1 {
                for &i in self.fine.get(&(cy + dy, cx + dx)).into_iter().flatten() {
                    let (la, lo) = self.pts[i as usize];
                    if dist_m(lat, lon, la, lo, self.lat0) <= MERGE_M {
                        return i;
                    }
                }
            }
        }
        let i = self.pts.len() as u32;
        self.pts.push((lat, lon));
        self.adj.push(Vec::new());
        self.fine.entry((cy, cx)).or_default().push(i);
        i
    }
}

/// Schneidet einen Linienzug auf den eigenen Bereich der Kachel (`0..=extent`) zu. Kacheln tragen einen Puffer
/// über den Rand hinaus; ohne Zuschnitt lägen die Punkte der Nachbarkacheln nicht aufeinander.
fn clip_to_tile(line: &[(i32, i32)], extent: f64) -> Vec<Vec<(f64, f64)>> {
    let mut out: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut cur: Vec<(f64, f64)> = Vec::new();
    for w in line.windows(2) {
        let (x0, y0) = (f64::from(w[0].0), f64::from(w[0].1));
        let (x1, y1) = (f64::from(w[1].0), f64::from(w[1].1));
        let (dx, dy) = (x1 - x0, y1 - y0);
        // Liang–Barsky.
        let (mut t0, mut t1) = (0.0f64, 1.0f64);
        let mut inside = true;
        for (p, q) in [(-dx, x0), (dx, extent - x0), (-dy, y0), (dy, extent - y0)] {
            if p == 0.0 {
                if q < 0.0 {
                    inside = false;
                }
            } else {
                let r = q / p;
                if p < 0.0 {
                    t0 = t0.max(r);
                } else {
                    t1 = t1.min(r);
                }
            }
        }
        if !inside || t0 > t1 {
            if cur.len() > 1 {
                out.push(std::mem::take(&mut cur));
            }
            cur.clear();
            continue;
        }
        let a = (x0 + t0 * dx, y0 + t0 * dy);
        let b = (x0 + t1 * dx, y0 + t1 * dy);
        if cur
            .last()
            .is_none_or(|l| (l.0 - a.0).abs() > 1e-9 || (l.1 - a.1).abs() > 1e-9)
        {
            if cur.len() > 1 {
                out.push(std::mem::take(&mut cur));
            }
            cur.clear();
            cur.push(a);
        }
        cur.push(b);
    }
    if cur.len() > 1 {
        out.push(cur);
    }
    out
}

fn err(m: impl Into<String>) -> OfflineError {
    OfflineError::new("E_WALKING", m)
}

/// Baut das Netz um `start` ([Breite, Länge]) und rechnet die Gehzeiten bis `max_minutes`.
///
/// `sources`: Grundkarten, die das Gebiet abdecken (die erste mit der Kachel gewinnt). `elevation` liefert die
/// Höhe über Meer [m] oder `None`; fehlt sie, gilt die Kante als eben.
pub fn build<S: RangeSource>(
    sources: &[&Reader<S>],
    start: [f64; 2],
    max_minutes: f64,
    elevation: &dyn Fn(f64, f64) -> Option<f64>,
) -> OfflineResult<WalkingField> {
    if !(start[0].is_finite() && start[1].is_finite() && max_minutes.is_finite() && max_minutes > 0.0) {
        return Err(err("Ausgangspunkt oder Höchstzeit ungültig"));
    }
    let lat0 = start[0];
    // Schneller als 6 km/h geht niemand nach Tobler; dazu etwas Rand für Kachelränder.
    let radius = (max_minutes / 60.0 * 6000.0 + 500.0).min(MAX_RADIUS_M);
    let (dlat, dlon) = (radius / M_PER_DEG, radius / (M_PER_DEG * lat0.to_radians().cos()));
    let bbox = BBox {
        min_latitude_deg: start[0] - dlat,
        min_longitude_deg: start[1] - dlon,
        max_latitude_deg: start[0] + dlat,
        max_longitude_deg: start[1] + dlon,
    };
    let (x0, x1, y0, y1) = pmtiles::tile_range(&bbox, ROAD_ZOOM);
    if (x1 - x0 + 1) as usize * (y1 - y0 + 1) as usize > MAX_TILES {
        return Err(err("Gebiet zu gross für das Wegnetz"));
    }
    let mut net = Net {
        pts: Vec::new(),
        adj: Vec::new(),
        fine: HashMap::new(),
        lat0,
    };
    let mut stats = Stats::default();
    for x in x0..=x1 {
        for y in y0..=y1 {
            let mut raw = None;
            for r in sources {
                if let Some(t) = r.tile(ROAD_ZOOM, x, y)? {
                    raw = Some(t);
                    break;
                }
            }
            let Some(raw) = raw else {
                stats.tiles_missing += 1;
                continue;
            };
            stats.tiles += 1;
            for layer in mvt::decode(&raw)?.into_iter().filter(|l| l.name == "roads") {
                for f in layer.features.iter().filter(|f| f.kind == GeomType::Line) {
                    let Some(factor) = walk_factor(f.str("kind").unwrap_or(""), f.str("kind_detail").unwrap_or(""))
                    else {
                        continue;
                    };
                    for part in f.parts.iter().flat_map(|p| clip_to_tile(p, f64::from(layer.extent))) {
                        let ids: Vec<u32> = part
                            .iter()
                            .map(|&(px, py)| {
                                let (lon, lat) = mvt::to_lon_lat(ROAD_ZOOM, x, y, layer.extent, px, py);
                                net.node(lat, lon)
                            })
                            .collect();
                        for w in ids.windows(2) {
                            let (a, b) = (w[0], w[1]);
                            if a == b {
                                continue;
                            }
                            let (pa, pb) = (net.pts[a as usize], net.pts[b as usize]);
                            let len = dist_m(pa.0, pa.1, pb.0, pb.1, lat0) as f32;
                            net.adj[a as usize].push((b, len, factor as f32));
                            net.adj[b as usize].push((a, len, factor as f32));
                        }
                    }
                }
            }
        }
    }
    stats.nodes = net.pts.len();
    if net.pts.is_empty() {
        return Err(err(
            "Kein Wegnetz in den Kartenpaketen: Grundkarte für das Gebiet laden",
        ));
    }

    // Nächster Knoten zum Ausgangspunkt.
    let mut coarse: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
    for (i, &(la, lo)) in net.pts.iter().enumerate() {
        coarse.entry(coarse_cell(la, lo, lat0)).or_default().push(i as u32);
    }
    let (cy, cx) = coarse_cell(start[0], start[1], lat0);
    let reach = (SNAP_START_M / COARSE_M).ceil() as i32;
    let mut first: Option<(f64, u32)> = None;
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            for &i in coarse.get(&(cy + dy, cx + dx)).into_iter().flatten() {
                let (la, lo) = net.pts[i as usize];
                let d = dist_m(start[0], start[1], la, lo, lat0);
                if d <= SNAP_START_M && first.is_none_or(|(b, _)| d < b) {
                    first = Some((d, i));
                }
            }
        }
    }
    let Some((d0, s)) = first else {
        return Err(err(format!(
            "Der Ausgangspunkt liegt mehr als {} m von jedem Weg entfernt",
            SNAP_START_M as u32
        )));
    };

    // Dijkstra; Höhen nur dort, wo gerechnet wird.
    let mut height: Vec<f32> = vec![f32::NAN; net.pts.len()];
    let mut h = |i: u32, net: &Net| -> Option<f64> {
        let slot = &mut height[i as usize];
        if slot.is_nan() {
            let (la, lo) = net.pts[i as usize];
            *slot = elevation(la, lo).map_or(f32::INFINITY, |v| v as f32);
        }
        slot.is_finite().then_some(f64::from(*slot))
    };
    let mut best: Vec<f32> = vec![f32::INFINITY; net.pts.len()];
    let start_cost = (d0 / (OFF_PATH_KMH * 1000.0 / 60.0)) as f32;
    best[s as usize] = start_cost;
    let mut heap = BinaryHeap::new();
    heap.push(State(start_cost, s));
    let limit = max_minutes as f32;
    while let Some(State(cost, i)) = heap.pop() {
        if cost > best[i as usize] {
            continue;
        }
        for &(j, len, factor) in &net.adj[i as usize] {
            let slope = match (h(i, &net), h(j, &net)) {
                (Some(a), Some(b)) if len > 0.0 => (b - a) / f64::from(len),
                _ => 0.0,
            };
            let kmh = (tobler_kmh(slope) * f64::from(factor)).max(0.3);
            let next = cost + (f64::from(len) / (kmh * 1000.0 / 60.0)) as f32;
            if next <= limit && next < best[j as usize] {
                best[j as usize] = next;
                heap.push(State(next, j));
            }
        }
    }

    let mut pts = Vec::new();
    let mut minutes = Vec::new();
    let mut grid: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
    for (i, &m) in best.iter().enumerate() {
        if m.is_finite() {
            let (la, lo) = net.pts[i];
            grid.entry(coarse_cell(la, lo, lat0))
                .or_default()
                .push(pts.len() as u32);
            pts.push((la, lo));
            minutes.push(m);
        }
    }
    stats.reached = pts.len();
    Ok(WalkingField {
        pts,
        minutes,
        grid,
        lat0,
        stats,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fetch::FileSource;

    fn varint(mut v: u64) -> Vec<u8> {
        let mut out = Vec::new();
        loop {
            let b = (v & 0x7f) as u8;
            v >>= 7;
            if v == 0 {
                out.push(b);
                return out;
            }
            out.push(b | 0x80);
        }
    }
    fn field(num: u64, wire: u64, payload: &[u8]) -> Vec<u8> {
        let mut o = varint(num << 3 | wire);
        if wire == 2 {
            o.extend(varint(payload.len() as u64));
        }
        o.extend_from_slice(payload);
        o
    }
    fn zz(v: i32) -> u64 {
        ((v << 1) ^ (v >> 31)) as u32 as u64
    }

    /// Weg: Art, Detail, Punkte in Kachelkoordinaten.
    type Road<'a> = (&'a str, &'a str, Vec<(i32, i32)>);

    /// Kachel mit Wegen.
    fn tile(roads: &[Road]) -> Vec<u8> {
        let mut l = field(1, 2, b"roads");
        for (i, (_, _, pts)) in roads.iter().enumerate() {
            let mut codes = vec![9u64, zz(pts[0].0), zz(pts[0].1), 2 | ((pts.len() as u64 - 1) << 3)];
            for w in pts.windows(2) {
                codes.push(zz(w[1].0 - w[0].0));
                codes.push(zz(w[1].1 - w[0].1));
            }
            let codes: Vec<u8> = codes.iter().flat_map(|v| varint(*v)).collect();
            let tags: Vec<u8> = [0u64, 2 * i as u64, 1, 2 * i as u64 + 1]
                .iter()
                .flat_map(|v| varint(*v))
                .collect();
            let mut f = field(2, 2, &tags);
            f.extend(field(3, 0, &varint(2)));
            f.extend(field(4, 2, &codes));
            l.extend(field(2, 2, &f));
        }
        l.extend(field(3, 2, b"kind"));
        l.extend(field(3, 2, b"kind_detail"));
        // Werte: je Weg Art und Detail.
        for (kind, detail, _) in roads {
            l.extend(field(4, 2, &field(1, 2, kind.as_bytes())));
            l.extend(field(4, 2, &field(1, 2, detail.as_bytes())));
        }
        l.extend(field(5, 0, &varint(4096)));
        field(3, 2, &l)
    }

    fn reader(name: &str, tiles: &[(u8, u32, u32, Vec<u8>)]) -> (Reader<FileSource>, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("pp-walk-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("Ordner");
        let path = dir.join("t.pmtiles");
        let bb = BBox {
            min_latitude_deg: 46.0,
            min_longitude_deg: 7.0,
            max_latitude_deg: 47.0,
            max_longitude_deg: 8.0,
        };
        pmtiles::write_archive(&path, bb, tiles).expect("Archiv");
        (Reader::open(FileSource::new(&path)).expect("Leser"), dir)
    }

    /// Kachel (x, y) auf Zoom 14 um 46.6, 8.0 und die Breite eines Rasterpunkts in Metern.
    fn base() -> (u32, u32) {
        let b = BBox {
            min_latitude_deg: 46.6,
            min_longitude_deg: 8.0,
            max_latitude_deg: 46.6,
            max_longitude_deg: 8.0,
        };
        let (x, _, y, _) = pmtiles::tile_range(&b, ROAD_ZOOM);
        (x, y)
    }

    fn flat(_: f64, _: f64) -> Option<f64> {
        Some(1000.0)
    }

    #[test]
    fn tobler_matches_the_published_function() {
        // 6·e^(−3,5·0,05) auf ebenem Weg, 6·e^(−3,5·0,15) bei 10 % Steigung.
        assert!((tobler_kmh(0.0) - 5.0368).abs() < 1e-3);
        assert!((tobler_kmh(0.1) - 3.5497).abs() < 1e-3);
        assert!((tobler_kmh(-0.05) - 6.0).abs() < 1e-9);
    }

    #[test]
    fn walks_a_straight_path_with_the_computed_time() {
        let (x, y) = base();
        // Waagrechter Weg über die ganze Kachel (4096 Punkte ≈ Kachelbreite) in zwei Stücken.
        let t = tile(&[("path", "path", vec![(0, 2000), (2048, 2000), (4096, 2000)])]);
        let (r, dir) = reader("line", &[(ROAD_ZOOM, x, y, t)]);
        // Kachelbreite in Metern am Mittelpunkt der Kachel.
        let (lon0, lat0) = mvt::to_lon_lat(ROAD_ZOOM, x, y, 4096, 0.0, 2000.0);
        let (lon1, _) = mvt::to_lon_lat(ROAD_ZOOM, x, y, 4096, 4096.0, 2000.0);
        let length = (lon1 - lon0) * M_PER_DEG * lat0.to_radians().cos();
        let f = build(&[&r], [lat0, lon0], 120.0, &flat).expect("Netz");
        let expected = length / (tobler_kmh(0.0) * 1000.0 / 60.0);
        let got = f.minutes_at(lat0, lon1).expect("erreichbar");
        assert!((got - expected).abs() < 0.05, "{got} min statt {expected} min");
        // Weit abseits des Wegs: nicht erreichbar.
        assert!(f.minutes_at(lat0 + 0.01, lon0).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn climbing_takes_longer_and_motorways_do_not_count() {
        let (x, y) = base();
        let t = tile(&[
            ("path", "footway", vec![(0, 1000), (4096, 1000)]),
            ("major_road", "motorway", vec![(0, 3000), (4096, 3000)]),
        ]);
        let (r, dir) = reader("slope", &[(ROAD_ZOOM, x, y, t)]);
        let (lon0, lat0) = mvt::to_lon_lat(ROAD_ZOOM, x, y, 4096, 0.0, 1000.0);
        let (lon1, _) = mvt::to_lon_lat(ROAD_ZOOM, x, y, 4096, 4096.0, 1000.0);
        let length = (lon1 - lon0) * M_PER_DEG * lat0.to_radians().cos();
        // 10 % Steigung nach Osten.
        let rising = move |_: f64, lon: f64| Some(1000.0 + 0.1 * (lon - lon0) * M_PER_DEG * lat0.to_radians().cos());
        let f = build(&[&r], [lat0, lon0], 240.0, &rising).expect("Netz");
        let expected = length / (tobler_kmh(0.1) * 1000.0 / 60.0);
        let got = f.minutes_at(lat0, lon1).expect("erreichbar");
        assert!((got - expected).abs() < 0.2, "{got} min statt {expected} min");
        // Die Autobahn bleibt aus dem Netz.
        let (_, lat_m) = mvt::to_lon_lat(ROAD_ZOOM, x, y, 4096, 0.0, 3000.0);
        assert!(f.minutes_at(lat_m, lon0).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn joins_paths_across_a_tile_seam() {
        let (x, y) = base();
        // Westkachel endet knapp hinter dem Rand (Puffer), Ostkachel beginnt knapp davor, Versatz ≈ 0,4 m.
        let west = tile(&[("path", "path", vec![(3000, 500), (4100, 500)])]);
        let east = tile(&[("path", "path", vec![(-4, 501), (1200, 501)])]);
        let (r, dir) = reader("seam", &[(ROAD_ZOOM, x, y, west), (ROAD_ZOOM, x + 1, y, east)]);
        let (lon0, lat0) = mvt::to_lon_lat(ROAD_ZOOM, x, y, 4096, 3000.0, 500.0);
        let (lon_end, lat_end) = mvt::to_lon_lat(ROAD_ZOOM, x + 1, y, 4096, 1200.0, 501.0);
        let f = build(&[&r], [lat0, lon0], 120.0, &flat).expect("Netz");
        assert!(f.minutes_at(lat_end, lon_end).is_some(), "Naht nicht verbunden");
        // Der Puffer zählt nicht doppelt: Strecke von 3000 bis 4096 in der Westkachel plus 0 bis 1200 in der Ostkachel.
        let (lon_mid, _) = mvt::to_lon_lat(ROAD_ZOOM, x + 1, y, 4096, 0.0, 500.0);
        let plain = (lon_end - lon0) * M_PER_DEG * lat0.to_radians().cos() / (tobler_kmh(0.0) * 1000.0 / 60.0);
        let got = f.minutes_at(lat_end, lon_end).expect("erreichbar");
        assert!(
            (got - plain).abs() < 0.1,
            "{got} min statt {plain} min (Mitte bei {lon_mid})"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn reports_a_start_far_from_any_path_and_missing_maps() {
        let (x, y) = base();
        let t = tile(&[("path", "path", vec![(0, 1000), (4096, 1000)])]);
        let (r, dir) = reader("far", &[(ROAD_ZOOM, x, y, t)]);
        let e = build(&[&r], [46.7, 8.2], 60.0, &flat).err().expect("Fehler");
        assert_eq!(e.code, "E_WALKING");
        assert!(build(&[&r], [f64::NAN, 8.0], 60.0, &flat).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
