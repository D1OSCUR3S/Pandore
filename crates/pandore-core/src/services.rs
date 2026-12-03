//! Platform services behind capabilities (Step 4, W1). The core owns the
//! policy (permission, scope, limits); a shell implements the trait with the
//! OS facility. A capability backed by a service is provided only when the
//! platform supplies that service.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::bus::{AddonEvent, AddonSender, HttpEvent, HttpFailure};

/// A service could not do what was asked. The detail goes to the developer
/// log only; the addon sees a platform error code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceError(pub String);

/// `clipboard.write`.
pub trait Clipboard: Send + Sync {
    fn write_text(&self, text: &str) -> Result<(), ServiceError>;
}

/// `storage.secret`. Keys are namespaced by addon id by the core.
pub trait SecretStore: Send + Sync {
    fn get(&self, addon: &str, key: &str) -> Result<Option<String>, ServiceError>;
    fn set(&self, addon: &str, key: &str, value: &str) -> Result<(), ServiceError>;
    /// `Ok(false)` when there was nothing to delete.
    fn delete(&self, addon: &str, key: &str) -> Result<bool, ServiceError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MetricKind {
    Cpu,
    Memory,
    Network,
    Disk,
    Processes,
}

impl MetricKind {
    pub fn parse(s: &str) -> Option<MetricKind> {
        Some(match s {
            "cpu" => MetricKind::Cpu,
            "memory" => MetricKind::Memory,
            "network" => MetricKind::Network,
            "disk" => MetricKind::Disk,
            "processes" => MetricKind::Processes,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct CpuSample {
    /// Load over every core, 0 to 1.
    pub load: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct UsedTotal {
    pub used: u64,
    pub total: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct NetworkSample {
    /// Bytes per second.
    pub rx: u64,
    pub tx: u64,
}

/// One running process the shell can read.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ProcessSample {
    pub name: String,
    /// Share of the whole processor since the previous sample, 0 to 1.
    pub cpu: f64,
    /// Bytes of memory the process uses.
    pub memory: u64,
    /// Its icon as a base64 PNG, when the shell has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

/// One sample, one field per requested kind (W11).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct MetricsSample {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpu: Option<CpuSample>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory: Option<UsedTotal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub network: Option<NetworkSample>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disk: Option<UsedTotal>,
    /// The processes using the most processor and the most memory.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub processes: Option<Vec<ProcessSample>>,
}

/// `system.metrics`. Called on the addon's thread: it must return quickly.
pub trait MetricsSource: Send + Sync {
    fn sample(&self, kinds: &[MetricKind]) -> Result<MetricsSample, ServiceError>;
}

/// A request the core has already checked against the scope and limits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: String,
    /// Always `https`, host in the granted scope.
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

/// `net.http`. `start` returns at once; the transport reports through the
/// sink from its own threads and stops when the sink is closed.
pub trait HttpTransport: Send + Sync {
    fn start(&self, request: HttpRequest, sink: HttpSink);
}

/// A native binary's code signature, as the platform reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Signature {
    /// No signature.
    None,
    /// Signed without an identity: integrity only.
    AdHoc,
    /// Signed with an identity, and the signature checks out.
    Valid,
    /// Signed, and the check fails: the file was changed after signing.
    Invalid,
}

impl Signature {
    /// Lower is worse. A change to a lower rank asks the user again.
    pub fn rank(self) -> u8 {
        match self {
            Signature::Invalid => 0,
            Signature::None => 1,
            Signature::AdHoc => 2,
            Signature::Valid => 3,
        }
    }
}

/// What the platform reads from a native binary before it runs. Every field
/// is reported, not proven: a Team ID names a signing account, not a person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BinaryInspection {
    pub signature: Signature,
    pub team_id: Option<String>,
    pub identifier: Option<String>,
    pub hardened_runtime: bool,
    /// The signature carries the OS sandbox entitlement. Whether the OS
    /// applies it when Pandore starts the binary is a separate question.
    pub app_sandbox: bool,
    /// The file carries the download quarantine attribute.
    pub download_quarantine: bool,
    /// Lowercase hex SHA-256 of the file.
    pub sha256: String,
    /// Lowercase hex SHA-256 over every file of the package (each relative
    /// path and its bytes, in path order), so a changed library, manifest or
    /// string file is seen too.
    pub package_sha256: String,
}

/// Reads a native binary (signature, attributes, hash) and hashes its
/// package. Never runs anything.
pub trait BinaryInspector: Send + Sync {
    fn inspect(
        &self,
        binary: &std::path::Path,
        package: &std::path::Path,
    ) -> Result<BinaryInspection, ServiceError>;
}

/// The services a platform supplies. `None` means not provided.
#[derive(Clone, Default)]
pub struct Services {
    pub clipboard: Option<Arc<dyn Clipboard>>,
    pub secrets: Option<Arc<dyn SecretStore>>,
    pub metrics: Option<Arc<dyn MetricsSource>>,
    pub http: Option<Arc<dyn HttpTransport>>,
    /// Native tier: without it, binaries are not inspected or pinned.
    pub inspector: Option<Arc<dyn BinaryInspector>>,
    /// Addon sources: without it, the store works from its cache only.
    pub fetcher: Option<Arc<dyn Fetcher>>,
}

/// Capabilities whose presence depends only on a service.
pub const SERVICE_BACKED: &[&str] = &[
    "clipboard.write",
    "storage.secret",
    "system.metrics",
    "net.http",
];

impl Services {
    fn has(&self, capability: &str) -> bool {
        match capability {
            "clipboard.write" => self.clipboard.is_some(),
            "storage.secret" => self.secrets.is_some(),
            "system.metrics" => self.metrics.is_some(),
            "net.http" => self.http.is_some(),
            _ => false,
        }
    }

    /// The shell's reported set, with service-backed capabilities replaced by
    /// what the services actually supply.
    pub fn adjust(&self, reported: &[String]) -> Vec<String> {
        let mut out: Vec<String> = reported
            .iter()
            .filter(|c| !SERVICE_BACKED.contains(&c.as_str()))
            .cloned()
            .collect();
        out.extend(
            SERVICE_BACKED
                .iter()
                .filter(|c| self.has(c))
                .map(|c| c.to_string()),
        );
        out
    }
}

/// Why a store download failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FetchFailure {
    /// No answer, a transport error, or the sink was dropped unanswered.
    Network,
    /// A final status outside 200 to 299.
    Status(u16),
    /// More bytes than the cap.
    TooLarge,
}

type FetchDone = Box<dyn FnOnce(Result<Vec<u8>, FetchFailure>) + Send>;

/// Where a [`Fetcher`] reports one download: raw bytes, capped. The result
/// reaches the core once, on `end`, `fail`, or when the sink is dropped
/// unanswered (reported as `Network`).
pub struct FetchSink {
    max_bytes: usize,
    buf: Mutex<Vec<u8>>,
    done: Mutex<Option<FetchDone>>,
}

impl FetchSink {
    pub fn new(
        max_bytes: usize,
        done: impl FnOnce(Result<Vec<u8>, FetchFailure>) + Send + 'static,
    ) -> FetchSink {
        FetchSink {
            max_bytes,
            buf: Mutex::new(Vec::new()),
            done: Mutex::new(Some(Box::new(done))),
        }
    }

    fn finish(&self, result: Result<Vec<u8>, FetchFailure>) {
        if let Some(done) = self.done.lock().unwrap().take() {
            done(result);
        }
    }

    pub fn is_closed(&self) -> bool {
        self.done.lock().unwrap().is_none()
    }

    /// Body bytes, any split. Returns `false` once closed or over the cap;
    /// the fetcher should then stop.
    pub fn chunk(&self, data: &[u8]) -> bool {
        if self.is_closed() {
            return false;
        }
        let over = {
            let mut buf = self.buf.lock().unwrap();
            if buf.len() + data.len() > self.max_bytes {
                true
            } else {
                buf.extend_from_slice(data);
                false
            }
        };
        if over {
            self.finish(Err(FetchFailure::TooLarge));
            return false;
        }
        true
    }

    /// The body is complete; `status` is the final HTTP status, after redirects.
    pub fn end(&self, status: u16) {
        let body = std::mem::take(&mut *self.buf.lock().unwrap());
        self.finish(if (200..300).contains(&status) {
            Ok(body)
        } else {
            Err(FetchFailure::Status(status))
        });
    }

    pub fn fail(&self) {
        self.finish(Err(FetchFailure::Network));
    }
}

impl Drop for FetchSink {
    fn drop(&mut self) {
        self.finish(Err(FetchFailure::Network));
    }
}

/// Downloads for the addon store: an index or a package, as bytes. Unlike
/// `net.http`, the transport follows redirects to `https` addresses (release
/// assets redirect to another host). `fetch` returns at once.
pub trait Fetcher: Send + Sync {
    fn fetch(&self, url: &str, sink: FetchSink);
}

/// Limits on one HTTP response, from the host limits.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ResponseLimits {
    pub max_bytes: usize,
    pub max_chunk_bytes: usize,
}

#[derive(Debug, Default)]
pub(crate) struct HttpShared {
    pub closed: AtomicBool,
    bytes: AtomicUsize,
    /// The start of a UTF-8 character split across two chunks.
    pending: Mutex<Vec<u8>>,
}

/// Where a transport reports one response. Every method returns `false` once
/// the request is closed (finished, cancelled, timed out, over a limit or the
/// addon stopped); the transport should then stop.
pub struct HttpSink {
    request: u32,
    sender: AddonSender,
    shared: Arc<HttpShared>,
    limits: ResponseLimits,
}

impl HttpSink {
    pub(crate) fn new(
        request: u32,
        sender: AddonSender,
        shared: Arc<HttpShared>,
        limits: ResponseLimits,
    ) -> HttpSink {
        HttpSink {
            request,
            sender,
            shared,
            limits,
        }
    }

    pub fn is_closed(&self) -> bool {
        self.shared.closed.load(Ordering::SeqCst)
    }

    fn send(&self, event: HttpEvent) -> bool {
        if self.is_closed() {
            return false;
        }
        if event.is_final() {
            self.shared.closed.store(true, Ordering::SeqCst);
        }
        let ok = self.sender.send_reliable(AddonEvent::Http(event)).is_ok();
        if !ok {
            self.shared.closed.store(true, Ordering::SeqCst);
        }
        ok && !self.is_closed()
    }

    pub fn head(&self, status: u16, headers: Vec<(String, String)>) -> bool {
        self.send(HttpEvent::Head {
            request: self.request,
            status,
            headers,
        })
    }

    /// Body bytes, any split, sent on as chunks no larger than the chunk limit.
    /// Bytes that are not UTF-8 end the request with `not-text`.
    pub fn chunk(&self, data: &[u8]) -> bool {
        let total = self.shared.bytes.fetch_add(data.len(), Ordering::SeqCst) + data.len();
        if total > self.limits.max_bytes {
            self.error(HttpFailure::TooLarge);
            return false;
        }
        let text = {
            let mut pending = self.shared.pending.lock().unwrap();
            pending.extend_from_slice(data);
            let valid = match std::str::from_utf8(&pending) {
                Ok(_) => pending.len(),
                Err(e) if e.error_len().is_none() => e.valid_up_to(),
                Err(_) => {
                    drop(pending);
                    self.error(HttpFailure::NotText);
                    return false;
                }
            };
            let tail = pending.split_off(valid);
            let head = std::mem::replace(&mut *pending, tail);
            String::from_utf8(head).expect("checked above")
        };
        let mut rest = text.as_str();
        while !rest.is_empty() {
            let mut cut = rest.len().min(self.limits.max_chunk_bytes.max(4));
            while !rest.is_char_boundary(cut) {
                cut -= 1;
            }
            let (part, tail) = rest.split_at(cut);
            if !self.send(HttpEvent::Chunk {
                request: self.request,
                data: part.to_string(),
            }) {
                return false;
            }
            rest = tail;
        }
        true
    }

    pub fn end(&self) {
        if !self.shared.pending.lock().unwrap().is_empty() {
            return self.error(HttpFailure::NotText);
        }
        self.send(HttpEvent::End {
            request: self.request,
        });
    }

    pub fn error(&self, reason: HttpFailure) {
        self.send(HttpEvent::Error {
            request: self.request,
            reason,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bus::{Received, addon_queue};

    fn sink(max_bytes: usize, chunk: usize) -> (HttpSink, crate::bus::AddonReceiver) {
        let (tx, rx) = addon_queue(64);
        let limits = ResponseLimits {
            max_bytes,
            max_chunk_bytes: chunk,
        };
        (HttpSink::new(7, tx, Arc::default(), limits), rx)
    }

    fn drain(rx: &crate::bus::AddonReceiver) -> Vec<HttpEvent> {
        let mut out = Vec::new();
        while let Received::Event(AddonEvent::Http(e)) =
            rx.recv_timeout(std::time::Duration::from_millis(1))
        {
            out.push(e);
        }
        out
    }

    #[test]
    fn chunks_split_on_limits_and_keep_split_characters_whole() {
        let (s, rx) = sink(100, 4);
        assert!(s.head(200, vec![]));
        let bytes = "abcdé".as_bytes();
        assert!(s.chunk(&bytes[..5]));
        assert!(s.chunk(&bytes[5..]));
        s.end();
        let data: Vec<String> = drain(&rx)
            .into_iter()
            .filter_map(|e| match e {
                HttpEvent::Chunk { data, .. } => Some(data),
                _ => None,
            })
            .collect();
        assert_eq!(data.concat(), "abcdé");
        assert!(data.iter().all(|d| d.len() <= 4));
        assert!(s.is_closed());
        assert!(!s.chunk(b"x"), "nothing after the end");
    }

    #[test]
    fn over_the_size_limit_or_not_text_ends_with_an_error() {
        let (s, rx) = sink(3, 16);
        assert!(!s.chunk(b"abcd"));
        assert_eq!(
            drain(&rx),
            vec![HttpEvent::Error {
                request: 7,
                reason: HttpFailure::TooLarge
            }]
        );
        let (s, rx) = sink(100, 16);
        assert!(!s.chunk(&[0xff, 0xfe]));
        assert_eq!(
            drain(&rx),
            vec![HttpEvent::Error {
                request: 7,
                reason: HttpFailure::NotText
            }]
        );
    }

    #[test]
    fn service_backed_capabilities_follow_the_services() {
        struct Clip;
        impl Clipboard for Clip {
            fn write_text(&self, _: &str) -> Result<(), ServiceError> {
                Ok(())
            }
        }
        let reported = vec!["ui.text-input".to_string(), "net.http".to_string()];
        let none = Services::default().adjust(&reported);
        assert_eq!(none, vec!["ui.text-input".to_string()]);
        let some = Services {
            clipboard: Some(Arc::new(Clip)),
            ..Services::default()
        }
        .adjust(&reported);
        assert_eq!(
            some,
            vec!["ui.text-input".to_string(), "clipboard.write".to_string()]
        );
    }
}
