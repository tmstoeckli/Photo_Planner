//! Byte-Bereiche lesen (HTTP oder Datei) und Dateien mit Fortsetzen herunterladen.

use crate::{OfflineError, OfflineResult};
use md5::Md5;
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::Duration;

/// Kennung des Programms gegenüber Servern (ohne Benutzerdaten).
pub const USER_AGENT: &str = concat!("PhotoPlannerPro/", env!("CARGO_PKG_VERSION"));

/// Quelle, aus der Byte-Bereiche gelesen werden.
pub trait RangeSource: Sync {
    /// Liest `length` Bytes ab `offset` (am Dateiende weniger).
    fn read(&self, offset: u64, length: u64) -> OfflineResult<Vec<u8>>;
    /// Bezeichnung für Meldungen und Provenienz (URL oder Dateiname).
    fn name(&self) -> String;
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(60))
        .user_agent(USER_AGENT)
        .build()
}

fn net(e: ureq::Error) -> OfflineError {
    match e {
        ureq::Error::Status(404, _) => {
            OfflineError::new("E_DOWNLOAD_NOT_FOUND", "Datei auf dem Server nicht vorhanden (404)")
        }
        ureq::Error::Status(code, r) => {
            OfflineError::new("E_DOWNLOAD", format!("Server antwortet {code} ({})", r.get_url()))
        }
        ureq::Error::Transport(t) => OfflineError::new("E_DOWNLOAD", format!("keine Verbindung: {t}")),
    }
}

/// HTTP-Quelle mit Range-Anfragen.
pub struct HttpSource {
    url: String,
    agent: ureq::Agent,
}

impl HttpSource {
    /// Neue Quelle.
    pub fn new(url: impl Into<String>) -> Self {
        HttpSource {
            url: url.into(),
            agent: agent(),
        }
    }
}

impl RangeSource for HttpSource {
    fn read(&self, offset: u64, length: u64) -> OfflineResult<Vec<u8>> {
        if length == 0 {
            return Ok(Vec::new());
        }
        crate::providers::admit(&self.url)?;
        let r = self
            .agent
            .get(&self.url)
            .set("Range", &format!("bytes={}-{}", offset, offset + length - 1))
            .call()
            .map_err(net)?;
        if r.status() != 206 {
            return Err(OfflineError::new(
                "E_DOWNLOAD",
                format!("Server unterstützt keine Teilabrufe (Status {})", r.status()),
            ));
        }
        let announced: Option<u64> = r.header("Content-Length").and_then(|v| v.parse().ok());
        let mut buf = Vec::with_capacity(length as usize);
        r.into_reader()
            .take(length)
            .read_to_end(&mut buf)
            .map_err(|e| OfflineError::new("E_DOWNLOAD", format!("Übertragung unterbrochen: {e}")))?;
        // Kürzer ist nur am Dateiende zulässig (Server kündigt dann weniger an).
        if buf.len() as u64 != announced.unwrap_or(length).min(length) {
            return Err(OfflineError::new("E_DOWNLOAD", "Übertragung unvollständig"));
        }
        Ok(buf)
    }
    fn name(&self) -> String {
        self.url.clone()
    }
}

impl RangeSource for Box<dyn RangeSource> {
    fn read(&self, offset: u64, length: u64) -> OfflineResult<Vec<u8>> {
        (**self).read(offset, length)
    }
    fn name(&self) -> String {
        (**self).name()
    }
}

/// `Read + Seek` über eine [`RangeSource`] mit Blockpuffer: Damit lesen Dateileser (z. B. TIFF) entfernte
/// Dateien in Blöcken von [`RangeReader::BLOCK`] Bytes, ohne die ganze Datei zu laden.
pub struct RangeReader<S: RangeSource> {
    source: S,
    size: u64,
    pos: u64,
    blocks: std::collections::HashMap<u64, Vec<u8>>,
    fetched: std::sync::Arc<std::sync::atomic::AtomicU64>,
    cancel: Option<Box<dyn Fn(u64) -> bool + Send>>,
}

impl<S: RangeSource> RangeReader<S> {
    /// Blockgrösse [Byte].
    pub const BLOCK: u64 = 256 * 1024;

    /// Neuer Leser; `size` = Dateigrösse [Byte].
    pub fn new(source: S, size: u64) -> Self {
        RangeReader {
            source,
            size,
            pos: 0,
            blocks: std::collections::HashMap::new(),
            fetched: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
            cancel: None,
        }
    }

    /// Zähler der bisher geladenen Bytes (für Fortschritt und Prognose).
    pub fn fetched(&self) -> std::sync::Arc<std::sync::atomic::AtomicU64> {
        self.fetched.clone()
    }

    /// Rückruf nach jedem geladenen Block mit der Summe der geladenen Bytes; `false` bricht ab.
    pub fn with_progress(mut self, f: impl Fn(u64) -> bool + Send + 'static) -> Self {
        self.cancel = Some(Box::new(f));
        self
    }

    fn block(&mut self, index: u64) -> std::io::Result<&[u8]> {
        if !self.blocks.contains_key(&index) {
            let start = index * Self::BLOCK;
            let len = Self::BLOCK.min(self.size.saturating_sub(start));
            let data = self
                .source
                .read(start, len)
                .map_err(|e| std::io::Error::other(e.to_string()))?;
            let total = self
                .fetched
                .fetch_add(data.len() as u64, std::sync::atomic::Ordering::Relaxed)
                + data.len() as u64;
            if let Some(f) = &self.cancel {
                if !f(total) {
                    return Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "abgebrochen"));
                }
            }
            if self.blocks.len() > 512 {
                self.blocks.clear();
            }
            self.blocks.insert(index, data);
        }
        Ok(self.blocks.get(&index).map(Vec::as_slice).unwrap_or(&[]))
    }
}

impl<S: RangeSource> Read for RangeReader<S> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.pos >= self.size || buf.is_empty() {
            return Ok(0);
        }
        let index = self.pos / Self::BLOCK;
        let offset = (self.pos % Self::BLOCK) as usize;
        let block = self.block(index)?;
        if offset >= block.len() {
            return Ok(0);
        }
        let n = buf.len().min(block.len() - offset);
        buf[..n].copy_from_slice(&block[offset..offset + n]);
        self.pos += n as u64;
        Ok(n)
    }
}

impl<S: RangeSource> Seek for RangeReader<S> {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        let p = match to {
            SeekFrom::Start(p) => p as i128,
            SeekFrom::End(d) => self.size as i128 + d as i128,
            SeekFrom::Current(d) => self.pos as i128 + d as i128,
        };
        if p < 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "Position vor Dateianfang",
            ));
        }
        self.pos = p as u64;
        Ok(self.pos)
    }
}

/// Ganze (kleine) Datei laden.
pub fn get(url: &str) -> OfflineResult<Vec<u8>> {
    crate::providers::admit(url)?;
    let r = agent().get(url).call().map_err(net)?;
    let mut buf = Vec::new();
    r.into_reader()
        .take(64 * 1024 * 1024)
        .read_to_end(&mut buf)
        .map_err(|e| OfflineError::new("E_DOWNLOAD", format!("Übertragung unterbrochen: {e}")))?;
    Ok(buf)
}

/// Lokale Datei als Quelle (Tests, lokale PMTiles).
pub struct FileSource {
    path: std::path::PathBuf,
}

impl FileSource {
    /// Neue Quelle.
    pub fn new(path: impl Into<std::path::PathBuf>) -> Self {
        FileSource { path: path.into() }
    }
}

impl RangeSource for FileSource {
    fn read(&self, offset: u64, length: u64) -> OfflineResult<Vec<u8>> {
        let mut f = File::open(&self.path)?;
        f.seek(SeekFrom::Start(offset))?;
        let mut buf = Vec::with_capacity(length as usize);
        f.take(length).read_to_end(&mut buf)?;
        Ok(buf)
    }
    fn name(&self) -> String {
        self.path.display().to_string()
    }
}

/// Grösse und Kennung einer entfernten Datei (HEAD).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteInfo {
    /// Grösse [Byte].
    pub size_bytes: u64,
    /// MD5 aus dem ETag, falls der Server ihn so liefert (S3 bei einteiligen Uploads).
    pub md5_hex: Option<String>,
    /// Änderungsdatum (`Last-Modified`) als ISO-8601 UTC.
    pub last_modified: Option<String>,
}

/// HTTP-Datum (`Mon, 09 May 2022 14:25:45 GMT`) → `2022-05-09T14:25:45Z`.
pub fn http_date_to_iso(v: &str) -> Option<String> {
    let parts: Vec<&str> = v.split_whitespace().collect();
    if parts.len() != 6 || parts[5] != "GMT" {
        return None;
    }
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let m = MONTHS.iter().position(|x| *x == parts[2])? + 1;
    let d: u32 = parts[1].parse().ok()?;
    let y: u32 = parts[3].parse().ok()?;
    let t = parts[4];
    if t.len() != 8 {
        return None;
    }
    Some(format!("{y:04}-{m:02}-{d:02}T{t}Z"))
}

/// Fragt Grösse und ETag ab. `Ok(None)`, wenn die Datei nicht existiert (z. B. Meereskachel).
pub fn head(url: &str) -> OfflineResult<Option<RemoteInfo>> {
    crate::providers::admit(url)?;
    match agent().head(url).call() {
        Ok(r) => {
            let size_bytes = r
                .header("Content-Length")
                .and_then(|v| v.parse().ok())
                .ok_or_else(|| OfflineError::new("E_DOWNLOAD", "Server nennt keine Dateigrösse"))?;
            let md5_hex = r
                .header("ETag")
                .map(|e| e.trim_matches('"').to_ascii_lowercase())
                .filter(|e| e.len() == 32 && e.chars().all(|c| c.is_ascii_hexdigit()));
            let last_modified = r.header("Last-Modified").and_then(http_date_to_iso);
            Ok(Some(RemoteInfo {
                size_bytes,
                md5_hex,
                last_modified,
            }))
        }
        Err(ureq::Error::Status(404 | 403, _)) => Ok(None),
        Err(e) => Err(net(e)),
    }
}

/// SHA-256 einer Datei (hex).
pub fn sha256_file(path: &Path) -> OfflineResult<String> {
    let mut f = File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

fn md5_file(path: &Path) -> OfflineResult<String> {
    let mut f = File::open(path)?;
    let mut h = Md5::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

/// Bytes als Kleinbuchstaben-Hex.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Lädt `url` nach `target`. Eine vorhandene `target.part` wird fortgesetzt (`Range`), sofern der
/// Server Teilabrufe erlaubt; sonst beginnt der Download neu. Prüft Grösse und – falls bekannt – MD5.
/// `done_before` und `total` gehen in den Fortschritt ein (mehrere Dateien eines Auftrags).
pub fn download_file(
    url: &str,
    target: &Path,
    expected: &RemoteInfo,
    done_before: u64,
    total: u64,
    progress: crate::Progress,
) -> OfflineResult<()> {
    let part = target.with_extension("part");
    let mut have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if have > expected.size_bytes {
        std::fs::remove_file(&part)?;
        have = 0;
    }
    if have < expected.size_bytes {
        crate::providers::admit(url)?;
        let mut req = agent().get(url);
        if have > 0 {
            req = req.set("Range", &format!("bytes={have}-"));
        }
        let r = req.call().map_err(net)?;
        let resumed = r.status() == 206;
        let mut out = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(!resumed)
            .open(&part)?;
        if resumed {
            out.seek(SeekFrom::Start(have))?;
        } else {
            have = 0;
        }
        let mut reader = r.into_reader();
        let mut buf = vec![0u8; 256 * 1024];
        let mut since = 0u64;
        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|e| OfflineError::new("E_DOWNLOAD", format!("Übertragung unterbrochen: {e}")))?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])?;
            have += n as u64;
            since += n as u64;
            if since >= 1 << 20 {
                since = 0;
                out.flush()?;
                if !progress(done_before + have, total, "Download") {
                    return Err(OfflineError::cancelled());
                }
            }
        }
        out.flush()?;
        out.sync_all()?;
    }
    if have != expected.size_bytes {
        return Err(OfflineError::new(
            "E_DOWNLOAD",
            format!(
                "Datei unvollständig ({have} von {} Bytes) – erneut starten setzt fort",
                expected.size_bytes
            ),
        ));
    }
    if let Some(md5) = &expected.md5_hex {
        if &md5_file(&part)? != md5 {
            std::fs::remove_file(&part)?;
            return Err(OfflineError::new(
                "E_CHECKSUM",
                "Prüfsumme (MD5) stimmt nicht – Datei verworfen",
            ));
        }
    }
    std::fs::rename(&part, target)?;
    Ok(())
}
