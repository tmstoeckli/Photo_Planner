//! Paketspeicher: `root/<paket-id>/manifest.json` plus Dateien. Arbeitsordner `root/.work/`,
//! Papierkorb `root/.trash/`, Einstellungen `root/settings.json`.
//!
//! Ein Paket wird nur über [`PackageStore::install`] sichtbar: Prüfsummen rechnen, Manifest schreiben,
//! dann Ordner atomar umbenennen. Abbrüche hinterlassen höchstens Arbeitsordner, nie halbe Pakete.

use crate::fetch::sha256_file;
use crate::{BBox, OfflineError, OfflineResult};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

/// Schemaversion des Manifests (Vertrag `DataPackage`).
pub const DATA_PACKAGE_SCHEMA_VERSION: u32 = 1;
/// Standardquote: 10 GB.
pub const DEFAULT_QUOTA_BYTES: u64 = 10_000_000_000;

/// Region eines Pakets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Region {
    /// Name.
    pub name: String,
    /// Ausdehnung.
    pub bbox: BBox,
}

/// Prüfsumme.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Checksum {
    /// Immer `SHA-256`.
    pub algorithm: String,
    /// Hex, 64 Zeichen.
    pub value: String,
}

/// Datei eines Pakets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PackageFile {
    /// Pfad relativ zum Paketordner, mit `/`.
    pub path: String,
    /// Grösse [Byte].
    pub size_bytes: u64,
    /// SHA-256 (hex).
    pub sha256: String,
}

/// Manifest – spiegelt den Vertrag `DataPackage` v1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[allow(missing_docs)]
pub struct Manifest {
    pub schema_version: u32,
    pub id: String,
    pub label: String,
    pub region: Region,
    pub crs: String,
    pub vertical_reference: String,
    pub resolution_m: Option<f64>,
    pub layers: Vec<String>,
    pub licence_register_id: String,
    /// SHA-256 über die Dateiliste (`sha256  pfad\n`, nach Pfad sortiert).
    pub checksum: Checksum,
    pub size_bytes: u64,
    pub data_date: String,
    pub expires_at: Option<String>,
    /// Dateien (seit P2 Etappe 4).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<PackageFile>,
    /// Herkunft (URL), seit P2 Etappe 4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
    /// Höchste Zoomstufe (Kartenpakete), seit P2 Etappe 4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_zoom: Option<u8>,
}

/// Prüft die Paket-ID (`^[a-z0-9][a-z0-9.-]{2,127}$`).
pub fn valid_id(id: &str) -> bool {
    let b = id.as_bytes();
    (3..=128).contains(&b.len())
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'.' || *c == b'-')
}

/// Prüfsumme über eine Dateiliste.
pub fn list_checksum(files: &[PackageFile]) -> String {
    let mut sorted: Vec<&PackageFile> = files.iter().collect();
    sorted.sort_by(|a, b| a.path.cmp(&b.path));
    let mut h = Sha256::new();
    for f in sorted {
        h.update(format!("{}  {}\n", f.sha256, f.path).as_bytes());
    }
    crate::fetch::hex(&h.finalize())
}

/// Installiertes Paket.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    /// Manifest.
    pub manifest: Manifest,
    /// Ordner.
    #[serde(skip)]
    pub dir: PathBuf,
}

/// Ergebnis einer Prüfung.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyReport {
    /// Paket-ID.
    pub id: String,
    /// `true`, wenn alle Dateien vorhanden sind und die Prüfsummen stimmen.
    pub ok: bool,
    /// Gefundene Probleme.
    pub problems: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    quota_bytes: u64,
}

/// Speicherbelegung.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    /// Installierte Pakete [Byte].
    pub packages_bytes: u64,
    /// Unvollständige Downloads und Papierkorb [Byte].
    pub work_bytes: u64,
    /// Quote [Byte].
    pub quota_bytes: u64,
}

/// Stand der installierten Pakete (aus dem Zwischenspeicher, nicht ändern).
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    /// Installierte Pakete (nach ID).
    pub installed: Vec<Installed>,
    /// Unlesbare Manifeste (Meldungen).
    pub broken: Vec<String>,
}

/// Zwischenspeicher der Paketliste: gültig, solange der Wurzelordner seine Änderungszeit behält.
type ListCache = Arc<Mutex<Option<(SystemTime, Arc<Snapshot>)>>>;

/// Paketspeicher. Die Paketliste wird zwischengespeichert (bei über tausend Paketen kostet das Lesen aller
/// Manifeste einen halben bis ganzen Sekundenbruchteil je Aufruf); Klone teilen den Zwischenspeicher.
#[derive(Debug, Clone)]
pub struct PackageStore {
    root: PathBuf,
    cache: ListCache,
}

fn dir_size(p: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(p) else { return 0 };
    rd.filter_map(Result::ok)
        .map(|e| {
            let path = e.path();
            match e.metadata() {
                Ok(m) if m.is_dir() => dir_size(&path),
                Ok(m) => m.len(),
                Err(_) => 0,
            }
        })
        .sum()
}

fn files_in(dir: &Path, base: &Path, out: &mut Vec<PathBuf>) -> OfflineResult<()> {
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        if p.is_dir() {
            files_in(&p, base, out)?;
        } else if p.file_name().and_then(|n| n.to_str()) != Some("manifest.json") {
            out.push(
                p.strip_prefix(base)
                    .map_err(|e| OfflineError::package(e.to_string()))?
                    .to_path_buf(),
            );
        }
    }
    Ok(())
}

fn now_suffix() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos().to_string())
        .unwrap_or_default()
}

impl PackageStore {
    /// Öffnet (und legt an) den Speicher.
    pub fn open(root: impl Into<PathBuf>) -> OfflineResult<Self> {
        let root = root.into();
        std::fs::create_dir_all(root.join(".work"))?;
        Ok(PackageStore {
            root,
            cache: ListCache::default(),
        })
    }

    /// Wurzelordner.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Arbeitsordner eines Auftrags (bleibt für das Fortsetzen erhalten).
    pub fn work_dir(&self, name: &str) -> OfflineResult<PathBuf> {
        if !valid_id(name) {
            return Err(OfflineError::package(format!("ungültiger Name '{name}'")));
        }
        let d = self.root.join(".work").join(name);
        std::fs::create_dir_all(&d)?;
        Ok(d)
    }

    /// Verwirft den Zwischenspeicher (nach jeder Änderung im Paketordner).
    fn invalidate(&self) {
        if let Ok(mut c) = self.cache.lock() {
            *c = None;
        }
    }

    /// Stand der installierten Pakete. Wird nur neu gelesen, wenn sich der Wurzelordner geändert hat (Paket
    /// hinzugefügt, ersetzt oder gelöscht, auch von aussen); die Rückgabe ist billig (`Arc`).
    pub fn snapshot(&self) -> Arc<Snapshot> {
        let stamp = std::fs::metadata(&self.root).and_then(|m| m.modified()).ok();
        if let (Some(stamp), Ok(c)) = (stamp, self.cache.lock()) {
            if let Some((at, snap)) = c.as_ref() {
                if *at == stamp {
                    return snap.clone();
                }
            }
        }
        let snap = Arc::new(self.read_all());
        if let (Some(stamp), Ok(mut c)) = (stamp, self.cache.lock()) {
            *c = Some((stamp, snap.clone()));
        }
        snap
    }

    /// Alle installierten Pakete (nach ID). Unlesbare Manifeste werden übersprungen und gemeldet.
    pub fn list(&self) -> (Vec<Installed>, Vec<String>) {
        let s = self.snapshot();
        (s.installed.clone(), s.broken.clone())
    }

    fn read_all(&self) -> Snapshot {
        let mut out = Vec::new();
        let mut broken = Vec::new();
        let Ok(rd) = std::fs::read_dir(&self.root) else {
            return Snapshot { installed: out, broken };
        };
        for e in rd.filter_map(Result::ok) {
            let dir = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || !dir.is_dir() {
                continue;
            }
            match std::fs::read(dir.join("manifest.json"))
                .map_err(|e| e.to_string())
                .and_then(|b| serde_json::from_slice::<Manifest>(&b).map_err(|e| e.to_string()))
            {
                Ok(manifest) if manifest.id == name => out.push(Installed { manifest, dir }),
                Ok(_) => broken.push(format!("{name}: Manifest passt nicht zum Ordner")),
                Err(err) => broken.push(format!("{name}: {err}")),
            }
        }
        out.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
        broken.sort();
        Snapshot { installed: out, broken }
    }

    /// Paket nach ID.
    pub fn get(&self, id: &str) -> Option<Installed> {
        self.snapshot().installed.iter().find(|p| p.manifest.id == id).cloned()
    }

    /// Übernimmt einen vorbereiteten Ordner als Paket: Dateien prüfen, Manifest ergänzen, atomar tauschen.
    /// Ein vorhandenes Paket gleicher ID wird erst nach erfolgreichem Tausch entfernt.
    pub fn install(&self, staging: &Path, mut manifest: Manifest) -> OfflineResult<Installed> {
        if !valid_id(&manifest.id) {
            return Err(OfflineError::package(format!("ungültige Paket-ID '{}'", manifest.id)));
        }
        let mut paths = Vec::new();
        files_in(staging, staging, &mut paths)?;
        if paths.is_empty() {
            return Err(OfflineError::package("Paket ohne Dateien"));
        }
        let mut files = Vec::new();
        for p in paths {
            let full = staging.join(&p);
            files.push(PackageFile {
                path: p.to_string_lossy().replace('\\', "/"),
                size_bytes: std::fs::metadata(&full)?.len(),
                sha256: sha256_file(&full)?,
            });
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        manifest.schema_version = DATA_PACKAGE_SCHEMA_VERSION;
        manifest.size_bytes = files.iter().map(|f| f.size_bytes).sum();
        manifest.checksum = Checksum {
            algorithm: "SHA-256".into(),
            value: list_checksum(&files),
        };
        manifest.files = files;
        std::fs::write(
            staging.join("manifest.json"),
            serde_json::to_vec_pretty(&manifest).map_err(|e| OfflineError::package(e.to_string()))?,
        )?;
        let target = self.root.join(&manifest.id);
        let trash = self.root.join(".trash");
        std::fs::create_dir_all(&trash)?;
        let old = trash.join(format!("{}-{}", manifest.id, now_suffix()));
        let replaced = target.exists();
        let old_date = if replaced {
            std::fs::read(target.join("manifest.json"))
                .ok()
                .and_then(|b| serde_json::from_slice::<Manifest>(&b).ok())
                .map(|m| m.data_date)
        } else {
            None
        };
        if replaced {
            std::fs::rename(&target, &old)?;
        }
        if let Err(e) = std::fs::rename(staging, &target) {
            // Altes Paket zurückholen.
            if replaced {
                let _ = std::fs::rename(&old, &target);
            }
            return Err(e.into());
        }
        if replaced {
            let _ = std::fs::remove_dir_all(&old);
        }
        let day = |s: &str| s.get(..10).unwrap_or(s).to_string();
        let (action, detail) = match old_date {
            Some(o) => (
                crate::datalog::Action::Replace,
                format!("Datenstand {} → {}", day(&o), day(&manifest.data_date)),
            ),
            None => (
                crate::datalog::Action::Install,
                format!("Datenstand {}", day(&manifest.data_date)),
            ),
        };
        self.invalidate();
        crate::datalog::append(&self.root, action, &manifest.id, &manifest.label, &detail);
        Ok(Installed { manifest, dir: target })
    }

    /// Prüft Dateien und Prüfsummen eines Pakets.
    pub fn verify(&self, id: &str) -> OfflineResult<VerifyReport> {
        let p = self
            .get(id)
            .ok_or_else(|| OfflineError::package(format!("Paket '{id}' nicht vorhanden")))?;
        let mut problems = Vec::new();
        for f in &p.manifest.files {
            let full = p.dir.join(&f.path);
            match std::fs::metadata(&full) {
                Err(_) => problems.push(format!("{} fehlt", f.path)),
                Ok(m) if m.len() != f.size_bytes => {
                    problems.push(format!("{}: Grösse {} statt {}", f.path, m.len(), f.size_bytes))
                }
                Ok(_) => {
                    if sha256_file(&full)? != f.sha256 {
                        problems.push(format!("{}: Prüfsumme stimmt nicht", f.path));
                    }
                }
            }
        }
        if list_checksum(&p.manifest.files) != p.manifest.checksum.value {
            problems.push("Prüfsumme der Dateiliste stimmt nicht".into());
        }
        Ok(VerifyReport {
            id: id.into(),
            ok: problems.is_empty(),
            problems,
        })
    }

    /// Entfernt ein Paket (erst umbenennen, dann löschen).
    pub fn delete(&self, id: &str) -> OfflineResult<()> {
        if !valid_id(id) {
            return Err(OfflineError::package(format!("ungültige Paket-ID '{id}'")));
        }
        let target = self.root.join(id);
        if !target.join("manifest.json").exists() {
            return Err(OfflineError::package(format!("Paket '{id}' nicht vorhanden")));
        }
        let trash = self.root.join(".trash");
        std::fs::create_dir_all(&trash)?;
        let label = std::fs::read(target.join("manifest.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Manifest>(&b).ok())
            .map(|m| m.label)
            .unwrap_or_default();
        let old = trash.join(format!("{id}-{}", now_suffix()));
        std::fs::rename(&target, &old)?;
        let _ = std::fs::remove_dir_all(&old);
        self.invalidate();
        crate::datalog::append(&self.root, crate::datalog::Action::Delete, id, &label, "gelöscht");
        Ok(())
    }

    /// Belegung und Quote.
    pub fn usage(&self) -> Usage {
        let (list, _) = self.list();
        Usage {
            packages_bytes: list.iter().map(|p| dir_size(&p.dir)).sum(),
            work_bytes: dir_size(&self.root.join(".work")) + dir_size(&self.root.join(".trash")),
            quota_bytes: self.quota(),
        }
    }

    /// Quote [Byte].
    pub fn quota(&self) -> u64 {
        std::fs::read(self.root.join("settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Settings>(&b).ok())
            .map_or(DEFAULT_QUOTA_BYTES, |s| s.quota_bytes)
    }

    /// Setzt die Quote (mindestens 100 MB).
    pub fn set_quota(&self, bytes: u64) -> OfflineResult<()> {
        if bytes < 100_000_000 {
            return Err(OfflineError::new("E_OUT_OF_RANGE", "Quote mindestens 100 MB"));
        }
        std::fs::write(
            self.root.join("settings.json"),
            serde_json::to_vec(&Settings { quota_bytes: bytes }).map_err(|e| OfflineError::package(e.to_string()))?,
        )?;
        Ok(())
    }

    /// Prüft, ob `additional` Bytes in die Quote passen (`replacing` = Grösse ersetzter Pakete).
    pub fn check_quota(&self, additional: u64, replacing: u64) -> OfflineResult<()> {
        let u = self.usage();
        let after = (u.packages_bytes + u.work_bytes + additional).saturating_sub(replacing);
        if after > u.quota_bytes {
            return Err(OfflineError::new(
                "E_QUOTA",
                format!(
                    "Quote überschritten: danach {:.1} GB belegt, Quote {:.1} GB",
                    after as f64 / 1e9,
                    u.quota_bytes as f64 / 1e9
                ),
            ));
        }
        Ok(())
    }

    /// Entfernt unvollständige Downloads und den Papierkorb (installierte Pakete bleiben unberührt).
    pub fn cleanup(&self) -> OfflineResult<u64> {
        let mut freed = 0;
        for d in [self.root.join(".work"), self.root.join(".trash")] {
            freed += dir_size(&d);
            if d.exists() {
                std::fs::remove_dir_all(&d)?;
            }
        }
        std::fs::create_dir_all(self.root.join(".work"))?;
        self.invalidate();
        Ok(freed)
    }
}
