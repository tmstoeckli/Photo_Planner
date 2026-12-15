//! PMTiles v3 (<https://github.com/protomaps/PMTiles/blob/main/spec/v3/spec.md>): lesen, Gebietsauszug
//! planen und als eigene Datei schreiben. Fortsetzen über einen Arbeitsordner mit Plan und Teildatei.

use crate::fetch::RangeSource;
use crate::{BBox, OfflineError, OfflineResult, Progress};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::Mutex;

/// Grösse des Kopfs [Byte].
pub const HEADER_LEN: usize = 127;
/// Kopf und Wurzelverzeichnis liegen in den ersten 16 KiB.
const ROOT_SPAN: u64 = 16_384;

fn fmt_err(m: impl Into<String>) -> OfflineError {
    OfflineError::new("E_PMTILES", m)
}

/// Kopf einer PMTiles-Datei.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub struct Header {
    pub root_offset: u64,
    pub root_length: u64,
    pub metadata_offset: u64,
    pub metadata_length: u64,
    pub leaf_offset: u64,
    pub leaf_length: u64,
    pub data_offset: u64,
    pub data_length: u64,
    pub addressed_tiles: u64,
    pub tile_entries: u64,
    pub tile_contents: u64,
    pub clustered: bool,
    /// 1 = keine, 2 = gzip.
    pub internal_compression: u8,
    /// 1 = keine, 2 = gzip.
    pub tile_compression: u8,
    /// 1 = MVT, 2 = PNG …
    pub tile_type: u8,
    pub min_zoom: u8,
    pub max_zoom: u8,
    pub min_lon_e7: i32,
    pub min_lat_e7: i32,
    pub max_lon_e7: i32,
    pub max_lat_e7: i32,
    pub center_zoom: u8,
    pub center_lon_e7: i32,
    pub center_lat_e7: i32,
}

fn u64_at(b: &[u8], i: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[i..i + 8]);
    u64::from_le_bytes(a)
}
fn i32_at(b: &[u8], i: usize) -> i32 {
    let mut a = [0u8; 4];
    a.copy_from_slice(&b[i..i + 4]);
    i32::from_le_bytes(a)
}

impl Header {
    /// Liest den Kopf.
    pub fn parse(b: &[u8]) -> OfflineResult<Header> {
        if b.len() < HEADER_LEN || &b[0..7] != b"PMTiles" {
            return Err(fmt_err("keine PMTiles-Datei"));
        }
        if b[7] != 3 {
            return Err(fmt_err(format!("PMTiles-Version {} nicht unterstützt (nur 3)", b[7])));
        }
        Ok(Header {
            root_offset: u64_at(b, 8),
            root_length: u64_at(b, 16),
            metadata_offset: u64_at(b, 24),
            metadata_length: u64_at(b, 32),
            leaf_offset: u64_at(b, 40),
            leaf_length: u64_at(b, 48),
            data_offset: u64_at(b, 56),
            data_length: u64_at(b, 64),
            addressed_tiles: u64_at(b, 72),
            tile_entries: u64_at(b, 80),
            tile_contents: u64_at(b, 88),
            clustered: b[96] == 1,
            internal_compression: b[97],
            tile_compression: b[98],
            tile_type: b[99],
            min_zoom: b[100],
            max_zoom: b[101],
            min_lon_e7: i32_at(b, 102),
            min_lat_e7: i32_at(b, 106),
            max_lon_e7: i32_at(b, 110),
            max_lat_e7: i32_at(b, 114),
            center_zoom: b[118],
            center_lon_e7: i32_at(b, 119),
            center_lat_e7: i32_at(b, 123),
        })
    }

    /// Schreibt den Kopf (127 Byte).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(HEADER_LEN);
        b.extend_from_slice(b"PMTiles");
        b.push(3);
        for v in [
            self.root_offset,
            self.root_length,
            self.metadata_offset,
            self.metadata_length,
            self.leaf_offset,
            self.leaf_length,
            self.data_offset,
            self.data_length,
            self.addressed_tiles,
            self.tile_entries,
            self.tile_contents,
        ] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&[
            u8::from(self.clustered),
            self.internal_compression,
            self.tile_compression,
            self.tile_type,
            self.min_zoom,
            self.max_zoom,
        ]);
        for v in [self.min_lon_e7, self.min_lat_e7, self.max_lon_e7, self.max_lat_e7] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.push(self.center_zoom);
        b.extend_from_slice(&self.center_lon_e7.to_le_bytes());
        b.extend_from_slice(&self.center_lat_e7.to_le_bytes());
        b
    }
}

/// Verzeichniseintrag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct Entry {
    pub tile_id: u64,
    pub offset: u64,
    pub length: u32,
    /// 0 = Verweis auf ein Blattverzeichnis.
    pub run_length: u32,
}

fn read_varint(b: &[u8], pos: &mut usize) -> OfflineResult<u64> {
    let mut v = 0u64;
    let mut shift = 0;
    loop {
        let byte = *b.get(*pos).ok_or_else(|| fmt_err("Verzeichnis abgeschnitten"))?;
        *pos += 1;
        v |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok(v);
        }
        shift += 7;
        if shift > 63 {
            return Err(fmt_err("Varint zu lang"));
        }
    }
}

fn write_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

/// Dekodiert ein (bereits entpacktes) Verzeichnis.
pub fn decode_directory(b: &[u8]) -> OfflineResult<Vec<Entry>> {
    let mut pos = 0;
    let n = read_varint(b, &mut pos)? as usize;
    if n > 10_000_000 {
        return Err(fmt_err("Verzeichnis zu gross"));
    }
    let mut e = vec![
        Entry {
            tile_id: 0,
            offset: 0,
            length: 0,
            run_length: 0
        };
        n
    ];
    let mut last = 0u64;
    for x in e.iter_mut() {
        last += read_varint(b, &mut pos)?;
        x.tile_id = last;
    }
    for x in e.iter_mut() {
        x.run_length = read_varint(b, &mut pos)? as u32;
    }
    for x in e.iter_mut() {
        x.length = read_varint(b, &mut pos)? as u32;
    }
    for i in 0..n {
        let v = read_varint(b, &mut pos)?;
        e[i].offset = if v == 0 && i > 0 {
            e[i - 1].offset + u64::from(e[i - 1].length)
        } else {
            v.checked_sub(1).ok_or_else(|| fmt_err("Versatz ungültig"))?
        };
    }
    Ok(e)
}

/// Kodiert ein Verzeichnis (unkomprimiert).
pub fn encode_directory(entries: &[Entry]) -> Vec<u8> {
    let mut out = Vec::new();
    write_varint(&mut out, entries.len() as u64);
    let mut last = 0;
    for e in entries {
        write_varint(&mut out, e.tile_id - last);
        last = e.tile_id;
    }
    for e in entries {
        write_varint(&mut out, u64::from(e.run_length));
    }
    for e in entries {
        write_varint(&mut out, u64::from(e.length));
    }
    for (i, e) in entries.iter().enumerate() {
        if i > 0 && e.offset == entries[i - 1].offset + u64::from(entries[i - 1].length) {
            write_varint(&mut out, 0);
        } else {
            write_varint(&mut out, e.offset + 1);
        }
    }
    out
}

/// gzip entpacken.
pub fn gunzip(b: &[u8]) -> OfflineResult<Vec<u8>> {
    let mut out = Vec::new();
    GzDecoder::new(b)
        .read_to_end(&mut out)
        .map_err(|e| fmt_err(format!("gzip: {e}")))?;
    Ok(out)
}

fn gzip(b: &[u8]) -> Vec<u8> {
    let mut enc = GzEncoder::new(Vec::new(), flate2::Compression::default());
    // Schreiben in einen Vec schlägt nicht fehl.
    let _ = enc.write_all(b);
    enc.finish().unwrap_or_default()
}

fn decompress(b: &[u8], compression: u8) -> OfflineResult<Vec<u8>> {
    match compression {
        0 | 1 => Ok(b.to_vec()),
        2 => gunzip(b),
        c => Err(fmt_err(format!("Kompression {c} nicht unterstützt"))),
    }
}

fn exact(b: Vec<u8>, len: u64) -> OfflineResult<Vec<u8>> {
    if b.len() as u64 == len {
        Ok(b)
    } else {
        Err(fmt_err(format!("Datei zu kurz ({} statt {len} Bytes)", b.len())))
    }
}

/// Hilbert-Kachel-ID (PMTiles) aus z/x/y.
pub fn zxy_to_id(z: u8, x: u32, y: u32) -> u64 {
    let n = 1u64 << z;
    let base = ((1u64 << (2 * u64::from(z))) - 1) / 3;
    let (mut x, mut y) = (u64::from(x), u64::from(y));
    let mut d = 0u64;
    let mut s = n / 2;
    while s > 0 {
        let rx = u64::from(x & s > 0);
        let ry = u64::from(y & s > 0);
        d += s * s * ((3 * rx) ^ ry);
        if ry == 0 {
            if rx == 1 {
                x = n - 1 - x;
                y = n - 1 - y;
            }
            std::mem::swap(&mut x, &mut y);
        }
        s /= 2;
    }
    base + d
}

/// z/x/y aus der Hilbert-Kachel-ID.
pub fn id_to_zxy(id: u64) -> (u8, u32, u32) {
    let mut z = 0u8;
    let mut base = 0u64;
    loop {
        let count = 1u64 << (2 * u64::from(z));
        if id < base + count {
            break;
        }
        base += count;
        z += 1;
    }
    let n = 1u64 << z;
    let mut t = id - base;
    let (mut x, mut y) = (0u64, 0u64);
    let mut s = 1u64;
    while s < n {
        let rx = 1 & (t / 2);
        let ry = 1 & (t ^ rx);
        if ry == 0 {
            if rx == 1 {
                x = s - 1 - x;
                y = s - 1 - y;
            }
            std::mem::swap(&mut x, &mut y);
        }
        x += s * rx;
        y += s * ry;
        t /= 4;
        s *= 2;
    }
    (z, x as u32, y as u32)
}

/// Kachelbereich (x0..=x1, y0..=y1) eines Gebiets auf Zoomstufe z (Web-Mercator).
pub fn tile_range(b: &BBox, z: u8) -> (u32, u32, u32, u32) {
    let n = f64::from(1u32 << z);
    let tx = |lon: f64| (((lon + 180.0) / 360.0 * n).floor()).clamp(0.0, n - 1.0) as u32;
    let ty = |lat: f64| {
        let r = lat.to_radians();
        (((1.0 - (r.tan() + 1.0 / r.cos()).ln() / std::f64::consts::PI) / 2.0 * n).floor()).clamp(0.0, n - 1.0) as u32
    };
    (
        tx(b.min_longitude_deg),
        tx(b.max_longitude_deg),
        ty(b.max_latitude_deg),
        ty(b.min_latitude_deg),
    )
}

/// Alle Kachel-IDs eines Gebiets bis `max_zoom`, aufsteigend.
pub fn tile_ids(b: &BBox, min_zoom: u8, max_zoom: u8) -> Vec<u64> {
    let mut ids = Vec::new();
    for z in min_zoom..=max_zoom {
        let (x0, x1, y0, y1) = tile_range(b, z);
        for x in x0..=x1 {
            for y in y0..=y1 {
                ids.push(zxy_to_id(z, x, y));
            }
        }
    }
    ids.sort_unstable();
    ids
}

/// Sucht den Eintrag, der `id` abdeckt (grösste `tile_id` ≤ id).
fn find(entries: &[Entry], id: u64) -> Option<&Entry> {
    let i = entries.partition_point(|e| e.tile_id <= id);
    let e = entries.get(i.checked_sub(1)?)?;
    if e.run_length == 0 || id < e.tile_id + u64::from(e.run_length) {
        Some(e)
    } else {
        None
    }
}

/// Lesender Zugriff auf eine PMTiles-Datei (Blattverzeichnisse werden zwischengespeichert).
pub struct Reader<S: RangeSource> {
    source: S,
    /// Kopf.
    pub header: Header,
    root: Vec<Entry>,
    leaves: Mutex<HashMap<u64, Vec<Entry>>>,
}

impl<S: RangeSource> Reader<S> {
    /// Öffnet die Quelle (liest Kopf und Wurzelverzeichnis).
    pub fn open(source: S) -> OfflineResult<Self> {
        let head = exact(source.read(0, HEADER_LEN as u64)?, HEADER_LEN as u64)?;
        let header = Header::parse(&head)?;
        let root_raw = exact(source.read(header.root_offset, header.root_length)?, header.root_length)?;
        let root = decode_directory(&decompress(&root_raw, header.internal_compression)?)?;
        Ok(Reader {
            source,
            header,
            root,
            leaves: Mutex::new(HashMap::new()),
        })
    }

    /// Öffnet eine entfernte Datei mit einem Abruf für Kopf und Wurzel (16 KiB).
    pub fn open_remote(source: S) -> OfflineResult<Self> {
        let first = source.read(0, ROOT_SPAN)?;
        let header = Header::parse(&first)?;
        let end = header.root_offset + header.root_length;
        let root_raw = if end <= first.len() as u64 {
            first[header.root_offset as usize..end as usize].to_vec()
        } else {
            source.read(header.root_offset, header.root_length)?
        };
        let root = decode_directory(&decompress(&root_raw, header.internal_compression)?)?;
        Ok(Reader {
            source,
            header,
            root,
            leaves: Mutex::new(HashMap::new()),
        })
    }

    fn leaf(&self, offset: u64, length: u32) -> OfflineResult<Vec<Entry>> {
        if let Some(e) = self.leaves.lock().ok().and_then(|m| m.get(&offset).cloned()) {
            return Ok(e);
        }
        let raw = exact(
            self.source.read(self.header.leaf_offset + offset, u64::from(length))?,
            u64::from(length),
        )?;
        let e = decode_directory(&decompress(&raw, self.header.internal_compression)?)?;
        if let Ok(mut m) = self.leaves.lock() {
            if m.len() > 256 {
                m.clear();
            }
            m.insert(offset, e.clone());
        }
        Ok(e)
    }

    /// Ort einer Kachel in der Datei (absoluter Versatz, Länge) oder `None`.
    pub fn locate(&self, id: u64) -> OfflineResult<Option<(u64, u32)>> {
        let mut dir = self.root.clone();
        for _ in 0..4 {
            let Some(e) = find(&dir, id).copied() else {
                return Ok(None);
            };
            if e.run_length > 0 {
                return Ok(Some((self.header.data_offset + e.offset, e.length)));
            }
            dir = self.leaf(e.offset, e.length)?;
        }
        Err(fmt_err("Verzeichnis zu tief verschachtelt"))
    }

    /// Kachel (entpackt) oder `None`.
    pub fn tile(&self, z: u8, x: u32, y: u32) -> OfflineResult<Option<Vec<u8>>> {
        match self.locate(zxy_to_id(z, x, y))? {
            Some((off, len)) => Ok(Some(decompress(
                &exact(self.source.read(off, u64::from(len))?, u64::from(len))?,
                self.header.tile_compression,
            )?)),
            None => Ok(None),
        }
    }

    /// Metadaten (JSON).
    pub fn metadata(&self) -> OfflineResult<serde_json::Value> {
        let raw = self
            .source
            .read(self.header.metadata_offset, self.header.metadata_length)?;
        serde_json::from_slice(&decompress(&raw, self.header.internal_compression)?)
            .map_err(|e| fmt_err(format!("Metadaten: {e}")))
    }
}

/// Plan eines Gebietsauszugs: welche Kacheln, welche Byte-Bereiche der Quelle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractPlan {
    /// Quelle (URL).
    pub source: String,
    /// Gebiet.
    pub bbox: BBox,
    /// Höchste Zoomstufe.
    pub max_zoom: u8,
    /// Kopf der Quelle.
    pub source_header: Header,
    /// Metadaten der Quelle (JSON).
    pub metadata: serde_json::Value,
    /// (Kachel-ID, Versatz in der Quelle relativ zu den Kacheldaten, Länge).
    pub tiles: Vec<(u64, u64, u32)>,
    /// Abrufblöcke (Versatz relativ zu den Kacheldaten, Länge), aufsteigend.
    pub chunks: Vec<(u64, u64)>,
    /// Summe der Kacheldaten im Auszug [Byte] (ohne Doppel).
    pub tile_bytes: u64,
    /// Zu ladende Bytes (Blöcke, inkl. kleiner Lücken).
    pub download_bytes: u64,
}

/// Lücke, bis zu der benachbarte Kacheln in einem Abruf zusammengefasst werden.
const MERGE_GAP: u64 = 64 * 1024;
/// Grösster Abrufblock.
const MAX_CHUNK: u64 = 8 * 1024 * 1024;

/// Plant den Auszug (liest nur Verzeichnisse).
pub fn plan_extract<S: RangeSource>(reader: &Reader<S>, bbox: BBox, max_zoom: u8) -> OfflineResult<ExtractPlan> {
    bbox.validate(10.0)?;
    let max_zoom = max_zoom.min(reader.header.max_zoom);
    let ids = tile_ids(&bbox, reader.header.min_zoom, max_zoom);
    let mut tiles = Vec::with_capacity(ids.len());
    for id in ids {
        if let Some((abs, len)) = reader.locate(id)? {
            tiles.push((id, abs - reader.header.data_offset, len));
        }
    }
    let mut contents: Vec<(u64, u64)> = tiles.iter().map(|t| (t.1, u64::from(t.2))).collect();
    contents.sort_unstable();
    contents.dedup();
    let tile_bytes = contents.iter().map(|c| c.1).sum();
    let mut chunks: Vec<(u64, u64)> = Vec::new();
    for (off, len) in contents {
        match chunks.last_mut() {
            Some((s, l)) if off <= *s + *l + MERGE_GAP && off + len - *s <= MAX_CHUNK => *l = (*l).max(off + len - *s),
            _ => chunks.push((off, len)),
        }
    }
    let download_bytes = chunks.iter().map(|c| c.1).sum();
    Ok(ExtractPlan {
        source: reader.source.name(),
        bbox,
        max_zoom,
        source_header: reader.header.clone(),
        metadata: reader.metadata()?,
        tiles,
        chunks,
        tile_bytes,
        download_bytes,
    })
}

#[derive(Serialize, Deserialize, Default)]
struct ResumeState {
    chunks_done: usize,
    bytes_done: u64,
}

/// Führt den Auszug aus: lädt die Blöcke nach `work/chunks.part` (fortsetzbar), schreibt dann `target`.
/// `work` enthält danach nur noch Plan und Zustand und kann gelöscht werden.
pub fn run_extract<S: RangeSource>(
    source: &S,
    plan: &ExtractPlan,
    work: &Path,
    target: &Path,
    progress: Progress,
) -> OfflineResult<()> {
    std::fs::create_dir_all(work)?;
    let plan_path = work.join("plan.json");
    let state_path = work.join("state.json");
    let part_path = work.join("chunks.part");
    // Gehört der Arbeitsordner zu einem anderen Plan, neu beginnen.
    let same = std::fs::read(&plan_path)
        .ok()
        .and_then(|b| serde_json::from_slice::<ExtractPlan>(&b).ok())
        .is_some_and(|p| &p == plan);
    let mut state: ResumeState = if same {
        std::fs::read(&state_path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    } else {
        std::fs::write(
            &plan_path,
            serde_json::to_vec(plan).map_err(|e| fmt_err(e.to_string()))?,
        )?;
        ResumeState::default()
    };
    let mut part = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(&part_path)?;
    part.set_len(state.bytes_done)?;
    part.seek(SeekFrom::End(0))?;
    let total = plan.download_bytes;
    let data_offset = plan.source_header.data_offset;
    while state.chunks_done < plan.chunks.len() {
        if !progress(state.bytes_done, total, "Grundkarte") {
            return Err(OfflineError::cancelled());
        }
        let (off, len) = plan.chunks[state.chunks_done];
        let bytes = exact(source.read(data_offset + off, len)?, len)?;
        part.write_all(&bytes)?;
        part.sync_data()?;
        state.chunks_done += 1;
        state.bytes_done += len;
        std::fs::write(
            &state_path,
            serde_json::to_vec(&state).map_err(|e| fmt_err(e.to_string()))?,
        )?;
    }
    let _ = progress(total, total, "Grundkarte schreiben");
    write_extract(plan, &part_path, target)?;
    std::fs::remove_file(&part_path)?;
    Ok(())
}

/// Position eines Quellversatzes in der Teildatei.
/// Schreibt eine PMTiles-Datei aus einzelnen (unkomprimierten) Vektorkacheln – für Tests und
/// Werkzeuge. Kacheln werden gzip-komprimiert abgelegt.
pub fn write_archive(target: &Path, bbox: BBox, tiles: &[(u8, u32, u32, Vec<u8>)]) -> OfflineResult<()> {
    let work = target.with_extension("work");
    std::fs::create_dir_all(&work)?;
    let part = work.join("chunks.part");
    let mut out = File::create(&part)?;
    let mut entries = Vec::new();
    let mut off = 0u64;
    for (z, x, y, raw) in tiles {
        let gz = gzip(raw);
        out.write_all(&gz)?;
        let len = u32::try_from(gz.len()).map_err(|_| fmt_err("Kachel zu gross"))?;
        entries.push((zxy_to_id(*z, *x, *y), off, len));
        off += u64::from(len);
    }
    drop(out);
    let (min_zoom, max_zoom) = (
        tiles.iter().map(|t| t.0).min().unwrap_or(0),
        tiles.iter().map(|t| t.0).max().unwrap_or(0),
    );
    let e7 = |v: f64| (v * 1e7).round() as i32;
    let header = Header {
        root_offset: 0,
        root_length: 0,
        metadata_offset: 0,
        metadata_length: 0,
        leaf_offset: 0,
        leaf_length: 0,
        data_offset: 0,
        data_length: off,
        addressed_tiles: 0,
        tile_entries: 0,
        tile_contents: 0,
        clustered: true,
        internal_compression: 2,
        tile_compression: 2,
        tile_type: 1,
        min_zoom,
        max_zoom,
        min_lon_e7: e7(bbox.min_longitude_deg),
        min_lat_e7: e7(bbox.min_latitude_deg),
        max_lon_e7: e7(bbox.max_longitude_deg),
        max_lat_e7: e7(bbox.max_latitude_deg),
        center_zoom: max_zoom,
        center_lon_e7: e7((bbox.min_longitude_deg + bbox.max_longitude_deg) / 2.0),
        center_lat_e7: e7((bbox.min_latitude_deg + bbox.max_latitude_deg) / 2.0),
    };
    let plan = ExtractPlan {
        source: "lokal".into(),
        bbox,
        max_zoom,
        source_header: header,
        metadata: serde_json::json!({ "name": "lokal" }),
        tiles: entries,
        chunks: vec![(0, off)],
        tile_bytes: off,
        download_bytes: off,
    };
    let r = write_extract(&plan, &part, target);
    let _ = std::fs::remove_dir_all(&work);
    r
}

fn part_position(chunks: &[(u64, u64)], offset: u64) -> Option<u64> {
    let i = chunks.partition_point(|c| c.0 <= offset).checked_sub(1)?;
    let before: u64 = chunks[..i].iter().map(|c| c.1).sum();
    Some(before + offset - chunks[i].0)
}

fn write_extract(plan: &ExtractPlan, part_path: &Path, target: &Path) -> OfflineResult<()> {
    let mut part = File::open(part_path)?;
    // Inhalte in Reihenfolge der Kachel-IDs; gleiche Inhalte nur einmal.
    let mut new_offset: BTreeMap<u64, u64> = BTreeMap::new();
    let mut data = Vec::new();
    let mut entries: Vec<Entry> = Vec::new();
    let mut tiles = plan.tiles.clone();
    tiles.sort_unstable();
    for (id, off, len) in tiles {
        let pos = match new_offset.get(&off) {
            Some(p) => *p,
            None => {
                let at = part_position(&plan.chunks, off).ok_or_else(|| fmt_err("Plan unvollständig"))?;
                part.seek(SeekFrom::Start(at))?;
                let mut buf = vec![0u8; len as usize];
                part.read_exact(&mut buf)?;
                let p = data.len() as u64;
                data.extend_from_slice(&buf);
                new_offset.insert(off, p);
                p
            }
        };
        match entries.last_mut() {
            Some(e) if e.offset == pos && e.tile_id + u64::from(e.run_length) == id => e.run_length += 1,
            _ => entries.push(Entry {
                tile_id: id,
                offset: pos,
                length: len,
                run_length: 1,
            }),
        }
    }
    let metadata = gzip(&serde_json::to_vec(&plan.metadata).map_err(|e| fmt_err(e.to_string()))?);
    // Wurzel direkt; passt sie nicht in 16 KiB, Blätter zu je 4096 Einträgen.
    let mut root = gzip(&encode_directory(&entries));
    let mut leaves = Vec::new();
    if HEADER_LEN + root.len() > ROOT_SPAN as usize {
        let mut root_entries = Vec::new();
        for chunk in entries.chunks(4096) {
            let leaf = gzip(&encode_directory(chunk));
            root_entries.push(Entry {
                tile_id: chunk[0].tile_id,
                offset: leaves.len() as u64,
                length: leaf.len() as u32,
                run_length: 0,
            });
            leaves.extend_from_slice(&leaf);
        }
        root = gzip(&encode_directory(&root_entries));
    }
    let b = &plan.bbox;
    let e7 = |v: f64| (v * 1e7).round() as i32;
    let src = &plan.source_header;
    let root_offset = HEADER_LEN as u64;
    let metadata_offset = root_offset + root.len() as u64;
    let leaf_offset = metadata_offset + metadata.len() as u64;
    let data_offset = leaf_offset + leaves.len() as u64;
    let header = Header {
        root_offset,
        root_length: root.len() as u64,
        metadata_offset,
        metadata_length: metadata.len() as u64,
        leaf_offset,
        leaf_length: leaves.len() as u64,
        data_offset,
        data_length: data.len() as u64,
        addressed_tiles: entries.iter().map(|e| u64::from(e.run_length)).sum(),
        tile_entries: entries.len() as u64,
        tile_contents: new_offset.len() as u64,
        clustered: true,
        internal_compression: 2,
        tile_compression: src.tile_compression,
        tile_type: src.tile_type,
        min_zoom: src.min_zoom,
        max_zoom: plan.max_zoom,
        min_lon_e7: e7(b.min_longitude_deg),
        min_lat_e7: e7(b.min_latitude_deg),
        max_lon_e7: e7(b.max_longitude_deg),
        max_lat_e7: e7(b.max_latitude_deg),
        center_zoom: plan.max_zoom.saturating_sub(3),
        center_lon_e7: e7((b.min_longitude_deg + b.max_longitude_deg) / 2.0),
        center_lat_e7: e7((b.min_latitude_deg + b.max_latitude_deg) / 2.0),
    };
    let tmp = target.with_extension("tmp");
    {
        let mut out = std::io::BufWriter::new(File::create(&tmp)?);
        out.write_all(&header.to_bytes())?;
        out.write_all(&root)?;
        out.write_all(&metadata)?;
        out.write_all(&leaves)?;
        out.write_all(&data)?;
        out.flush()?;
        out.get_ref().sync_all()?;
    }
    std::fs::rename(&tmp, target)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hilbert_ids_match_the_specification() {
        assert_eq!(zxy_to_id(0, 0, 0), 0);
        assert_eq!(zxy_to_id(1, 0, 0), 1);
        assert_eq!(zxy_to_id(1, 0, 1), 2);
        assert_eq!(zxy_to_id(1, 1, 1), 3);
        assert_eq!(zxy_to_id(1, 1, 0), 4);
        assert_eq!(zxy_to_id(2, 0, 0), 5);
        // Werte aus der Referenzimplementierung (pmtiles, JavaScript-Tests).
        assert_eq!(zxy_to_id(20, 0, 0), 366_503_875_925);
        for id in [0, 1, 4, 5, 20, 21, 84, 85, 19_078_479, 366_503_875_925, 1_431_655_764] {
            let (z, x, y) = id_to_zxy(id);
            assert_eq!(zxy_to_id(z, x, y), id, "{id}");
        }
        for (z, x, y) in [(12u8, 3423u32, 1763u32), (15, 17_000, 11_500), (7, 66, 45)] {
            assert_eq!(id_to_zxy(zxy_to_id(z, x, y)), (z, x, y));
        }
    }

    #[test]
    fn directory_round_trip() {
        let e = vec![
            Entry {
                tile_id: 5,
                offset: 0,
                length: 100,
                run_length: 1,
            },
            Entry {
                tile_id: 6,
                offset: 100,
                length: 20,
                run_length: 3,
            },
            Entry {
                tile_id: 20,
                offset: 0,
                length: 100,
                run_length: 1,
            },
            Entry {
                tile_id: 300,
                offset: 5000,
                length: 7,
                run_length: 0,
            },
        ];
        assert_eq!(decode_directory(&encode_directory(&e)).expect("ok"), e);
        let h = Header {
            root_offset: 127,
            root_length: 10,
            metadata_offset: 137,
            metadata_length: 5,
            leaf_offset: 142,
            leaf_length: 0,
            data_offset: 142,
            data_length: 99,
            addressed_tiles: 3,
            tile_entries: 2,
            tile_contents: 2,
            clustered: true,
            internal_compression: 2,
            tile_compression: 2,
            tile_type: 1,
            min_zoom: 0,
            max_zoom: 14,
            min_lon_e7: 79_000_000,
            min_lat_e7: 465_000_000,
            max_lon_e7: 81_000_000,
            max_lat_e7: 467_000_000,
            center_zoom: 11,
            center_lon_e7: 80_000_000,
            center_lat_e7: -1,
        };
        let b = h.to_bytes();
        assert_eq!(b.len(), HEADER_LEN);
        assert_eq!(Header::parse(&b).expect("ok"), h);
    }

    #[test]
    fn tile_range_of_bern_oberland() {
        let b = BBox {
            min_latitude_deg: 46.5,
            min_longitude_deg: 7.9,
            max_latitude_deg: 46.7,
            max_longitude_deg: 8.1,
        };
        let (x0, x1, y0, y1) = tile_range(&b, 12);
        // z12: x = (lon+180)/360·4096, y aus Mercator; 7,9° → 2137, 8,1° → 2140; 46,7° → 1445, 46,5° → 1448.
        assert_eq!((x0, x1, y0, y1), (2137, 2140, 1445, 1448));
    }
}
