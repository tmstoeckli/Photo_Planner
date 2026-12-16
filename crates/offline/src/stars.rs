//! Sternpaket (AST-005, ADR-0019): Hipparcos-Hauptkatalog (ESA 1997, CC BY-NC 3.0 IGO) laden oder importieren
//! und in das kompakte Sternpaket `stars.bin` umwandeln. Die Rohdatei (53 MB) wird nicht aufbewahrt.

use crate::store::{Installed, PackageStore};
use crate::{BBox, OfflineError, OfflineResult};
use std::path::Path;

/// Paket-ID des Sternkatalogs.
pub const STARS_ID: &str = "stars.hipparcos";
/// Quelle: CDS-Spiegel am Harvard-Smithsonian Center for Astrophysics (CDS Strassburg leitet um).
pub const STARS_URL: &str = "https://vizier.cfa.harvard.edu/ftp/cats/I/239/hip_main.dat";
/// Erwartete Paketgrösse [Byte] (118 217 Sterne × 40 Byte + Kopf), für die Prognose.
pub const STARS_PACKAGE_BYTES: u64 = 4_728_692;
/// Registereintrag.
pub const STARS_REGISTER_ID: &str = "hipparcos";

impl From<pp_sky::SkyError> for OfflineError {
    fn from(e: pp_sky::SkyError) -> Self {
        OfflineError::new(e.code, e.message)
    }
}

/// Wandelt `hip_main.dat` in ein Sternpaket um und übernimmt es atomar (altes Paket wird ersetzt).
pub fn install_from_file(
    store: &PackageStore,
    source: &Path,
    source_url: Option<String>,
    data_date: String,
) -> OfflineResult<(Installed, pp_sky::hipparcos::ParseStats)> {
    let text = std::fs::read_to_string(source)
        .map_err(|e| OfflineError::new("E_IO", format!("Katalog nicht lesbar ({}): {e}", source.display())))?;
    let (stars, stats) = pp_sky::hipparcos::parse_catalog(&text)?;
    if stats.stars < 100_000 {
        return Err(OfflineError::package(format!(
            "nur {} Sterne gelesen – das ist nicht der vollständige Hipparcos-Hauptkatalog (hip_main.dat)",
            stats.stars
        )));
    }
    let work = store.work_dir(STARS_ID)?;
    let staging = work.join("pkg");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;
    std::fs::write(
        staging.join(pp_sky::hipparcos::PACKAGE_FILE),
        pp_sky::hipparcos::write_package(&stars),
    )?;
    let mut m = crate::jobs::base_manifest(
        STARS_ID,
        format!("Sternkatalog Hipparcos ({} Sterne, NC)", stats.stars),
        BBox {
            min_latitude_deg: -90.0,
            min_longitude_deg: -180.0,
            max_latitude_deg: 90.0,
            max_longitude_deg: 180.0,
        },
        "ganzer Himmel".into(),
    );
    m.crs = "ICRS".into();
    m.layers = vec!["stars".into()];
    m.licence_register_id = STARS_REGISTER_ID.into();
    m.data_date = data_date;
    m.source_url = source_url;
    let installed = store.install(&staging, m)?;
    let _ = std::fs::remove_dir_all(&work);
    Ok((installed, stats))
}

/// Lädt das Sternpaket eines installierten Pakets.
pub fn load(p: &Installed) -> OfflineResult<pp_sky::StarCatalog> {
    let bytes = std::fs::read(p.dir.join(pp_sky::hipparcos::PACKAGE_FILE))?;
    Ok(pp_sky::StarCatalog::read_package(&bytes)?)
}
