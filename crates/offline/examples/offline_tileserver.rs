//! Entwicklungshilfe: liefert die Offline-Pakete aus `data/offline-test/` über http://127.0.0.1:8765
//! (wie das App-Protokoll `pptiles`), um den Kartenstil im Browser zu prüfen.
//! `cargo run -p pp-offline --example offline_tileserver -- <ordner mit index.html/style.json/maplibre>`
#![allow(missing_docs)]

use pp_core::coords::VerticalReference;
use pp_core::provenance::DataSourceRef;
use pp_geo::{read_geotiff, DemSet};
use pp_offline::fetch::FileSource;
use pp_offline::pmtiles::{tile_range, Reader};
use pp_offline::relief::{self, Layer};
use pp_offline::store::PackageStore;
use std::io::{BufRead, BufReader, Write};
use std::sync::Arc;

fn main() {
    let web = std::path::PathBuf::from(std::env::args().nth(1).expect("Ordner der Testseite"));
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/offline-test");
    let store = PackageStore::open(&root).expect("Speicher");
    let (list, _) = store.list();
    let mut dem = DemSet::new();
    let mut maps = Vec::new();
    let mut glyphs = None;
    for p in &list {
        if p.manifest.layers == ["dem"] {
            for f in &p.manifest.files {
                let g = read_geotiff(
                    BufReader::new(std::fs::File::open(p.dir.join(&f.path)).expect("Datei")),
                    VerticalReference::Egm2008,
                    DataSourceRef {
                        id: "copernicus-dem".into(),
                        version: "Test".into(),
                    },
                )
                .expect("Kachel");
                dem.add(g).expect("passt");
            }
        } else if p.manifest.layers == ["basemap"] {
            maps.push((
                p.manifest.region.bbox,
                Reader::open(FileSource::new(p.dir.join("basemap.pmtiles"))).expect("lesbar"),
            ));
        } else if p.manifest.layers == ["glyphs"] {
            glyphs = Some(p.dir.join("glyphs"));
        }
    }
    let state = Arc::new((dem, maps, glyphs, web));
    let listener = std::net::TcpListener::bind("127.0.0.1:8765").expect("Port");
    println!("bereit: http://127.0.0.1:8765/");
    for conn in listener.incoming().flatten() {
        let state = Arc::clone(&state);
        std::thread::spawn(move || {
            let mut r = BufReader::new(conn.try_clone().expect("conn"));
            let mut line = String::new();
            if r.read_line(&mut line).is_err() {
                return;
            }
            loop {
                let mut h = String::new();
                if r.read_line(&mut h).map(|n| n <= 2).unwrap_or(true) {
                    break;
                }
            }
            let path = line
                .split_whitespace()
                .nth(1)
                .unwrap_or("/")
                .split('?')
                .next()
                .unwrap_or("/")
                .replace("%20", " ");
            let path = path.trim_start_matches('/');
            let parts: Vec<&str> = path.split('/').collect();
            let (dem, maps, glyphs, web) = &*state;
            let zxy = |ext: &str| -> Option<(u8, u32, u32)> {
                Some((
                    parts.get(1)?.parse().ok()?,
                    parts.get(2)?.parse().ok()?,
                    parts.get(3)?.strip_suffix(ext)?.parse().ok()?,
                ))
            };
            let (mime, body): (&str, Vec<u8>) = match parts[0] {
                "basemap" => {
                    let (z, x, y) = zxy(".mvt").unwrap_or((0, 0, 0));
                    let mut out = Vec::new();
                    for (b, m) in maps {
                        let (x0, x1, y0, y1) = tile_range(b, z);
                        if (x0..=x1).contains(&x) && (y0..=y1).contains(&y) {
                            if let Ok(Some(t)) = m.tile(z, x, y) {
                                out = t;
                                break;
                            }
                        }
                    }
                    ("application/x-protobuf", out)
                }
                "glyphs" => (
                    "application/x-protobuf",
                    glyphs
                        .as_ref()
                        .and_then(|g| {
                            std::fs::read(g.join(parts[1].split(',').next().unwrap_or("")).join(parts[2])).ok()
                        })
                        .unwrap_or_default(),
                ),
                "relief" | "contours" => {
                    let (z, x, y) = zxy(".png").unwrap_or((0, 0, 0));
                    let layer = if parts[0] == "relief" {
                        Layer::Hillshade
                    } else {
                        Layer::Contours
                    };
                    (
                        "image/png",
                        relief::render(dem, layer, z, x, y)
                            .ok()
                            .flatten()
                            .unwrap_or_else(relief::empty_png),
                    )
                }
                _ => {
                    let file = if path.is_empty() { "index.html" } else { path };
                    let mime = if file.ends_with(".html") {
                        "text/html"
                    } else if file.ends_with(".js") || file.ends_with(".mjs") {
                        "text/javascript"
                    } else if file.ends_with(".css") {
                        "text/css"
                    } else {
                        "application/json"
                    };
                    (mime, std::fs::read(web.join(file)).unwrap_or_default())
                }
            };
            let mut c = conn;
            let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n", body.len());
            let _ = c.write_all(&body);
        });
    }
}
