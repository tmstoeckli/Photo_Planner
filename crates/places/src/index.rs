//! Namensindex aus den Grundkarten-Paketen (Protomaps-Schema): Gipfel, Orte, Hütten, Pässe,
//! Aussichtspunkte, Gletscher, Gewässer, Bahnhöfe. Gesucht wird ohne Netz, nur in heruntergeladenen
//! Gebieten (Entscheid Auftraggeber 2026-12-15).

use crate::mvt::{point_features, PointFeature};
use pp_offline::fetch::FileSource;
use pp_offline::pmtiles::{id_to_zxy, tile_ids, Reader};
use pp_offline::BBox;
use serde::Serialize;
use std::path::PathBuf;

/// Art eines Ortes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PlaceKind {
    /// Gipfel.
    Peak,
    /// Ortschaft, Weiler, Quartier.
    Locality,
    /// Berghütte.
    Hut,
    /// Pass, Sattel.
    Pass,
    /// Aussichtspunkt.
    Viewpoint,
    /// Gletscher.
    Glacier,
    /// See, Gewässer.
    Water,
    /// Bahnhof, Station.
    Station,
    /// Sehenswürdigkeit, Burg, Ruine.
    Attraction,
}

impl PlaceKind {
    /// Anzeigename.
    pub fn label(self) -> &'static str {
        match self {
            PlaceKind::Peak => "Gipfel",
            PlaceKind::Locality => "Ort",
            PlaceKind::Hut => "Hütte",
            PlaceKind::Pass => "Pass",
            PlaceKind::Viewpoint => "Aussichtspunkt",
            PlaceKind::Glacier => "Gletscher",
            PlaceKind::Water => "Gewässer",
            PlaceKind::Station => "Bahnhof",
            PlaceKind::Attraction => "Sehenswürdigkeit",
        }
    }

    fn of(f: &PointFeature) -> Option<PlaceKind> {
        let kind = f.props.get("kind").and_then(|v| v.text()).unwrap_or("");
        Some(match (f.layer.as_str(), kind) {
            ("pois", "peak" | "volcano") => PlaceKind::Peak,
            ("pois", "saddle" | "mountain_pass") => PlaceKind::Pass,
            ("pois", "alpine_hut" | "wilderness_hut") => PlaceKind::Hut,
            ("pois", "viewpoint") => PlaceKind::Viewpoint,
            ("pois", "glacier") => PlaceKind::Glacier,
            ("pois", "station" | "halt") => PlaceKind::Station,
            ("pois", "attraction" | "castle" | "ruins") => PlaceKind::Attraction,
            ("places", "locality" | "neighbourhood" | "macrohood") => PlaceKind::Locality,
            ("water", _) => PlaceKind::Water,
            _ => return None,
        })
    }
}

/// Eintrag des Index.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    /// Name (wie in OpenStreetMap).
    pub name: String,
    /// Art.
    pub kind: PlaceKind,
    /// Anzeigename der Art.
    pub kind_label: &'static str,
    /// Breite [°].
    pub latitude_deg: f64,
    /// Länge [°].
    pub longitude_deg: f64,
    /// Höhe laut OpenStreetMap [m] (Gipfel, Hütten), sonst `None`.
    pub elevation_m: Option<f64>,
    /// Bevölkerungsrang (Orte, Protomaps), sonst `None`.
    #[serde(skip)]
    pub population_rank: Option<f64>,
    /// Paket, aus dem der Eintrag stammt.
    pub package_id: String,
}

/// Grundkarten-Paket als Quelle.
#[derive(Debug, Clone)]
pub struct Source {
    /// Paket-ID.
    pub package_id: String,
    /// Gebiet.
    pub bbox: BBox,
    /// Höchste Zoomstufe (dort sind alle Namen enthalten).
    pub max_zoom: u8,
    /// PMTiles-Datei.
    pub path: PathBuf,
}

/// Namensindex.
#[derive(Debug, Clone, Default)]
pub struct PlaceIndex {
    places: Vec<Place>,
    keys: Vec<String>,
    /// Pakete, die nicht gelesen werden konnten.
    pub problems: Vec<String>,
}

/// Kleinschreibung und ohne Akzente: «Mönch» → «monch», «Hüttä» → «hutta», «ß» → «ss».
pub fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        match c {
            'ä' | 'à' | 'á' | 'â' | 'ã' | 'å' => out.push('a'),
            'æ' => out.push_str("ae"),
            'ç' => out.push('c'),
            'è' | 'é' | 'ê' | 'ë' => out.push('e'),
            'ì' | 'í' | 'î' | 'ï' => out.push('i'),
            'ñ' => out.push('n'),
            'ö' | 'ò' | 'ó' | 'ô' | 'õ' | 'ø' => out.push('o'),
            'œ' => out.push_str("oe"),
            'ü' | 'ù' | 'ú' | 'û' => out.push('u'),
            'ÿ' | 'ý' => out.push('y'),
            'ß' => out.push_str("ss"),
            '-' | '\'' | '’' | '.' | ',' | '/' | '(' | ')' => out.push(' '),
            c => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn to_lat_lon(z: u8, x: u32, y: u32, f: &PointFeature) -> (f64, f64) {
    let n = f64::from(1u32 << z);
    let gx = (f64::from(x) + f.x / f.extent) / n;
    let gy = (f64::from(y) + f.y / f.extent) / n;
    let lon = gx * 360.0 - 180.0;
    let lat = (std::f64::consts::PI * (1.0 - 2.0 * gy)).sinh().atan().to_degrees();
    (lat, lon)
}

impl PlaceIndex {
    /// Baut den Index aus den Grundkarten-Paketen (liest nur die Kacheln der höchsten Zoomstufe).
    pub fn build(sources: &[Source]) -> PlaceIndex {
        let mut idx = PlaceIndex::default();
        for s in sources {
            let reader = match Reader::open(FileSource::new(&s.path)) {
                Ok(r) => r,
                Err(e) => {
                    idx.problems.push(format!("{}: {}", s.package_id, e.message));
                    continue;
                }
            };
            for id in tile_ids(&s.bbox, s.max_zoom, s.max_zoom) {
                let (z, x, y) = id_to_zxy(id);
                let Ok(Some(tile)) = reader.tile(z, x, y) else { continue };
                let Some(features) = point_features(&tile, &["pois", "places", "water"]) else {
                    idx.problems
                        .push(format!("{}: Kachel {z}/{x}/{y} unlesbar", s.package_id));
                    continue;
                };
                for f in features {
                    let Some(kind) = PlaceKind::of(&f) else { continue };
                    let Some(name) = f.props.get("name").and_then(|v| v.text()).map(str::trim) else {
                        continue;
                    };
                    if name.is_empty() {
                        continue;
                    }
                    let (lat, lon) = to_lat_lon(z, x, y, &f);
                    let b = &s.bbox;
                    if lat < b.min_latitude_deg
                        || lat > b.max_latitude_deg
                        || lon < b.min_longitude_deg
                        || lon > b.max_longitude_deg
                    {
                        continue;
                    }
                    idx.add(Place {
                        name: name.to_string(),
                        kind,
                        kind_label: kind.label(),
                        latitude_deg: lat,
                        longitude_deg: lon,
                        elevation_m: f
                            .props
                            .get("elevation")
                            .and_then(|v| v.number())
                            .filter(|e| *e > -500.0 && *e < 9000.0),
                        population_rank: f.props.get("population_rank").and_then(|v| v.number()),
                        package_id: s.package_id.clone(),
                    });
                }
            }
        }
        idx
    }

    /// Fügt einen Eintrag hinzu; Doppelte (gleicher Name und Art, < 300 m) werden übergangen.
    pub fn add(&mut self, p: Place) {
        let key = normalize(&p.name);
        let dup = self.places.iter().zip(&self.keys).any(|(q, k)| {
            *k == key
                && q.kind == p.kind
                && (q.latitude_deg - p.latitude_deg).abs() < 0.003
                && (q.longitude_deg - p.longitude_deg).abs() < 0.004
        });
        if !dup {
            self.keys.push(key);
            self.places.push(p);
        }
    }

    /// Anzahl Einträge.
    pub fn len(&self) -> usize {
        self.places.len()
    }

    /// `true` ohne Einträge.
    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    /// Sucht nach Namen (ohne Gross-/Kleinschreibung und Akzente). Reihenfolge: genauer Name, Anfang,
    /// Wortanfang, irgendwo enthalten; dann Gipfel vor Orten vor Hütten …, höhere Gipfel und grössere Orte zuerst.
    pub fn search(&self, query: &str, limit: usize) -> Vec<Place> {
        let q = normalize(query);
        if q.is_empty() {
            return Vec::new();
        }
        let words: Vec<&str> = q.split(' ').collect();
        let mut hits: Vec<(u8, &Place)> = self
            .places
            .iter()
            .zip(&self.keys)
            .filter_map(|(p, k)| {
                let level = if *k == q {
                    0
                } else if k.starts_with(&q) {
                    1
                } else if words.iter().all(|w| k.split(' ').any(|kw| kw.starts_with(w))) {
                    2
                } else if k.contains(&q) {
                    3
                } else {
                    return None;
                };
                Some((level, p))
            })
            .collect();
        hits.sort_by(|(la, a), (lb, b)| {
            la.cmp(lb)
                .then(a.kind.cmp(&b.kind))
                .then(b.elevation_m.unwrap_or(0.0).total_cmp(&a.elevation_m.unwrap_or(0.0)))
                .then(
                    b.population_rank
                        .unwrap_or(0.0)
                        .total_cmp(&a.population_rank.unwrap_or(0.0)),
                )
                .then(a.name.cmp(&b.name))
        });
        hits.into_iter().take(limit).map(|(_, p)| p.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(name: &str, kind: PlaceKind, ele: Option<f64>, lat: f64) -> Place {
        Place {
            name: name.into(),
            kind,
            kind_label: kind.label(),
            latitude_deg: lat,
            longitude_deg: 8.0,
            elevation_m: ele,
            population_rank: None,
            package_id: "test".into(),
        }
    }

    #[test]
    fn normalizes_names() {
        assert_eq!(normalize("  Mönch "), "monch");
        assert_eq!(normalize("Grosse Scheidegg"), "grosse scheidegg");
        assert_eq!(normalize("Große Scheidegg"), "grosse scheidegg");
        assert_eq!(normalize("Piz Bernina-Süd"), "piz bernina sud");
        assert_eq!(normalize("Dent d’Hérens"), "dent d herens");
    }

    #[test]
    fn ranks_exact_before_prefix_before_word() {
        let mut idx = PlaceIndex::default();
        idx.add(place("Kleine Scheidegg", PlaceKind::Locality, None, 46.58));
        idx.add(place("Eiger", PlaceKind::Peak, Some(3970.0), 46.577));
        idx.add(place("Eigergletscher", PlaceKind::Station, None, 46.57));
        idx.add(place("Eiger", PlaceKind::Peak, Some(3970.0), 46.5771)); // doppelt
        idx.add(place("Mönch", PlaceKind::Peak, Some(4110.0), 46.55));
        idx.add(place("Mönchsjochhütte", PlaceKind::Hut, Some(3657.0), 46.56));
        assert_eq!(idx.len(), 5);
        let r = idx.search("eiger", 10);
        assert_eq!(
            r.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            ["Eiger", "Eigergletscher"]
        );
        let r = idx.search("monch", 10);
        assert_eq!(r[0].name, "Mönch");
        assert_eq!(r[1].kind, PlaceKind::Hut);
        assert_eq!(idx.search("scheid", 10)[0].name, "Kleine Scheidegg");
        assert_eq!(idx.search("kl sch", 10)[0].name, "Kleine Scheidegg");
        assert!(idx.search("matterhorn", 10).is_empty());
        assert!(idx.search("  ", 10).is_empty());
    }

    #[test]
    fn builds_from_a_pmtiles_package() {
        use pp_offline::pmtiles;
        // Ein Paket mit einer z14-Kachel: Eiger an Pixel (2048, 2048) der Kachel 14/8556/5784.
        let dir = std::env::temp_dir().join(format!("pp-places-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let (z, x, y) = (14u8, 8556u32, 5784u32);
        let t = crate::mvt::tests::tile(
            "pois",
            &[("Eiger", "peak", 3970, 2048, 2048), ("Parkplatz", "parking", 0, 10, 10)],
        );
        let path = dir.join("basemap.pmtiles");
        let n = f64::from(1u32 << z);
        let lon = (f64::from(x) + 0.5) / n * 360.0 - 180.0;
        let lat = (std::f64::consts::PI * (1.0 - 2.0 * (f64::from(y) + 0.5) / n))
            .sinh()
            .atan()
            .to_degrees();
        let bbox = BBox {
            min_latitude_deg: lat - 0.005,
            min_longitude_deg: lon - 0.005,
            max_latitude_deg: lat + 0.005,
            max_longitude_deg: lon + 0.005,
        };
        pmtiles::write_archive(&path, bbox, &[(z, x, y, t)]).expect("schreiben");
        let idx = PlaceIndex::build(&[Source {
            package_id: "p".into(),
            bbox,
            max_zoom: z,
            path,
        }]);
        assert!(idx.problems.is_empty(), "{:?}", idx.problems);
        assert_eq!(idx.len(), 1, "nur der Gipfel, kein Parkplatz");
        let e = &idx.search("Eiger", 1)[0];
        assert!((e.latitude_deg - lat).abs() < 1e-9 && (e.longitude_deg - lon).abs() < 1e-9);
        assert_eq!(e.elevation_m, Some(3970.0));
    }
}
