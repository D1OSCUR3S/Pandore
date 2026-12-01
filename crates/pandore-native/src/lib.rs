//! Native tier host for the Pandore core (unstable 0.x API).
//!
//! Each native addon runs as its own child process
//! (docs/specs/ADDON-ABI.md, "Native tier"). The core talks to it with the wire
//! protocol of `pandore_native_sdk::protocol` over the child's stdin and
//! stdout. Every host call goes through `pandore_core::host::AddonHost`, the
//! same checks as the WASM tier.
//!
//! This is not a sandbox. The child runs with the user's rights and can call
//! the OS directly; only what goes through the pipe is checked. What the
//! process boundary gives: a crash, a hang or a protocol error ends only the
//! child, and the core counts it as a failure.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use pandore_core::UserMessage;
use pandore_core::binary::NATIVE_ENTRY;
use pandore_core::bus::{AddonEvent, AddonReceiver};
use pandore_core::capabilities::{Arch, Os};
use pandore_core::host::{AddonHost, CallError};
use pandore_core::manifest::Tier;
use pandore_core::runtime::{
    AddonContext, AddonInstance, AddonRuntime, Failure, Report, ReportSink,
};
use pandore_core::tree::Node;
use pandore_native_sdk::protocol::{PROTOCOL, read_frame, write_frame};
use serde_json::{Value, json};

/// Host settings for the native tier. Defaults: docs/DECISIONS.md, "Native
/// tier from Step 6".
#[derive(Clone, Copy, Debug)]
pub struct NativeSettings {
    /// Time to answer the handshake after the process starts.
    pub handshake: Duration,
    /// Time to send `done` for one event. Time the host spends on the
    /// addon's calls is not counted.
    pub event_deadline: Duration,
    /// Time to finish after `stop`, then the process group is killed.
    pub stop_deadline: Duration,
    /// Largest frame accepted from the addon.
    pub max_frame: usize,
    /// Address space and data limit set before `exec`, if any. On macOS
    /// 27.0.1 the test N-T5 shows it is not enforced, so it is off by
    /// default and memory is not guarded there.
    pub memory_limit_bytes: Option<u64>,
}

impl NativeSettings {
    pub const DEFAULT: NativeSettings = NativeSettings {
        handshake: Duration::from_secs(5),
        event_deadline: Duration::from_secs(5),
        stop_deadline: Duration::from_secs(2),
        max_frame: 512 * 1024,
        memory_limit_bytes: None,
    };
}

impl Default for NativeSettings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Environment variables passed to the child (N9). Everything else, such as
/// `DYLD_*`, is cleared.
pub const ENV_ALLOWED: &[&str] = &[
    "HOME", "PATH", "LANG", "LC_ALL", "LC_CTYPE", "TMPDIR", "USER", "LOGNAME", "SHELL",
];

const MAX_LOG: usize = 4096;

pub struct NativeRuntime {
    settings: NativeSettings,
    os: Os,
    arch: Arch,
}

impl NativeRuntime {
    /// `os` and `arch` pick the binary from the manifest, as the shell
    /// reports them for badges.
    pub fn new(settings: NativeSettings, os: Os, arch: Arch) -> NativeRuntime {
        NativeRuntime { settings, os, arch }
    }
}

struct Instance(Vec<std::thread::JoinHandle<()>>);

impl AddonInstance for Instance {
    fn join(self: Box<Self>) {
        for t in self.0 {
            let _ = t.join();
        }
    }
}

enum Inbox {
    Event(AddonEvent),
    Frame(Vec<u8>),
    /// The child closed stdout.
    Eof,
    /// A frame that cannot be read (too large, cut).
    BadFrame(String),
}

impl AddonRuntime for NativeRuntime {
    fn tier(&self) -> Tier {
        Tier::Native
    }

    fn load(
        &mut self,
        context: AddonContext,
        events: AddonReceiver,
        sink: ReportSink,
    ) -> Result<Box<dyn AddonInstance>, String> {
        let binary = context
            .manifest
            .binaries
            .iter()
            .find(|b| b.os == self.os && b.arch == self.arch)
            .ok_or("no binary for this machine")?;
        if binary.entry != NATIVE_ENTRY {
            return Err(format!("unknown entry {}", binary.entry));
        }
        let path = context.package.join(&binary.path);
        let (tx, inbox) = channel();
        let events_tx = tx.clone();
        let forwarder = std::thread::Builder::new()
            .name(format!("pandore-native-events-{}", sink.addon_id()))
            .spawn(move || {
                // Ends after `stop`, or when the core drops the queue.
                while let Some(e) = events.recv() {
                    let stop = e == AddonEvent::Stop;
                    if events_tx.send(Inbox::Event(e)).is_err() || stop {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        let settings = self.settings;
        let main = std::thread::Builder::new()
            .name(format!("pandore-native-{}", sink.addon_id()))
            .spawn(move || {
                let report = sink.clone();
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    run(settings, path, context, tx, inbox, sink)
                }));
                if result.is_err() {
                    report.send(Report::Failed(Failure::HostPanic));
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Box::new(Instance(vec![main, forwarder])))
    }
}

/// The child and its process group.
struct Process {
    child: Child,
    stdin: Option<ChildStdin>,
}

impl Process {
    /// Kills the whole process group, then reaps the child.
    fn kill(&mut self) {
        self.stdin = None;
        #[cfg(unix)]
        {
            let pid = self.child.id() as libc::pid_t;
            // SAFETY: plain syscall; the group was created by `setpgid` in the
            // child, so `-pid` names only the addon and what it started there.
            unsafe { libc::kill(-pid, libc::SIGKILL) };
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    fn send(&mut self, message: &Value) -> bool {
        let Some(stdin) = self.stdin.as_mut() else {
            return false;
        };
        let bytes = serde_json::to_vec(message).expect("message encodes");
        write_frame(stdin, &bytes).is_ok()
    }

    /// How the child ended, once it has.
    fn ended(&mut self, within: Duration) -> Option<Failure> {
        let until = Instant::now() + within;
        loop {
            match self.child.try_wait() {
                Ok(Some(status)) => {
                    #[cfg(unix)]
                    {
                        use std::os::unix::process::ExitStatusExt;
                        if let Some(signal) = status.signal() {
                            return Some(Failure::Signaled(signal));
                        }
                    }
                    return Some(Failure::Exited(status.code().unwrap_or(-1)));
                }
                Ok(None) if Instant::now() < until => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                _ => return None,
            }
        }
    }
}

fn spawn(
    settings: NativeSettings,
    path: &PathBuf,
    cx: &AddonContext,
    tx: &Sender<Inbox>,
    sink: &ReportSink,
) -> Result<Process, Failure> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(path)
            .map_err(|e| Failure::Load(e.to_string()))?
            .permissions()
            .mode();
        if mode & 0o111 == 0 {
            return Err(Failure::Load("the binary is not executable".into()));
        }
    }
    let mut command = Command::new(path);
    command
        .current_dir(&cx.package)
        .env_clear()
        .envs(
            ENV_ALLOWED
                .iter()
                .filter_map(|k| Some((k, std::env::var_os(k)?))),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let limit = settings.memory_limit_bytes;
        // SAFETY: only async-signal-safe calls between fork and exec.
        unsafe {
            command.pre_exec(move || {
                // Own process group, so a kill reaches what the addon started (N16).
                libc::setpgid(0, 0);
                if let Some(bytes) = limit {
                    let rl = libc::rlimit {
                        rlim_cur: bytes as libc::rlim_t,
                        rlim_max: bytes as libc::rlim_t,
                    };
                    libc::setrlimit(libc::RLIMIT_AS, &rl);
                    libc::setrlimit(libc::RLIMIT_DATA, &rl);
                }
                Ok(())
            })
        };
    }
    let mut child = command.spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::PermissionDenied => Failure::OsRefused(e.to_string()),
        _ => Failure::Load(e.to_string()),
    })?;
    let stdout = child.stdout.take().expect("piped");
    let stderr = child.stderr.take().expect("piped");
    let stdin = child.stdin.take();
    let frames = tx.clone();
    let max = settings.max_frame;
    // Readers end when the child closes its pipes; they are not joined, so a
    // grandchild that keeps a pipe open cannot block the core.
    let _ = std::thread::Builder::new()
        .name(format!("pandore-native-out-{}", sink.addon_id()))
        .spawn(move || {
            let mut stdout = stdout;
            loop {
                let msg = match read_frame(&mut stdout, max) {
                    Ok(Some(f)) => Inbox::Frame(f),
                    Ok(None) => Inbox::Eof,
                    Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => Inbox::Eof,
                    Err(e) => Inbox::BadFrame(e.to_string()),
                };
                let last = !matches!(msg, Inbox::Frame(_));
                if frames.send(msg).is_err() || last {
                    break;
                }
            }
        });
    let log = sink.clone();
    let _ = std::thread::Builder::new()
        .name(format!("pandore-native-err-{}", sink.addon_id()))
        .spawn(move || {
            for line in BufReader::new(stderr).split(b'\n') {
                let Ok(mut line) = line else { break };
                line.truncate(MAX_LOG);
                log.send(Report::Log(String::from_utf8_lossy(&line).into_owned()));
            }
        });
    Ok(Process { child, stdin })
}

/// What the addon is handling now.
struct Waiting {
    deadline: Instant,
    start: bool,
    stop: bool,
}

fn run(
    settings: NativeSettings,
    path: PathBuf,
    cx: AddonContext,
    tx: Sender<Inbox>,
    inbox: Receiver<Inbox>,
    sink: ReportSink,
) {
    let mut process = match spawn(settings, &path, &cx, &tx, &sink) {
        Ok(p) => p,
        Err(f) => return sink.send(Report::Failed(f)),
    };
    drop(tx);
    let api_req = cx.manifest.api.clone();
    let hello = json!({
        "type": "hello",
        "protocol": PROTOCOL,
        "api": pandore_core::manifest::host_api().to_string(),
        "id": cx.manifest.id,
        "locales": [cx.manifest.default_locale],
    });
    let mut host = AddonHost::new(cx);
    let fail = |process: &mut Process, f: Failure| {
        process.kill();
        sink.send(Report::Failed(f));
    };
    if !process.send(&hello) {
        let f = process
            .ended(Duration::from_millis(200))
            .unwrap_or_else(|| Failure::Protocol("stdin closed".into()));
        return fail(&mut process, f);
    }
    // Handshake: the first frame must be the addon's hello.
    let deadline = Instant::now() + settings.handshake;
    let mut early = Vec::new();
    let answer = loop {
        match inbox.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(Inbox::Frame(f)) => break f,
            // Lifecycle events wait until the handshake is over.
            Ok(Inbox::Event(e)) => {
                if e == AddonEvent::Stop {
                    return process.kill();
                }
                early.push(e);
            }
            Ok(Inbox::Eof) | Err(RecvTimeoutError::Disconnected) => {
                let f = process
                    .ended(settings.stop_deadline)
                    .unwrap_or(Failure::Protocol("closed before the handshake".into()));
                return fail(&mut process, f);
            }
            Ok(Inbox::BadFrame(e)) => return fail(&mut process, Failure::Protocol(e)),
            Err(RecvTimeoutError::Timeout) => return fail(&mut process, Failure::NotStarted),
        }
    };
    if let Err(why) = check_hello(&answer, &api_req) {
        return fail(&mut process, Failure::Protocol(why));
    }

    let mut pending: VecDeque<AddonEvent> = VecDeque::from([AddonEvent::Start]);
    pending.extend(early.into_iter().filter(|e| *e != AddonEvent::Start));
    let mut waiting: Option<Waiting> = None;
    let mut rendered = false;
    loop {
        if waiting.is_none()
            && let Some(event) = pending.pop_front()
        {
            if !host.accept(&event) {
                continue;
            }
            let stop = event == AddonEvent::Stop;
            let event_json: Value =
                serde_json::from_slice(&pandore_wasm::event_json(&event)).expect("event JSON");
            let start = event == AddonEvent::Start;
            if !process.send(&json!({"type": "event", "event": event_json})) {
                if stop {
                    return process.kill();
                }
                let f = process
                    .ended(settings.stop_deadline)
                    .unwrap_or(Failure::Protocol("stdin closed".into()));
                return fail(&mut process, f);
            }
            let wait = if stop {
                settings.stop_deadline
            } else {
                settings.event_deadline
            };
            waiting = Some(Waiting {
                deadline: Instant::now() + wait,
                start,
                stop,
            });
            continue;
        }
        let next = [waiting.as_ref().map(|w| w.deadline), host.next_deadline()]
            .into_iter()
            .flatten()
            .min();
        let received = match next {
            Some(at) => inbox.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => inbox.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match received {
            Ok(Inbox::Event(e)) => pending.push_back(e),
            Ok(Inbox::Frame(frame)) => {
                let Ok(message) = serde_json::from_slice::<Value>(&frame) else {
                    return fail(&mut process, Failure::Protocol("not JSON".into()));
                };
                match message["type"].as_str() {
                    Some("done") => {
                        let Some(w) = waiting.take() else {
                            return fail(&mut process, Failure::Protocol("done, no event".into()));
                        };
                        // Clears the press flag: a call after `done` is not
                        // part of the user's action (W5).
                        host.accept(&AddonEvent::Start);
                        if w.stop {
                            let _ = process.ended(settings.stop_deadline);
                            return process.kill();
                        }
                        if w.start {
                            if !rendered {
                                return fail(
                                    &mut process,
                                    Failure::Protocol("no tree after start".into()),
                                );
                            }
                            sink.send(Report::Started);
                        }
                    }
                    Some("render") => {
                        if host.charge().is_err() {
                            continue;
                        }
                        let limit = host.context().tree.max_encoded_bytes;
                        if frame.len() > limit {
                            return fail(
                                &mut process,
                                Failure::BadTree(
                                    UserMessage::new("tree.error.too-large")
                                        .with("limit", limit.to_string()),
                                ),
                            );
                        }
                        match serde_json::from_value::<Node>(message["tree"].clone()) {
                            Ok(tree) => {
                                rendered = true;
                                sink.send(Report::Tree(tree));
                            }
                            Err(_) => {
                                return fail(
                                    &mut process,
                                    Failure::BadTree(UserMessage::new("tree.error.decode")),
                                );
                            }
                        }
                    }
                    Some("call") => {
                        let began = Instant::now();
                        let (code, result) = match dispatch(
                            &mut host,
                            &sink,
                            message["name"].as_str().unwrap_or_default(),
                            &message["args"],
                        ) {
                            Ok(v) => (0, v),
                            Err(e) => (code(e), Value::Null),
                        };
                        let reply = json!({"type": "reply", "seq": message["seq"], "code": code, "result": result});
                        if !process.send(&reply) {
                            continue;
                        }
                        // The host's own time is not the addon's (N5).
                        if let Some(w) = waiting.as_mut() {
                            w.deadline += began.elapsed();
                        }
                    }
                    Some("log") => {
                        if host.charge().is_ok() {
                            let mut text = message["text"].as_str().unwrap_or_default().to_string();
                            text.truncate(text.floor_char_boundary(MAX_LOG));
                            sink.send(Report::Log(text));
                        }
                    }
                    _ => return fail(&mut process, Failure::Protocol("unknown message".into())),
                }
            }
            Ok(Inbox::Eof) | Err(RecvTimeoutError::Disconnected) => {
                if waiting.as_ref().is_some_and(|w| w.stop) {
                    return process.kill();
                }
                let f = process
                    .ended(settings.stop_deadline)
                    .unwrap_or(Failure::Protocol("stdout closed".into()));
                return fail(&mut process, f);
            }
            Ok(Inbox::BadFrame(e)) => return fail(&mut process, Failure::Protocol(e)),
            Err(RecvTimeoutError::Timeout) => {
                let now = Instant::now();
                if let Some(w) = &waiting
                    && now >= w.deadline
                {
                    if w.stop {
                        return process.kill();
                    }
                    return fail(&mut process, Failure::Unresponsive);
                }
                pending.extend(host.due(now));
            }
        }
    }
}

fn check_hello(frame: &[u8], api_req: &semver::VersionReq) -> Result<(), String> {
    let hello: Value = serde_json::from_slice(frame).map_err(|_| "hello is not JSON")?;
    if hello["type"] != "hello" {
        return Err("first message is not hello".into());
    }
    if hello["protocol"].as_u64() != Some(PROTOCOL) {
        return Err(format!("protocol {} not spoken", hello["protocol"]));
    }
    let api = hello["api"]
        .as_str()
        .and_then(|s| semver::Version::parse(s).ok())
        .ok_or("no api version")?;
    if !api_req.matches(&api) {
        return Err(format!(
            "SDK api {api} outside the manifest range {api_req}"
        ));
    }
    Ok(())
}

fn code(e: CallError) -> i32 {
    match e {
        CallError::NotFound => -1,
        CallError::NotGranted => -2,
        CallError::NotProvided => -3,
        CallError::BadInput => -4,
        CallError::Storage => -5,
        CallError::RateLimited => -6,
        CallError::Invalid => -7,
        CallError::NeedsUserAction => -8,
        CallError::Busy => -9,
        CallError::Platform => -10,
    }
}

fn text<'a>(args: &'a Value, key: &str) -> Result<&'a str, CallError> {
    args[key].as_str().ok_or(CallError::BadInput)
}

fn int(args: &Value, key: &str) -> Result<i32, CallError> {
    args[key]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .ok_or(CallError::BadInput)
}

/// A capability the addon takes from the OS (provider `os`) is never in the
/// provided set, so `granted` reports the user's answer instead. It tells the
/// addon what the user allowed; Pandore cannot enforce it.
fn os_granted(host: &AddonHost, name: &str) -> bool {
    let cx = host.context();
    cx.manifest.declared().any(|c| c == name)
        && cx.grants.is_granted(name)
        && pandore_core::compatibility::from_os(
            &cx.manifest,
            name,
            pandore_core::capabilities::Catalog::builtin(),
        )
}

fn json_bytes(bytes: Vec<u8>) -> Result<Value, CallError> {
    serde_json::from_slice(&bytes).map_err(|_| CallError::Platform)
}

/// One host call. Every rule is in `AddonHost`, as for WASM.
fn dispatch(
    host: &mut AddonHost,
    sink: &ReportSink,
    name: &str,
    args: &Value,
) -> Result<Value, CallError> {
    let unit = |r: Result<(), CallError>| r.map(|()| Value::Null);
    match name {
        "granted" => {
            let name = text(args, "name")?;
            Ok(Value::Bool(host.granted(name) || os_granted(host, name)))
        }
        "timer_set" => unit(host.timer_set(
            int(args, "id")?,
            int(args, "interval_ms")?,
            args["repeat"].as_bool().unwrap_or(false),
        )),
        "timer_clear" => unit(host.timer_clear(int(args, "id")?)),
        "kv_get" => host.kv_get(text(args, "key")?).map(Value::String),
        "kv_set" => unit(host.kv_set(text(args, "key")?, text(args, "value")?)),
        "kv_delete" => unit(host.kv_delete(text(args, "key")?)),
        "kv_keys" => json_bytes(host.kv_keys()?),
        "clipboard_write" => unit(host.clipboard_write(text(args, "text")?)),
        "terminal_write" => {
            let (node, data) = (text(args, "node")?, text(args, "data")?);
            host.terminal_write(node, data)?;
            sink.send(Report::Terminal {
                node: node.to_string(),
                data: data.to_string(),
            });
            Ok(Value::Null)
        }
        "terminal_close" => {
            let node = text(args, "node")?;
            host.terminal_close(node)?;
            sink.send(Report::TerminalClosed {
                node: node.to_string(),
            });
            Ok(Value::Null)
        }
        "transient_show" => {
            let duration = int(args, "duration_ms")?;
            host.transient_show(duration)?;
            let nodes = |key: &str| {
                serde_json::from_value::<Vec<pandore_core::tree::Node>>(
                    args.get(key).cloned().unwrap_or(Value::Array(vec![])),
                )
                .map_err(|_| CallError::BadInput)
            };
            sink.send(Report::Transient {
                leading: nodes("leading")?,
                trailing: nodes("trailing")?,
                duration_ms: duration as u32,
            });
            Ok(Value::Null)
        }
        "secret_get" => host.secret_get(text(args, "key")?).map(Value::String),
        "secret_set" => unit(host.secret_set(text(args, "key")?, text(args, "value")?)),
        "secret_delete" => unit(host.secret_delete(text(args, "key")?)),
        "metrics_read" => {
            let kinds = serde_json::to_vec(&args["kinds"]).map_err(|_| CallError::BadInput)?;
            json_bytes(host.metrics_read(&kinds)?)
        }
        "http_request" => {
            let request = serde_json::to_vec(&args["request"]).map_err(|_| CallError::BadInput)?;
            host.http_request(&request).map(Value::from)
        }
        "http_cancel" => unit(host.http_cancel(int(args, "id")?)),
        _ => {
            // Unknown names still cost a call, so they cannot be used to spin.
            host.charge()?;
            Err(CallError::Invalid)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sdk_and_the_core_name_the_same_contract() {
        assert_eq!(NATIVE_ENTRY, pandore_native_sdk::protocol::ENTRY);
        assert_eq!(
            pandore_core::manifest::host_api().to_string(),
            pandore_native_sdk::protocol::API
        );
    }

    #[test]
    fn the_handshake_checks_protocol_and_api() {
        let req = semver::VersionReq::parse(">=0.1.0, <0.2.0").unwrap();
        let ok = br#"{"type":"hello","protocol":1,"api":"0.1.0"}"#;
        assert_eq!(check_hello(ok, &req), Ok(()));
        let p = br#"{"type":"hello","protocol":2,"api":"0.1.0"}"#;
        assert!(check_hello(p, &req).is_err());
        let a = br#"{"type":"hello","protocol":1,"api":"0.2.0"}"#;
        assert!(check_hello(a, &req).is_err());
        assert!(check_hello(br#"{"type":"done"}"#, &req).is_err());
    }
}
