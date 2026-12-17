//! Angaben zur Planung im exportierten Sucherbild (VIS-007, P3 Etappe 8, ADR-0025).
//!
//! Das Bild selbst rendert die Oberfläche aus dem Sucher; hier kommen nur die Metadaten hinein, ohne die Bilddaten
//! anzufassen:
//!
//! * **PNG:** `iTXt`-Blöcke «Title», «Description», «Software» und «XML:com.adobe.xmp» (XMP) vor dem ersten `IDAT`.
//! * **JPEG:** APP1-Segment mit XMP und ein Kommentar (COM) direkt nach SOI bzw. nach einem APP0 (JFIF).
//!
//! XMP enthält `dc:title`, `dc:description`, `xmp:CreatorTool` und jede Angabe als `pp:…` im eigenen Namensraum.

use serde::{Deserialize, Serialize};

/// Bildformat des Exports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExportFormat {
    /// PNG (verlustfrei).
    Png,
    /// JPEG.
    Jpeg,
}

/// Angaben zur Planung.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportMetadata {
    /// Titel (Projekt bzw. Variante).
    pub title: String,
    /// Infozeile als Text.
    pub description: String,
    /// Einzelne Angaben (Schlüssel aus `[A-Za-z][A-Za-z0-9]*`, Wert als Text).
    pub fields: Vec<(String, String)>,
}

/// Namensraum der eigenen Angaben im XMP.
pub const XMP_NAMESPACE: &str = "https://photoplanner.app/ns/plan/1.0/";
/// Programmname in den Metadaten.
pub const CREATOR_TOOL: &str = "PhotoPlanner Pro";

/// Fehler beim Einbetten.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ExportError {
    /// Keine gültigen PNG- bzw. JPEG-Daten.
    #[error("Bilddaten sind kein gültiges {0}")]
    InvalidImage(&'static str),
    /// Ungültiger Schlüssel einer Angabe.
    #[error("ungültiger Schlüssel «{0}» (erlaubt: Buchstaben und Ziffern, beginnend mit einem Buchstaben)")]
    InvalidKey(String),
    /// Metadaten zu gross für ein JPEG-Segment.
    #[error("Metadaten zu gross ({0} Byte, höchstens 65 000)")]
    TooLarge(usize),
}

impl ExportError {
    /// Stabiler Fehlercode.
    pub fn code(&self) -> &'static str {
        "E_EXPORT"
    }
}

fn escape_xml(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            c if (c as u32) < 0x20 && c != '\n' && c != '\t' => {}
            c => o.push(c),
        }
    }
    o
}

fn check_keys(meta: &ExportMetadata) -> Result<(), ExportError> {
    for (k, _) in &meta.fields {
        let mut ch = k.chars();
        let ok = ch.next().is_some_and(|c| c.is_ascii_alphabetic()) && ch.all(|c| c.is_ascii_alphanumeric());
        if !ok {
            return Err(ExportError::InvalidKey(k.clone()));
        }
    }
    Ok(())
}

/// XMP-Paket der Angaben.
pub fn xmp(meta: &ExportMetadata) -> Result<String, ExportError> {
    check_keys(meta)?;
    let fields: String = meta
        .fields
        .iter()
        .map(|(k, v)| format!("   <pp:{k}>{}</pp:{k}>\n", escape_xml(v)))
        .collect();
    Ok(format!(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
 <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
  <rdf:Description rdf:about=\"\"\n\
    xmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n\
    xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\"\n\
    xmlns:pp=\"{XMP_NAMESPACE}\">\n\
   <dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt></dc:title>\n\
   <dc:description><rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt></dc:description>\n\
   <xmp:CreatorTool>{CREATOR_TOOL}</xmp:CreatorTool>\n\
{fields}  </rdf:Description>\n\
 </rdf:RDF>\n\
</x:xmpmeta>\n\
<?xpacket end=\"w\"?>",
        escape_xml(&meta.title),
        escape_xml(&meta.description),
    ))
}

/// Bettet die Angaben ein; die Bilddaten bleiben Byte für Byte erhalten.
pub fn embed(bytes: &[u8], format: ExportFormat, meta: &ExportMetadata) -> Result<Vec<u8>, ExportError> {
    let packet = xmp(meta)?;
    match format {
        ExportFormat::Png => embed_png(bytes, meta, &packet),
        ExportFormat::Jpeg => embed_jpeg(bytes, meta, &packet),
    }
}

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// CRC-32 (ISO-HDLC) wie in PNG.
pub fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(data.len() + 12);
    o.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = o.len();
    o.extend_from_slice(kind);
    o.extend_from_slice(data);
    let crc = crc32(&o[start..]);
    o.extend_from_slice(&crc.to_be_bytes());
    o
}

fn itxt(keyword: &str, text: &str) -> Vec<u8> {
    // Schlüssel, 0, Kompression 0, Methode 0, Sprache "", 0, übersetzter Schlüssel "", 0, Text (UTF-8)
    let mut d = Vec::new();
    d.extend_from_slice(keyword.as_bytes());
    d.extend_from_slice(&[0, 0, 0, 0, 0]);
    d.extend_from_slice(text.as_bytes());
    png_chunk(b"iTXt", &d)
}

/// Block einer PNG-Datei: (Typ, Daten).
pub type PngChunk<'a> = ([u8; 4], &'a [u8]);

/// Blöcke einer PNG-Datei. Prüft Aufbau und Prüfsummen.
pub fn png_chunks(bytes: &[u8]) -> Result<Vec<PngChunk<'_>>, ExportError> {
    let bad = ExportError::InvalidImage("PNG");
    if bytes.len() < 8 || bytes[..8] != PNG_SIGNATURE {
        return Err(bad);
    }
    let mut out = Vec::new();
    let mut i = 8;
    while i + 12 <= bytes.len() {
        let len = u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]) as usize;
        let end = i
            .checked_add(12 + len)
            .filter(|e| *e <= bytes.len())
            .ok_or(ExportError::InvalidImage("PNG"))?;
        let kind: [u8; 4] = [bytes[i + 4], bytes[i + 5], bytes[i + 6], bytes[i + 7]];
        let crc = u32::from_be_bytes([bytes[end - 4], bytes[end - 3], bytes[end - 2], bytes[end - 1]]);
        if crc32(&bytes[i + 4..end - 4]) != crc {
            return Err(ExportError::InvalidImage("PNG"));
        }
        out.push((kind, &bytes[i + 8..end - 4]));
        i = end;
        if &kind == b"IEND" {
            return Ok(out);
        }
    }
    Err(bad)
}

fn embed_png(bytes: &[u8], meta: &ExportMetadata, packet: &str) -> Result<Vec<u8>, ExportError> {
    png_chunks(bytes)?;
    // Vor dem ersten IDAT einfügen: Leser, die beim Bild aufhören, finden die Angaben so auch.
    let mut i = 8;
    let at = loop {
        let len = u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]) as usize;
        let kind = &bytes[i + 4..i + 8];
        if kind == b"IDAT" || kind == b"IEND" {
            break i;
        }
        i += 12 + len;
    };
    let mut o = Vec::with_capacity(bytes.len() + packet.len() + 512);
    o.extend_from_slice(&bytes[..at]);
    o.extend(itxt("Title", &meta.title));
    o.extend(itxt("Description", &meta.description));
    o.extend(itxt("Software", CREATOR_TOOL));
    o.extend(itxt("XML:com.adobe.xmp", packet));
    o.extend_from_slice(&bytes[at..]);
    Ok(o)
}

const XMP_JPEG_HEADER: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";

fn jpeg_segment(marker: u8, data: &[u8]) -> Result<Vec<u8>, ExportError> {
    let len = data.len() + 2;
    if len > 65_000 {
        return Err(ExportError::TooLarge(len));
    }
    let mut o = vec![0xFF, marker];
    o.extend_from_slice(&(len as u16).to_be_bytes());
    o.extend_from_slice(data);
    Ok(o)
}

/// Segmente am Anfang einer JPEG-Datei bis zum ersten SOS: (Marker, Nutzdaten).
pub fn jpeg_segments(bytes: &[u8]) -> Result<Vec<(u8, &[u8])>, ExportError> {
    let bad = || ExportError::InvalidImage("JPEG");
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return Err(bad());
    }
    let mut out = Vec::new();
    let mut i = 2;
    while i + 4 <= bytes.len() {
        if bytes[i] != 0xFF {
            return Err(bad());
        }
        let marker = bytes[i + 1];
        let len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
        if len < 2 || i + 2 + len > bytes.len() {
            return Err(bad());
        }
        out.push((marker, &bytes[i + 4..i + 2 + len]));
        if marker == 0xDA {
            return Ok(out);
        }
        i += 2 + len;
    }
    Err(bad())
}

fn embed_jpeg(bytes: &[u8], meta: &ExportMetadata, packet: &str) -> Result<Vec<u8>, ExportError> {
    let segs = jpeg_segments(bytes)?;
    // Nach SOI und einem allfälligen APP0 (JFIF) einfügen.
    let insert_at = match segs.first() {
        Some((0xE0, d)) => 2 + 2 + 2 + d.len(),
        _ => 2,
    };
    let mut app1 = XMP_JPEG_HEADER.to_vec();
    app1.extend_from_slice(packet.as_bytes());
    let comment = format!("{} – {}", meta.title, meta.description);
    let mut o = Vec::with_capacity(bytes.len() + app1.len() + comment.len() + 16);
    o.extend_from_slice(&bytes[..insert_at]);
    o.extend(jpeg_segment(0xE1, &app1)?);
    o.extend(jpeg_segment(0xFE, comment.as_bytes())?);
    o.extend_from_slice(&bytes[insert_at..]);
    Ok(o)
}

/// XMP-Paket aus einem exportierten Bild lesen (für Tests und die Prüfung nach dem Speichern).
pub fn read_xmp(bytes: &[u8], format: ExportFormat) -> Result<Option<String>, ExportError> {
    match format {
        ExportFormat::Png => Ok(png_chunks(bytes)?.into_iter().find_map(|(k, d)| {
            let key = b"XML:com.adobe.xmp\0";
            (&k == b"iTXt" && d.starts_with(key)).then(|| String::from_utf8_lossy(&d[key.len() + 4..]).into_owned())
        })),
        ExportFormat::Jpeg => Ok(jpeg_segments(bytes)?.into_iter().find_map(|(m, d)| {
            (m == 0xE1 && d.starts_with(XMP_JPEG_HEADER))
                .then(|| String::from_utf8_lossy(&d[XMP_JPEG_HEADER.len()..]).into_owned())
        })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_of_known_values() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
    }
}
