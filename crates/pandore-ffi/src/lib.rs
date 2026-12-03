//! C ABI between the Pandore core and the macOS shell (header:
//! `include/pandore.h`). Unstable 0.x ABI.
//!
//! One generic message channel: `ShellMessage` goes out as JSON through the
//! `deliver` callback on the core thread, `ShellInput` comes in as JSON
//! through `pandore_send`. Services are C callbacks that run on addon or
//! service threads. Rules from docs/DECISIONS.md, "Rust to Swift bridge": no
//! panic crosses, the receiver copies borrowed bytes, `pandore_free` joins.

use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use pandore_core::bus::{HttpFailure, ShellInput, ShellMessage};
use pandore_core::capabilities::{Arch, Os};
use pandore_core::services::{BinaryInspection, BinaryInspector};
use pandore_core::services::{
    Clipboard, CpuSample, FetchSink, Fetcher, HttpRequest, HttpSink, HttpTransport, MetricKind,
    MetricsSample, MetricsSource, NetworkSample, ProcessSample, SecretStore, ServiceError,
    Services, UsedTotal,
};
use pandore_core::{Core, Platform, Settings};
use pandore_native::{NativeRuntime, NativeSettings};
use pandore_wasm::{WasmRuntime, WasmSettings};
use serde::Deserialize;

pub const PANDORE_OK: i32 = 0;
pub const PANDORE_ERR_NULL: i32 = -1;
pub const PANDORE_ERR_INPUT: i32 = -2;
pub const PANDORE_ERR_PANIC: i32 = -3;

const METRIC_CPU: u32 = 1;
const METRIC_MEMORY: u32 = 2;
const METRIC_NETWORK: u32 = 4;
const METRIC_DISK: u32 = 8;
const METRIC_PROCESSES: u32 = 16;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PandoreMetrics {
    pub has_cpu: bool,
    pub cpu_load: f64,
    pub has_memory: bool,
    pub memory_used: u64,
    pub memory_total: u64,
    pub has_network: bool,
    pub network_rx: u64,
    pub network_tx: u64,
    pub has_disk: bool,
    pub disk_used: u64,
    pub disk_total: u64,
}

/// A buffer a callback fills with `pandore_buf_set`.
pub struct PandoreBuf(Option<Vec<u8>>);

/// One HTTP response, owned by the shell until `pandore_http_sink_free`.
pub struct PandoreHttpSink(HttpSink);

/// One store download, owned by the shell until `pandore_fetch_sink_free`.
pub struct PandoreFetchSink(FetchSink);

type Deliver = extern "C" fn(*mut c_void, *const u8, usize);
type ClipboardWrite = extern "C" fn(*mut c_void, *const u8, usize) -> bool;
type SecretGet =
    extern "C" fn(*mut c_void, *const u8, usize, *const u8, usize, *mut PandoreBuf) -> i32;
type SecretSet =
    extern "C" fn(*mut c_void, *const u8, usize, *const u8, usize, *const u8, usize) -> bool;
type SecretDelete = extern "C" fn(*mut c_void, *const u8, usize, *const u8, usize) -> i32;
type MetricsSampleFn = extern "C" fn(*mut c_void, u32, *mut PandoreMetrics) -> bool;
type MetricsProcessesFn = extern "C" fn(*mut c_void, *mut PandoreBuf) -> bool;
type HttpStart = extern "C" fn(*mut c_void, *const u8, usize, *mut PandoreHttpSink);
type InspectBinary = extern "C" fn(*mut c_void, *const u8, usize, *mut PandoreBuf) -> bool;
type FetchStart = extern "C" fn(*mut c_void, *const u8, usize, *mut PandoreFetchSink);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PandoreCallbacks {
    pub ctx: *mut c_void,
    pub deliver: Option<Deliver>,
    pub clipboard_write: Option<ClipboardWrite>,
    pub secret_get: Option<SecretGet>,
    pub secret_set: Option<SecretSet>,
    pub secret_delete: Option<SecretDelete>,
    pub metrics_sample: Option<MetricsSampleFn>,
    pub http_start: Option<HttpStart>,
    /// Native tier: reads a binary's signature, attributes and SHA-256.
    pub inspect_binary: Option<InspectBinary>,
    /// Addon sources: GET as bytes, following redirects to https only.
    pub fetch_start: Option<FetchStart>,
    /// `system.metrics` kind `processes`: a JSON list of processes.
    pub metrics_processes: Option<MetricsProcessesFn>,
}

/// The callbacks with a context the shell promises is usable from any thread
/// until `pandore_free` returns (header contract).
#[derive(Clone, Copy)]
struct Shell(PandoreCallbacks);
// SAFETY: the header requires `ctx` and every callback to be thread-safe.
unsafe impl Send for Shell {}
unsafe impl Sync for Shell {}

#[derive(Deserialize)]
struct Config {
    data_dir: PathBuf,
    bundled_dir: Option<PathBuf>,
    user_locales: Vec<String>,
    os: Os,
    arch: Arch,
    provided: Vec<String>,
}

struct FfiPlatform {
    config: Config,
    shell: Shell,
    deliver: Deliver,
}

impl Platform for FfiPlatform {
    fn data_dir(&self) -> PathBuf {
        self.config.data_dir.clone()
    }
    fn bundled_dir(&self) -> Option<PathBuf> {
        self.config.bundled_dir.clone()
    }
    fn user_locales(&self) -> Vec<String> {
        self.config.user_locales.clone()
    }
    fn local_target(&self) -> (Os, Arch) {
        (self.config.os, self.config.arch)
    }
    fn provided_capabilities(&self) -> Vec<String> {
        self.config.provided.clone()
    }
    fn now_unix_secs(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    }
    fn deliver(&self, message: ShellMessage) {
        match serde_json::to_vec(&message) {
            Ok(json) => (self.deliver)(self.shell.0.ctx, json.as_ptr(), json.len()),
            Err(e) => eprintln!("pandore-ffi: cannot encode a message: {e}"),
        }
    }
    fn services(&self) -> Services {
        let s = self.shell;
        let cb = s.0;
        Services {
            clipboard: cb
                .clipboard_write
                .map(|f| Arc::new(FfiClipboard(s, f)) as Arc<dyn Clipboard>),
            secrets: match (cb.secret_get, cb.secret_set, cb.secret_delete) {
                (Some(g), Some(st), Some(d)) => Some(Arc::new(FfiSecrets(s, g, st, d))),
                _ => None,
            },
            metrics: cb.metrics_sample.map(|f| {
                Arc::new(FfiMetrics(s, f, cb.metrics_processes)) as Arc<dyn MetricsSource>
            }),
            http: cb
                .http_start
                .map(|f| Arc::new(FfiHttp(s, f)) as Arc<dyn HttpTransport>),
            inspector: cb
                .inspect_binary
                .map(|f| Arc::new(FfiInspector(s, f)) as Arc<dyn BinaryInspector>),
            fetcher: cb
                .fetch_start
                .map(|f| Arc::new(FfiFetch(s, f)) as Arc<dyn Fetcher>),
        }
    }
}

fn failed(what: &str) -> ServiceError {
    ServiceError(format!("shell {what} failed"))
}

struct FfiInspector(Shell, InspectBinary);
impl BinaryInspector for FfiInspector {
    fn inspect(
        &self,
        binary: &std::path::Path,
        package: &std::path::Path,
    ) -> Result<BinaryInspection, ServiceError> {
        let request = serde_json::json!({"binary": binary, "package": package}).to_string();
        let mut out = PandoreBuf(None);
        if !(self.1)(self.0.0.ctx, request.as_ptr(), request.len(), &mut out) {
            return Err(failed("binary inspection"));
        }
        serde_json::from_slice(&out.0.unwrap_or_default())
            .map_err(|e| ServiceError(format!("binary inspection: {e}")))
    }
}

struct FfiClipboard(Shell, ClipboardWrite);
impl Clipboard for FfiClipboard {
    fn write_text(&self, text: &str) -> Result<(), ServiceError> {
        (self.1)(self.0.0.ctx, text.as_ptr(), text.len())
            .then_some(())
            .ok_or_else(|| failed("clipboard"))
    }
}

struct FfiSecrets(Shell, SecretGet, SecretSet, SecretDelete);
impl SecretStore for FfiSecrets {
    fn get(&self, addon: &str, key: &str) -> Result<Option<String>, ServiceError> {
        let mut out = PandoreBuf(None);
        let ctx = self.0.0.ctx;
        match (self.1)(
            ctx,
            addon.as_ptr(),
            addon.len(),
            key.as_ptr(),
            key.len(),
            &mut out,
        ) {
            1 => {
                let bytes = out.0.unwrap_or_default();
                String::from_utf8(bytes)
                    .map(Some)
                    .map_err(|_| failed("secret value"))
            }
            0 => Ok(None),
            _ => Err(failed("secret get")),
        }
    }
    fn set(&self, addon: &str, key: &str, value: &str) -> Result<(), ServiceError> {
        let ctx = self.0.0.ctx;
        (self.2)(
            ctx,
            addon.as_ptr(),
            addon.len(),
            key.as_ptr(),
            key.len(),
            value.as_ptr(),
            value.len(),
        )
        .then_some(())
        .ok_or_else(|| failed("secret set"))
    }
    fn delete(&self, addon: &str, key: &str) -> Result<bool, ServiceError> {
        let ctx = self.0.0.ctx;
        match (self.3)(ctx, addon.as_ptr(), addon.len(), key.as_ptr(), key.len()) {
            1 => Ok(true),
            0 => Ok(false),
            _ => Err(failed("secret delete")),
        }
    }
}

struct FfiMetrics(Shell, MetricsSampleFn, Option<MetricsProcessesFn>);
impl MetricsSource for FfiMetrics {
    fn sample(&self, kinds: &[MetricKind]) -> Result<MetricsSample, ServiceError> {
        let mask = kinds.iter().fold(0, |m, k| {
            m | match k {
                MetricKind::Cpu => METRIC_CPU,
                MetricKind::Memory => METRIC_MEMORY,
                MetricKind::Network => METRIC_NETWORK,
                MetricKind::Disk => METRIC_DISK,
                MetricKind::Processes => METRIC_PROCESSES,
            }
        });
        let mut out = PandoreMetrics::default();
        if !(self.1)(self.0.0.ctx, mask, &mut out) {
            return Err(failed("metrics"));
        }
        let mut sample = MetricsSample::default();
        for k in kinds {
            let filled = match k {
                MetricKind::Cpu => out.has_cpu.then(|| {
                    sample.cpu = Some(CpuSample {
                        load: out.cpu_load.clamp(0.0, 1.0),
                    })
                }),
                MetricKind::Memory => out.has_memory.then(|| {
                    sample.memory = Some(UsedTotal {
                        used: out.memory_used,
                        total: out.memory_total,
                    })
                }),
                MetricKind::Network => out.has_network.then(|| {
                    sample.network = Some(NetworkSample {
                        rx: out.network_rx,
                        tx: out.network_tx,
                    })
                }),
                MetricKind::Disk => out.has_disk.then(|| {
                    sample.disk = Some(UsedTotal {
                        used: out.disk_used,
                        total: out.disk_total,
                    })
                }),
                MetricKind::Processes => self.processes().map(|p| sample.processes = Some(p)),
            };
            // A kind the shell cannot read is an error, not a silent gap.
            filled.ok_or_else(|| ServiceError(format!("metric kind {k:?} not available")))?;
        }
        Ok(sample)
    }
}

impl FfiMetrics {
    /// The shell's JSON list, or `None` when it has no such callback, fails
    /// or writes something else.
    fn processes(&self) -> Option<Vec<ProcessSample>> {
        let f = self.2?;
        let mut buf = PandoreBuf(None);
        if !f(self.0.0.ctx, &mut buf) {
            return None;
        }
        let mut list: Vec<ProcessSample> = serde_json::from_slice(&buf.0?).ok()?;
        for p in &mut list {
            p.cpu = if p.cpu.is_finite() {
                p.cpu.clamp(0.0, 1.0)
            } else {
                0.0
            };
        }
        Some(list)
    }
}

struct FfiHttp(Shell, HttpStart);
impl HttpTransport for FfiHttp {
    fn start(&self, request: HttpRequest, sink: HttpSink) {
        let json = serde_json::json!({
            "method": request.method,
            "url": request.url,
            "headers": request.headers,
            "body": request.body,
        })
        .to_string();
        let sink = Box::into_raw(Box::new(PandoreHttpSink(sink)));
        (self.1)(self.0.0.ctx, json.as_ptr(), json.len(), sink);
    }
}

struct FfiFetch(Shell, FetchStart);
impl Fetcher for FfiFetch {
    fn fetch(&self, url: &str, sink: FetchSink) {
        let sink = Box::into_raw(Box::new(PandoreFetchSink(sink)));
        (self.1)(self.0.0.ctx, url.as_ptr(), url.len(), sink);
    }
}

/// The running core behind a handle.
pub struct PandoreHandle(Core);

fn guard<T>(fallback: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(fallback)
}

/// # Safety
/// `ptr` is null with `len` 0, or valid for `len` bytes.
unsafe fn bytes<'a>(ptr: *const u8, len: usize) -> Option<&'a [u8]> {
    if ptr.is_null() {
        return (len == 0).then_some(&[]);
    }
    // SAFETY: the caller guarantees `len` readable bytes.
    Some(unsafe { std::slice::from_raw_parts(ptr, len) })
}

/// # Safety
/// `config` is valid for `len` bytes; `callbacks` points to a valid struct.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pandore_start(
    config: *const u8,
    len: usize,
    callbacks: *const PandoreCallbacks,
) -> *mut PandoreHandle {
    guard(std::ptr::null_mut(), || {
        // SAFETY: per the function contract.
        let (Some(config), Some(cb)) =
            (unsafe { bytes(config, len) }, unsafe { callbacks.as_ref() })
        else {
            return std::ptr::null_mut();
        };
        let Some(deliver) = cb.deliver else {
            return std::ptr::null_mut();
        };
        let config: Config = match serde_json::from_slice(config) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("pandore-ffi: bad config: {e}");
                return std::ptr::null_mut();
            }
        };
        let platform = Arc::new(FfiPlatform {
            config,
            shell: Shell(*cb),
            deliver,
        });
        let (os, arch) = (platform.config.os, platform.config.arch);
        let runtimes: Vec<Box<dyn pandore_core::runtime::AddonRuntime>> = vec![
            Box::new(WasmRuntime::new(WasmSettings::default())),
            Box::new(NativeRuntime::new(NativeSettings::default(), os, arch)),
        ];
        match Core::start(platform, runtimes, Settings::default()) {
            Ok(core) => Box::into_raw(Box::new(PandoreHandle(core))),
            Err(e) => {
                eprintln!("pandore-ffi: cannot start the core: {e}");
                std::ptr::null_mut()
            }
        }
    })
}

/// # Safety
/// `handle` comes from `pandore_start` and was not freed; `input` is valid for
/// `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pandore_send(
    handle: *mut PandoreHandle,
    input: *const u8,
    len: usize,
) -> i32 {
    guard(PANDORE_ERR_PANIC, || {
        // SAFETY: per the function contract.
        let (Some(h), Some(input)) = (unsafe { handle.as_ref() }, unsafe { bytes(input, len) })
        else {
            return PANDORE_ERR_NULL;
        };
        match serde_json::from_slice::<ShellInput>(input) {
            Ok(input) => {
                h.0.send(input);
                PANDORE_OK
            }
            Err(e) => {
                eprintln!("pandore-ffi: bad input: {e}");
                PANDORE_ERR_INPUT
            }
        }
    })
}

/// # Safety
/// `handle` comes from `pandore_start` and is freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pandore_free(handle: *mut PandoreHandle) {
    guard((), || {
        if !handle.is_null() {
            // SAFETY: per the function contract; dropping joins every thread.
            unsafe { Box::from_raw(handle) }.0.shutdown();
        }
    })
}

/// # Safety
/// `buf` is the buffer given to a callback, during that call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pandore_buf_set(buf: *mut PandoreBuf, data: *const u8, len: usize) {
    guard((), || {
        // SAFETY: per the function contract.
        if let (Some(buf), Some(data)) = (unsafe { buf.as_mut() }, unsafe { bytes(data, len) }) {
            buf.0 = Some(data.to_vec());
        }
    })
}

/// # Safety
/// `sink` was given to `http_start` and not freed.
unsafe fn sink<'a>(sink: *const PandoreHttpSink) -> Option<&'a HttpSink> {
    // SAFETY: per the caller's contract.
    unsafe { sink.as_ref() }.map(|s| &s.0)
}

/// # Safety
/// See `sink`; `headers` is valid for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pandore_http_head(
    s: *mut PandoreHttpSink,
    status: u16,
    headers: *const u8,
    len: usize,
) -> bool {
    guard(false, || {
        // SAFETY: per the function contract.
        let (Some(s), Some(h)) = (unsafe { sink(s) }, unsafe { bytes(headers, len) }) else {
            return false;
        };
        let headers: Vec<(String, String)> = serde_json::from_slice(h).unwrap_or_default();
        s.head(status, headers)
    })
}

/// # Safety
/// See `sink`; `data` is valid for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pandore_http_chunk(
    s: *mut PandoreHttpSink,
    data: *const u8,
    len: usize,
) -> bool {
    guard(false, || {
        // SAFETY: per the function contract.
        match (unsafe { sink(s) }, unsafe { bytes(data, len) }) {
            (Some(s), Some(d)) => s.chunk(d),
            _ => false,
        }
    })
}

/// # Safety
/// See `sink`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pandore_http_end(s: *mut PandoreHttpSink) {
    // SAFETY: per the function contract.
    guard((), || {
        unsafe { sink(s) }.into_iter().for_each(HttpSink::end)
    })
}

/// # Safety
/// See `sink`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pandore_http_error(s: *mut PandoreHttpSink, reason: i32) {
    let reason = if reason == 1 {
        HttpFailure::Timeout
    } else {
        HttpFailure::Network
    };
    // SAFETY: per the function contract.
    guard((), || {
        unsafe { sink(s) }.into_iter().for_each(|s| s.error(reason))
    })
}

/// # Safety
/// See `sink`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pandore_http_is_closed(s: *const PandoreHttpSink) -> bool {
    // SAFETY: per the function contract.
    guard(true, || unsafe { sink(s) }.is_none_or(HttpSink::is_closed))
}

/// # Safety
/// `s` was given to `http_start`; freed once, not used after.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pandore_http_sink_free(s: *mut PandoreHttpSink) {
    guard((), || {
        if !s.is_null() {
            // SAFETY: per the function contract.
            drop(unsafe { Box::from_raw(s) });
        }
    })
}

/// # Safety
/// `sink` was given to `fetch_start` and not freed.
unsafe fn fetch_sink<'a>(sink: *const PandoreFetchSink) -> Option<&'a FetchSink> {
    // SAFETY: per the caller's contract.
    unsafe { sink.as_ref() }.map(|s| &s.0)
}

/// # Safety
/// See `fetch_sink`; `data` is valid for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pandore_fetch_chunk(
    s: *mut PandoreFetchSink,
    data: *const u8,
    len: usize,
) -> bool {
    guard(false, || {
        // SAFETY: per the function contract.
        match (unsafe { fetch_sink(s) }, unsafe { bytes(data, len) }) {
            (Some(s), Some(d)) => s.chunk(d),
            _ => false,
        }
    })
}

/// # Safety
/// See `fetch_sink`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pandore_fetch_end(s: *mut PandoreFetchSink, status: u16) {
    // SAFETY: per the function contract.
    guard((), || {
        unsafe { fetch_sink(s) }
            .into_iter()
            .for_each(|s| s.end(status))
    })
}

/// # Safety
/// See `fetch_sink`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pandore_fetch_error(s: *mut PandoreFetchSink) {
    // SAFETY: per the function contract.
    guard((), || {
        unsafe { fetch_sink(s) }
            .into_iter()
            .for_each(FetchSink::fail)
    })
}

/// # Safety
/// `s` was given to `fetch_start`; freed once, not used after.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pandore_fetch_sink_free(s: *mut PandoreFetchSink) {
    guard((), || {
        if !s.is_null() {
            // SAFETY: per the function contract.
            drop(unsafe { Box::from_raw(s) });
        }
    })
}
