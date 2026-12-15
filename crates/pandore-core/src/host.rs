//! What an addon may ask of the host, for every tier: the capability check,
//! the rate limit, argument limits, timers and open HTTP requests. A tier only
//! moves bytes in and out; every rule is here.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::bus::{AddonEvent, HttpEvent, HttpFailure, WidgetEventKind};
use crate::capabilities::CallRefused;
use crate::runtime::AddonContext;
use crate::services::{HttpRequest, HttpShared, HttpSink, MetricKind, ResponseLimits};

/// Limits on host calls, host settings. Defaults: docs/DECISIONS.md, "WASM
/// tier from Step 4".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostLimits {
    /// Host calls per second per addon (token bucket of the same size).
    pub calls_per_second: u32,
    pub max_timers: usize,
    pub min_timer_interval: Duration,
    pub clipboard_max_bytes: usize,
    pub terminal_max_bytes: usize,
    pub terminals_max: usize,
    pub secret_key_max_bytes: usize,
    pub secret_value_max_bytes: usize,
    pub http_max_open: usize,
    pub http_max_headers: usize,
    pub http_max_request_bytes: usize,
    pub http_max_response_bytes: usize,
    pub http_max_chunk_bytes: usize,
    pub http_timeout: Duration,
}

impl HostLimits {
    pub const DEFAULT: HostLimits = HostLimits {
        calls_per_second: 200,
        max_timers: 4,
        min_timer_interval: Duration::from_millis(250),
        clipboard_max_bytes: 1024 * 1024,
        terminal_max_bytes: 64 * 1024,
        terminals_max: 8,
        secret_key_max_bytes: 128,
        secret_value_max_bytes: 4 * 1024,
        http_max_open: 2,
        http_max_headers: 32,
        http_max_request_bytes: 64 * 1024,
        http_max_response_bytes: 4 * 1024 * 1024,
        http_max_chunk_bytes: 16 * 1024,
        http_timeout: Duration::from_secs(60),
    };
}

/// How long a `transient_show` stays, in milliseconds.
pub const TRANSIENT_MIN_MS: i32 = 500;
pub const TRANSIENT_MAX_MS: i32 = 5000;

impl Default for HostLimits {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Why a host call returned no result. A refused call is never a failure of
/// the addon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallError {
    NotFound,
    /// Not declared, or declared and not granted.
    NotGranted,
    NotProvided,
    /// Bad pointer or text that is not UTF-8 (raised by the tier).
    BadInput,
    Storage,
    RateLimited,
    /// Bad JSON, a value over a limit, an interval too short, outside scope.
    Invalid,
    /// Only allowed while handling a user action (W5).
    NeedsUserAction,
    /// Too many open timers or requests.
    Busy,
    /// The platform service failed.
    Platform,
}

impl From<CallRefused> for CallError {
    fn from(r: CallRefused) -> Self {
        match r {
            CallRefused::NotDeclared | CallRefused::NotGranted => CallError::NotGranted,
            CallRefused::NotProvided => CallError::NotProvided,
        }
    }
}

struct Timer {
    interval: Duration,
    next: Instant,
    repeat: bool,
}

struct OpenRequest {
    /// `None` once the timeout fired: the request stays open until the addon
    /// has received its final event.
    deadline: Option<Instant>,
    shared: Arc<HttpShared>,
}

/// The host side of one running addon. Owned by the instance thread.
pub struct AddonHost {
    cx: AddonContext,
    tokens: f64,
    refilled: Instant,
    in_press: bool,
    /// `terminal` nodes written to and not closed.
    terminals: std::collections::BTreeSet<String>,
    timers: BTreeMap<u32, Timer>,
    http: BTreeMap<u32, OpenRequest>,
    next_request: u32,
}

impl Drop for AddonHost {
    fn drop(&mut self) {
        for r in self.http.values() {
            r.shared.closed.store(true, Ordering::SeqCst);
        }
    }
}

const HTTP_METHODS: &[&str] = &["GET", "POST", "PUT", "PATCH", "DELETE"];
/// Longest `terminal` node id the terminal calls accept.
const MAX_NODE_ID: usize = 64;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestJson {
    method: String,
    url: String,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    #[serde(default)]
    body: String,
}

impl AddonHost {
    pub fn new(cx: AddonContext) -> AddonHost {
        AddonHost {
            tokens: f64::from(cx.limits.calls_per_second),
            refilled: Instant::now(),
            in_press: false,
            terminals: std::collections::BTreeSet::new(),
            timers: BTreeMap::new(),
            http: BTreeMap::new(),
            next_request: 1,
            cx,
        }
    }

    pub fn context(&self) -> &AddonContext {
        &self.cx
    }

    /// Called before each event reaches the addon. `false` means drop it (an
    /// HTTP event of a request that is no longer open).
    pub fn accept(&mut self, event: &AddonEvent) -> bool {
        self.in_press = matches!(event, AddonEvent::Widget(w) if w.kind == WidgetEventKind::Press);
        match event {
            AddonEvent::GrantsChanged(g) => {
                self.cx.grants = g.clone();
                true
            }
            AddonEvent::Http(e) => {
                if !self.http.contains_key(&e.request()) {
                    return false;
                }
                if e.is_final() {
                    self.http.remove(&e.request());
                }
                true
            }
            _ => true,
        }
    }

    /// The earliest timer or request deadline.
    pub fn next_deadline(&self) -> Option<Instant> {
        let timers = self.timers.values().map(|t| t.next);
        let requests = self.http.values().filter_map(|r| r.deadline);
        timers.chain(requests).min()
    }

    /// Events due at `now`: timers that fired (late ticks coalesce into one)
    /// and requests that timed out.
    pub fn due(&mut self, now: Instant) -> Vec<AddonEvent> {
        let mut out = Vec::new();
        let mut done = Vec::new();
        for (id, t) in &mut self.timers {
            if t.next <= now {
                out.push(AddonEvent::Timer(*id));
                if t.repeat {
                    t.next = now + t.interval;
                } else {
                    done.push(*id);
                }
            }
        }
        for id in done {
            self.timers.remove(&id);
        }
        for (id, r) in &mut self.http {
            if r.deadline.is_some_and(|d| d <= now) {
                r.deadline = None;
                r.shared.closed.store(true, Ordering::SeqCst);
                out.push(AddonEvent::Http(HttpEvent::Error {
                    request: *id,
                    reason: HttpFailure::Timeout,
                }));
            }
        }
        out
    }

    /// Takes one token, or refuses with `RateLimited`.
    pub fn charge(&mut self) -> Result<(), CallError> {
        let rate = f64::from(self.cx.limits.calls_per_second);
        let now = Instant::now();
        let elapsed = now.duration_since(self.refilled).as_secs_f64();
        self.refilled = now;
        self.tokens = (self.tokens + elapsed * rate).min(rate);
        if self.tokens < 1.0 {
            return Err(CallError::RateLimited);
        }
        self.tokens -= 1.0;
        Ok(())
    }

    fn capability(&mut self, name: &str) -> Result<(), CallError> {
        self.cx.check(name)?;
        self.charge()
    }

    pub fn granted(&self, name: &str) -> bool {
        self.cx.check(name).is_ok()
    }

    // ---- base API ----

    pub fn timer_set(&mut self, id: i32, interval_ms: i32, repeat: bool) -> Result<(), CallError> {
        self.charge()?;
        let (Ok(id), Ok(ms)) = (u32::try_from(id), u64::try_from(interval_ms)) else {
            return Err(CallError::Invalid);
        };
        let interval = Duration::from_millis(ms);
        if interval < self.cx.limits.min_timer_interval {
            return Err(CallError::Invalid);
        }
        if !self.timers.contains_key(&id) && self.timers.len() >= self.cx.limits.max_timers {
            return Err(CallError::Busy);
        }
        self.timers.insert(
            id,
            Timer {
                interval,
                next: Instant::now() + interval,
                repeat,
            },
        );
        Ok(())
    }

    pub fn timer_clear(&mut self, id: i32) -> Result<(), CallError> {
        self.charge()?;
        let id = u32::try_from(id).map_err(|_| CallError::Invalid)?;
        self.timers
            .remove(&id)
            .map(|_| ())
            .ok_or(CallError::NotFound)
    }

    // ---- storage.kv ----

    fn kv_ready(&mut self) -> Result<(), CallError> {
        self.capability("storage.kv")?;
        if self.cx.kv.is_none() {
            return Err(CallError::NotProvided);
        }
        Ok(())
    }

    pub fn kv_get(&mut self, key: &str) -> Result<String, CallError> {
        self.kv_ready()?;
        self.cx
            .kv
            .as_ref()
            .and_then(|kv| kv.get(key))
            .map(str::to_owned)
            .ok_or(CallError::NotFound)
    }

    pub fn kv_set(&mut self, key: &str, value: &str) -> Result<(), CallError> {
        self.kv_ready()?;
        let kv = self.cx.kv.as_mut().unwrap();
        kv.set(key, value).map_err(|e| {
            (self.cx.log)(&format!("pandore-core: {}: kv: {e}", self.cx.manifest.id));
            CallError::Storage
        })
    }

    pub fn kv_delete(&mut self, key: &str) -> Result<(), CallError> {
        self.kv_ready()?;
        match self.cx.kv.as_mut().unwrap().delete(key) {
            Ok(true) => Ok(()),
            Ok(false) => Err(CallError::NotFound),
            Err(_) => Err(CallError::Storage),
        }
    }

    /// The keys as a JSON array.
    pub fn kv_keys(&mut self) -> Result<Vec<u8>, CallError> {
        self.kv_ready()?;
        let keys = self.cx.kv.as_ref().unwrap().keys();
        Ok(serde_json::to_vec(&keys).expect("strings encode"))
    }

    // ---- terminal ----

    /// Checks one `terminal_write`; the tier forwards the text. A node is
    /// open from its first write until `terminal_close`, at most
    /// `terminals_max` at once, so a node need not be in the tree to keep
    /// its screen (a terminal in another tab).
    pub fn terminal_write(&mut self, node: &str, data: &str) -> Result<(), CallError> {
        self.charge()?;
        if node.is_empty()
            || node.len() > MAX_NODE_ID
            || data.len() > self.cx.limits.terminal_max_bytes
            || (!self.terminals.contains(node)
                && self.terminals.len() >= self.cx.limits.terminals_max)
        {
            return Err(CallError::Invalid);
        }
        self.terminals.insert(node.to_string());
        Ok(())
    }

    /// Checks one `terminal_close`: the shell then forgets that screen, if
    /// it has one. Closing a node never written to is not an error.
    pub fn terminal_close(&mut self, node: &str) -> Result<(), CallError> {
        self.charge()?;
        if node.is_empty() || node.len() > MAX_NODE_ID {
            return Err(CallError::Invalid);
        }
        self.terminals.remove(node);
        Ok(())
    }

    // ---- ui.transient ----

    /// Checks one `transient_show`; the tier forwards the nodes, which the
    /// core checks as a header's.
    pub fn transient_show(&mut self, duration_ms: i32) -> Result<(), CallError> {
        self.capability("ui.transient")?;
        if !(TRANSIENT_MIN_MS..=TRANSIENT_MAX_MS).contains(&duration_ms) {
            return Err(CallError::Invalid);
        }
        Ok(())
    }

    // ---- clipboard.write ----

    pub fn clipboard_write(&mut self, text: &str) -> Result<(), CallError> {
        self.capability("clipboard.write")?;
        if !self.in_press {
            return Err(CallError::NeedsUserAction);
        }
        if text.len() > self.cx.limits.clipboard_max_bytes {
            return Err(CallError::Invalid);
        }
        let service = self.cx.services.clipboard.clone();
        let service = service.ok_or(CallError::NotProvided)?;
        service.write_text(text).map_err(|e| self.platform_error(e))
    }

    fn platform_error(&self, e: crate::services::ServiceError) -> CallError {
        (self.cx.log)(&format!(
            "pandore-core: {}: service: {}",
            self.cx.manifest.id, e.0
        ));
        CallError::Platform
    }

    // ---- storage.secret ----

    fn secret_key(
        &mut self,
        key: &str,
    ) -> Result<Arc<dyn crate::services::SecretStore>, CallError> {
        self.capability("storage.secret")?;
        if key.is_empty() || key.len() > self.cx.limits.secret_key_max_bytes {
            return Err(CallError::Invalid);
        }
        self.cx
            .services
            .secrets
            .clone()
            .ok_or(CallError::NotProvided)
    }

    pub fn secret_get(&mut self, key: &str) -> Result<String, CallError> {
        let store = self.secret_key(key)?;
        match store.get(&self.cx.manifest.id, key) {
            Ok(Some(v)) => Ok(v),
            Ok(None) => Err(CallError::NotFound),
            Err(e) => Err(self.platform_error(e)),
        }
    }

    pub fn secret_set(&mut self, key: &str, value: &str) -> Result<(), CallError> {
        let store = self.secret_key(key)?;
        if value.len() > self.cx.limits.secret_value_max_bytes {
            return Err(CallError::Invalid);
        }
        store
            .set(&self.cx.manifest.id, key, value)
            .map_err(|e| self.platform_error(e))
    }

    pub fn secret_delete(&mut self, key: &str) -> Result<(), CallError> {
        let store = self.secret_key(key)?;
        match store.delete(&self.cx.manifest.id, key) {
            Ok(true) => Ok(()),
            Ok(false) => Err(CallError::NotFound),
            Err(e) => Err(self.platform_error(e)),
        }
    }

    // ---- system.metrics ----

    fn scope(&self, capability: &str) -> Vec<String> {
        let m = &self.cx.manifest;
        m.required
            .iter()
            .chain(&m.optional)
            .find(|e| e.name == capability)
            .and_then(|e| e.scope.clone())
            .unwrap_or_default()
    }

    /// `kinds` is a JSON array of kind names; empty means every granted kind.
    /// Returns one sample as JSON.
    pub fn metrics_read(&mut self, kinds: &[u8]) -> Result<Vec<u8>, CallError> {
        self.capability("system.metrics")?;
        let asked: Vec<String> = serde_json::from_slice(kinds).map_err(|_| CallError::Invalid)?;
        let scope = self.scope("system.metrics");
        let asked = if asked.is_empty() {
            scope.clone()
        } else {
            asked
        };
        let mut list = Vec::new();
        for name in &asked {
            let kind = MetricKind::parse(name).ok_or(CallError::Invalid)?;
            if !scope.contains(name) {
                return Err(CallError::Invalid);
            }
            list.push(kind);
        }
        list.sort();
        list.dedup();
        let service = self
            .cx
            .services
            .metrics
            .clone()
            .ok_or(CallError::NotProvided)?;
        let s = service.sample(&list).map_err(|e| self.platform_error(e))?;
        // Only what was asked leaves the host, whatever the source returned.
        let filtered = crate::services::MetricsSample {
            cpu: s.cpu.filter(|_| list.contains(&MetricKind::Cpu)),
            memory: s.memory.filter(|_| list.contains(&MetricKind::Memory)),
            network: s.network.filter(|_| list.contains(&MetricKind::Network)),
            disk: s.disk.filter(|_| list.contains(&MetricKind::Disk)),
            processes: s
                .processes
                .filter(|_| list.contains(&MetricKind::Processes))
                .map(top_processes),
        };
        Ok(serde_json::to_vec(&filtered).expect("sample encodes"))
    }

    // ---- net.http ----

    /// Starts a request from its JSON form. Progress arrives as `Http` events.
    pub fn http_request(&mut self, json: &[u8]) -> Result<u32, CallError> {
        self.capability("net.http")?;
        let l = self.cx.limits;
        if json.len() > l.http_max_request_bytes {
            return Err(CallError::Invalid);
        }
        let r: RequestJson = serde_json::from_slice(json).map_err(|_| CallError::Invalid)?;
        if !HTTP_METHODS.contains(&r.method.as_str())
            || r.headers.len() > l.http_max_headers
            || !r.headers.iter().all(|(n, v)| header_ok(n, v))
            || !url_in_scope(&r.url, &self.scope("net.http"))
        {
            return Err(CallError::Invalid);
        }
        if self.http.len() >= l.http_max_open {
            return Err(CallError::Busy);
        }
        let transport = self
            .cx
            .services
            .http
            .clone()
            .ok_or(CallError::NotProvided)?;
        let id = self.next_request;
        self.next_request = self.next_request.wrapping_add(1).max(1);
        let shared = Arc::new(HttpShared::default());
        self.http.insert(
            id,
            OpenRequest {
                deadline: Some(Instant::now() + l.http_timeout),
                shared: shared.clone(),
            },
        );
        let sink = HttpSink::new(
            id,
            self.cx.sender.clone(),
            shared,
            ResponseLimits {
                max_bytes: l.http_max_response_bytes,
                max_chunk_bytes: l.http_max_chunk_bytes,
            },
        );
        transport.start(
            HttpRequest {
                method: r.method,
                url: r.url,
                headers: r.headers.into_iter().collect(),
                body: r.body,
            },
            sink,
        );
        Ok(id)
    }

    /// Closes a request. No further event arrives for it.
    pub fn http_cancel(&mut self, id: i32) -> Result<(), CallError> {
        self.capability("net.http")?;
        let id = u32::try_from(id).map_err(|_| CallError::Invalid)?;
        let r = self.http.remove(&id).ok_or(CallError::NotFound)?;
        r.shared.closed.store(true, Ordering::SeqCst);
        Ok(())
    }
}

fn header_ok(name: &str, value: &str) -> bool {
    let token = |b: u8| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b);
    !name.is_empty()
        && name.bytes().all(token)
        && !name.eq_ignore_ascii_case("host")
        && !name.eq_ignore_ascii_case("content-length")
        && value
            .bytes()
            .all(|b| b == b'\t' || (b >= 0x20 && b != 0x7f))
}

/// `https`, a host equal to one in the scope, nothing that could change the
/// host (user info, port), no space or control character.
fn url_in_scope(url: &str, scope: &[String]) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    if !url.bytes().all(|b| b > 0x20 && b != 0x7f) {
        return false;
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = &rest[..end];
    scope.iter().any(|s| s == host)
}

/// How many processes a sample keeps, by processor and by memory.
const TOP_PROCESSES: usize = 5;

/// The busiest processes by processor, then the largest by memory not
/// already listed: an addon gets a few lines, not the whole process table.
fn top_processes(
    mut all: Vec<crate::services::ProcessSample>,
) -> Vec<crate::services::ProcessSample> {
    all.retain(|p| p.cpu.is_finite());
    all.sort_by(|a, b| b.cpu.total_cmp(&a.cpu));
    let rest = all.split_off(all.len().min(TOP_PROCESSES));
    let mut by_memory = rest;
    by_memory.sort_by_key(|p| std::cmp::Reverse(p.memory));
    by_memory.truncate(TOP_PROCESSES);
    all.extend(by_memory);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_are_checked_against_the_scope() {
        let scope = vec!["api.example.org".to_string()];
        for (url, ok) in [
            ("https://api.example.org/v1/chat", true),
            ("https://api.example.org", true),
            ("https://api.example.org?x=1", true),
            ("http://api.example.org/", false),
            ("https://API.example.org/", false),
            ("https://api.example.org:8443/", false),
            ("https://user@api.example.org/", false),
            ("https://api.example.org.evil.test/", false),
            ("https://evil.test/api.example.org", false),
            ("https://api.example.org/a b", false),
        ] {
            assert_eq!(url_in_scope(url, &scope), ok, "{url}");
        }
    }

    #[test]
    fn headers_refuse_injection_and_host() {
        assert!(header_ok("Authorization", "Bearer x"));
        assert!(!header_ok("X-A", "a\r\nHost: evil"));
        assert!(!header_ok("Host", "evil"));
        assert!(!header_ok("Bad Name", "x"));
        assert!(!header_ok("", "x"));
    }

    #[test]
    fn top_processes_keeps_busiest_then_largest() {
        let p = |name: &str, cpu: f64, memory: u64| crate::services::ProcessSample {
            name: name.into(),
            cpu,
            memory,
            icon: None,
        };
        let mut all: Vec<_> = (0..8)
            .map(|i| p(&format!("c{i}"), i as f64 / 10.0, 1))
            .collect();
        all.push(p("big", 0.0, 9_000));
        all.push(p("nan", f64::NAN, 9_999));
        let top = top_processes(all);
        let names: Vec<_> = top.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names[..5], ["c7", "c6", "c5", "c4", "c3"]);
        assert_eq!(names[5], "big");
        assert!(!names.contains(&"nan"));
        assert_eq!(top.len(), 9);
    }
}
