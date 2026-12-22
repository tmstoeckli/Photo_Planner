//! Download-Aufträge (OFF-002): Gebiet wählen → Plan mit Speicherprognose → Ausführen mit Fortschritt,
//! Abbruch und Fortsetzen. Jedes Paket wird einzeln und atomar übernommen.

use crate::copernicus;
use crate::fetch::{self, FileSource, HttpSource, RangeSource, RemoteInfo};
use crate::pmtiles::{self, ExtractPlan, Reader};
use crate::store::{Checksum, Manifest, PackageStore, Region};
use crate::{BBox, OfflineError, OfflineResult, Progress};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

/// Liste der Protomaps-Builds.
pub const PROTOMAPS_BUILDS_URL: &str = "https://build-metadata.protomaps.dev/builds.json";
/// Ablage der Protomaps-Builds.
pub const PROTOMAPS_BUILD_BASE: &str = "https://build.protomaps.com";
/// Schriften (Glyphen) zum Protomaps-Stil.
pub const GLYPHS_BASE: &str = "https://protomaps.github.io/basemaps-assets/fonts";
/// Schriften, die der Kartenstil verwendet.
pub const FONTS: [&str; 3] = ["Noto Sans Regular", "Noto Sans Medium", "Noto Sans Italic"];
/// Zeichenbereiche: Latein, Latein-1/Erweitert (Umlaute, ß), Satzzeichen.
pub const GLYPH_RANGES: [&str; 3] = ["0-255", "256-511", "8192-8447"];
/// Paket-ID der Schriften.
pub const GLYPHS_ID: &str = "protomaps.glyphs";
/// Grösste Gebietskante [°] für einen Auftrag.
pub const MAX_EXTENT_DEG: f64 = 3.0;

/// Netzzugriff (austauschbar für Tests).
pub trait Net: Sync {
    /// Grösse/ETag oder `None` (nicht vorhanden).
    fn head(&self, url: &str) -> OfflineResult<Option<RemoteInfo>>;
    /// Datei laden (fortsetzbar über `target.part`).
    fn download(
        &self,
        url: &str,
        target: &Path,
        info: &RemoteInfo,
        done: u64,
        total: u64,
        progress: Progress,
    ) -> OfflineResult<()>;
    /// Quelle für Byte-Bereiche.
    fn source(&self, url: &str) -> Box<dyn RangeSource>;
    /// Kleine Datei ganz laden.
    fn get(&self, url: &str) -> OfflineResult<Vec<u8>>;
}

/// Echtes Netz (HTTPS).
pub struct HttpNet;

impl Net for HttpNet {
    fn head(&self, url: &str) -> OfflineResult<Option<RemoteInfo>> {
        fetch::head(url)
    }
    fn download(
        &self,
        url: &str,
        target: &Path,
        info: &RemoteInfo,
        done: u64,
        total: u64,
        progress: Progress,
    ) -> OfflineResult<()> {
        fetch::download_file(url, target, info, done, total, progress)
    }
    fn source(&self, url: &str) -> Box<dyn RangeSource> {
        Box::new(HttpSource::new(url))
    }
    fn get(&self, url: &str) -> OfflineResult<Vec<u8>> {
        fetch::get(url)
    }
}

/// Auftrag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DownloadRequest {
    /// Gebiet.
    pub bbox: BBox,
    /// Anzeigename des Gebiets.
    pub region_name: String,
    /// Höhenmodell (Copernicus GLO-30) laden.
    pub dem: bool,
    /// Grundkarte (Protomaps-Auszug) laden.
    pub basemap: bool,
    /// Höchste Zoomstufe der Grundkarte (10–15).
    pub max_zoom: u8,
    /// Sternkatalog (Hipparcos) laden (seit P3 Etappe 2; unabhängig vom Gebiet).
    #[serde(default)]
    pub stars: bool,
    /// Vegetationshöhe (ETH Global Canopy Height) für das Gebiet laden (seit P3 Etappe 5; Gebiet ≤ 0,5°).
    #[serde(default)]
    pub canopy: bool,
    /// swissALTI3D (swisstopo, 2 m) für das Gebiet laden (seit P9 H3, ADR-0056; nur Schweiz).
    #[serde(default)]
    pub swiss_dem: bool,
    /// swissSURFACE3D (Gebäude und Bäume, nur als Höhe über Grund) für das Gebiet laden (nur Schweiz; verlangt
    /// `swiss_dem`, weil die Höhe über Grund das Gelände braucht).
    #[serde(default)]
    pub swiss_surface: bool,
}

/// Art eines Plan-Eintrags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ItemKind {
    /// Höhenkachel.
    Dem,
    /// Grundkarte.
    Basemap,
    /// Schriften.
    Glyphs,
    /// Sternkatalog (Hipparcos).
    Stars,
    /// Vegetationshöhe (ETH, Gebietsauszug).
    Canopy,
    /// swissALTI3D-Kacheln (ein Eintrag für das ganze Gebiet).
    SwissDem,
    /// swissSURFACE3D-Kacheln als Höhe über Grund (ein Eintrag für das ganze Gebiet).
    SwissSurface,
}

/// Was mit einem Eintrag geschieht.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Action {
    /// Neu laden.
    New,
    /// Vorhandenes Paket ersetzen (neuere Daten).
    Replace,
    /// Bereits vorhanden, nichts zu tun.
    Installed,
    /// Quelle hat für dieses Gebiet keine Daten (z. B. Meer).
    Missing,
}

/// Eintrag im Plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanItem {
    /// Paket-ID.
    pub id: String,
    /// Anzeigename.
    pub label: String,
    /// Art.
    pub kind: ItemKind,
    /// Aktion.
    pub action: Action,
    /// Zu ladende Bytes (0 bei `Installed`/`Missing`).
    pub download_bytes: u64,
    /// Erwartete Grösse auf der Platte [Byte].
    pub disk_bytes: u64,
    /// Quelle.
    pub url: String,
}

/// Plan mit Speicherprognose.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadPlan {
    /// Auftrag.
    pub request: DownloadRequest,
    /// Einträge.
    pub items: Vec<PlanItem>,
    /// Summe der zu ladenden Bytes.
    pub download_bytes: u64,
    /// Zusätzlich belegter Speicher nach dem Download [Byte] (ersetzte Pakete abgezogen).
    pub additional_disk_bytes: u64,
    /// Kontaktierte Server.
    pub hosts: Vec<String>,
    /// Protomaps-Build (z. B. `20261215`).
    pub build: Option<String>,
    /// Passt in die Quote.
    pub fits_quota: bool,
    /// Belegter Speicher vor dem Download [Byte].
    pub used_bytes: u64,
    /// Quote [Byte].
    pub quota_bytes: u64,
    /// Auszugsplan der Grundkarte (intern, nicht an die Oberfläche).
    #[serde(skip)]
    pub basemap_plan: Option<ExtractPlan>,
    /// Kopfdaten der Höhenkacheln (intern).
    #[serde(skip)]
    pub dem_info: Vec<(String, RemoteInfo)>,
    /// Kacheln der Vegetationshöhe: (Dateiname, Adresse, Grösse, Änderungsdatum) (intern).
    #[serde(skip)]
    pub canopy_tiles: Vec<(String, String, u64, Option<String>)>,
    /// Kacheln von swissALTI3D mit Adresse und Prüfsumme laut Katalog (intern).
    #[serde(skip)]
    pub swiss_tiles: Vec<crate::swissalti::SwissTile>,
    /// Kacheln von swissSURFACE3D mit Adresse und Prüfsumme laut Katalog (intern).
    #[serde(skip)]
    pub surface_tiles: Vec<crate::swisssurface::SurfaceTile>,
}

/// Ergebnis eines Laufs.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunReport {
    /// Übernommene Pakete.
    pub installed: Vec<String>,
    /// Abbruch oder Fehler (bereits übernommene Pakete bleiben gültig).
    pub error: Option<(String, String)>,
}

fn host(url: &str) -> String {
    url.split('/').nth(2).unwrap_or(url).to_string()
}

/// Paket-ID einer Grundkarte für Gebiet und Zoom (unabhängig vom Build → neuer Build ersetzt).
pub fn basemap_id(b: &BBox, max_zoom: u8) -> String {
    let key = format!(
        "{:.4},{:.4},{:.4},{:.4},{max_zoom}",
        b.min_latitude_deg, b.min_longitude_deg, b.max_latitude_deg, b.max_longitude_deg
    );
    let h = fetch::hex(&Sha256::digest(key.as_bytes()));
    format!("protomaps.basemap.{}", &h[..12])
}

/// Neuester Protomaps-Build (Dateiname `YYYYMMDD.pmtiles`).
pub fn latest_build(net: &dyn Net) -> OfflineResult<String> {
    let raw = net.get(PROTOMAPS_BUILDS_URL)?;
    let list: Vec<serde_json::Value> = serde_json::from_slice(&raw)
        .map_err(|e| OfflineError::new("E_DOWNLOAD", format!("Build-Liste unlesbar: {e}")))?;
    list.iter()
        .filter_map(|b| b.get("key").and_then(|k| k.as_str()))
        .filter(|k| k.len() == 16 && k.ends_with(".pmtiles") && k[..8].chars().all(|c| c.is_ascii_digit()))
        .max()
        .map(|k| k[..8].to_string())
        .ok_or_else(|| OfflineError::new("E_DOWNLOAD", "keine Protomaps-Builds gefunden"))
}

fn fmt_deg(v: f64) -> String {
    format!("{v:.2}").replace('.', ",")
}

fn region_text(b: &BBox) -> String {
    format!(
        "{}–{}° N, {}–{}° O",
        fmt_deg(b.min_latitude_deg),
        fmt_deg(b.max_latitude_deg),
        fmt_deg(b.min_longitude_deg),
        fmt_deg(b.max_longitude_deg)
    )
}

/// Erstellt den Plan (liest nur Kopfdaten und Verzeichnisse).
pub fn plan(store: &PackageStore, net: &dyn Net, request: DownloadRequest) -> OfflineResult<DownloadPlan> {
    plan_with_imports(store, net, request, &[])
}

/// Wie [`plan`]; Höhenkacheln, die der Benutzer schon selbst importiert hat (Dateinamen wie
/// `Copernicus_DSM_COG_10_N46_00_E007_00_DEM.tif`), gelten als vorhanden und werden nicht geladen.
pub fn plan_with_imports(
    store: &PackageStore,
    net: &dyn Net,
    request: DownloadRequest,
    imported: &[String],
) -> OfflineResult<DownloadPlan> {
    request.bbox.validate(MAX_EXTENT_DEG)?;
    if !request.dem
        && !request.basemap
        && !request.stars
        && !request.canopy
        && !request.swiss_dem
        && !request.swiss_surface
    {
        return Err(OfflineError::new(
            "E_OUT_OF_RANGE",
            "nichts gewählt (Höhenmodell, Grundkarte, Sternkatalog oder Vegetationshöhe)",
        ));
    }
    if request.canopy {
        crate::canopy::check_extent(&request.bbox)?;
    }
    if request.swiss_surface && !request.swiss_dem {
        return Err(OfflineError::new(
            "E_OUT_OF_RANGE",
            "Oberfläche (swissSURFACE3D) braucht das Höhenmodell swissALTI3D im selben Auftrag",
        ));
    }
    if !(10..=15).contains(&request.max_zoom) {
        return Err(OfflineError::new("E_OUT_OF_RANGE", "Zoomstufe 10 bis 15"));
    }
    let mut items = Vec::new();
    let mut dem_info = Vec::new();
    let mut hosts = Vec::new();
    let mut replacing = 0u64;
    let mut build = None;
    let mut basemap_plan = None;
    let mut canopy_tiles = Vec::new();
    let mut swiss_tiles = Vec::new();
    let mut surface_tiles = Vec::new();
    if request.swiss_dem {
        hosts.push(crate::swissalti::HOST.to_string());
        let b = &request.bbox;
        let mut url = Some(crate::swissalti::items_url(
            b.min_longitude_deg,
            b.min_latitude_deg,
            b.max_longitude_deg,
            b.max_latitude_deg,
        ));
        let mut all = Vec::new();
        let mut pages = 0;
        while let Some(u) = url.take() {
            pages += 1;
            if pages > 50 {
                return Err(OfflineError::new(
                    "E_STAC",
                    "Katalog liefert zu viele Seiten – Gebiet verkleinern",
                ));
            }
            let (tiles, next) = crate::swissalti::parse_items(&net.get(&u)?)?;
            all.extend(tiles);
            if all.len() > crate::swissalti::MAX_TILES * 2 {
                return Err(OfflineError::new(
                    "E_OUT_OF_RANGE",
                    format!(
                        "Gebiet zu gross für swissALTI3D (mehr als {} Kacheln)",
                        crate::swissalti::MAX_TILES
                    ),
                ));
            }
            url = next.filter(|n| n.starts_with(&format!("https://{}/", crate::swissalti::HOST)));
        }
        swiss_tiles = crate::swissalti::newest_per_tile(all);
        if swiss_tiles.len() > crate::swissalti::MAX_TILES {
            return Err(OfflineError::new(
                "E_OUT_OF_RANGE",
                format!(
                    "{} Kacheln: Gebiet zu gross für swissALTI3D (höchstens {})",
                    swiss_tiles.len(),
                    crate::swissalti::MAX_TILES
                ),
            ));
        }
        let missing = swiss_tiles
            .iter()
            .filter(|t| store.get(&t.package_id()).is_none())
            .count() as u64;
        let label = format!(
            "swissALTI3D 2 m, {} Kacheln ({} schon vorhanden), Grösse geschätzt",
            swiss_tiles.len(),
            swiss_tiles.len() as u64 - missing
        );
        let first_url = swiss_tiles.first().map(|t| t.url.clone()).unwrap_or_default();
        let (action, bytes) = if swiss_tiles.is_empty() {
            (Action::Missing, 0)
        } else if missing == 0 {
            (Action::Installed, 0)
        } else {
            (Action::New, missing * crate::swissalti::TILE_BYTES_ESTIMATE)
        };
        items.push(PlanItem {
            id: "swissalti3d.gebiet".into(),
            label,
            kind: ItemKind::SwissDem,
            action,
            download_bytes: bytes,
            disk_bytes: bytes,
            url: first_url,
        });
    }
    if request.swiss_surface {
        let b = &request.bbox;
        let mut url = Some(crate::swisssurface::items_url(
            b.min_longitude_deg,
            b.min_latitude_deg,
            b.max_longitude_deg,
            b.max_latitude_deg,
        ));
        let mut all = Vec::new();
        let mut pages = 0;
        while let Some(u) = url.take() {
            pages += 1;
            if pages > 50 {
                return Err(OfflineError::new(
                    "E_STAC",
                    "Katalog liefert zu viele Seiten – Gebiet verkleinern",
                ));
            }
            let (tiles, next) = crate::swisssurface::parse_items(&net.get(&u)?)?;
            all.extend(tiles);
            if all.len() > crate::swisssurface::MAX_TILES * 2 {
                return Err(OfflineError::new(
                    "E_OUT_OF_RANGE",
                    format!(
                        "Gebiet zu gross für swissSURFACE3D (mehr als {} Kacheln)",
                        crate::swisssurface::MAX_TILES
                    ),
                ));
            }
            url = next.filter(|n| n.starts_with(&format!("https://{}/", crate::swisssurface::HOST)));
        }
        surface_tiles = crate::swisssurface::newest_per_tile(all);
        if surface_tiles.len() > crate::swisssurface::MAX_TILES {
            return Err(OfflineError::new(
                "E_OUT_OF_RANGE",
                format!(
                    "{} Kacheln: Gebiet zu gross für swissSURFACE3D (höchstens {})",
                    surface_tiles.len(),
                    crate::swisssurface::MAX_TILES
                ),
            ));
        }
        let missing = surface_tiles
            .iter()
            .filter(|t| store.get(&t.package_id()).is_none())
            .count() as u64;
        let label = format!(
            "swissSURFACE3D (Höhe über Grund, 2 m), {} Kacheln ({} schon vorhanden), Download geschätzt",
            surface_tiles.len(),
            surface_tiles.len() as u64 - missing
        );
        let first_url = surface_tiles.first().map(|t| t.url.clone()).unwrap_or_default();
        let (action, bytes, disk) = if surface_tiles.is_empty() {
            (Action::Missing, 0, 0)
        } else if missing == 0 {
            (Action::Installed, 0, 0)
        } else {
            (
                Action::New,
                missing * crate::swisssurface::TILE_BYTES_ESTIMATE,
                missing * crate::swisssurface::DISK_BYTES_ESTIMATE,
            )
        };
        items.push(PlanItem {
            id: "swisssurface.gebiet".into(),
            label,
            kind: ItemKind::SwissSurface,
            action,
            download_bytes: bytes,
            disk_bytes: disk,
            url: first_url,
        });
    }
    if request.dem {
        hosts.push(host(copernicus::BASE_URL));
        for (lat, lon) in copernicus::tiles_for(&request.bbox) {
            let id = copernicus::package_id(lat, lon);
            let name = copernicus::tile_name(lat, lon);
            let url = copernicus::tile_url(&name);
            let imported_here = imported.iter().any(|f| f.eq_ignore_ascii_case(&format!("{name}.tif")));
            let label = if imported_here {
                format!("Höhenmodell {name} (selbst importiert)")
            } else {
                format!("Höhenmodell {name}")
            };
            if imported_here || store.get(&id).is_some() {
                items.push(PlanItem {
                    id,
                    label,
                    kind: ItemKind::Dem,
                    action: Action::Installed,
                    download_bytes: 0,
                    disk_bytes: 0,
                    url,
                });
                continue;
            }
            match net.head(&url)? {
                Some(info) => {
                    items.push(PlanItem {
                        id,
                        label,
                        kind: ItemKind::Dem,
                        action: Action::New,
                        download_bytes: info.size_bytes,
                        disk_bytes: info.size_bytes,
                        url: url.clone(),
                    });
                    dem_info.push((url, info));
                }
                None => items.push(PlanItem {
                    id,
                    label,
                    kind: ItemKind::Dem,
                    action: Action::Missing,
                    download_bytes: 0,
                    disk_bytes: 0,
                    url,
                }),
            }
        }
    }
    if request.basemap {
        hosts.push(host(PROTOMAPS_BUILDS_URL));
        hosts.push(host(PROTOMAPS_BUILD_BASE));
        let key = latest_build(net)?;
        let url = format!("{PROTOMAPS_BUILD_BASE}/{key}.pmtiles");
        let id = basemap_id(&request.bbox, request.max_zoom);
        let existing = store.get(&id);
        let label = format!(
            "Grundkarte {} (bis Zoom {}, Stand {key})",
            region_text(&request.bbox),
            request.max_zoom
        );
        if existing.as_ref().and_then(|p| p.manifest.source_url.clone()).as_deref() == Some(url.as_str()) {
            items.push(PlanItem {
                id,
                label,
                kind: ItemKind::Basemap,
                action: Action::Installed,
                download_bytes: 0,
                disk_bytes: 0,
                url,
            });
        } else {
            let reader = Reader::open_remote(net.source(&url))?;
            let p = pmtiles::plan_extract(&reader, request.bbox, request.max_zoom)?;
            let disk = p.tile_bytes + 64 * 1024;
            if let Some(e) = &existing {
                replacing += e.manifest.size_bytes;
            }
            items.push(PlanItem {
                id,
                label,
                kind: ItemKind::Basemap,
                action: if existing.is_some() {
                    Action::Replace
                } else {
                    Action::New
                },
                download_bytes: p.download_bytes + 64 * 1024,
                disk_bytes: disk,
                url,
            });
            basemap_plan = Some(p);
        }
        build = Some(key);
        let glyph_url = format!("{GLYPHS_BASE}/");
        hosts.push(host(&glyph_url));
        let installed = store.get(GLYPHS_ID).is_some();
        let est = 9 * 80 * 1024;
        items.push(PlanItem {
            id: GLYPHS_ID.into(),
            label: "Schriften für die Kartenbeschriftung (Noto Sans)".into(),
            kind: ItemKind::Glyphs,
            action: if installed { Action::Installed } else { Action::New },
            download_bytes: if installed { 0 } else { est },
            disk_bytes: if installed { 0 } else { est },
            url: glyph_url,
        });
    }
    if request.stars {
        let url = crate::stars::STARS_URL.to_string();
        hosts.push(host(&url));
        let label = "Sternkatalog Hipparcos (ESA, CC BY-NC – nicht kommerziell)".to_string();
        let installed = store.get(crate::stars::STARS_ID);
        if installed.is_some() {
            items.push(PlanItem {
                id: crate::stars::STARS_ID.into(),
                label,
                kind: ItemKind::Stars,
                action: Action::Installed,
                download_bytes: 0,
                disk_bytes: 0,
                url,
            });
        } else {
            let info = net
                .head(&url)?
                .ok_or_else(|| OfflineError::new("E_DOWNLOAD", "Sternkatalog beim Anbieter nicht gefunden"))?;
            items.push(PlanItem {
                id: crate::stars::STARS_ID.into(),
                label,
                kind: ItemKind::Stars,
                action: Action::New,
                download_bytes: info.size_bytes,
                disk_bytes: crate::stars::STARS_PACKAGE_BYTES,
                url: url.clone(),
            });
            // Kopfdaten wie bei den Höhenkacheln (Grösse, ETag) für die Prüfung nach dem Download.
            dem_info.push((url, info));
        }
    }
    if request.canopy {
        let id = crate::canopy::package_id(&request.bbox);
        let label = format!("Vegetationshöhe {} (ETH 2020, 10 m)", region_text(&request.bbox));
        let first_url = crate::canopy::tile_url(&crate::canopy::tile_name(
            crate::canopy::tile_corner(request.bbox.min_latitude_deg, request.bbox.min_longitude_deg).0,
            crate::canopy::tile_corner(request.bbox.min_latitude_deg, request.bbox.min_longitude_deg).1,
        ));
        hosts.push(host(&first_url));
        if store.get(&id).is_some() {
            items.push(PlanItem {
                id,
                label,
                kind: ItemKind::Canopy,
                action: Action::Installed,
                download_bytes: 0,
                disk_bytes: 0,
                url: first_url,
            });
        } else {
            let mut sources: Vec<(String, Box<dyn RangeSource>, u64)> = Vec::new();
            for (lat, lon) in crate::canopy::tiles_for(&request.bbox) {
                let name = crate::canopy::tile_name(lat, lon);
                let url = crate::canopy::tile_url(&name);
                if let Some(info) = net.head(&url)? {
                    sources.push((name.clone(), net.source(&url), info.size_bytes));
                    canopy_tiles.push((name, url, info.size_bytes, info.last_modified));
                }
            }
            if sources.is_empty() {
                items.push(PlanItem {
                    id,
                    label,
                    kind: ItemKind::Canopy,
                    action: Action::Missing,
                    download_bytes: 0,
                    disk_bytes: 0,
                    url: first_url,
                });
            } else {
                let bytes = crate::canopy::plan_bytes(sources, &request.bbox)?;
                items.push(PlanItem {
                    id,
                    label,
                    kind: ItemKind::Canopy,
                    action: Action::New,
                    download_bytes: bytes,
                    disk_bytes: crate::canopy::disk_bytes(&request.bbox),
                    url: first_url,
                });
            }
        }
    }
    hosts.dedup();
    let download_bytes = items.iter().map(|i| i.download_bytes).sum();
    let disk: u64 = items.iter().map(|i| i.disk_bytes).sum();
    let usage = store.usage();
    Ok(DownloadPlan {
        request,
        items,
        download_bytes,
        additional_disk_bytes: disk.saturating_sub(replacing),
        hosts,
        build,
        fits_quota: store.check_quota(disk, replacing).is_ok(),
        used_bytes: usage.packages_bytes + usage.work_bytes,
        quota_bytes: usage.quota_bytes,
        basemap_plan,
        dem_info,
        canopy_tiles,
        swiss_tiles,
        surface_tiles,
    })
}

pub(crate) fn base_manifest(id: &str, label: String, bbox: BBox, region: String) -> Manifest {
    Manifest {
        schema_version: crate::store::DATA_PACKAGE_SCHEMA_VERSION,
        id: id.into(),
        label,
        region: Region { name: region, bbox },
        crs: "EPSG:4326".into(),
        vertical_reference: "UNKNOWN".into(),
        resolution_m: None,
        layers: Vec::new(),
        licence_register_id: String::new(),
        checksum: Checksum {
            algorithm: "SHA-256".into(),
            value: String::new(),
        },
        size_bytes: 0,
        data_date: String::new(),
        expires_at: None,
        files: Vec::new(),
        source_url: None,
        max_zoom: None,
    }
}

fn now_iso() -> String {
    let s = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    pp_core::time::UtcInstant::from_unix_seconds(s.floor())
        .map(|t| t.to_iso8601())
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".into())
}

/// Führt den Plan aus. Abbruch und Fehler beenden den Lauf; bereits übernommene Pakete bleiben,
/// unvollständige liegen im Arbeitsordner und werden beim nächsten Lauf fortgesetzt.
pub fn run(store: &PackageStore, net: &dyn Net, plan: &DownloadPlan, progress: Progress) -> RunReport {
    let mut report = RunReport {
        installed: Vec::new(),
        error: None,
    };
    if let Err(e) = store.check_quota(plan.additional_disk_bytes, 0) {
        report.error = Some((e.code.into(), e.message));
        return report;
    }
    let total = plan.download_bytes.max(1);
    let mut done = 0u64;
    for item in plan
        .items
        .iter()
        .filter(|i| matches!(i.action, Action::New | Action::Replace))
    {
        let r = match item.kind {
            ItemKind::Glyphs => run_glyphs(store, net, item),
            ItemKind::Dem => run_dem(store, net, plan, item, done, total, progress),
            ItemKind::Basemap => run_basemap(store, net, plan, item, done, total, progress),
            ItemKind::Stars => run_stars(store, net, plan, item, done, total, progress),
            ItemKind::Canopy => run_canopy(store, net, plan, item, done, total, progress),
            ItemKind::SwissDem => run_swiss(store, net, plan, item, done, total, progress),
            ItemKind::SwissSurface => run_surface(store, net, plan, item, done, total, progress),
        };
        match r {
            Ok(()) => {
                report.installed.push(item.id.clone());
                done += item.download_bytes;
                let _ = progress(done, total, "übernommen");
            }
            Err(e) => {
                report.error = Some((e.code.into(), format!("{}: {}", item.label, e.message)));
                return report;
            }
        }
    }
    let _ = progress(total, total, "fertig");
    report
}

fn run_glyphs(store: &PackageStore, net: &dyn Net, item: &PlanItem) -> OfflineResult<()> {
    let work = store.work_dir(&item.id)?;
    let staging = work.join("pkg");
    let _ = std::fs::remove_dir_all(&staging);
    for font in FONTS {
        let dir = staging.join("glyphs").join(font);
        std::fs::create_dir_all(&dir)?;
        for range in GLYPH_RANGES {
            let url = format!("{GLYPHS_BASE}/{}/{range}.pbf", font.replace(' ', "%20"));
            std::fs::write(dir.join(format!("{range}.pbf")), net.get(&url)?)?;
        }
    }
    let mut m = base_manifest(
        &item.id,
        item.label.clone(),
        BBox {
            min_latitude_deg: -85.0,
            min_longitude_deg: -180.0,
            max_latitude_deg: 85.0,
            max_longitude_deg: 180.0,
        },
        "weltweit".into(),
    );
    m.layers = vec!["glyphs".into()];
    m.licence_register_id = "protomaps-fonts".into();
    m.data_date = now_iso();
    m.source_url = Some(item.url.clone());
    store.install(&staging, m)?;
    let _ = std::fs::remove_dir_all(&work);
    Ok(())
}

fn run_stars(
    store: &PackageStore,
    net: &dyn Net,
    plan: &DownloadPlan,
    item: &PlanItem,
    done: u64,
    total: u64,
    progress: Progress,
) -> OfflineResult<()> {
    let info = plan
        .dem_info
        .iter()
        .find(|(u, _)| *u == item.url)
        .map(|(_, i)| i.clone())
        .ok_or_else(|| OfflineError::package("Plan unvollständig"))?;
    // Rohdatei in einem eigenen Arbeitsordner (fortsetzbar), das Paket wird daraus erzeugt.
    let raw_dir = store.work_dir("stars.hipparcos.raw")?;
    let raw = raw_dir.join("hip_main.dat");
    net.download(&item.url, &raw, &info, done, total, progress)?;
    let _ = progress(done + item.download_bytes, total, "Sternpaket erzeugen");
    crate::stars::install_from_file(
        store,
        &raw,
        Some(item.url.clone()),
        info.last_modified.clone().unwrap_or_else(now_iso),
    )?;
    let _ = std::fs::remove_dir_all(&raw_dir);
    Ok(())
}

fn run_dem(
    store: &PackageStore,
    net: &dyn Net,
    plan: &DownloadPlan,
    item: &PlanItem,
    done: u64,
    total: u64,
    progress: Progress,
) -> OfflineResult<()> {
    let info = plan
        .dem_info
        .iter()
        .find(|(u, _)| *u == item.url)
        .map(|(_, i)| i.clone())
        .ok_or_else(|| OfflineError::package("Plan unvollständig"))?;
    let work = store.work_dir(&item.id)?;
    let staging = work.join("pkg");
    std::fs::create_dir_all(&staging)?;
    let name = item.url.rsplit('/').next().unwrap_or("tile.tif").to_string();
    net.download(&item.url, &staging.join(&name), &info, done, total, progress)?;
    // Nur die Kachel übernehmen (Reste früherer Versuche entfernen).
    for e in std::fs::read_dir(&staging)?.filter_map(Result::ok) {
        if e.file_name().to_string_lossy() != name {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let id = &item.id;
    let lat: i32 = id[16..18].parse().unwrap_or(0) * if &id[15..16] == "s" { -1 } else { 1 };
    let lon: i32 = id[19..22].parse().unwrap_or(0) * if &id[18..19] == "w" { -1 } else { 1 };
    let bbox = BBox {
        min_latitude_deg: f64::from(lat),
        min_longitude_deg: f64::from(lon),
        max_latitude_deg: f64::from(lat + 1),
        max_longitude_deg: f64::from(lon + 1),
    };
    let mut m = base_manifest(id, item.label.clone(), bbox, region_text(&bbox));
    m.vertical_reference = "EGM2008".into();
    m.resolution_m = Some(30.0);
    m.layers = vec!["dem".into()];
    m.licence_register_id = "copernicus-dem".into();
    m.data_date = info.last_modified.clone().unwrap_or_else(now_iso);
    m.source_url = Some(item.url.clone());
    store.install(&staging, m)?;
    let _ = std::fs::remove_dir_all(&work);
    Ok(())
}

/// Lädt die Kacheln des Plans einzeln: Grösse per HEAD, Download fortsetzbar, SHA-256 gegen den Katalog; jede
/// Kachel wird als eigenes Paket übernommen (ein Abbruch behält die fertigen).
fn run_swiss(
    store: &PackageStore,
    net: &dyn Net,
    plan: &DownloadPlan,
    _item: &PlanItem,
    done: u64,
    total: u64,
    progress: Progress,
) -> OfflineResult<()> {
    let mut have = done;
    for tile in &plan.swiss_tiles {
        let id = tile.package_id();
        if store.get(&id).is_some() {
            continue;
        }
        let info = net
            .head(&tile.url)?
            .ok_or_else(|| OfflineError::new("E_DOWNLOAD", format!("Kachel {} nicht gefunden", tile.name)))?;
        let work = store.work_dir(&id)?;
        let staging = work.join("pkg");
        std::fs::create_dir_all(&staging)?;
        let name = tile.url.rsplit('/').next().unwrap_or("tile.tif").to_string();
        let file = staging.join(&name);
        net.download(
            &tile.url,
            &file,
            &info,
            have,
            total.max(have + info.size_bytes),
            progress,
        )?;
        if fetch::sha256_file(&file)? != tile.sha256 {
            let _ = std::fs::remove_dir_all(&work);
            return Err(OfflineError::new(
                "E_CHECKSUM",
                format!(
                    "Prüfsumme der Kachel {} stimmt nicht mit dem Katalog überein – Datei verworfen",
                    tile.name
                ),
            ));
        }
        for e in std::fs::read_dir(&staging)?.filter_map(Result::ok) {
            if e.file_name().to_string_lossy() != name {
                let _ = std::fs::remove_file(e.path());
            }
        }
        let (s, w, n, e) = pp_geo::lv95_bounds(std::io::BufReader::new(std::fs::File::open(&file)?))
            .map_err(|e| OfflineError::new("E_DOWNLOAD", format!("Kachel {} nicht lesbar: {e}", tile.name)))?;
        let bbox = BBox {
            min_latitude_deg: s,
            min_longitude_deg: w,
            max_latitude_deg: n,
            max_longitude_deg: e,
        };
        let mut m = base_manifest(&id, format!("swissALTI3D {}", tile.name), bbox, region_text(&bbox));
        m.crs = "EPSG:2056".into();
        m.vertical_reference = "LN02".into();
        m.resolution_m = Some(2.0);
        m.layers = vec!["swissdem".into()];
        m.licence_register_id = "swisstopo-geodata".into();
        m.data_date = format!("{}-01-01T00:00:00Z", tile.year);
        m.source_url = Some(tile.url.clone());
        store.install(&staging, m)?;
        let _ = std::fs::remove_dir_all(&work);
        have += info.size_bytes;
        let _ = progress(have, total.max(have), "übernommen");
    }
    Ok(())
}

/// Lädt die Kacheln der Oberfläche einzeln (0,5 m, Prüfsumme gegen den Katalog), rechnet sie mit der Geländekachel
/// swissALTI3D (2 m) zur Höhe über Grund um und übernimmt je Kachel ein kleines Paket; die grosse Datei wird
/// danach gelöscht. Kacheln ohne Geländekachel werden übersprungen und am Ende gemeldet.
fn run_surface(
    store: &PackageStore,
    net: &dyn Net,
    plan: &DownloadPlan,
    _item: &PlanItem,
    done: u64,
    total: u64,
    progress: Progress,
) -> OfflineResult<()> {
    use pp_core::coords::VerticalReference::Ln02;
    let mut have = done;
    let mut skipped = Vec::new();
    for tile in &plan.surface_tiles {
        let id = tile.package_id();
        if store.get(&id).is_some() {
            continue;
        }
        let Some(ground_pkg) = store.get(&tile.ground_id()) else {
            skipped.push(tile.name.clone());
            continue;
        };
        let ground_file = std::fs::read_dir(&ground_pkg.dir)?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|x| x == "tif"))
            .ok_or_else(|| OfflineError::new("E_DOWNLOAD", format!("Geländekachel {} ohne Datei", tile.name)))?;
        let info = net
            .head(&tile.url)?
            .ok_or_else(|| OfflineError::new("E_DOWNLOAD", format!("Kachel {} nicht gefunden", tile.name)))?;
        let work = store.work_dir(&id)?;
        let staging = work.join("pkg");
        std::fs::create_dir_all(&staging)?;
        let file = work.join("dsm.tif");
        net.download(
            &tile.url,
            &file,
            &info,
            have,
            total.max(have + info.size_bytes),
            progress,
        )?;
        if fetch::sha256_file(&file)? != tile.sha256 {
            let _ = std::fs::remove_dir_all(&work);
            return Err(OfflineError::new(
                "E_CHECKSUM",
                format!(
                    "Prüfsumme der Kachel {} stimmt nicht mit dem Katalog überein – Datei verworfen",
                    tile.name
                ),
            ));
        }
        let read = |path: &std::path::Path| -> OfflineResult<pp_geo::GridDem> {
            let f = std::io::BufReader::new(std::fs::File::open(path)?);
            pp_geo::read_geotiff_lv95(f, Ln02, crate::swisssurface::source_ref(), 2.0)
                .map_err(|e| OfflineError::new("E_DOWNLOAD", format!("Kachel {} nicht lesbar: {e}", tile.name)))
        };
        let (dsm, ground) = (read(&file)?, read(&ground_file)?);
        let grid = pp_geo::obstacles::CanopyGrid::above_ground(&dsm, &ground, crate::swisssurface::source_ref())?;
        std::fs::write(staging.join(crate::swisssurface::PACKAGE_FILE), grid.to_bytes())?;
        let bounds = grid.bounds();
        let bbox = BBox {
            min_latitude_deg: bounds[0],
            min_longitude_deg: bounds[1],
            max_latitude_deg: bounds[2],
            max_longitude_deg: bounds[3],
        };
        let mut m = base_manifest(
            &id,
            format!("swissSURFACE3D {} (Höhe über Grund)", tile.name),
            bbox,
            region_text(&bbox),
        );
        m.crs = "EPSG:4326".into();
        m.resolution_m = Some(2.0);
        m.layers = vec![crate::swisssurface::LAYER.into()];
        m.licence_register_id = crate::swisssurface::REGISTER_ID.into();
        m.data_date = format!("{}-01-01T00:00:00Z", tile.year);
        m.source_url = Some(tile.url.clone());
        store.install(&staging, m)?;
        let _ = std::fs::remove_dir_all(&work);
        have += info.size_bytes;
        let _ = progress(have, total.max(have), "übernommen");
    }
    if skipped.is_empty() {
        Ok(())
    } else {
        Err(OfflineError::new(
            "E_PARTIAL",
            format!(
                "{} Kacheln ohne Geländekachel swissALTI3D übersprungen (zuerst das Höhenmodell laden): {}",
                skipped.len(),
                skipped.join(", ")
            ),
        ))
    }
}

fn run_basemap(
    store: &PackageStore,
    net: &dyn Net,
    plan: &DownloadPlan,
    item: &PlanItem,
    done: u64,
    total: u64,
    progress: Progress,
) -> OfflineResult<()> {
    let p = plan
        .basemap_plan
        .as_ref()
        .ok_or_else(|| OfflineError::package("Plan unvollständig"))?;
    let work = store.work_dir(&item.id)?;
    let staging = work.join("pkg");
    std::fs::create_dir_all(&staging)?;
    let source = net.source(&item.url);
    let offset = |d: u64, t: u64, phase: &str| progress(done + d.min(item.download_bytes), total.max(t), phase);
    pmtiles::run_extract(&source, p, &work, &staging.join("basemap.pmtiles"), &offset)?;
    // Plausibilität: Datei lässt sich öffnen und enthält die gröbste Kachel des Gebiets.
    let check = Reader::open(FileSource::new(staging.join("basemap.pmtiles")))?;
    if check.header.addressed_tiles == 0 {
        return Err(OfflineError::new("E_PMTILES", "Auszug ohne Kacheln"));
    }
    let b = p.bbox;
    let mut m = base_manifest(&item.id, item.label.clone(), b, plan.request.region_name.clone());
    m.crs = "EPSG:3857".into();
    m.layers = vec!["basemap".into()];
    m.licence_register_id = "protomaps-basemap".into();
    let key = plan.build.clone().unwrap_or_default();
    m.data_date = if key.len() == 8 {
        format!("{}-{}-{}T00:00:00Z", &key[..4], &key[4..6], &key[6..8])
    } else {
        now_iso()
    };
    m.source_url = Some(item.url.clone());
    m.max_zoom = Some(p.max_zoom);
    store.install(&staging, m)?;
    let _ = std::fs::remove_dir_all(&work);
    Ok(())
}

fn run_canopy(
    store: &PackageStore,
    net: &dyn Net,
    plan: &DownloadPlan,
    item: &PlanItem,
    done: u64,
    total: u64,
    progress: Progress,
) -> OfflineResult<()> {
    if plan.canopy_tiles.is_empty() {
        return Err(OfflineError::package("Plan unvollständig"));
    }
    // Fortschritt: geladene Bytes (Blöcke) über Atomics an den Rückruf dieses Threads weiterreichen.
    let loaded = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (l2, s2) = (loaded.clone(), stop.clone());
    let cb: std::sync::Arc<dyn Fn(u64) -> bool + Send + Sync> = std::sync::Arc::new(move |n| {
        l2.store(n, std::sync::atomic::Ordering::Relaxed);
        !s2.load(std::sync::atomic::Ordering::Relaxed)
    });
    let bbox = plan.request.bbox;
    let result = std::thread::scope(|scope| {
        let tiles = &plan.canopy_tiles;
        let worker = scope.spawn(move || {
            let sources: Vec<(String, Box<dyn RangeSource>, u64)> = tiles
                .iter()
                .map(|(name, url, size, _)| (name.clone(), net.source(url), *size))
                .collect();
            crate::canopy::extract(sources, &bbox, cb)
        });
        while !worker.is_finished() {
            let n = loaded.load(std::sync::atomic::Ordering::Relaxed);
            if !progress(done + n.min(item.download_bytes), total, "Vegetationshöhe") {
                stop.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        worker
            .join()
            .unwrap_or_else(|_| Err(OfflineError::package("Auszug abgebrochen (interner Fehler)")))
    })?;
    let date = plan
        .canopy_tiles
        .iter()
        .filter_map(|t| t.3.clone())
        .max()
        .unwrap_or_else(now_iso);
    crate::canopy::install(
        store,
        &result,
        bbox,
        plan.request.region_name.clone(),
        item.label.clone(),
        date,
        item.url.clone(),
    )?;
    Ok(())
}
