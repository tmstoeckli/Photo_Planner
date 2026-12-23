//! Höhenmodell aus mehreren Ebenen mit Vorrang und Kacheln, die erst bei Bedarf geladen werden (ADR-0056).
//!
//! * [`LayeredDem`]: feinere Ebene zuerst (z. B. swissALTI3D), darunter die gröbere (Copernicus). Alle Ebenen
//!   müssen denselben Höhenbezug melden; verschiedene Bezüge werden nie still gemischt.
//! * [`LazyTiles`]: viele Kacheln, von denen nur die gerade benutzten im Speicher liegen. Jede Abfrage findet die
//!   Kachel über einen Index, lädt sie bei Bedarf und wirft die am längsten unbenutzten wieder hinaus, sobald
//!   das Speicherbudget überschritten ist.

use crate::dem::{ElevationModel, GridDem};
use pp_core::coords::VerticalReference;
use pp_core::provenance::DataSourceRef;
use pp_core::{CoreError, CoreResult};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, OnceLock, RwLock};

/// Kleinste Abtastweite der Sichtlinie [m]: feinere Ebenen werden trotzdem mit dieser Weite abgetastet, damit eine
/// Sichtlinie über Dutzende Kilometer nicht zehntausende Proben braucht.
pub const MIN_SAMPLING_M: f64 = 10.0;

/// Eine Ebene des Höhenmodells.
pub type Layer = Box<dyn ElevationModel + Send + Sync>;

/// Ebenen mit Vorrang (die erste Ebene mit Daten an der Stelle gewinnt).
#[derive(Default)]
pub struct LayeredDem {
    layers: Vec<Layer>,
}

impl LayeredDem {
    /// Ebenen in der Reihenfolge ihres Vorrangs (fein vor grob). Alle müssen denselben Höhenbezug haben.
    pub fn new(layers: Vec<Layer>) -> CoreResult<Self> {
        if let Some(first) = layers.first() {
            let reference = first.vertical_reference();
            if let Some(other) = layers.iter().find(|l| l.vertical_reference() != reference) {
                return Err(CoreError::HeightReferenceMismatch {
                    reference: other.vertical_reference().as_str(),
                    reason: "alle Ebenen eines Höhenmodells brauchen denselben Höhenbezug",
                });
            }
        }
        Ok(LayeredDem { layers })
    }

    /// Anzahl Ebenen.
    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }
}

impl ElevationModel for LayeredDem {
    fn elevation_m(&self, latitude_deg: f64, longitude_deg: f64) -> CoreResult<Option<f64>> {
        for l in &self.layers {
            if let Some(h) = l.elevation_m(latitude_deg, longitude_deg)? {
                return Ok(Some(h));
            }
        }
        Ok(None)
    }

    fn vertical_reference(&self) -> VerticalReference {
        self.layers
            .first()
            .map_or(VerticalReference::Unknown, |l| l.vertical_reference())
    }

    fn ground_spacing_m(&self) -> f64 {
        self.layers
            .iter()
            .map(|l| l.ground_spacing_m())
            .fold(f64::INFINITY, f64::min)
            .clamp(MIN_SAMPLING_M, 1_000.0)
    }

    /// Quelle der obersten Ebene; die übrigen stehen in der Version.
    fn source(&self) -> DataSourceRef {
        let mut it = self.layers.iter().map(|l| l.source());
        let Some(first) = it.next() else {
            return DataSourceRef {
                id: "synthetic-test-data".into(),
                version: "leer".into(),
            };
        };
        let rest: Vec<String> = it.map(|s| format!("{} {}", s.id, s.version)).collect();
        if rest.is_empty() {
            first
        } else {
            DataSourceRef {
                id: first.id,
                version: format!("{}; darunter {}", first.version, rest.join("; ")),
            }
        }
    }
}

/// Ausdehnung einer Kachel in Grad (für den Index).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TileBounds {
    /// Süd [°].
    pub south_deg: f64,
    /// West [°].
    pub west_deg: f64,
    /// Nord [°].
    pub north_deg: f64,
    /// Ost [°].
    pub east_deg: f64,
}

/// Rand, um den die Ausdehnung im Index vergrössert wird [°] (die umgerechnete Kachel ragt eine Zelle über den Rahmen).
const INDEX_MARGIN_DEG: f64 = 0.0002;
/// Kantenlänge der Indexzellen [°].
const INDEX_CELL_DEG: f64 = 0.01;

/// Grobe Fassung einer Kachel (wird einmal gebaut; `None` = Kachel nicht lesbar).
type CoarseSlot = OnceLock<Option<Arc<GridDem>>>;

struct Slot {
    tile: OnceLock<Option<Arc<GridDem>>>,
    last_used: AtomicU64,
}

/// Lädt eine Kachel (Nummer im Index) und liefert das Gitter.
pub type Loader = Box<dyn Fn(usize) -> CoreResult<GridDem> + Send + Sync>;

/// Viele Kacheln einer Quelle; geladen wird erst bei der ersten Abfrage in der Kachel.
pub struct LazyTiles {
    bounds: Vec<TileBounds>,
    index: HashMap<(i32, i32), Vec<u32>>,
    loader: Loader,
    cache: RwLock<HashMap<usize, Arc<Slot>>>,
    budget_cells: usize,
    clock: AtomicU64,
    reference: VerticalReference,
    source: DataSourceRef,
    spacing_m: f64,
    loads: AtomicU64,
    /// Grobe Stufe (siehe [`LazyTiles::with_coarse`]): Blockgrösse, 0 = aus.
    coarse_factor: usize,
    /// Kacheln näher als dieser Abstand zum Vorladeort werden fein gelesen [m].
    near_m: f64,
    /// Stufe je Kachel nach dem letzten Vorladen: 0 fein, 1 grob.
    tier: Vec<AtomicU8>,
    /// Grobe Fassungen; bleiben im Speicher (je Kachel rund 1/64 der Zellen bei Faktor 8).
    coarse: RwLock<HashMap<usize, Arc<CoarseSlot>>>,
}

fn cell_of(v: f64) -> i32 {
    (v / INDEX_CELL_DEG).floor() as i32
}

impl LazyTiles {
    /// `bounds`: Ausdehnung jeder Kachel; `loader` lädt Kachel Nummer *i*; `budget_cells`: höchstens so viele
    /// Zellen bleiben im Speicher (4 Bytes je Zelle); `spacing_m`: Zellgrösse der Quelle.
    pub fn new(
        bounds: Vec<TileBounds>,
        loader: Loader,
        budget_cells: usize,
        reference: VerticalReference,
        source: DataSourceRef,
        spacing_m: f64,
    ) -> Self {
        let mut index: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (i, b) in bounds.iter().enumerate() {
            for la in cell_of(b.south_deg - INDEX_MARGIN_DEG)..=cell_of(b.north_deg + INDEX_MARGIN_DEG) {
                for lo in cell_of(b.west_deg - INDEX_MARGIN_DEG)..=cell_of(b.east_deg + INDEX_MARGIN_DEG) {
                    index.entry((la, lo)).or_default().push(i as u32);
                }
            }
        }
        let tier = (0..bounds.len()).map(|_| AtomicU8::new(0)).collect();
        LazyTiles {
            bounds,
            index,
            loader,
            cache: RwLock::new(HashMap::new()),
            budget_cells,
            clock: AtomicU64::new(0),
            reference,
            source,
            spacing_m,
            loads: AtomicU64::new(0),
            coarse_factor: 0,
            near_m: f64::INFINITY,
            tier,
            coarse: RwLock::new(HashMap::new()),
        }
    }

    /// Schaltet die grobe Stufe ein: Nach jedem [`LazyTiles::prefetch`] werden Kacheln, deren Mitte weiter als
    /// `near_m` vom Vorladeort liegt, nur noch als Höchstwert-Gitter mit `factor`-facher Zellgrösse gelesen. Die
    /// groben Fassungen bleiben im Speicher, die feinen Kacheln der Ferne sind nicht mehr nötig; so passt auch ein
    /// grosses Gebiet in ein kleines Budget. Ohne Vorladen gilt überall die feine Stufe.
    pub fn with_coarse(mut self, factor: usize, near_m: f64) -> Self {
        self.coarse_factor = factor;
        self.near_m = near_m;
        self
    }

    /// Anzahl grober Fassungen im Speicher.
    pub fn coarse_resident(&self) -> usize {
        self.coarse
            .read()
            .map(|c| c.values().filter(|s| matches!(s.get(), Some(Some(_)))).count())
            .unwrap_or(0)
    }

    /// Anzahl Kacheln im Index.
    pub fn tile_count(&self) -> usize {
        self.bounds.len()
    }

    /// Anzahl Kacheln, die gerade im Speicher liegen.
    pub fn resident(&self) -> usize {
        self.cache
            .read()
            .map(|c| c.values().filter(|s| matches!(s.tile.get(), Some(Some(_)))).count())
            .unwrap_or(0)
    }

    /// Wie oft eine Kachel geladen wurde (zur Kontrolle der Zwischenspeicherung).
    pub fn loads(&self) -> u64 {
        self.loads.load(Ordering::Relaxed)
    }

    /// Lädt die noch nicht geladenen Kacheln im Umkreis auf mehreren Threads vor, die nächsten zuerst, höchstens
    /// `max_tiles`. Eine Szene braucht beim ersten Mal viele Kacheln hintereinander; nacheinander geladen dauert das
    /// Sekunden (jede Kachel muss entpackt und umgerechnet werden). Gibt die Zahl der neu geladenen Kacheln zurück.
    pub fn prefetch(&self, latitude_deg: f64, longitude_deg: f64, radius_m: f64, max_tiles: usize) -> usize {
        const M_PER_DEG: f64 = 111_195.0;
        let kx = M_PER_DEG * latitude_deg.to_radians().cos().max(0.01);
        let coarse_on = self.coarse_factor >= 2;
        let mut near: Vec<(f64, usize)> = Vec::new();
        let mut far: Vec<usize> = Vec::new();
        for (i, b) in self.bounds.iter().enumerate() {
            let dy = ((b.south_deg + b.north_deg) / 2.0 - latitude_deg) * M_PER_DEG;
            let dx = ((b.west_deg + b.east_deg) / 2.0 - longitude_deg) * kx;
            let d = dx.hypot(dy);
            let is_far = coarse_on && d > self.near_m;
            self.tier[i].store(u8::from(is_far), Ordering::Relaxed);
            if d <= radius_m {
                if is_far {
                    far.push(i);
                } else {
                    near.push((d * d, i));
                }
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.truncate(max_tiles);
        let resident = |i: &usize| {
            self.cache
                .read()
                .ok()
                .is_some_and(|c| c.get(i).is_some_and(|s| s.tile.get().is_some()))
        };
        let mut todo: Vec<(usize, bool)> = near
            .into_iter()
            .map(|(_, i)| i)
            .filter(|i| !resident(i))
            .map(|i| (i, false))
            .collect();
        todo.extend(
            far.into_iter()
                .filter(|i| {
                    !self
                        .coarse
                        .read()
                        .ok()
                        .is_some_and(|c| c.get(i).is_some_and(|s| s.get().is_some()))
                })
                .map(|i| (i, true)),
        );
        if todo.is_empty() {
            return 0;
        }
        let before = self.loads();
        let threads = std::thread::available_parallelism()
            .map_or(2, |n| n.get())
            .clamp(1, 8)
            .min(todo.len());
        let next = AtomicU64::new(0);
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(|| loop {
                    let k = next.fetch_add(1, Ordering::Relaxed) as usize;
                    let Some(&(i, coarse)) = todo.get(k) else { break };
                    if coarse {
                        let _ = self.coarse_tile(i);
                    } else {
                        let _ = self.tile(i);
                    }
                });
            }
        });
        (self.loads() - before) as usize
    }

    /// Grobe Fassung der Kachel *i*; baut sie bei Bedarf aus der feinen (liegt diese nicht im Speicher, wird sie
    /// geladen und gleich wieder vergessen).
    fn coarse_tile(&self, i: usize) -> Option<Arc<GridDem>> {
        let slot = {
            let cached = self.coarse.read().ok().and_then(|c| c.get(&i).cloned());
            match cached {
                Some(s) => s,
                None => {
                    let Ok(mut c) = self.coarse.write() else { return None };
                    c.entry(i).or_default().clone()
                }
            }
        };
        slot.get_or_init(|| {
            let resident = self
                .cache
                .read()
                .ok()
                .and_then(|c| c.get(&i).and_then(|s| s.tile.get().cloned()))
                .flatten();
            let fine = match resident {
                Some(t) => t,
                None => {
                    self.loads.fetch_add(1, Ordering::Relaxed);
                    match (self.loader)(i) {
                        Ok(g) => Arc::new(g),
                        Err(e) => {
                            eprintln!("Höhenkachel {i} nicht lesbar: {e}");
                            return None;
                        }
                    }
                }
            };
            fine.coarsened(self.coarse_factor).ok().map(Arc::new)
        })
        .clone()
    }

    /// Kachel für eine Abfrage in der aktuellen Stufe (fein oder grob).
    fn lookup_tile(&self, i: usize) -> Option<Arc<GridDem>> {
        if self.coarse_factor >= 2 && self.tier[i].load(Ordering::Relaxed) == 1 {
            self.coarse_tile(i)
        } else {
            self.tile(i)
        }
    }

    fn slot(&self, i: usize) -> Arc<Slot> {
        let now = self.clock.fetch_add(1, Ordering::Relaxed);
        if let Some(s) = self.cache.read().ok().and_then(|c| c.get(&i).cloned()) {
            s.last_used.store(now, Ordering::Relaxed);
            return s;
        }
        let Ok(mut cache) = self.cache.write() else {
            return Arc::new(Slot {
                tile: OnceLock::new(),
                last_used: AtomicU64::new(now),
            });
        };
        let s = cache
            .entry(i)
            .or_insert_with(|| {
                Arc::new(Slot {
                    tile: OnceLock::new(),
                    last_used: AtomicU64::new(now),
                })
            })
            .clone();
        s.last_used.store(now, Ordering::Relaxed);
        s
    }

    /// Gitter der Kachel *i*; lädt sie bei Bedarf. Ein Ladefehler gilt wie «keine Daten» (und wird nicht wiederholt).
    fn tile(&self, i: usize) -> Option<Arc<GridDem>> {
        let slot = self.slot(i);
        let mut just_loaded = false;
        let loaded = slot
            .tile
            .get_or_init(|| {
                just_loaded = true;
                self.loads.fetch_add(1, Ordering::Relaxed);
                match (self.loader)(i) {
                    Ok(g) => Some(Arc::new(g)),
                    Err(e) => {
                        eprintln!("Höhenkachel {i} nicht lesbar: {e}");
                        None
                    }
                }
            })
            .clone();
        // Das Budget ändert sich nur, wenn eine Kachel dazukam. Jeder Abruf prüfte es früher: Schreibsperre auf den
        // ganzen Speicher und ein Gang durch alle geladenen Kacheln, hundertausendfach je Szene.
        if just_loaded && loaded.is_some() {
            self.evict_if_needed(i);
        }
        loaded
    }

    /// Hält das Speicherbudget ein: wirft die am längsten unbenutzten Kacheln hinaus (nie die eben benutzte).
    fn evict_if_needed(&self, keep: usize) {
        let Ok(mut cache) = self.cache.write() else { return };
        // Zellen der geladenen Kacheln zählen (Zellzahl steht im Gitter selbst).
        let mut resident: Vec<(usize, u64, usize)> = cache
            .iter()
            .filter_map(|(k, s)| match s.tile.get() {
                Some(Some(t)) => {
                    let (r, c) = t.shape();
                    Some((*k, s.last_used.load(Ordering::Relaxed), r * c))
                }
                _ => None,
            })
            .collect();
        let mut total: usize = resident.iter().map(|x| x.2).sum();
        if total <= self.budget_cells {
            return;
        }
        resident.sort_by_key(|x| x.1);
        for (k, _, n) in resident {
            if total <= self.budget_cells {
                break;
            }
            if k == keep {
                continue;
            }
            cache.remove(&k);
            total -= n;
        }
    }
}

impl ElevationModel for LazyTiles {
    fn elevation_m(&self, latitude_deg: f64, longitude_deg: f64) -> CoreResult<Option<f64>> {
        let Some(ids) = self.index.get(&(cell_of(latitude_deg), cell_of(longitude_deg))) else {
            return Ok(None);
        };
        for &i in ids {
            let b = &self.bounds[i as usize];
            if latitude_deg < b.south_deg - INDEX_MARGIN_DEG
                || latitude_deg > b.north_deg + INDEX_MARGIN_DEG
                || longitude_deg < b.west_deg - INDEX_MARGIN_DEG
                || longitude_deg > b.east_deg + INDEX_MARGIN_DEG
            {
                continue;
            }
            if let Some(t) = self.lookup_tile(i as usize) {
                if let Some(h) = t.elevation_m(latitude_deg, longitude_deg)? {
                    return Ok(Some(h));
                }
            }
        }
        Ok(None)
    }

    fn vertical_reference(&self) -> VerticalReference {
        self.reference
    }

    fn ground_spacing_m(&self) -> f64 {
        self.spacing_m
    }

    fn source(&self) -> DataSourceRef {
        self.source.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src(id: &str) -> DataSourceRef {
        DataSourceRef {
            id: id.into(),
            version: "test".into(),
        }
    }

    /// Kachel Nummer `i`: 0,01° breit, ab 46 °N / 7 °O + i·0,01°, 11 × 11 Zellen, Höhe = 100·(i + 1).
    fn tile(i: usize, reference: VerticalReference) -> GridDem {
        GridDem::new(
            46.0,
            7.0 + i as f64 * 0.01,
            0.001,
            0.001,
            11,
            11,
            vec![100.0 * (i as f32 + 1.0); 121],
            reference,
            src("synthetic-test-data"),
        )
        .expect("Kachel")
    }

    fn bounds(n: usize) -> Vec<TileBounds> {
        (0..n)
            .map(|i| TileBounds {
                south_deg: 46.0,
                west_deg: 7.0 + i as f64 * 0.01,
                north_deg: 46.01,
                east_deg: 7.01 + i as f64 * 0.01,
            })
            .collect()
    }

    fn lazy(n: usize, budget: usize) -> LazyTiles {
        LazyTiles::new(
            bounds(n),
            Box::new(|i| Ok(tile(i, VerticalReference::Egm2008))),
            budget,
            VerticalReference::Egm2008,
            src("fein"),
            2.0,
        )
    }

    #[test]
    fn loads_a_tile_only_when_it_is_asked_for_and_only_once() {
        let l = lazy(5, 10_000);
        assert_eq!(l.loads(), 0);
        assert_eq!(l.elevation_m(46.005, 7.025).expect("ok"), Some(300.0));
        assert_eq!(l.elevation_m(46.006, 7.026).expect("ok"), Some(300.0));
        assert_eq!((l.loads(), l.resident()), (1, 1));
        // Ausserhalb jeder Kachel: keine Ladung.
        assert_eq!(l.elevation_m(47.0, 7.025).expect("ok"), None);
        assert_eq!(l.loads(), 1);
    }

    #[test]
    fn prefetch_loads_the_nearest_tiles_once_and_in_parallel() {
        // Kacheln 0,01° breit (rund 772 m); Mitte von Kachel i bei 7,005 + 0,01·i °O.
        let l = lazy(5, 10_000);
        // Umkreis 1500 m um die Mitte von Kachel 0: Kacheln 0 (0 m) und 1 (772 m), Kachel 2 (1543 m) nicht mehr.
        assert_eq!(l.prefetch(46.005, 7.005, 1_500.0, 10), 2);
        assert_eq!((l.loads(), l.resident()), (2, 2));
        // Nochmal: nichts mehr zu laden.
        assert_eq!(l.prefetch(46.005, 7.005, 1_500.0, 10), 0);
        // Höchstzahl: von 5 Kacheln im Umkreis nur die 2 nächsten, davon 1 schon da.
        assert_eq!(
            l.prefetch(46.005, 7.025, 100_000.0, 3),
            2,
            "Mitte bei Kachel 2: die Kacheln 2, 1 und 3 sind die nächsten"
        );
        assert_eq!(l.loads(), 4);
        // Die vorgeladenen Kacheln liefern dieselben Höhen wie beim Einzelabruf.
        assert_eq!(l.elevation_m(46.005, 7.025).expect("ok"), Some(300.0));
        assert_eq!(l.loads(), 4);
        // Ausserhalb des Index: nichts.
        assert_eq!(l.prefetch(10.0, 10.0, 5_000.0, 10), 0);
    }

    #[test]
    fn the_far_range_is_read_coarse_and_kept_small() {
        // Kacheln 0 und 1 liegen näher als 1000 m an der Mitte von Kachel 0 (0 m, 772 m), 2 bis 4 weiter weg.
        let l = lazy(5, 10_000).with_coarse(4, 1_000.0);
        assert_eq!(l.prefetch(46.005, 7.005, 100_000.0, 10), 5);
        assert_eq!((l.resident(), l.coarse_resident(), l.loads()), (2, 3, 5));
        // Die Ferne liefert die Höhe aus der groben Fassung, ohne die feine Kachel zu laden.
        assert_eq!(l.elevation_m(46.005, 7.045).expect("ok"), Some(500.0));
        assert_eq!((l.resident(), l.loads()), (2, 5));
        // Die Nähe bleibt fein.
        assert_eq!(l.elevation_m(46.005, 7.005).expect("ok"), Some(100.0));
        // Ortswechsel: jetzt ist Kachel 4 nah und wird fein geladen, die groben Fassungen bleiben.
        l.prefetch(46.005, 7.045, 100_000.0, 10);
        assert_eq!(
            l.resident(),
            4,
            "0, 1 und 3, 4 (Kachel 2 liegt 1543 m entfernt, also grob)"
        );
        assert_eq!(
            l.coarse_resident(),
            5,
            "Kacheln 0 und 1 sind jetzt fern und kamen grob dazu"
        );
        assert_eq!(l.elevation_m(46.005, 7.045).expect("ok"), Some(500.0));
    }

    #[test]
    fn the_coarse_grid_keeps_the_ridge_and_the_gaps() {
        let mut v = vec![100.0_f32; 121];
        v[5 * 11 + 5] = 500.0;
        v[0] = f32::NAN;
        v[1] = f32::NAN;
        v[11] = f32::NAN;
        v[12] = f32::NAN;
        let fine = GridDem::new(
            46.0,
            7.0,
            0.001,
            0.001,
            11,
            11,
            v,
            VerticalReference::Egm2008,
            src("synthetic-test-data"),
        )
        .expect("Gitter");
        let coarse = fine.coarsened(5).expect("grob");
        assert_eq!(coarse.shape(), (3, 3));
        assert!(coarse.values().contains(&500.0), "der Kamm bleibt als Höchstwert");
        // Block (0, 0) hat noch gültige Zellen (nur vier von 25 fehlen)
        assert_eq!(coarse.values()[0], 100.0);
        // Faktor 1 ändert nichts (NaN ist nie gleich, daher Form und Werte einzeln)
        let same = fine.coarsened(1).expect("gleich");
        assert_eq!(same.shape(), fine.shape());
        assert_eq!(same.values().iter().filter(|v| v.is_nan()).count(), 4);
        // Mitte des ersten Blocks: 2 Zellen vom Rand, 0,002° von Süd und West
        assert!((coarse.bounds().0 - 46.002).abs() < 1e-9);
    }

    #[test]
    fn evicts_the_least_recently_used_tile_over_budget() {
        // Budget für zwei Kacheln (2 · 121 Zellen).
        let l = lazy(4, 242);
        for x in [7.005, 7.015, 7.025] {
            l.elevation_m(46.005, x).expect("ok");
        }
        // Dritte Kachel verdrängt die erste.
        assert_eq!(l.resident(), 2);
        assert_eq!(l.loads(), 3);
        // Zweite und dritte sind noch da (keine Neuladung), die erste wird neu geladen.
        l.elevation_m(46.005, 7.015).expect("ok");
        l.elevation_m(46.005, 7.025).expect("ok");
        assert_eq!(l.loads(), 3);
        assert_eq!(l.elevation_m(46.005, 7.005).expect("ok"), Some(100.0));
        assert_eq!(l.loads(), 4);
        assert_eq!(l.resident(), 2);
    }

    #[test]
    fn a_failing_tile_counts_as_no_data_and_is_not_retried() {
        let l = LazyTiles::new(
            bounds(1),
            Box::new(|_| {
                Err(CoreError::InvalidContract {
                    contract: "GeoTIFF",
                    reason: "kaputt".into(),
                })
            }),
            1000,
            VerticalReference::Egm2008,
            src("fein"),
            2.0,
        );
        assert_eq!(l.elevation_m(46.005, 7.005).expect("ok"), None);
        assert_eq!(l.elevation_m(46.005, 7.005).expect("ok"), None);
        assert_eq!(l.loads(), 1);
    }

    #[test]
    fn finer_layer_wins_where_it_has_data_and_the_coarse_one_fills_the_rest() {
        let coarse = {
            let mut s = crate::DemSet::new();
            s.add(
                GridDem::new(
                    45.9,
                    6.9,
                    0.1,
                    0.1,
                    3,
                    3,
                    vec![50.0; 9],
                    VerticalReference::Egm2008,
                    src("synthetic-test-data"),
                )
                .expect("grob"),
            )
            .expect("add");
            s
        };
        let layered = LayeredDem::new(vec![Box::new(lazy(2, 10_000)), Box::new(coarse)]).expect("Ebenen");
        assert_eq!(layered.layer_count(), 2);
        // Feine Ebene.
        assert_eq!(layered.elevation_m(46.005, 7.005).expect("ok"), Some(100.0));
        // Ausserhalb der feinen Kacheln, innerhalb der groben.
        assert_eq!(layered.elevation_m(46.1, 7.1).expect("ok"), Some(50.0));
        assert_eq!(layered.elevation_m(40.0, 7.1).expect("ok"), None);
        // Abtastweite: fein 2 m, aber nie unter 10 m.
        assert!((layered.ground_spacing_m() - MIN_SAMPLING_M).abs() < 1e-9);
        let s = layered.source();
        assert_eq!(s.id, "fein");
        assert!(s.version.contains("darunter"), "{}", s.version);
    }

    #[test]
    fn layers_with_different_vertical_references_are_refused() {
        let other = LazyTiles::new(
            bounds(1),
            Box::new(|i| Ok(tile(i, VerticalReference::Ln02))),
            1000,
            VerticalReference::Ln02,
            src("ln"),
            2.0,
        );
        let e = LayeredDem::new(vec![Box::new(lazy(1, 1000)), Box::new(other)])
            .err()
            .expect("Fehler");
        assert_eq!(e.code(), "E_HEIGHT_REFERENCE_MISMATCH");
    }

    #[test]
    fn parallel_queries_load_each_tile_once() {
        let l = std::sync::Arc::new(lazy(3, 100_000));
        let handles: Vec<_> = (0..8)
            .map(|k| {
                let l = l.clone();
                std::thread::spawn(move || {
                    for step in 0..200 {
                        let x = 7.0 + ((step * 7 + k) % 30) as f64 * 0.001;
                        assert!(l.elevation_m(46.005, x).expect("ok").is_some());
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().expect("Thread");
        }
        assert_eq!(l.loads(), 3);
    }
}
