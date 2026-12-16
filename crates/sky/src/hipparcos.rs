//! Hipparcos-Hauptkatalog (ESA 1997, CDS I/239, `hip_main.dat`) lesen und als kompaktes Sternpaket schreiben.
//!
//! Spalten (Byte, 1-basiert, laut CDS-ReadMe): HIP 9–14, RAhms 18–28, DEdms 30–40, Vmag 42–46,
//! RAdeg 52–63, DEdeg 65–76, Plx 80–86, pmRA 88–95, pmDE 97–104, B−V 246–251. Örter ICRS, Epoche J1991.25.
//! 263 Einträge haben keine Astrometrie (RAdeg/DEdeg leer); für sie gilt der gerundete Ort aus RAhms/DEdms
//! ohne Eigenbewegung. Einträge ohne V-Helligkeit werden ausgelassen.

use crate::{SkyError, SkyResult};
use pp_astro::stars::{CatalogStar, HIPPARCOS_EPOCH_JYEAR, MAS_TO_RAD};
use std::collections::HashMap;

/// Kennung des Paketformats (8 Byte).
pub const MAGIC: &[u8; 8] = b"PPSTAR01";
/// Grösse eines Datensatzes [Byte].
pub const RECORD_BYTES: usize = 40;
/// Dateiname im Paket.
pub const PACKAGE_FILE: &str = "stars.bin";

/// Stern des Pakets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StarRecord {
    /// Hipparcos-Nummer.
    pub hip: u32,
    /// Rektaszension ICRS, Epoche J1991.25 [°].
    pub ra_deg: f64,
    /// Deklination ICRS, Epoche J1991.25 [°].
    pub dec_deg: f64,
    /// Eigenbewegung μ_α·cos δ [mas/Jahr].
    pub pm_ra_mas: f32,
    /// Eigenbewegung μ_δ [mas/Jahr].
    pub pm_dec_mas: f32,
    /// Parallaxe [mas] (NaN = unbekannt).
    pub plx_mas: f32,
    /// Helligkeit V [mag].
    pub vmag: f32,
    /// Farbindex B−V [mag] (NaN = unbekannt).
    pub bv: f32,
}

impl StarRecord {
    /// Katalogstern für die Positionsrechnung.
    pub fn catalog_star(&self) -> CatalogStar {
        CatalogStar {
            ra_rad: self.ra_deg.to_radians(),
            dec_rad: self.dec_deg.to_radians(),
            pm_ra_cos_dec_rad_per_year: f64::from(self.pm_ra_mas) * MAS_TO_RAD,
            pm_dec_rad_per_year: f64::from(self.pm_dec_mas) * MAS_TO_RAD,
            epoch_jyear: HIPPARCOS_EPOCH_JYEAR,
        }
    }
}

/// Zählung beim Einlesen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ParseStats {
    /// Gelesene Zeilen.
    pub lines: usize,
    /// Übernommene Sterne.
    pub stars: usize,
    /// Ohne V-Helligkeit ausgelassen.
    pub without_magnitude: usize,
    /// Ort aus RAhms/DEdms (keine Astrometrie).
    pub position_from_hms: usize,
}

fn col(line: &str, from: usize, to: usize) -> &str {
    line.get(from - 1..to.min(line.len())).unwrap_or("").trim()
}

fn num(s: &str) -> Option<f64> {
    if s.is_empty() {
        None
    } else {
        s.parse().ok()
    }
}

fn sexagesimal(s: &str) -> Option<f64> {
    let neg = s.starts_with('-');
    let mut parts = s
        .trim_start_matches(['+', '-'])
        .split_whitespace()
        .map(str::parse::<f64>);
    let a = parts.next()?.ok()?;
    let b = parts.next()?.ok()?;
    let c = parts.next()?.ok()?;
    let v = a + b / 60.0 + c / 3600.0;
    Some(if neg { -v } else { v })
}

/// Eine Zeile von `hip_main.dat`. `Ok(None)` = ohne Helligkeit (ausgelassen); `Err` = Zeile unlesbar.
pub fn parse_line(line: &str) -> SkyResult<Option<(StarRecord, bool)>> {
    let bad = |what: &str| {
        SkyError::new(
            "E_CATALOG",
            format!("Hipparcos-Zeile unlesbar ({what}): {}", line.get(..20).unwrap_or(line)),
        )
    };
    if !line.starts_with('H') || line.len() < 104 {
        return Err(bad("Format"));
    }
    let hip: u32 = col(line, 9, 14).parse().map_err(|_| bad("HIP"))?;
    let Some(vmag) = num(col(line, 42, 46)) else {
        return Ok(None);
    };
    let (ra, dec, from_hms) = match (num(col(line, 52, 63)), num(col(line, 65, 76))) {
        (Some(ra), Some(dec)) => (ra, dec, false),
        _ => (
            sexagesimal(col(line, 18, 28)).ok_or_else(|| bad("RAhms"))? * 15.0,
            sexagesimal(col(line, 30, 40)).ok_or_else(|| bad("DEdms"))?,
            true,
        ),
    };
    if !(0.0..360.0).contains(&ra) || !(-90.0..=90.0).contains(&dec) {
        return Err(bad("Ort"));
    }
    let f = |s: &str| num(s).map_or(f32::NAN, |v| v as f32);
    let pm = |s: &str| if from_hms { 0.0 } else { num(s).unwrap_or(0.0) as f32 };
    Ok(Some((
        StarRecord {
            hip,
            ra_deg: ra,
            dec_deg: dec,
            pm_ra_mas: pm(col(line, 88, 95)),
            pm_dec_mas: pm(col(line, 97, 104)),
            plx_mas: f(col(line, 80, 86)),
            vmag: vmag as f32,
            bv: f(col(line, 246, 251)),
        },
        from_hms,
    )))
}

/// Liest den ganzen Katalog (Text). Sortiert nach Helligkeit (hellste zuerst), bei Gleichstand nach HIP.
pub fn parse_catalog(text: &str) -> SkyResult<(Vec<StarRecord>, ParseStats)> {
    let mut stats = ParseStats::default();
    let mut stars = Vec::with_capacity(120_000);
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        stats.lines += 1;
        match parse_line(line)? {
            Some((s, from_hms)) => {
                stats.position_from_hms += usize::from(from_hms);
                stars.push(s);
            }
            None => stats.without_magnitude += 1,
        }
    }
    if stars.is_empty() {
        return Err(SkyError::new("E_CATALOG", "keine Sterne im Katalog"));
    }
    sort(&mut stars);
    stats.stars = stars.len();
    Ok((stars, stats))
}

fn sort(stars: &mut [StarRecord]) {
    stars.sort_by(|a, b| a.vmag.total_cmp(&b.vmag).then(a.hip.cmp(&b.hip)));
}

/// Schreibt das Sternpaket (`stars.bin`, Little Endian).
pub fn write_package(stars: &[StarRecord]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + stars.len() * RECORD_BYTES);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(stars.len() as u32).to_le_bytes());
    for s in stars {
        out.extend_from_slice(&s.hip.to_le_bytes());
        out.extend_from_slice(&s.ra_deg.to_le_bytes());
        out.extend_from_slice(&s.dec_deg.to_le_bytes());
        for v in [s.pm_ra_mas, s.pm_dec_mas, s.plx_mas, s.vmag, s.bv] {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    out
}

/// Geladener Sternkatalog (nach Helligkeit sortiert).
#[derive(Debug, Clone, PartialEq)]
pub struct StarCatalog {
    stars: Vec<StarRecord>,
    by_hip: HashMap<u32, usize>,
}

impl StarCatalog {
    /// Aus Datensätzen (werden sortiert).
    pub fn new(mut stars: Vec<StarRecord>) -> Self {
        sort(&mut stars);
        let by_hip = stars.iter().enumerate().map(|(i, s)| (s.hip, i)).collect();
        StarCatalog { stars, by_hip }
    }

    /// Liest ein Sternpaket und prüft Kennung, Länge und Wertebereiche.
    pub fn read_package(bytes: &[u8]) -> SkyResult<Self> {
        let bad = |m: &str| SkyError::new("E_PACKAGE", format!("Sternpaket ungültig: {m}"));
        if bytes.len() < 12 || &bytes[..8] != MAGIC {
            return Err(bad("Kennung fehlt"));
        }
        let n = u32::from_le_bytes(bytes[8..12].try_into().map_err(|_| bad("Länge"))?) as usize;
        if bytes.len() != 12 + n * RECORD_BYTES {
            return Err(bad("Länge passt nicht zur Anzahl"));
        }
        let mut stars = Vec::with_capacity(n);
        for r in bytes[12..].as_chunks::<RECORD_BYTES>().0 {
            let u = |o: usize| u32::from_le_bytes([r[o], r[o + 1], r[o + 2], r[o + 3]]);
            let d = |o: usize| f64::from_le_bytes(r[o..o + 8].try_into().unwrap_or([0; 8]));
            let f = |o: usize| f32::from_bits(u(o));
            let s = StarRecord {
                hip: u(0),
                ra_deg: d(4),
                dec_deg: d(12),
                pm_ra_mas: f(20),
                pm_dec_mas: f(24),
                plx_mas: f(28),
                vmag: f(32),
                bv: f(36),
            };
            if !(0.0..360.0).contains(&s.ra_deg)
                || !(-90.0..=90.0).contains(&s.dec_deg)
                || !s.vmag.is_finite()
                || !s.pm_ra_mas.is_finite()
                || !s.pm_dec_mas.is_finite()
            {
                return Err(bad(&format!("Datensatz HIP {}", s.hip)));
            }
            stars.push(s);
        }
        if stars.windows(2).any(|w| w[0].vmag > w[1].vmag) {
            return Err(bad("nicht nach Helligkeit sortiert"));
        }
        let by_hip = stars.iter().enumerate().map(|(i, s)| (s.hip, i)).collect();
        Ok(StarCatalog { stars, by_hip })
    }

    /// Anzahl Sterne.
    pub fn len(&self) -> usize {
        self.stars.len()
    }

    /// Leer?
    pub fn is_empty(&self) -> bool {
        self.stars.is_empty()
    }

    /// Alle Sterne bis zur Grenzhelligkeit (einschliesslich), hellste zuerst.
    pub fn brighter_than(&self, limit_mag: f64) -> &[StarRecord] {
        let n = self.stars.partition_point(|s| f64::from(s.vmag) <= limit_mag);
        &self.stars[..n]
    }

    /// Stern nach HIP-Nummer.
    pub fn by_hip(&self, hip: u32) -> Option<&StarRecord> {
        self.by_hip.get(&hip).map(|&i| &self.stars[i])
    }
}
