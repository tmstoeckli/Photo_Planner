//! Schlanker PDF-Schreiber für den Planungsbericht (PDF 1.4, A4 hoch).
//!
//! - Schriften: die PDF-Standardschriften Helvetica und Helvetica-Bold (nicht eingebettet) mit WinAnsiEncoding;
//!   Umlaute, «», °, ±, –, × usw. sind darin enthalten. Zeichen ausserhalb werden ersetzt (′ → ', − → -, ≤ → <=,
//!   → → ->), übrige als «?». Breiten nach den Adobe-Metriken (AFM) der beiden Schriften, für Umbruch und
//!   Ausrichtung.
//! - Inhalt: Titel, Überschriften, Absätze, Hinweise, Schlüssel-Wert-Listen, Tabellen (Kopfzeile wird auf jeder
//!   Seite wiederholt) und Bilder als JPEG (unverändert eingebettet, `DCTDecode`).
//! - Fusszeile mit «Seite n von m» auf jeder Seite.
//!
//! Kein freies Layout: Die Blöcke fliessen von oben nach unten, mit Seitenumbruch.

use crate::{base64, parse_utc, ExchangeError, ExchangeResult};
use serde::{Deserialize, Serialize};

/// Ausrichtung einer Tabellenspalte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Align {
    /// Links.
    #[default]
    Left,
    /// Rechts (Zahlen).
    Right,
}

/// Tabellenspalte.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TableColumn {
    /// Titel.
    pub title: String,
    /// Ausrichtung.
    #[serde(default)]
    pub align: Align,
}

/// Block des Berichts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Block {
    /// Überschrift.
    Heading {
        /// Text.
        text: String,
    },
    /// Absatz.
    Paragraph {
        /// Text (Zeilenumbrüche bleiben erhalten).
        text: String,
    },
    /// Hinweis (klein, grau).
    Note {
        /// Text.
        text: String,
    },
    /// Schlüssel-Wert-Liste.
    KeyValues {
        /// Zeilen `[Schlüssel, Wert]`.
        rows: Vec<[String; 2]>,
    },
    /// Tabelle.
    Table {
        /// Spalten.
        columns: Vec<TableColumn>,
        /// Zeilen.
        rows: Vec<Vec<String>>,
    },
    /// Bild (JPEG).
    Image {
        /// JPEG-Daten (Base64).
        jpeg_base64: String,
        /// Bildunterschrift.
        #[serde(default)]
        caption: Option<String>,
        /// Grösste Höhe [mm] (Standard 120).
        #[serde(default)]
        max_height_mm: Option<f64>,
    },
}

/// Bericht.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Report {
    /// Titel (erste Seite und Dokumenteigenschaften).
    pub title: String,
    /// Untertitel.
    #[serde(default)]
    pub subtitle: Option<String>,
    /// Text der Fusszeile (vor «Seite n von m»).
    pub footer: String,
    /// Zeitpunkt der Erstellung (UTC) für die Dokumenteigenschaften.
    pub created_utc: String,
    /// Inhalt.
    pub blocks: Vec<Block>,
}

// ---------------------------------------------------------------------------------------------------------------
// Zeichen und Breiten

/// Helvetica, Zeichen 32…126 (Adobe AFM).
const HELV: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556,
    556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833,
    722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556,
    556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334,
    260, 334, 584,
];

/// Helvetica-Bold, Zeichen 32…126 (Adobe AFM).
const HELV_BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556,
    556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833,
    722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611,
    556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389,
    280, 389, 584,
];

/// Breite [1/1000 em] eines WinAnsi-Codes.
fn glyph_width(code: u8, bold: bool) -> u16 {
    let pick = |r: u16, b: u16| if bold { b } else { r };
    match code {
        32..=126 => {
            let i = (code - 32) as usize;
            if bold {
                HELV_BOLD[i]
            } else {
                HELV[i]
            }
        }
        0x80 | 0x83 | 0x86 | 0x87 | 0x96 | 0xA2..=0xA5 | 0xA7 | 0xAB | 0xBB => 556,
        0x82 | 0x91 | 0x92 => pick(222, 278),
        0x84 | 0x93 | 0x94 => pick(333, 500),
        0x85 | 0x89 | 0x8C | 0x97 | 0x99 | 0xC6 => 1000,
        0x88 | 0x8B | 0x98 | 0x9B | 0xA1 | 0xA8 | 0xAD | 0xAF | 0xB2 | 0xB3 | 0xB4 | 0xB8 | 0xB9 => 333,
        0x8A | 0x9F | 0xC8..=0xCB | 0xDD | 0xDE => 667,
        0x8E => 611,
        0x95 => 350,
        0x9A => pick(500, 556),
        0x9C => 944,
        0x9E => 500,
        0xA0 | 0xB7 => 278,
        0xA6 => pick(260, 280),
        0xA9 | 0xAE => 737,
        0xAA => 370,
        0xAC | 0xB1 | 0xD7 | 0xF7 => 584,
        0xB0 => 400,
        0xB5 => pick(556, 611),
        0xB6 => pick(537, 556),
        0xBA => 365,
        0xBC..=0xBE => 834,
        0xBF | 0xDF | 0xF8 => 611,
        0xC0..=0xC5 => pick(667, 722),
        0xC7 | 0xD0 | 0xD1 | 0xD9..=0xDC => 722,
        0xCC..=0xCF | 0xEC..=0xEF => 278,
        0xD2..=0xD6 | 0xD8 => 778,
        0xE0..=0xE5 | 0xE8..=0xEB => 556,
        0xE6 => 889,
        0xE7 => pick(500, 556),
        0xF0..=0xF6 | 0xF9..=0xFC | 0xFE => pick(556, 611),
        0xFD | 0xFF => pick(500, 556),
        _ => 556,
    }
}

/// Wandelt Text in WinAnsi-Codes; nicht darstellbare Zeichen werden ersetzt.
pub fn to_win_ansi(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for c in s.chars() {
        let code = c as u32;
        match c {
            ' '..='~' => out.push(code as u8),
            '\u{a0}'..='\u{ff}' => out.push(code as u8),
            '€' => out.push(0x80),
            '‚' => out.push(0x82),
            'ƒ' => out.push(0x83),
            '„' => out.push(0x84),
            '…' => out.push(0x85),
            '†' => out.push(0x86),
            '‡' => out.push(0x87),
            'ˆ' => out.push(0x88),
            '‰' => out.push(0x89),
            'Š' => out.push(0x8A),
            '‹' => out.push(0x8B),
            'Œ' => out.push(0x8C),
            'Ž' => out.push(0x8E),
            '‘' => out.push(0x91),
            '’' => out.push(0x92),
            '“' => out.push(0x93),
            '”' => out.push(0x94),
            '•' => out.push(0x95),
            '–' => out.push(0x96),
            '—' => out.push(0x97),
            '˜' => out.push(0x98),
            '™' => out.push(0x99),
            'š' => out.push(0x9A),
            '›' => out.push(0x9B),
            'œ' => out.push(0x9C),
            'ž' => out.push(0x9E),
            'Ÿ' => out.push(0x9F),
            '\t' | '\u{2009}' | '\u{202f}' | '\u{2007}' | '\u{2002}' | '\u{2003}' => out.push(b' '),
            '′' => out.push(b'\''),
            '″' => out.push(b'"'),
            '−' | '‐' | '‑' => out.push(b'-'),
            '≈' => out.push(b'~'),
            '≤' => out.extend_from_slice(b"<="),
            '≥' => out.extend_from_slice(b">="),
            '→' => out.extend_from_slice(b"->"),
            '←' => out.extend_from_slice(b"<-"),
            '↔' => out.extend_from_slice(b"<->"),
            '✓' => out.extend_from_slice(b"ok"),
            '\n' | '\r' => {}
            _ => out.push(b'?'),
        }
    }
    out
}

fn width_pt(bytes: &[u8], size: f64, bold: bool) -> f64 {
    bytes.iter().map(|&b| glyph_width(b, bold) as f64).sum::<f64>() * size / 1000.0
}

/// Breite eines Texts [pt].
pub fn text_width(s: &str, size: f64, bold: bool) -> f64 {
    width_pt(&to_win_ansi(s), size, bold)
}

/// Bricht Text auf eine Breite um (an Leerzeichen; zu lange Wörter werden geteilt). `\n` erzwingt einen Umbruch.
pub fn wrap(s: &str, size: f64, bold: bool, max_width: f64) -> Vec<String> {
    let mut lines = Vec::new();
    for para in s.split('\n') {
        let mut line = String::new();
        for word in para.split(' ').filter(|w| !w.is_empty()) {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if text_width(&candidate, size, bold) <= max_width {
                line = candidate;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            // Wort allein zu lang: zeichenweise teilen.
            let mut piece = String::new();
            for ch in word.chars() {
                let next = format!("{piece}{ch}");
                if text_width(&next, size, bold) > max_width && !piece.is_empty() {
                    lines.push(std::mem::take(&mut piece));
                    piece.push(ch);
                } else {
                    piece = next;
                }
            }
            line = piece;
        }
        lines.push(line);
    }
    lines
}

fn pdf_string(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() + 2);
    s.push('(');
    for &b in bytes {
        match b {
            b'(' | b')' | b'\\' => {
                s.push('\\');
                s.push(b as char);
            }
            32..=126 => s.push(b as char),
            _ => s.push_str(&format!("\\{b:03o}")),
        }
    }
    s.push(')');
    s
}

fn utf16_hex(s: &str) -> String {
    let mut out = String::from("<FEFF");
    for u in s.encode_utf16() {
        out.push_str(&format!("{u:04X}"));
    }
    out.push('>');
    out
}

// ---------------------------------------------------------------------------------------------------------------
// JPEG

/// Grösse und Farbkanäle eines JPEG (aus dem SOF-Segment).
pub fn jpeg_info(data: &[u8]) -> ExchangeResult<(u32, u32, u8)> {
    let bad = |m: &str| ExchangeError::InvalidInput(format!("JPEG: {m}"));
    if data.len() < 4 || data[0] != 0xFF || data[1] != 0xD8 {
        return Err(bad("kein JPEG (SOI fehlt)"));
    }
    let mut i = 2;
    while i + 4 <= data.len() {
        if data[i] != 0xFF {
            return Err(bad("Segment ohne Marker"));
        }
        let marker = data[i + 1];
        if marker == 0xFF {
            i += 1;
            continue;
        }
        let len = u16::from_be_bytes([data[i + 2], data[i + 3]]) as usize;
        if len < 2 || i + 2 + len > data.len() {
            return Err(bad("Segmentlänge ungültig"));
        }
        // SOF0…SOF15 ausser DHT (C4), JPG (C8), DAC (CC).
        if (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            if len < 8 {
                return Err(bad("SOF zu kurz"));
            }
            let h = u16::from_be_bytes([data[i + 5], data[i + 6]]) as u32;
            let w = u16::from_be_bytes([data[i + 7], data[i + 8]]) as u32;
            let comps = data[i + 9];
            if w == 0 || h == 0 {
                return Err(bad("Bildgrösse 0"));
            }
            if comps != 1 && comps != 3 {
                return Err(bad("nur Graustufen oder RGB"));
            }
            return Ok((w, h, comps));
        }
        if marker == 0xDA {
            break;
        }
        i += 2 + len;
    }
    Err(bad("SOF fehlt"))
}

// ---------------------------------------------------------------------------------------------------------------
// Satz

const PAGE_W: f64 = 595.276;
const PAGE_H: f64 = 841.89;
const MARGIN: f64 = 56.693; // 20 mm
const BOTTOM: f64 = 70.0;
const BODY: f64 = 10.0;
const SMALL: f64 = 8.5;
const PAD: f64 = 3.0;
const MM: f64 = 72.0 / 25.4;

struct Image {
    data: Vec<u8>,
    width: u32,
    height: u32,
    components: u8,
}

struct Layout {
    pages: Vec<String>,
    y: f64,
    images: Vec<Image>,
}

impl Layout {
    fn new() -> Self {
        Layout {
            pages: vec![String::new()],
            y: PAGE_H - MARGIN,
            images: Vec::new(),
        }
    }

    fn page(&mut self) -> &mut String {
        self.pages.last_mut().expect("mindestens eine Seite")
    }

    fn new_page(&mut self) {
        self.pages.push(String::new());
        self.y = PAGE_H - MARGIN;
    }

    /// Sorgt für `h` Punkte Platz; sonst neue Seite. Gibt `true` zurück, wenn umgebrochen wurde.
    fn ensure(&mut self, h: f64) -> bool {
        if self.y - h < BOTTOM && self.y < PAGE_H - MARGIN - 1.0 {
            self.new_page();
            true
        } else {
            false
        }
    }

    fn text(&mut self, x: f64, baseline: f64, size: f64, bold: bool, grey: bool, s: &str) {
        let font = if bold { "F2" } else { "F1" };
        let colour = if grey { "0.38 g " } else { "" };
        let reset = if grey { " 0 g" } else { "" };
        let op = format!(
            "{colour}BT /{font} {size:.2} Tf 1 0 0 1 {x:.2} {baseline:.2} Tm {} Tj ET{reset}\n",
            pdf_string(&to_win_ansi(s))
        );
        self.page().push_str(&op);
    }

    fn lines(&mut self, s: &str, size: f64, bold: bool, grey: bool, gap_after: f64) {
        let leading = size * 1.3;
        for l in wrap(s, size, bold, PAGE_W - 2.0 * MARGIN) {
            self.ensure(leading);
            self.y -= leading;
            self.text(MARGIN, self.y + size * 0.25, size, bold, grey, &l);
        }
        self.y -= gap_after;
    }

    fn rule(&mut self, x1: f64, x2: f64, y: f64, grey: f64) {
        let op = format!("{grey:.2} G 0.5 w {x1:.2} {y:.2} m {x2:.2} {y:.2} l S 0 G\n");
        self.page().push_str(&op);
    }

    fn key_values(&mut self, rows: &[[String; 2]]) {
        let avail = PAGE_W - 2.0 * MARGIN;
        let key_w = rows
            .iter()
            .map(|r| text_width(&r[0], BODY, true))
            .fold(0.0, f64::max)
            .min(avail * 0.4)
            + 10.0;
        let leading = BODY * 1.3;
        for [k, v] in rows {
            let kl = wrap(k, BODY, true, key_w - 10.0);
            let vl = wrap(v, BODY, false, avail - key_w);
            let n = kl.len().max(vl.len());
            self.ensure(n as f64 * leading);
            for i in 0..n {
                self.y -= leading;
                let base = self.y + BODY * 0.25;
                if let Some(t) = kl.get(i) {
                    self.text(MARGIN, base, BODY, true, false, t);
                }
                if let Some(t) = vl.get(i) {
                    self.text(MARGIN + key_w, base, BODY, false, false, t);
                }
            }
        }
        self.y -= 6.0;
    }

    fn table(&mut self, columns: &[TableColumn], rows: &[Vec<String>]) -> ExchangeResult<()> {
        if columns.is_empty() {
            return Ok(());
        }
        for (i, r) in rows.iter().enumerate() {
            if r.len() != columns.len() {
                return Err(ExchangeError::InvalidInput(format!(
                    "Tabelle: Zeile {} hat {} statt {} Zellen",
                    i + 1,
                    r.len(),
                    columns.len()
                )));
            }
        }
        let avail = PAGE_W - 2.0 * MARGIN;
        let natural: Vec<f64> = (0..columns.len())
            .map(|c| {
                let head = text_width(&columns[c].title, SMALL, true);
                rows.iter()
                    .map(|r| text_width(&r[c], SMALL, false))
                    .fold(head, f64::max)
                    + 2.0 * PAD
            })
            .collect();
        let sum: f64 = natural.iter().sum();
        let widths: Vec<f64> = if sum <= avail {
            natural.clone()
        } else {
            // Schmale Spalten behalten ihre Breite, breite teilen sich den Rest.
            let min_w = 36.0_f64;
            let fixed: f64 = natural.iter().filter(|w| **w <= min_w).sum();
            let flex: f64 = natural.iter().filter(|w| **w > min_w).sum();
            let scale = ((avail - fixed) / flex).max(0.05);
            natural
                .iter()
                .map(|w| {
                    if *w <= min_w {
                        *w
                    } else {
                        (w * scale).max(min_w.min(*w))
                    }
                })
                .collect()
        };
        let total: f64 = widths.iter().sum();
        let leading = SMALL * 1.25;
        let cell_lines = |cells: &[String], bold: bool| -> Vec<Vec<String>> {
            cells
                .iter()
                .zip(&widths)
                .map(|(t, w)| wrap(t, SMALL, bold, w - 2.0 * PAD))
                .collect()
        };
        let header: Vec<String> = columns.iter().map(|c| c.title.clone()).collect();
        let head_lines = cell_lines(&header, true);
        let head_h = head_lines.iter().map(Vec::len).max().unwrap_or(1) as f64 * leading + 2.0 * PAD;
        let draw_row = |lay: &mut Layout, lines: &[Vec<String>], bold: bool, h: f64, fill: bool| {
            let top = lay.y;
            if fill {
                let op = format!("0.92 g {:.2} {:.2} {:.2} {h:.2} re f 0 g\n", MARGIN, top - h, total);
                lay.page().push_str(&op);
            }
            let mut x = MARGIN;
            for (c, w) in widths.iter().enumerate() {
                for (i, l) in lines[c].iter().enumerate() {
                    let base = top - PAD - (i as f64 + 1.0) * leading + SMALL * 0.28;
                    let tx = match columns[c].align {
                        Align::Left => x + PAD,
                        Align::Right => x + w - PAD - text_width(l, SMALL, bold),
                    };
                    lay.text(tx, base, SMALL, bold, false, l);
                }
                x += w;
            }
            lay.y = top - h;
            let y = lay.y;
            lay.rule(MARGIN, MARGIN + total, y, 0.75);
        };
        self.ensure(head_h + leading + 2.0 * PAD);
        draw_row(self, &head_lines, true, head_h, true);
        for r in rows {
            let lines = cell_lines(r, false);
            let h = lines.iter().map(Vec::len).max().unwrap_or(1) as f64 * leading + 2.0 * PAD;
            if self.ensure(h) {
                draw_row(self, &head_lines, true, head_h, true);
            }
            draw_row(self, &lines, false, h, false);
        }
        self.y -= 8.0;
        Ok(())
    }

    fn image(&mut self, b64: &str, caption: Option<&str>, max_h_mm: Option<f64>) -> ExchangeResult<()> {
        let data = base64::decode(b64).ok_or_else(|| ExchangeError::InvalidInput("Bild: Base64 ungültig".into()))?;
        let (w, h, components) = jpeg_info(&data)?;
        let avail = PAGE_W - 2.0 * MARGIN;
        let max_h = max_h_mm.unwrap_or(120.0).clamp(20.0, 230.0) * MM;
        let scale = (avail / w as f64).min(max_h / h as f64);
        let (dw, dh) = (w as f64 * scale, h as f64 * scale);
        let cap_h = if caption.is_some() { SMALL * 1.3 * 2.0 } else { 0.0 };
        self.ensure(dh + cap_h + 6.0);
        self.y -= dh;
        let name = format!("Im{}", self.images.len() + 1);
        let op = format!("q {dw:.2} 0 0 {dh:.2} {:.2} {:.2} cm /{name} Do Q\n", MARGIN, self.y);
        self.page().push_str(&op);
        self.images.push(Image {
            data,
            width: w,
            height: h,
            components,
        });
        self.y -= 4.0;
        if let Some(c) = caption {
            self.lines(c, SMALL, false, true, 0.0);
        }
        self.y -= 8.0;
        Ok(())
    }
}

/// Erzeugt das PDF.
pub fn render(report: &Report) -> ExchangeResult<Vec<u8>> {
    let created = parse_utc(&report.created_utc, "Erstellungszeit")?;
    let mut lay = Layout::new();
    lay.lines(&report.title, 18.0, true, false, 2.0);
    if let Some(sub) = report.subtitle.as_deref().filter(|s| !s.is_empty()) {
        lay.lines(sub, 11.0, false, true, 0.0);
    }
    lay.y -= 6.0;
    let y = lay.y;
    lay.rule(MARGIN, PAGE_W - MARGIN, y, 0.5);
    lay.y -= 10.0;
    for b in &report.blocks {
        match b {
            Block::Heading { text } => {
                // Überschrift nicht allein am Seitenende.
                lay.ensure(13.0 * 1.3 + 4.0 * BODY * 1.3);
                lay.y -= 4.0;
                lay.lines(text, 13.0, true, false, 3.0);
            }
            Block::Paragraph { text } => lay.lines(text, BODY, false, false, 6.0),
            Block::Note { text } => lay.lines(text, SMALL, false, true, 6.0),
            Block::KeyValues { rows } => lay.key_values(rows),
            Block::Table { columns, rows } => lay.table(columns, rows)?,
            Block::Image {
                jpeg_base64,
                caption,
                max_height_mm,
            } => lay.image(jpeg_base64, caption.as_deref(), *max_height_mm)?,
        }
    }
    // Fusszeilen.
    let n = lay.pages.len();
    for (i, page) in lay.pages.iter_mut().enumerate() {
        let text = format!("{} · Seite {} von {n}", report.footer, i + 1);
        let op = format!(
            "0.38 g BT /F1 {SMALL:.2} Tf 1 0 0 1 {MARGIN:.2} 34.00 Tm {} Tj ET 0 g\n",
            pdf_string(&to_win_ansi(&text))
        );
        page.push_str(&op);
    }
    Ok(assemble(
        &lay,
        &report.title,
        &created.format("D:%Y%m%d%H%M%SZ").to_string(),
    ))
}

fn assemble(lay: &Layout, title: &str, date: &str) -> Vec<u8> {
    // Objekte: 1 Katalog, 2 Seitenbaum, 3/4 Schriften, 5 Info, dann Bilder, dann je Seite Seite + Inhalt.
    let first_image = 6;
    let first_page = first_image + lay.images.len();
    let page_ids: Vec<usize> = (0..lay.pages.len()).map(|i| first_page + 2 * i).collect();
    let mut objects: Vec<Vec<u8>> = Vec::new();
    objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    let kids: Vec<String> = page_ids.iter().map(|id| format!("{id} 0 R")).collect();
    objects.push(
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.join(" "),
            page_ids.len()
        )
        .into_bytes(),
    );
    for base in ["Helvetica", "Helvetica-Bold"] {
        objects.push(
            format!("<< /Type /Font /Subtype /Type1 /BaseFont /{base} /Encoding /WinAnsiEncoding >>").into_bytes(),
        );
    }
    objects.push(
        format!(
            "<< /Title {} /Producer {} /Creator {} /CreationDate ({date}) >>",
            utf16_hex(title),
            utf16_hex("PhotoPlanner Pro"),
            utf16_hex("PhotoPlanner Pro")
        )
        .into_bytes(),
    );
    for img in &lay.images {
        let cs = if img.components == 1 { "DeviceGray" } else { "DeviceRGB" };
        let mut o = format!(
            "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /{cs} /BitsPerComponent 8 \
             /Filter /DCTDecode /Length {} >>\nstream\n",
            img.width,
            img.height,
            img.data.len()
        )
        .into_bytes();
        o.extend_from_slice(&img.data);
        o.extend_from_slice(b"\nendstream");
        objects.push(o);
    }
    let xobjects: Vec<String> = (0..lay.images.len())
        .map(|i| format!("/Im{} {} 0 R", i + 1, first_image + i))
        .collect();
    for (i, content) in lay.pages.iter().enumerate() {
        let content_id = page_ids[i] + 1;
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_W:.3} {PAGE_H:.3}] /Resources << /Font << /F1 3 0 R \
                 /F2 4 0 R >> /XObject << {} >> >> /Contents {content_id} 0 R >>",
                xobjects.join(" ")
            )
            .into_bytes(),
        );
        let mut o = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        o.extend_from_slice(content.as_bytes());
        o.extend_from_slice(b"\nendstream");
        objects.push(o);
    }
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (i, o) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f\r\n", objects.len() + 1).as_bytes());
    for off in offsets {
        out.extend_from_slice(format!("{off:010} 00000 n\r\n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bericht genau in der Form, die die Oberfläche schickt (camelCase, alle Blockarten).
    #[test]
    fn report_reads_the_shape_sent_by_the_desktop() {
        let json = r#"{
            "title": "T", "subtitle": "S", "footer": "F", "createdUtc": "2026-12-18T10:00:00Z",
            "blocks": [
                { "type": "HEADING", "text": "H" },
                { "type": "PARAGRAPH", "text": "P" },
                { "type": "NOTE", "text": "N" },
                { "type": "KEY_VALUES", "rows": [["a", "b"]] },
                { "type": "TABLE", "columns": [{ "title": "c", "align": "RIGHT" }], "rows": [["1"]] },
                { "type": "IMAGE", "jpegBase64": "AAAA", "caption": "K", "maxHeightMm": 110 }
            ]
        }"#;
        let r: Report = serde_json::from_str(json).expect("Bericht lesbar");
        assert_eq!(r.blocks.len(), 6);
        assert!(matches!(r.blocks[5], Block::Image { .. }));
        // Die alte Schreibweise wird abgewiesen statt still übergangen.
        let old = r#"{ "type": "IMAGE", "jpeg_base64": "AAAA" }"#;
        assert!(serde_json::from_str::<Block>(old).is_err());
    }

    #[test]
    fn win_ansi_maps_swiss_text() {
        assert_eq!(
            to_win_ansi("Höhe 12,5° ± 0,1′ – «Ziel»"),
            b"H\xF6he 12,5\xB0 \xB1 0,1' \x96 \xABZiel\xBB".to_vec()
        );
        assert_eq!(to_win_ansi("a≤b → c ☉"), b"a<=b -> c ?".to_vec());
    }

    #[test]
    fn widths_follow_the_metrics() {
        // «Hello» in Helvetica: H 722 + e 556 + l 222 + l 222 + o 556 = 2278 → 22,78 pt bei 10 pt.
        assert!((text_width("Hello", 10.0, false) - 22.78).abs() < 1e-9);
        assert!(text_width("Hello", 10.0, true) > text_width("Hello", 10.0, false));
        assert_eq!(glyph_width(0xE4, false), 556); // ä
        assert_eq!(glyph_width(0xB0, true), 400); // °
    }

    #[test]
    fn wrap_respects_width_and_breaks() {
        let lines = wrap("eins zwei drei vier fünf sechs\nneu", 10.0, false, 60.0);
        assert!(lines.iter().all(|l| text_width(l, 10.0, false) <= 60.0));
        assert_eq!(lines.last().map(String::as_str), Some("neu"));
        let long = wrap(&"x".repeat(100), 10.0, false, 50.0);
        assert!(long.len() > 1 && long.iter().all(|l| text_width(l, 10.0, false) <= 50.0));
    }

    #[test]
    fn jpeg_info_reads_sof() {
        let mut j = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00];
        j.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x11, 0x08, 0x01, 0x2C, 0x02, 0x58, 0x03]);
        j.extend_from_slice(&[0u8; 9]);
        assert_eq!(jpeg_info(&j).expect("ok"), (600, 300, 3));
        assert!(jpeg_info(b"\x89PNG").is_err());
    }

    #[test]
    fn pdf_string_escapes() {
        assert_eq!(pdf_string(b"a(b)\\c\xB0"), "(a\\(b\\)\\\\c\\260)");
    }
}
