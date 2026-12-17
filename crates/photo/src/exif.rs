//! EXIF aus eigenen Fotos (PRJ-001, CAM-003; P3 Etappe 6).
//!
//! Liest mit `kamadak-exif` (BSD-2-Clause) die für die Planung wichtigen Felder: Kamera, Objektiv, Brennweite,
//! Blende, Belichtungszeit, ISO, Aufnahmezeit mit Zeitversatz, Bildgrösse und GPS (Ort, Höhe, Richtung, Zeit).
//! Unterstützt JPEG, TIFF, HEIF, PNG, WebP und TIFF-basierte RAW-Formate (z. B. Sony ARW).
//!
//! Die Aufnahmezeit in UTC wird in dieser Reihenfolge bestimmt (CAM-003, nichts wird still überschrieben):
//! 1. `DateTimeOriginal` mit `OffsetTimeOriginal` (`EXIF_OFFSET`),
//! 2. GPS-Datum und -Zeit (`GPS`, immer UTC),
//! 3. `DateTimeOriginal` in der angegebenen Zeitzone (`TIME_ZONE`; doppelte Zeit bei der Zeitumstellung: die
//!    frühere, mit Hinweis),
//! 4. sonst keine (`NONE`), von Hand zu ergänzen.
//!
//! Weichen Kamerazeit mit Versatz und GPS-Zeit um mehr als 2 Minuten ab, gibt es einen Hinweis (Kamerauhr).

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use exif::{In, Reader, Tag, Value};
use pp_core::time::local::{resolve_local_time, LocalTimeResolution, TimeZoneId};
use pp_core::time::UtcInstant;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// GPS-Angaben (WGS84), wie im Vertrag `PhotoGps`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotoGps {
    /// Breite [°], Nord positiv.
    pub latitude_deg: f64,
    /// Länge [°], Ost positiv.
    pub longitude_deg: f64,
    /// Höhe [m] (unter dem Meeresspiegel negativ).
    pub altitude_m: Option<f64>,
    /// Aufnahmerichtung [°].
    pub img_direction_deg: Option<f64>,
    /// `TRUE` (geografisch) oder `MAGNETIC`.
    pub direction_ref: Option<String>,
    /// GPS-Zeit in UTC.
    pub gps_utc: Option<String>,
}

/// EXIF-Werte, wie im Vertrag `PhotoExif`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotoExif {
    /// Hersteller.
    pub make: Option<String>,
    /// Kameramodell.
    pub model: Option<String>,
    /// Objektiv.
    pub lens_model: Option<String>,
    /// Brennweite [mm].
    pub focal_length_mm: Option<f64>,
    /// Brennweite Kleinbild-äquivalent [mm].
    #[serde(rename = "focalLength35mmMm")]
    pub focal_length_35mm_mm: Option<f64>,
    /// Blendenzahl.
    pub f_number: Option<f64>,
    /// Belichtungszeit [s].
    pub exposure_time_s: Option<f64>,
    /// ISO.
    pub iso: Option<u32>,
    /// Lokale Kamerazeit `YYYY-MM-DDTHH:MM:SS`.
    pub date_time_original: Option<String>,
    /// Zeitversatz `±HH:MM`.
    pub offset_time_original: Option<String>,
    /// Bildbreite [px].
    pub width_px: Option<u32>,
    /// Bildhöhe [px].
    pub height_px: Option<u32>,
    /// Ausrichtung 1–8.
    pub orientation: Option<u32>,
    /// GPS.
    pub gps: Option<PhotoGps>,
}

/// Ein eingelesenes Foto.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotoFile {
    /// Dateiname.
    pub file_name: String,
    /// Pfad wie übergeben.
    pub path: String,
    /// Dateigrösse [Byte].
    pub size_bytes: u64,
    /// EXIF-Werte (alle leer, wenn die Datei keine EXIF-Daten hat).
    pub exif: PhotoExif,
    /// Aufnahmezeit in UTC.
    pub capture_utc: Option<String>,
    /// `EXIF_OFFSET`, `GPS`, `TIME_ZONE` oder `NONE`.
    pub capture_time_source: String,
    /// Hinweise (deutsch).
    pub notes: Vec<String>,
}

/// Fehler beim Einlesen.
#[derive(Debug, thiserror::Error)]
pub enum PhotoError {
    /// Datei nicht lesbar.
    #[error("Datei {path} nicht lesbar: {reason}")]
    Io {
        /// Pfad.
        path: String,
        /// Grund.
        reason: String,
    },
}

impl PhotoError {
    /// Stabiler Fehlercode.
    pub fn code(&self) -> &'static str {
        match self {
            PhotoError::Io { .. } => "E_PHOTO",
        }
    }
}

fn ascii(e: &exif::Exif, tag: Tag, ifd: In) -> Option<String> {
    let f = e.get_field(tag, ifd)?;
    match &f.value {
        Value::Ascii(v) => {
            let s = String::from_utf8_lossy(v.first()?)
                .trim()
                .trim_end_matches('\0')
                .trim()
                .to_owned();
            (!s.is_empty()).then_some(s.chars().take(200).collect())
        }
        _ => None,
    }
}

fn rational(e: &exif::Exif, tag: Tag, ifd: In, i: usize) -> Option<f64> {
    let f = e.get_field(tag, ifd)?;
    let v = match &f.value {
        Value::Rational(v) => v.get(i).filter(|r| r.denom != 0).map(exif::Rational::to_f64),
        Value::SRational(v) => v.get(i).filter(|r| r.denom != 0).map(exif::SRational::to_f64),
        other => other.get_uint(i).map(f64::from),
    }?;
    v.is_finite().then_some(v)
}

fn uint(e: &exif::Exif, tag: Tag, ifd: In) -> Option<u32> {
    e.get_field(tag, ifd)?.value.get_uint(0)
}

fn positive(v: Option<f64>) -> Option<f64> {
    v.filter(|x| *x > 0.0)
}

/// `YYYY:MM:DD HH:MM:SS` → Datum und Zeit.
fn parse_exif_datetime(s: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(s.trim(), "%Y:%m:%d %H:%M:%S").ok()
}

/// `±HH:MM` → Sekunden.
fn parse_offset(s: &str) -> Option<i32> {
    let b = s.trim().as_bytes();
    if b.len() != 6 || b[3] != b':' {
        return None;
    }
    let sign = match b[0] {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let h: i32 = s[1..3].parse().ok()?;
    let m: i32 = s[4..6].parse().ok()?;
    (h <= 18 && m < 60).then_some(sign * (h * 3600 + m * 60))
}

fn iso(dt: NaiveDateTime) -> String {
    UtcInstant::from_datetime(dt.and_utc()).to_iso8601()
}

fn dms(e: &exif::Exif, tag: Tag) -> Option<f64> {
    let d = rational(e, tag, In::PRIMARY, 0)?;
    let m = rational(e, tag, In::PRIMARY, 1).unwrap_or(0.0);
    let s = rational(e, tag, In::PRIMARY, 2).unwrap_or(0.0);
    Some(d + m / 60.0 + s / 3600.0)
}

fn read_gps(e: &exif::Exif) -> Option<PhotoGps> {
    let lat = dms(e, Tag::GPSLatitude)?;
    let lon = dms(e, Tag::GPSLongitude)?;
    let lat_sign = if ascii(e, Tag::GPSLatitudeRef, In::PRIMARY).as_deref() == Some("S") {
        -1.0
    } else {
        1.0
    };
    let lon_sign = if ascii(e, Tag::GPSLongitudeRef, In::PRIMARY).as_deref() == Some("W") {
        -1.0
    } else {
        1.0
    };
    let (lat, lon) = (lat * lat_sign, lon * lon_sign);
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return None;
    }
    let altitude_m = rational(e, Tag::GPSAltitude, In::PRIMARY, 0)
        .map(|a| {
            if uint(e, Tag::GPSAltitudeRef, In::PRIMARY) == Some(1) {
                -a
            } else {
                a
            }
        })
        .filter(|a| (-1000.0..=10000.0).contains(a));
    let img_direction_deg = rational(e, Tag::GPSImgDirection, In::PRIMARY, 0).filter(|d| (0.0..=360.0).contains(d));
    let direction_ref = img_direction_deg.and(match ascii(e, Tag::GPSImgDirectionRef, In::PRIMARY).as_deref() {
        Some("T") => Some("TRUE".to_owned()),
        Some("M") => Some("MAGNETIC".to_owned()),
        _ => None,
    });
    let gps_utc = (|| {
        let date = NaiveDate::parse_from_str(&ascii(e, Tag::GPSDateStamp, In::PRIMARY)?, "%Y:%m:%d").ok()?;
        let h = rational(e, Tag::GPSTimeStamp, In::PRIMARY, 0)?;
        let m = rational(e, Tag::GPSTimeStamp, In::PRIMARY, 1)?;
        let s = rational(e, Tag::GPSTimeStamp, In::PRIMARY, 2)?;
        let secs = (h * 3600.0 + m * 60.0 + s).round();
        if !(0.0..86_400.0).contains(&secs) {
            return None;
        }
        let t = NaiveTime::from_num_seconds_from_midnight_opt(secs as u32, 0)?;
        Some(iso(date.and_time(t)))
    })();
    Some(PhotoGps {
        latitude_deg: lat,
        longitude_deg: lon,
        altitude_m,
        img_direction_deg,
        direction_ref,
        gps_utc,
    })
}

/// Liest die EXIF-Werte aus einem bereits geöffneten Exif-Block.
pub fn exif_values(e: &exif::Exif) -> PhotoExif {
    let dto = ascii(e, Tag::DateTimeOriginal, In::PRIMARY)
        .or_else(|| ascii(e, Tag::DateTime, In::PRIMARY))
        .and_then(|s| parse_exif_datetime(&s));
    let offset = ascii(e, Tag::OffsetTimeOriginal, In::PRIMARY)
        .or_else(|| ascii(e, Tag::OffsetTime, In::PRIMARY))
        .filter(|s| parse_offset(s).is_some());
    PhotoExif {
        make: ascii(e, Tag::Make, In::PRIMARY),
        model: ascii(e, Tag::Model, In::PRIMARY),
        lens_model: ascii(e, Tag::LensModel, In::PRIMARY),
        focal_length_mm: positive(rational(e, Tag::FocalLength, In::PRIMARY, 0)),
        focal_length_35mm_mm: positive(uint(e, Tag::FocalLengthIn35mmFilm, In::PRIMARY).map(f64::from)),
        f_number: positive(rational(e, Tag::FNumber, In::PRIMARY, 0)),
        exposure_time_s: positive(rational(e, Tag::ExposureTime, In::PRIMARY, 0)),
        iso: uint(e, Tag::PhotographicSensitivity, In::PRIMARY).filter(|v| *v > 0),
        date_time_original: dto.map(|d| d.format("%Y-%m-%dT%H:%M:%S").to_string()),
        offset_time_original: offset,
        width_px: uint(e, Tag::PixelXDimension, In::PRIMARY)
            .or_else(|| uint(e, Tag::ImageWidth, In::PRIMARY))
            .filter(|v| *v > 0),
        height_px: uint(e, Tag::PixelYDimension, In::PRIMARY)
            .or_else(|| uint(e, Tag::ImageLength, In::PRIMARY))
            .filter(|v| *v > 0),
        orientation: uint(e, Tag::Orientation, In::PRIMARY).filter(|v| (1..=8).contains(v)),
        gps: read_gps(e),
    }
}

/// Bestimmt die UTC-Aufnahmezeit (siehe Moduldoku). Liefert (Zeit, Quelle, Hinweise).
pub fn capture_time(exif: &PhotoExif, zone: Option<TimeZoneId>) -> (Option<String>, &'static str, Vec<String>) {
    let mut notes = Vec::new();
    let local = exif
        .date_time_original
        .as_deref()
        .and_then(|s| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S").ok());
    let gps = exif.gps.as_ref().and_then(|g| g.gps_utc.clone());
    if let (Some(local), Some(off)) = (local, exif.offset_time_original.as_deref().and_then(parse_offset)) {
        let utc = local - chrono::Duration::seconds(i64::from(off));
        let utc_s = iso(utc);
        if let Some(g) = gps.as_deref().and_then(|g| UtcInstant::parse_iso8601(g).ok()) {
            let diff = (g.unix_seconds() - utc.and_utc().timestamp() as f64).abs();
            if diff > 120.0 {
                notes.push(format!(
                    "Kamerazeit und GPS-Zeit weichen um {:.0} min ab; Kamerauhr prüfen.",
                    diff / 60.0
                ));
            }
        }
        return (Some(utc_s), "EXIF_OFFSET", notes);
    }
    if let Some(g) = gps {
        if local.is_some() {
            notes.push("Kein Zeitversatz in EXIF; Aufnahmezeit aus der GPS-Zeit (UTC).".into());
        }
        return (Some(g), "GPS", notes);
    }
    match (local, zone) {
        (Some(local), Some(zone)) => {
            let utc = match resolve_local_time(local, zone) {
                LocalTimeResolution::Unique(t) => t,
                LocalTimeResolution::Ambiguous { earlier, .. } => {
                    notes.push(format!(
                        "Kamerazeit liegt in der doppelten Stunde der Zeitumstellung ({}); die frühere angenommen.",
                        zone.name()
                    ));
                    earlier
                }
                LocalTimeResolution::NonExistent { shifted_forward } => {
                    notes.push(format!(
                        "Kamerazeit liegt in der übersprungenen Stunde der Zeitumstellung ({}); verschoben.",
                        zone.name()
                    ));
                    shifted_forward
                }
            };
            notes.push(format!(
                "Kein Zeitversatz in EXIF; Kamerazeit als {} gelesen. Bitte prüfen, ob die Kamera so eingestellt war.",
                zone.name()
            ));
            (Some(utc.to_iso8601()), "TIME_ZONE", notes)
        }
        (Some(_), None) => {
            notes.push("Kein Zeitversatz in EXIF und keine Zeitzone angegeben; Aufnahmezeit von Hand setzen.".into());
            (None, "NONE", notes)
        }
        (None, _) => {
            notes.push("Keine Aufnahmezeit in EXIF; von Hand setzen.".into());
            (None, "NONE", notes)
        }
    }
}

/// Bei TIFF-basierten Dateien (RAW wie Sony ARW, 20–100 MB) liegen die EXIF-Verzeichnisse am Dateianfang: zuerst
/// nur die ersten 4 MiB lesen, die ganze Datei nur, wenn das nicht reicht. Andere Formate liest kamadak-exif
/// abschnittsweise.
const TIFF_HEAD_BYTES: u64 = 4 * 1024 * 1024;

fn read_exif_block(path: &Path) -> Result<exif::Exif, exif::Error> {
    use std::io::Read;
    let mut head = Vec::new();
    std::fs::File::open(path)?
        .take(TIFF_HEAD_BYTES)
        .read_to_end(&mut head)?;
    let tiff = head.starts_with(b"II*\0") || head.starts_with(b"MM\0*");
    if tiff {
        if let Ok(e) = Reader::new().read_raw(head) {
            return Ok(e);
        }
    }
    let mut reader = std::io::BufReader::new(std::fs::File::open(path)?);
    Reader::new().read_from_container(&mut reader)
}

/// Liest ein Foto. Eine Datei ohne EXIF ergibt leere Werte und einen Hinweis, keinen Fehler.
pub fn read_photo(path: &Path, zone: Option<TimeZoneId>) -> Result<PhotoFile, PhotoError> {
    let io = |e: std::io::Error| PhotoError::Io {
        path: path.display().to_string(),
        reason: e.to_string(),
    };
    let meta = std::fs::metadata(path).map_err(io)?;
    if !meta.is_file() {
        return Err(PhotoError::Io {
            path: path.display().to_string(),
            reason: "keine Datei".into(),
        });
    }
    let mut notes = Vec::new();
    let exif = match read_exif_block(path) {
        Ok(e) => exif_values(&e),
        Err(exif::Error::Io(e)) => return Err(io(e)),
        Err(e) => {
            notes.push(format!("Keine lesbaren EXIF-Daten ({e}); Werte von Hand ergänzen."));
            PhotoExif::default()
        }
    };
    let (capture_utc, source, mut time_notes) = capture_time(&exif, zone);
    notes.append(&mut time_notes);
    if exif.gps.is_none() {
        notes.push("Kein GPS-Ort in EXIF.".into());
    }
    Ok(PhotoFile {
        file_name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        path: path.display().to_string(),
        size_bytes: meta.len(),
        exif,
        capture_utc,
        capture_time_source: source.to_owned(),
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets() {
        assert_eq!(parse_offset("+01:00"), Some(3600));
        assert_eq!(parse_offset("-05:30"), Some(-19800));
        assert_eq!(parse_offset("01:00"), None);
        assert_eq!(parse_offset("+1:00"), None);
    }
}
