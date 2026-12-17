//! Gebäude-Ebene aus den Grundkarten-Paketen (TER-004, ADR-0022): OpenStreetMap-Grundrisse der
//! Protomaps-Ebene `buildings` mit Höhe (`height`), sonst angenommene Höhe (als «geschätzt» markiert).
//!
//! Protomaps fasst auf Zoomstufe 14 Gebäude gleicher Eigenschaften zu Mehrfachflächen zusammen;
//! jeder äussere Ring wird hier als eigener Grundriss behandelt.

use crate::index::Source;
use crate::mvt::polygon_features;
use pp_core::provenance::DataSourceRef;
use pp_geo::obstacles::{BuildingLayer, Footprint, DEFAULT_BUILDING_HEIGHT_M};
use pp_offline::fetch::FileSource;
use pp_offline::pmtiles::{tile_range, Reader};
use pp_offline::BBox;

/// Zoomstufe, auf der Gebäude gelesen werden (Grundkarten-Pakete ab Zoom 14 enthalten sie).
pub const BUILDING_ZOOM: u8 = 14;

fn to_lat_lon(z: u8, x: u32, y: u32, extent: f64, px: f64, py: f64) -> (f64, f64) {
    let n = f64::from(1u32 << z);
    let gx = (f64::from(x) + px / extent) / n;
    let gy = (f64::from(y) + py / extent) / n;
    let lon = gx * 360.0 - 180.0;
    let lat = (std::f64::consts::PI * (1.0 - 2.0 * gy)).sinh().atan().to_degrees();
    (lat, lon)
}

/// Gebäude im Umkreis `radius_m` um (lat, lon) aus allen Grundkarten, die den Ort berühren und mindestens
/// bis Zoom 14 reichen. `None`, wenn keine solche Grundkarte vorhanden ist. Zweiter Wert: Probleme (Text).
pub fn load_buildings(sources: &[Source], lat: f64, lon: f64, radius_m: f64) -> (Option<BuildingLayer>, Vec<String>) {
    let dlat = radius_m / 111_132.0;
    let dlon = radius_m / (111_320.0 * lat.to_radians().cos().max(0.01));
    let area = BBox {
        min_latitude_deg: lat - dlat,
        min_longitude_deg: lon - dlon,
        max_latitude_deg: lat + dlat,
        max_longitude_deg: lon + dlon,
    };
    let mut layer: Option<BuildingLayer> = None;
    let mut problems = Vec::new();
    for s in sources {
        let b = &s.bbox;
        if s.max_zoom < BUILDING_ZOOM
            || b.max_latitude_deg < area.min_latitude_deg
            || b.min_latitude_deg > area.max_latitude_deg
            || b.max_longitude_deg < area.min_longitude_deg
            || b.min_longitude_deg > area.max_longitude_deg
        {
            continue;
        }
        let reader = match Reader::open(FileSource::new(&s.path)) {
            Ok(r) => r,
            Err(e) => {
                problems.push(format!("{}: {}", s.package_id, e.message));
                continue;
            }
        };
        let clipped = BBox {
            min_latitude_deg: area.min_latitude_deg.max(b.min_latitude_deg),
            min_longitude_deg: area.min_longitude_deg.max(b.min_longitude_deg),
            max_latitude_deg: area.max_latitude_deg.min(b.max_latitude_deg),
            max_longitude_deg: area.max_longitude_deg.min(b.max_longitude_deg),
        };
        let l = layer.get_or_insert_with(|| BuildingLayer {
            footprints: Vec::new(),
            covered: Vec::new(),
            source: DataSourceRef {
                id: "openstreetmap".into(),
                version: "OSM-Gebäude aus der Protomaps-Grundkarte".into(),
            },
        });
        l.covered.push([
            b.min_latitude_deg,
            b.min_longitude_deg,
            b.max_latitude_deg,
            b.max_longitude_deg,
        ]);
        let z = BUILDING_ZOOM;
        let (x0, x1, y0, y1) = tile_range(&clipped, z);
        for x in x0..=x1 {
            for y in y0..=y1 {
                let tile = match reader.tile(z, x, y) {
                    Ok(Some(t)) => t,
                    Ok(None) => continue,
                    Err(e) => {
                        problems.push(format!("{}: Kachel {z}/{x}/{y}: {}", s.package_id, e.message));
                        continue;
                    }
                };
                let Some(features) = polygon_features(&tile, &["buildings"]) else {
                    problems.push(format!("{}: Kachel {z}/{x}/{y} unlesbar", s.package_id));
                    continue;
                };
                for f in features {
                    let height = f
                        .props
                        .get("height")
                        .and_then(|v| v.number())
                        .filter(|h| h.is_finite() && *h > 0.0 && *h < 1000.0);
                    for ring in &f.rings {
                        let ring: Vec<(f64, f64)> = ring
                            .iter()
                            .map(|(px, py)| to_lat_lon(z, x, y, f.extent, *px, *py))
                            .collect();
                        l.footprints.push(Footprint {
                            ring,
                            height_m: height.unwrap_or(DEFAULT_BUILDING_HEIGHT_M),
                            estimated: height.is_none(),
                        });
                    }
                }
            }
        }
    }
    (layer, problems)
}
