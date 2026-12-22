//! # pp-sky – Sternhimmel (AST-005, ADR-0019)
//!
//! * [`hipparcos`]: Hipparcos-Hauptkatalog lesen, kompaktes Sternpaket (`stars.bin`) schreiben und laden.
//! * [`constellations`]: Sternbildnamen, Linienfiguren und Grenzen aus d3-celestial (BSD-3, mitgeliefert).
//! * [`names`]: IAU-Sternnamen (WGSN, CC BY, mitgeliefert).
//! * [`deepsky`]: Deep-Sky-Objekte aus OpenNGC (Messier, NGC, IC; CC BY-SA 4.0, mitgeliefert), AST-006.
//! * [`search`]: Suche nach HIP-Nummer, Name, Bayer-Bezeichnung, Sternbild und Deep-Sky-Bezeichnung.
//!
//! Die Positionsrechnung (Eigenbewegung, Aberration, Erdrotation) liegt in `pp_astro::stars`.

pub mod constellations;
pub mod deepsky;
pub mod hipparcos;
pub mod names;
pub mod outlines;
pub mod search;

pub use constellations::{Constellation, Constellations};
pub use deepsky::{DeepSkyCatalog, DeepSkyObject};
pub use hipparcos::{StarCatalog, StarRecord};
pub use names::StarName;
pub use outlines::{Contour, Outlines};
pub use search::{search, HitKind, SkyHit};

use pp_astro::stars::{CatalogStar, MAS_TO_RAD};
use std::sync::OnceLock;

/// Fehler der Himmelsdaten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkyError {
    /// Code wie in der Oberfläche (`E_CATALOG`, `E_PACKAGE`, `E_NOT_FOUND`).
    pub code: &'static str,
    /// Meldung (deutsch).
    pub message: String,
}

impl SkyError {
    /// Neuer Fehler.
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        SkyError {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for SkyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for SkyError {}

/// Ergebnis mit [`SkyError`].
pub type SkyResult<T> = Result<T, SkyError>;

/// Mitgelieferte Himmelsdaten (ohne Sternkatalog).
#[derive(Debug, Clone, PartialEq)]
pub struct SkyData {
    /// Sternbilder.
    pub constellations: Constellations,
    /// IAU-Sternnamen.
    pub names: Vec<StarName>,
    /// Deep-Sky-Objekte (OpenNGC-Auszug).
    pub deep_sky: DeepSkyCatalog,
}

/// Herkunft eines aufgelösten Sterns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StarRef {
    /// Aus dem Hipparcos-Paket.
    Catalog(StarRecord),
    /// Nur aus der IAU-Liste (J2000, ohne Eigenbewegung).
    NameList,
}

/// Aufgelöster Stern.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedStar {
    /// Katalogort für die Positionsrechnung.
    pub star: CatalogStar,
    /// Helligkeit [mag].
    pub mag: Option<f64>,
    /// Herkunft.
    pub source: StarRef,
}

/// Aufgelöstes Ziel (für den Sucher).
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedTarget {
    /// Kennung wie in [`SkyHit::id`].
    pub id: String,
    /// Anzeigetext.
    pub label: String,
    /// Katalogort.
    pub star: CatalogStar,
    /// Helligkeit [mag].
    pub mag: Option<f64>,
    /// Art.
    pub kind: HitKind,
    /// Deep-Sky-Objekt (nur bei [`HitKind::DeepSky`]).
    pub deep_sky: Option<DeepSkyObject>,
}

impl SkyData {
    /// Mitgelieferte Daten (einmal gelesen und dann geteilt).
    pub fn embedded() -> &'static SkyResult<SkyData> {
        static DATA: OnceLock<SkyResult<SkyData>> = OnceLock::new();
        DATA.get_or_init(|| {
            Ok(SkyData {
                constellations: Constellations::embedded()?,
                names: names::embedded()?,
                deep_sky: DeepSkyCatalog::embedded()?,
            })
        })
    }

    /// IAU-Name zu einer HIP-Nummer.
    pub fn name_of(&self, hip: u32) -> Option<&StarName> {
        self.names.iter().find(|n| n.hip == Some(hip))
    }

    /// Stern aus Paket (bevorzugt) oder IAU-Liste.
    pub fn star(
        &self,
        catalog: Option<&StarCatalog>,
        hip: Option<u32>,
        name: Option<&StarName>,
    ) -> Option<ResolvedStar> {
        if let Some(r) = hip.and_then(|h| catalog.and_then(|c| c.by_hip(h))) {
            return Some(ResolvedStar {
                star: r.catalog_star(),
                mag: Some(f64::from(r.vmag)),
                source: StarRef::Catalog(*r),
            });
        }
        let n = name?;
        Some(ResolvedStar {
            star: CatalogStar {
                ra_rad: n.ra_deg.to_radians(),
                dec_rad: n.dec_deg.to_radians(),
                pm_ra_cos_dec_rad_per_year: 0.0,
                pm_dec_rad_per_year: 0.0,
                epoch_jyear: 2000.0,
            },
            mag: n.mag,
            source: StarRef::NameList,
        })
    }

    /// Löst eine Kennung (`HIP 32349`, `IAU Sirius`, `CON Ori`, `DSO NGC0224`) auf.
    pub fn resolve(&self, catalog: Option<&StarCatalog>, id: &str) -> SkyResult<ResolvedTarget> {
        let missing = || SkyError::new("E_NOT_FOUND", format!("Himmelsobjekt «{id}» nicht gefunden"));
        let (kind, key) = id.split_once(' ').ok_or_else(missing)?;
        match kind {
            "HIP" => {
                let hip: u32 = key.trim().parse().map_err(|_| missing())?;
                let name = self.name_of(hip);
                let r = self.star(catalog, Some(hip), name).ok_or_else(missing)?;
                Ok(ResolvedTarget {
                    id: id.to_string(),
                    label: search::star_label(self, Some(hip), name),
                    star: r.star,
                    mag: r.mag,
                    kind: HitKind::Star,
                    deep_sky: None,
                })
            }
            "IAU" => {
                let n = self.names.iter().find(|n| n.name_ascii == key).ok_or_else(missing)?;
                let r = self.star(catalog, n.hip, Some(n)).ok_or_else(missing)?;
                Ok(ResolvedTarget {
                    id: id.to_string(),
                    label: search::star_label(self, n.hip, Some(n)),
                    star: r.star,
                    mag: r.mag,
                    kind: HitKind::Star,
                    deep_sky: None,
                })
            }
            "CON" => {
                let c = self.constellations.by_id(key).ok_or_else(missing)?;
                Ok(ResolvedTarget {
                    id: id.to_string(),
                    label: format!("Sternbild {}", c.name_de),
                    star: CatalogStar {
                        ra_rad: c.label[0].to_radians(),
                        dec_rad: c.label[1].to_radians(),
                        pm_ra_cos_dec_rad_per_year: 0.0,
                        pm_dec_rad_per_year: 0.0,
                        epoch_jyear: 2000.0,
                    },
                    mag: None,
                    kind: HitKind::Constellation,
                    deep_sky: None,
                })
            }
            "DSO" => {
                let o = self.deep_sky.by_id(key).ok_or_else(missing)?;
                Ok(ResolvedTarget {
                    id: id.to_string(),
                    label: o.label(),
                    star: CatalogStar {
                        ra_rad: o.ra_deg.to_radians(),
                        dec_rad: o.dec_deg.to_radians(),
                        pm_ra_cos_dec_rad_per_year: o.pm_ra_mas * MAS_TO_RAD,
                        pm_dec_rad_per_year: o.pm_dec_mas * MAS_TO_RAD,
                        epoch_jyear: 2000.0,
                    },
                    mag: o.mag(),
                    kind: HitKind::DeepSky,
                    deep_sky: Some(o.clone()),
                })
            }
            "PLG" => resolve_plugin_object(key).ok_or_else(missing),
            _ => Err(missing()),
        }
    }
}

/// Ziel aus einem Katalog-Plugin (`PLG <Rektaszension°>;<Deklination°>;<mag oder ->;<Name>`, J2000, ohne Eigenbewegung).
/// Die Kennung trägt Ort und Namen selbst: Das Ziel bleibt auch ohne das Plugin auflösbar (Projekte, Ereignisfenster).
fn resolve_plugin_object(key: &str) -> Option<ResolvedTarget> {
    let mut parts = key.splitn(4, ';');
    let ra: f64 = parts.next()?.trim().parse().ok()?;
    let dec: f64 = parts.next()?.trim().parse().ok()?;
    let mag = match parts.next()?.trim() {
        "-" => None,
        m => Some(m.parse::<f64>().ok()?),
    };
    let name = parts.next()?.trim();
    let ok = (0.0..360.0).contains(&ra)
        && (-90.0..=90.0).contains(&dec)
        && mag.is_none_or(|m| (-30.0..=40.0).contains(&m))
        && !name.is_empty()
        && name.chars().count() <= 120;
    ok.then(|| ResolvedTarget {
        id: format!("PLG {key}"),
        label: name.to_string(),
        star: CatalogStar {
            ra_rad: ra.to_radians(),
            dec_rad: dec.to_radians(),
            pm_ra_cos_dec_rad_per_year: 0.0,
            pm_dec_rad_per_year: 0.0,
            epoch_jyear: 2000.0,
        },
        mag,
        kind: HitKind::Star,
        deep_sky: None,
    })
}

/// Eigenbewegung in mas/Jahr → rad/Jahr (für Tests und Aufrufer).
pub fn mas_per_year(v: f64) -> f64 {
    v * MAS_TO_RAD
}
