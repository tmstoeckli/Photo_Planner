//! Die Sandbox: führt ein WebAssembly-Modul mit festen Grenzen aus.
//!
//! * **Keine Rechte von Haus aus**: Das Modul darf nur die zwei Host-Funktionen `pp.log` und `pp.http_get` einbinden;
//!   verlangt es mehr (z. B. WASI-Dateizugriff), wird es beim Laden abgewiesen.
//! * **Rechenzeit**: Treibstoff ([`FUEL`]) je Aufruf; ein Endlosschleifen-Plugin bricht ab (`E_PLUGIN_LIMIT`).
//! * **Speicher**: höchstens [`MEMORY_BYTES`].
//! * **Frische Instanz je Aufruf**: kein Zustand zwischen Aufrufen, ein Absturz betrifft nur diesen Aufruf.
//! * **Netz**: `pp.http_get` nur zu freigegebenen Hosts, nur HTTPS, höchstens [`MAX_HTTP_CALLS`] Anfragen und
//!   [`MAX_HTTP_BYTES`] je Aufruf; die Verbindung macht ein [`Fetcher`] des Aufrufers.
//!
//! Schnittstelle (ABI) Version 1, Exporte des Moduls: `memory`, `alloc(len: i32) -> i32`, `pp_api_version() -> i32`,
//! `pp_call(ptr: i32, len: i32) -> i64`. `pp_call` bekommt die Anfrage (JSON) und gibt Zeiger und Länge der Antwort (JSON)
//! als `(ptr << 32) | len` zurück. Importe (Modul `pp`): `log(ptr, len)`, `http_get(url_ptr, url_len) -> i64`
//! (Zeiger und Länge der Antwort im Speicher des Plugins, `-1` = nicht erlaubt, `-2` = Abruf fehlgeschlagen).

use crate::{PluginError, PluginResult, API_VERSION};
use std::sync::Arc;
use wasmtime::{Caller, Config, Engine, Linker, Module, Store, StoreLimits, StoreLimitsBuilder, Trap};

/// Treibstoff (ungefähr Anzahl Anweisungen) je Aufruf.
pub const FUEL: u64 = 300_000_000;
/// Höchster Speicher des Plugins [Byte].
pub const MEMORY_BYTES: usize = 32 * 1024 * 1024;
/// Grösste Anfrage an das Plugin [Byte].
pub const MAX_REQUEST_BYTES: usize = 64 * 1024;
/// Grösste Antwort des Plugins [Byte].
pub const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
/// Grösstes Modul [Byte].
pub const MAX_MODULE_BYTES: usize = 16 * 1024 * 1024;
/// Anfragen ins Netz je Aufruf.
pub const MAX_HTTP_CALLS: u32 = 3;
/// Grösste Antwort einer Netzanfrage [Byte].
pub const MAX_HTTP_BYTES: usize = 2 * 1024 * 1024;
/// Höchste Zahl Protokollzeilen je Aufruf.
pub const MAX_LOG_LINES: usize = 20;

/// Verbindung ins Netz für Plugins. Der Aufrufer setzt Zeitlimit, Grösse und Herkunft durch.
pub trait Fetcher: Send + Sync {
    /// Holt `url` (immer HTTPS, Host bereits geprüft) und gibt höchstens `max_bytes` zurück.
    fn get(&self, url: &str, max_bytes: usize) -> Result<Vec<u8>, String>;
}

/// Fetcher, der nie verbindet (kein Netz).
#[derive(Debug, Default, Clone, Copy)]
pub struct NoNetwork;

impl Fetcher for NoNetwork {
    fn get(&self, _url: &str, _max_bytes: usize) -> Result<Vec<u8>, String> {
        Err("kein Netz".into())
    }
}

struct HostState {
    limits: StoreLimits,
    hosts: Vec<String>,
    fetcher: Arc<dyn Fetcher>,
    http_calls: u32,
    log: Vec<String>,
}

/// Ergebnis eines Aufrufs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallOutput {
    /// Antwort des Plugins (JSON-Bytes).
    pub response: Vec<u8>,
    /// Zeilen, die das Plugin protokolliert hat.
    pub log: Vec<String>,
}

/// Geladenes Modul, bereit für Aufrufe.
pub struct Sandbox {
    engine: Engine,
    module: Module,
    hosts: Vec<String>,
    fetcher: Arc<dyn Fetcher>,
}

impl std::fmt::Debug for Sandbox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sandbox")
            .field("hosts", &self.hosts)
            .finish_non_exhaustive()
    }
}

fn module_err(what: &str, e: &wasmtime::Error) -> PluginError {
    PluginError::Module(format!("{what}: {e}"))
}

/// Hostname einer `https://`-Adresse, sonst `None` (Zugangsdaten in der Adresse, andere Protokolle und Zahlenadressen sind abgewiesen).
fn https_host(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.is_empty() || authority.contains('@') || authority.contains('\\') || !url.is_ascii() {
        return None;
    }
    let host = match authority.rsplit_once(':') {
        Some((h, port)) if !port.is_empty() && port.bytes().all(|c| c.is_ascii_digit()) => {
            if port != "443" {
                return None;
            }
            h
        }
        Some(_) => return None,
        None => authority,
    };
    Some(host.to_ascii_lowercase())
}

fn read_guest(caller: &mut Caller<'_, HostState>, ptr: i32, len: i32) -> Option<Vec<u8>> {
    let (ptr, len) = (usize::try_from(ptr).ok()?, usize::try_from(len).ok()?);
    let mem = caller.get_export("memory")?.into_memory()?;
    mem.data(&*caller).get(ptr..ptr.checked_add(len)?).map(<[u8]>::to_vec)
}

impl Sandbox {
    /// Übersetzt und prüft das Modul: Magic, Grösse, nur erlaubte Importe, Schnittstellenversion.
    /// `hosts` sind die freigegebenen Hosts für `pp.http_get`.
    pub fn new(wasm: &[u8], hosts: Vec<String>, fetcher: Arc<dyn Fetcher>) -> PluginResult<Self> {
        if wasm.len() > MAX_MODULE_BYTES {
            return Err(PluginError::Module("Das Modul ist grösser als 16 MB".into()));
        }
        if !wasm.starts_with(b"\0asm") {
            return Err(PluginError::Module("Das Modul ist keine WebAssembly-Binärdatei".into()));
        }
        let mut config = Config::new();
        config.consume_fuel(true);
        let engine = Engine::new(&config).map_err(|e| module_err("Laufzeit", &e))?;
        let module = Module::new(&engine, wasm).map_err(|e| module_err("Modul ungültig", &e))?;
        for import in module.imports() {
            let allowed = import.module() == "pp" && matches!(import.name(), "log" | "http_get");
            if !allowed {
                return Err(PluginError::Import(format!(
                    "Das Plugin verlangt «{}.{}»; die Sandbox bietet nur pp.log und pp.http_get (kein Dateizugriff, keine Systemaufrufe)",
                    import.module(),
                    import.name()
                )));
            }
        }
        let sandbox = Self {
            engine,
            module,
            hosts,
            fetcher,
        };
        sandbox.check_api()?;
        Ok(sandbox)
    }

    fn linker(&self) -> PluginResult<Linker<HostState>> {
        let mut linker = Linker::new(&self.engine);
        linker
            .func_wrap("pp", "log", |mut caller: Caller<'_, HostState>, ptr: i32, len: i32| {
                if len > 400 {
                    return;
                }
                if let Some(bytes) = read_guest(&mut caller, ptr, len) {
                    let state = caller.data_mut();
                    if state.log.len() < MAX_LOG_LINES {
                        let line: String = String::from_utf8_lossy(&bytes)
                            .chars()
                            .filter(|c| !c.is_control())
                            .collect();
                        state.log.push(line);
                    }
                }
            })
            .map_err(|e| module_err("Host-Funktion log", &e))?;
        linker
            .func_wrap(
                "pp",
                "http_get",
                |mut caller: Caller<'_, HostState>, ptr: i32, len: i32| -> wasmtime::Result<i64> {
                    let Some(url) = read_guest(&mut caller, ptr, len).and_then(|b| String::from_utf8(b).ok()) else {
                        return Ok(-2);
                    };
                    let allowed = https_host(&url).is_some_and(|h| caller.data().hosts.contains(&h));
                    if !allowed || caller.data().http_calls >= MAX_HTTP_CALLS {
                        return Ok(-1);
                    }
                    caller.data_mut().http_calls += 1;
                    let fetcher = Arc::clone(&caller.data().fetcher);
                    let Ok(body) = fetcher.get(&url, MAX_HTTP_BYTES) else {
                        return Ok(-2);
                    };
                    if body.len() > MAX_HTTP_BYTES {
                        return Ok(-2);
                    }
                    let alloc = caller
                        .get_export("alloc")
                        .and_then(wasmtime::Extern::into_func)
                        .ok_or_else(|| wasmtime::Error::msg("alloc fehlt"))?
                        .typed::<i32, i32>(&caller)?;
                    let out = alloc.call(&mut caller, i32::try_from(body.len())?)?;
                    let mem = caller
                        .get_export("memory")
                        .and_then(wasmtime::Extern::into_memory)
                        .ok_or_else(|| wasmtime::Error::msg("memory fehlt"))?;
                    mem.write(&mut caller, usize::try_from(out)?, &body)?;
                    Ok((i64::from(out) << 32) | i64::try_from(body.len())?)
                },
            )
            .map_err(|e| module_err("Host-Funktion http_get", &e))?;
        Ok(linker)
    }

    fn store(&self) -> PluginResult<Store<HostState>> {
        let mut store = Store::new(
            &self.engine,
            HostState {
                limits: StoreLimitsBuilder::new()
                    .memory_size(MEMORY_BYTES)
                    .instances(1)
                    .tables(4)
                    .table_elements(100_000)
                    .memories(1)
                    .build(),
                hosts: self.hosts.clone(),
                fetcher: Arc::clone(&self.fetcher),
                http_calls: 0,
                log: Vec::new(),
            },
        );
        store.limiter(|s| &mut s.limits);
        store.set_fuel(FUEL).map_err(|e| module_err("Treibstoff", &e))?;
        Ok(store)
    }

    fn map_trap(e: &wasmtime::Error) -> PluginError {
        if e.downcast_ref::<Trap>() == Some(&Trap::OutOfFuel) {
            PluginError::Limit("Das Plugin hat die erlaubte Rechenzeit überschritten und wurde abgebrochen".into())
        } else {
            PluginError::Trapped(format!("Das Plugin ist abgestürzt: {e}"))
        }
    }

    fn check_api(&self) -> PluginResult<()> {
        let mut store = self.store()?;
        let linker = self.linker()?;
        let instance = linker
            .instantiate(&mut store, &self.module)
            .map_err(|e| PluginError::Module(format!("Das Modul lässt sich nicht starten: {e}")))?;
        let version = instance
            .get_typed_func::<(), i32>(&mut store, "pp_api_version")
            .map_err(|_| PluginError::Api("Das Plugin exportiert pp_api_version nicht".into()))?
            .call(&mut store, ())
            .map_err(|e| Self::map_trap(&e))?;
        if u32::try_from(version).ok() != Some(API_VERSION) {
            return Err(PluginError::Api(format!(
                "Das Plugin spricht die Schnittstelle {version}, diese App bietet {API_VERSION}"
            )));
        }
        for name in ["memory", "alloc", "pp_call"] {
            if instance.get_export(&mut store, name).is_none() {
                return Err(PluginError::Api(format!("Das Plugin exportiert «{name}» nicht")));
            }
        }
        Ok(())
    }

    /// Ruft `pp_call` mit der Anfrage in einer frischen Instanz auf.
    pub fn call(&self, request: &[u8]) -> PluginResult<CallOutput> {
        if request.len() > MAX_REQUEST_BYTES {
            return Err(PluginError::Response("Die Anfrage an das Plugin ist zu gross".into()));
        }
        let mut store = self.store()?;
        let linker = self.linker()?;
        let instance = linker
            .instantiate(&mut store, &self.module)
            .map_err(|e| Self::map_instantiate(&e))?;
        let memory = instance
            .get_memory(&mut store, "memory")
            .ok_or_else(|| PluginError::Api("Das Plugin exportiert «memory» nicht".into()))?;
        let alloc = instance
            .get_typed_func::<i32, i32>(&mut store, "alloc")
            .map_err(|_| PluginError::Api("Das Plugin exportiert «alloc» nicht".into()))?;
        let pp_call = instance
            .get_typed_func::<(i32, i32), i64>(&mut store, "pp_call")
            .map_err(|_| PluginError::Api("Das Plugin exportiert «pp_call» nicht".into()))?;
        let len = i32::try_from(request.len()).map_err(|_| PluginError::Response("Anfrage zu gross".into()))?;
        let ptr = alloc.call(&mut store, len).map_err(|e| Self::map_trap(&e))?;
        let start =
            usize::try_from(ptr).map_err(|_| PluginError::Response("alloc gab eine ungültige Adresse".into()))?;
        memory
            .write(&mut store, start, request)
            .map_err(|_| PluginError::Response("alloc gab eine Adresse ausserhalb des Speichers".into()))?;
        let packed = pp_call.call(&mut store, (ptr, len)).map_err(|e| Self::map_trap(&e))?;
        let (out_ptr, out_len) = (((packed >> 32) & 0xffff_ffff) as usize, (packed & 0xffff_ffff) as usize);
        if out_len > MAX_RESPONSE_BYTES {
            return Err(PluginError::Response(
                "Die Antwort des Plugins ist grösser als 2 MB".into(),
            ));
        }
        let response = memory
            .data(&store)
            .get(out_ptr..out_ptr.saturating_add(out_len))
            .ok_or_else(|| PluginError::Response("Die Antwort des Plugins liegt ausserhalb seines Speichers".into()))?
            .to_vec();
        Ok(CallOutput {
            response,
            log: std::mem::take(&mut store.data_mut().log),
        })
    }

    fn map_instantiate(e: &wasmtime::Error) -> PluginError {
        if e.downcast_ref::<Trap>() == Some(&Trap::OutOfFuel) {
            Self::map_trap(e)
        } else {
            PluginError::Limit(format!(
                "Das Plugin lässt sich nicht starten (Speichergrenze 32 MB oder ungültiger Start): {e}"
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::https_host;

    #[test]
    fn only_plain_https_hosts_are_accepted() {
        assert_eq!(
            https_host("https://api.example.org/v1?x=1").as_deref(),
            Some("api.example.org")
        );
        assert_eq!(
            https_host("https://API.Example.org:443/").as_deref(),
            Some("api.example.org")
        );
        for bad in [
            "http://api.example.org/",
            "https://user:pw@api.example.org/",
            "https://api.example.org:8443/",
            "https://api.example.org@evil.org/",
            "ftp://api.example.org/",
            "https:///x",
            "https://api.example.org\\@evil.org/",
            "api.example.org",
        ] {
            assert_eq!(https_host(bad), None, "{bad}");
        }
    }
}
