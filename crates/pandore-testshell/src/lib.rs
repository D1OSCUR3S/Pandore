//! A headless shell for tests: a [`Platform`] with in-memory service doubles,
//! a text renderer for widget trees, and input helpers. Nothing in the
//! product depends on this crate; only tests do.
//!
//! The reference addons in `addons/` are built for `wasm32-unknown-unknown`
//! by this crate's build script; [`addon_package`] assembles a package from
//! an addon's sources and its built module.

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use pandore_core::bus::{
    AddonSummary, ConfirmationAnswer, ConfirmationRequest, Decision, HttpFailure, ShellInput,
    ShellMessage, WidgetEvent, WidgetEventKind,
};
use pandore_core::capabilities::{Arch, Os};
use pandore_core::lifecycle::AddonState;
use pandore_core::manifest::Tier;
use pandore_core::services::{
    BinaryInspection, BinaryInspector, Clipboard, FetchSink, Fetcher, HttpRequest, HttpSink,
    HttpTransport, MetricKind, MetricsSample, MetricsSource, SecretStore, ServiceError, Services,
    Signature,
};
use pandore_core::tree::ShellNode;
use pandore_core::wings::ShownWings;
use pandore_core::{Core, Platform, Settings, UserMessage};
use pandore_native::{NativeRuntime, NativeSettings};
use pandore_wasm::{WasmRuntime, WasmSettings};

// ---- service doubles ----

#[derive(Default)]
pub struct MemClipboard {
    pub writes: Mutex<Vec<String>>,
}

impl Clipboard for MemClipboard {
    fn write_text(&self, text: &str) -> Result<(), ServiceError> {
        self.writes.lock().unwrap().push(text.to_string());
        Ok(())
    }
}

#[derive(Default)]
pub struct MemSecrets {
    pub values: Mutex<BTreeMap<(String, String), String>>,
}

impl SecretStore for MemSecrets {
    fn get(&self, addon: &str, key: &str) -> Result<Option<String>, ServiceError> {
        let v = self.values.lock().unwrap();
        Ok(v.get(&(addon.to_string(), key.to_string())).cloned())
    }
    fn set(&self, addon: &str, key: &str, value: &str) -> Result<(), ServiceError> {
        let mut v = self.values.lock().unwrap();
        v.insert((addon.to_string(), key.to_string()), value.to_string());
        Ok(())
    }
    fn delete(&self, addon: &str, key: &str) -> Result<bool, ServiceError> {
        let mut v = self.values.lock().unwrap();
        Ok(v.remove(&(addon.to_string(), key.to_string())).is_some())
    }
}

/// Returns `sample`, and records which kinds each call asked for.
#[derive(Default)]
pub struct ScriptedMetrics {
    pub sample: Mutex<MetricsSample>,
    pub asked: Mutex<Vec<Vec<MetricKind>>>,
}

impl MetricsSource for ScriptedMetrics {
    fn sample(&self, kinds: &[MetricKind]) -> Result<MetricsSample, ServiceError> {
        self.asked.lock().unwrap().push(kinds.to_vec());
        Ok(self.sample.lock().unwrap().clone())
    }
}

/// One step a scripted response plays.
#[derive(Clone, Debug)]
pub enum Step {
    Head(u16),
    Chunk(Vec<u8>),
    End,
    Fail(HttpFailure),
    /// Never answers again (for timeouts).
    Hang,
}

/// Replays one script per request, in order, on its own thread, and records
/// every request.
#[derive(Default)]
pub struct ScriptedHttp {
    pub scripts: Mutex<VecDeque<Vec<Step>>>,
    pub requests: Mutex<Vec<HttpRequest>>,
}

impl ScriptedHttp {
    pub fn push(&self, script: Vec<Step>) {
        self.scripts.lock().unwrap().push_back(script);
    }
}

impl HttpTransport for ScriptedHttp {
    fn start(&self, request: HttpRequest, sink: HttpSink) {
        self.requests.lock().unwrap().push(request);
        let script = self.scripts.lock().unwrap().pop_front().unwrap_or_default();
        std::thread::spawn(move || {
            for step in script {
                let go_on = match step {
                    Step::Head(s) => sink.head(s, vec![]),
                    Step::Chunk(b) => sink.chunk(&b),
                    Step::End => {
                        sink.end();
                        false
                    }
                    Step::Fail(f) => {
                        sink.error(f);
                        false
                    }
                    Step::Hang => {
                        while !sink.is_closed() {
                            std::thread::sleep(Duration::from_millis(5));
                        }
                        false
                    }
                };
                if !go_on {
                    return;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        });
    }
}

/// Serves store downloads from a map of URL to (status, body). A URL not in
/// the map fails as a network error, like a machine offline. Records every
/// URL asked for.
#[derive(Default)]
pub struct ScriptedFetch {
    pub responses: Mutex<BTreeMap<String, (u16, Vec<u8>)>>,
    pub asked: Mutex<Vec<String>>,
}

impl ScriptedFetch {
    pub fn serve(&self, url: &str, status: u16, body: Vec<u8>) {
        self.responses
            .lock()
            .unwrap()
            .insert(url.to_string(), (status, body));
    }

    pub fn offline(&self) {
        self.responses.lock().unwrap().clear();
    }
}

impl Fetcher for ScriptedFetch {
    fn fetch(&self, url: &str, sink: FetchSink) {
        self.asked.lock().unwrap().push(url.to_string());
        let response = self.responses.lock().unwrap().get(url).cloned();
        std::thread::spawn(move || match response {
            Some((status, body)) => {
                for part in body.chunks(4096) {
                    if !sink.chunk(part) {
                        return;
                    }
                }
                sink.end(status);
            }
            None => sink.fail(),
        });
    }
}

/// A `.tar.gz` holding every file under `package`, at the archive root.
pub fn tar_gz(package: &Path) -> Vec<u8> {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut tar = tar::Builder::new(gz);
    tar.append_dir_all(".", package).unwrap();
    tar.into_inner().unwrap().finish().unwrap()
}

/// Inspects native binaries for tests. The "hash" is FNV-1a 64 in hex, not
/// SHA-256: enough to see a changed file. The signature and sandbox flag are
/// whatever the test sets.
pub struct TestInspector {
    pub signature: Mutex<Signature>,
    pub app_sandbox: std::sync::atomic::AtomicBool,
    pub download_quarantine: std::sync::atomic::AtomicBool,
}

impl Default for TestInspector {
    fn default() -> Self {
        TestInspector {
            signature: Mutex::new(Signature::AdHoc),
            app_sandbox: Default::default(),
            download_quarantine: Default::default(),
        }
    }
}

impl BinaryInspector for TestInspector {
    fn inspect(&self, path: &Path, package: &Path) -> Result<BinaryInspection, ServiceError> {
        let fnv = |bytes: &[u8], mut h: u64| {
            for b in bytes {
                h = (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
            }
            h
        };
        let read = |p: &Path| std::fs::read(p).map_err(|e| ServiceError(e.to_string()));
        let h = fnv(&read(path)?, 0xcbf2_9ce4_8422_2325);
        let mut files = Vec::new();
        let mut dirs = vec![package.to_path_buf()];
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(&d).map_err(|e| ServiceError(e.to_string()))? {
                let p = e.map_err(|e| ServiceError(e.to_string()))?.path();
                if p.is_dir() {
                    dirs.push(p)
                } else {
                    files.push(p)
                }
            }
        }
        files.sort();
        let mut ph: u64 = 0xcbf2_9ce4_8422_2325;
        for f in files {
            ph = fnv(
                f.strip_prefix(package)
                    .unwrap()
                    .to_string_lossy()
                    .as_bytes(),
                ph,
            );
            ph = fnv(&read(&f)?, ph);
        }
        Ok(BinaryInspection {
            signature: *self.signature.lock().unwrap(),
            team_id: None,
            identifier: None,
            hardened_runtime: false,
            app_sandbox: self.app_sandbox.load(Ordering::Relaxed),
            download_quarantine: self.download_quarantine.load(Ordering::Relaxed),
            sha256: format!("{h:016x}"),
            package_sha256: format!("{ph:016x}"),
        })
    }
}

/// Which services the shell supplies.
#[derive(Clone)]
pub struct Options {
    pub locales: Vec<String>,
    /// What the shell reports besides the services.
    pub reported: Vec<String>,
    pub clipboard: bool,
    pub secrets: bool,
    pub metrics: bool,
    pub http: bool,
    pub inspector: bool,
    pub fetcher: bool,
    pub settings: Settings,
    pub wasm: WasmSettings,
    /// The native runtime, or none.
    pub native: Option<NativeSettings>,
    /// The bundled addons folder, if any.
    pub bundled: Option<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            locales: vec!["en".into()],
            reported: vec!["ui.text-input".into()],
            clipboard: true,
            secrets: true,
            metrics: true,
            http: true,
            inspector: true,
            fetcher: true,
            settings: Settings::default(),
            wasm: WasmSettings::DEFAULT,
            native: Some(NativeSettings::DEFAULT),
            bundled: None,
        }
    }
}

// ---- the shell ----

pub struct TestShell {
    data: PathBuf,
    options: Options,
    pub clipboard: Arc<MemClipboard>,
    pub secrets: Arc<MemSecrets>,
    pub metrics: Arc<ScriptedMetrics>,
    pub http: Arc<ScriptedHttp>,
    pub inspector: Arc<TestInspector>,
    pub fetch: Arc<ScriptedFetch>,
    messages: Mutex<Vec<ShellMessage>>,
    arrived: Condvar,
}

impl Platform for TestShell {
    fn data_dir(&self) -> PathBuf {
        self.data.clone()
    }
    fn bundled_dir(&self) -> Option<PathBuf> {
        self.options.bundled.clone()
    }
    fn user_locales(&self) -> Vec<String> {
        self.options.locales.clone()
    }
    fn local_target(&self) -> (Os, Arch) {
        (Os::Macos, Arch::Arm64)
    }
    fn provided_capabilities(&self) -> Vec<String> {
        self.options.reported.clone()
    }
    fn now_unix_secs(&self) -> u64 {
        1_000
    }
    fn deliver(&self, message: ShellMessage) {
        self.messages.lock().unwrap().push(message);
        self.arrived.notify_all();
    }
    fn services(&self) -> Services {
        let o = &self.options;
        Services {
            clipboard: o
                .clipboard
                .then(|| self.clipboard.clone() as Arc<dyn Clipboard>),
            secrets: o
                .secrets
                .then(|| self.secrets.clone() as Arc<dyn SecretStore>),
            metrics: o
                .metrics
                .then(|| self.metrics.clone() as Arc<dyn MetricsSource>),
            http: o.http.then(|| self.http.clone() as Arc<dyn HttpTransport>),
            inspector: o
                .inspector
                .then(|| self.inspector.clone() as Arc<dyn BinaryInspector>),
            fetcher: o.fetcher.then(|| self.fetch.clone() as Arc<dyn Fetcher>),
        }
    }
}

const WAIT: Duration = Duration::from_secs(20);

impl TestShell {
    /// Waits for the first message `f` accepts, and drops it and every
    /// message before it.
    pub fn wait<T>(&self, what: &str, mut f: impl FnMut(&ShellMessage) -> Option<T>) -> T {
        let deadline = Instant::now() + WAIT;
        let mut messages = self.messages.lock().unwrap();
        loop {
            if let Some((pos, found)) = messages
                .iter()
                .enumerate()
                .find_map(|(i, m)| f(m).map(|t| (i, t)))
            {
                messages.drain(..=pos);
                return found;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(
                !left.is_zero(),
                "timed out waiting for {what}; got {messages:#?}"
            );
            messages = self.arrived.wait_timeout(messages, left).unwrap().0;
        }
    }

    /// Whether any message still queued matches.
    pub fn has(&self, f: impl Fn(&ShellMessage) -> bool) -> bool {
        self.messages.lock().unwrap().iter().any(f)
    }
}

/// A running core with one [`TestShell`] and the WASM tier.
pub struct Harness {
    pub shell: Arc<TestShell>,
    pub core: Core,
    pub root: PathBuf,
}

/// A fresh directory for one test.
pub fn temp(name: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join("pandore-testshell").join(format!(
        "{}-{name}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

impl Harness {
    pub fn start(options: Options) -> Harness {
        let root = temp("h");
        Harness::start_at(root, options)
    }

    pub fn start_at(root: PathBuf, options: Options) -> Harness {
        let shell = Arc::new(TestShell {
            data: root.join("data"),
            clipboard: Arc::default(),
            secrets: Arc::default(),
            metrics: Arc::default(),
            http: Arc::default(),
            inspector: Arc::default(),
            fetch: Arc::default(),
            messages: Mutex::new(vec![]),
            arrived: Condvar::new(),
            options: options.clone(),
        });
        let mut runtimes: Vec<Box<dyn pandore_core::runtime::AddonRuntime>> =
            vec![Box::new(WasmRuntime::new(options.wasm))];
        if let Some(native) = options.native {
            runtimes.push(Box::new(NativeRuntime::new(native, Os::Macos, Arch::Arm64)));
        }
        let core = Core::start(shell.clone(), runtimes, options.settings).unwrap();
        Harness { shell, core, root }
    }

    /// Imports `package` and confirms it, which grants every capability it
    /// declares. Returns the confirmation request.
    pub fn install(&self, package: &Path) -> ConfirmationRequest {
        self.core.send(ShellInput::Import {
            package: package.to_path_buf(),
            source: "test".into(),
        });
        let request = self.shell.wait("confirmation", |m| match m {
            ShellMessage::ConfirmationRequest(r) => Some((**r).clone()),
            _ => None,
        });
        self.core.send(ShellInput::Answer(ConfirmationAnswer {
            token: request.token,
            decision: Decision::Confirm,
            native_acknowledged: request.tier == Tier::Native,
        }));
        request
    }

    /// The next tree of `id`, rendered as text.
    pub fn tree(&self, id: &str) -> String {
        self.tree_where(id, |_| true)
    }

    /// The first tree of `id` whose text `f` accepts.
    pub fn tree_where(&self, id: &str, f: impl Fn(&str) -> bool) -> String {
        self.shell.wait("tree", |m| match m {
            ShellMessage::Tree { id: i, tree } if i == id => {
                let text = render(tree);
                f(&text).then_some(text)
            }
            _ => None,
        })
    }

    /// The first shown wings whose text (`render_wings`) `f` accepts.
    pub fn wings_where(&self, f: impl Fn(&str) -> bool) -> String {
        self.shell.wait("wings", |m| match m {
            ShellMessage::Wings(w) => {
                let text = render_wings(w);
                f(&text).then_some(text)
            }
            _ => None,
        })
    }

    pub fn set_wing_place(&self, id: &str, wing: &str, place: Option<&str>) {
        self.core.send(ShellInput::SetWingPlace {
            id: id.into(),
            wing: wing.into(),
            place: place.map(|p| p.parse().unwrap()),
        });
    }

    /// Wing priority, first highest, as `(addon, wing)` pairs.
    pub fn set_wing_order(&self, order: &[(&str, &str)]) {
        self.core.send(ShellInput::SetWingOrder {
            order: order
                .iter()
                .map(|(id, wing)| pandore_core::bus::WingRef {
                    id: id.to_string(),
                    wing: wing.to_string(),
                })
                .collect(),
        });
    }

    pub fn notice(&self, id: &str, key: &str) -> UserMessage {
        self.shell.wait(key, |m| match m {
            ShellMessage::Notice {
                id: Some(i),
                message,
            } if i == id && message.key == key => Some(message.clone()),
            _ => None,
        })
    }

    pub fn state(&self, id: &str, state: AddonState) -> AddonSummary {
        self.shell.wait(&format!("{state:?}"), |m| match m {
            ShellMessage::Addons(l) => l.iter().find(|a| a.id == id && a.state == state).cloned(),
            _ => None,
        })
    }

    fn widget(&self, id: &str, node: &str, kind: WidgetEventKind, value: Option<&str>) {
        self.core.send(ShellInput::Widget {
            id: id.into(),
            event: WidgetEvent {
                node: node.into(),
                kind,
                value: value.map(str::to_string),
            },
        });
    }

    pub fn press(&self, id: &str, node: &str) {
        self.widget(id, node, WidgetEventKind::Press, None);
    }

    pub fn change(&self, id: &str, node: &str, value: &str) {
        self.widget(id, node, WidgetEventKind::Change, Some(value));
    }

    pub fn submit(&self, id: &str, node: &str, value: &str) {
        self.widget(id, node, WidgetEventKind::Submit, Some(value));
    }

    /// Keys typed in a `terminal` node.
    pub fn input(&self, id: &str, node: &str, keys: &str) {
        self.widget(id, node, WidgetEventKind::Input, Some(keys));
    }

    pub fn resize(&self, id: &str, node: &str, cols: u16, rows: u16) {
        self.widget(
            id,
            node,
            WidgetEventKind::Resize,
            Some(&format!("{cols}x{rows}")),
        );
    }

    /// A tab shortcut typed in a `terminal` node (`new`, `close`,
    /// `previous`, `next`).
    pub fn shortcut(&self, id: &str, node: &str, action: &str) {
        self.widget(id, node, WidgetEventKind::Shortcut, Some(action));
    }

    /// Waits until the output streamed to a `terminal` node, joined, holds
    /// `wanted`, and returns what was joined.
    pub fn terminal_output(&self, id: &str, wanted: &str) -> String {
        let mut joined = String::new();
        self.shell
            .wait(&format!("{id} terminal output {wanted:?}"), |m| match m {
                ShellMessage::Terminal { id: i, data, .. } if i == id => {
                    joined.push_str(data);
                    joined.contains(wanted).then(|| joined.clone())
                }
                _ => None,
            })
    }

    pub fn set_setting(&self, id: &str, setting: &str, value: serde_json::Value) {
        self.core.send(ShellInput::SetSetting {
            id: id.into(),
            setting: setting.into(),
            value,
        });
    }
}

/// Polls `f` until it holds, for state that no message announces.
pub fn wait_until(what: &str, f: impl Fn() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !f() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

// ---- renderer ----

/// One node per line, two spaces per level: the node type, `#id` for nodes
/// that send events, the display text in quotes, then the non-default style.
pub fn render(node: &ShellNode) -> String {
    let mut out = String::new();
    line(node, 0, &mut out);
    out
}

fn line(node: &ShellNode, depth: usize, out: &mut String) {
    let pad = "  ".repeat(depth);
    let json = serde_json::to_value(node).unwrap();
    let style = |keys: &[&str]| {
        keys.iter()
            .filter_map(|k| {
                let v = &json[*k];
                let default = matches!(v.as_str(), Some("normal" | "default")) || v == false;
                (!v.is_null() && !default).then(|| match v {
                    serde_json::Value::Bool(_) => format!(" {k}"),
                    other => format!(" {}", other.as_str().unwrap_or(&other.to_string())),
                })
            })
            .collect::<String>()
    };
    match node {
        ShellNode::Column { children } | ShellNode::Row { children } => {
            out.push_str(&format!("{pad}{}\n", json["type"].as_str().unwrap()));
            for c in children {
                line(c, depth + 1, out);
            }
        }
        ShellNode::Scroll { child, .. } => {
            out.push_str(&format!("{pad}scroll\n"));
            line(child, depth + 1, out);
        }
        ShellNode::KeepOpen => out.push_str(&format!("{pad}keep-open\n")),
        ShellNode::Pressable {
            id,
            child,
            selected,
            plain,
        } => {
            let s = if *selected { " selected" } else { "" };
            let s = if *plain {
                format!("{s} plain")
            } else {
                s.to_string()
            };
            out.push_str(&format!("{pad}pressable #{id}{s}\n"));
            line(child, depth + 1, out);
        }
        ShellNode::Text { text, .. } => out.push_str(&format!(
            "{pad}text {text:?}{}\n",
            style(&["size", "weight", "monospace", "color", "marquee"])
        )),
        ShellNode::Terminal { id, font } => {
            out.push_str(&format!("{pad}terminal #{id}"));
            if let Some(f) = font {
                out.push_str(&format!(" font {f:?}"));
            }
            out.push('\n');
        }
        ShellNode::Button { id, label, icon } => out.push_str(&format!(
            "{pad}button #{id} {label:?}{}\n",
            icon.map(|i| format!(" icon {i:?}")).unwrap_or_default()
        )),
        ShellNode::TextInput {
            id,
            value,
            placeholder,
            ..
        } => out.push_str(&format!(
            "{pad}text-input #{id} {value:?}{}{}\n",
            placeholder
                .as_ref()
                .map(|p| format!(" placeholder {p:?}"))
                .unwrap_or_default(),
            style(&["multiline", "secure"])
        )),
        // Image bytes are summarized by length, not printed.
        ShellNode::Image { path, data, size } => out.push_str(&format!(
            "{pad}image {}{}\n",
            match (path, data) {
                (Some(p), _) => format!("{p:?}"),
                (None, d) => format!("data {} bytes", d.as_ref().map_or(0, |d| d.len())),
            },
            size.map(|s| format!(" size {s}")).unwrap_or_default()
        )),
        ShellNode::Visualizer { active } => out.push_str(&format!(
            "{pad}visualizer{}\n",
            if *active { " active" } else { "" }
        )),
        ShellNode::Meter { value } => out.push_str(&format!("{pad}meter {value}\n")),
        ShellNode::Icon { name } => out.push_str(&format!("{pad}icon {name:?}\n")),
        ShellNode::Wave { level } => out.push_str(&format!("{pad}wave {level}\n")),
        ShellNode::Spacer => out.push_str(&format!("{pad}spacer\n")),
        ShellNode::Wing { id, children } => {
            out.push_str(&format!("{pad}wing {id}\n"));
            for c in children {
                line(c, depth + 1, out);
            }
        }
    }
}

/// The shown wings, one side per line from the notch outward: `left`, then
/// `addon/wing size n` and its nodes, then `right` and the same.
pub fn render_wings(wings: &ShownWings) -> String {
    let mut out = String::new();
    for (side, list) in [("left", &wings.left), ("right", &wings.right)] {
        out.push_str(&format!("{side}\n"));
        for w in list {
            out.push_str(&format!("  {}/{} size {}\n", w.id, w.wing, w.size));
            for c in &w.children {
                line(c, 2, &mut out);
            }
        }
    }
    out
}

// ---- packages ----

/// Where the build script put the reference addons' modules.
pub fn built_addons_dir() -> PathBuf {
    PathBuf::from(env!("PANDORE_ADDONS_WASM_DIR"))
}

/// The source folder of the reference addons.
pub fn addons_source_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons")
}

/// A package for reference addon `name` (a folder of `addons/`): its manifest
/// and locales, plus the module the build script produced.
pub fn addon_package(name: &str) -> PathBuf {
    let src = addons_source_dir().join(name);
    let dst = temp(&format!("pkg-{name}")).join(name);
    std::fs::create_dir_all(dst.join("locales")).unwrap();
    std::fs::copy(src.join("manifest.toml"), dst.join("manifest.toml")).unwrap();
    std::fs::copy(src.join("icon.svg"), dst.join("icon.svg")).unwrap();
    for f in std::fs::read_dir(src.join("locales")).unwrap() {
        let f = f.unwrap().path();
        std::fs::copy(&f, dst.join("locales").join(f.file_name().unwrap())).unwrap();
    }
    let module = format!("{}.wasm", name.replace('-', "_"));
    let built = built_addons_dir().join(&module);
    std::fs::copy(&built, dst.join(&module)).unwrap_or_else(|e| panic!("{}: {e}", built.display()));
    dst
}

/// A package with `wat` as its module, for tests of the host. `required` and
/// `optional` are TOML arrays of capability entries, without brackets.
pub fn wat_package(id: &str, wat: &str, required: &str, optional: &str) -> PathBuf {
    let p = temp("wat").join(id);
    std::fs::create_dir_all(p.join("locales")).unwrap();
    std::fs::write(p.join("locales/en.toml"), "name = \"Test\"\n").unwrap();
    std::fs::write(
        p.join("icon.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
    )
    .unwrap();
    std::fs::write(p.join("addon.wasm"), wat::parse_str(wat).unwrap()).unwrap();
    let manifest = format!(
        "manifest_version = 1\nid = \"{id}\"\nversion = \"0.1.0\"\nname = \"name\"\ndescription = \"name\"\nicon = \"icon.svg\"\ntier = \"wasm\"\napi = \">=0.1.0, <0.2.0\"\n\
         [capabilities]\nrequired = [{required}]\noptional = [{optional}]\n[entry]\nmodule = \"addon.wasm\"\n\
         [localization]\ndefault_locale = \"en\"\nresources = \"locales\"\n"
    );
    std::fs::write(p.join("manifest.toml"), manifest).unwrap();
    p
}

/// A native package around `binary` (copied to `bin/addon`), for macOS arm64.
/// `required` and `optional` are TOML arrays of capability entries, without
/// brackets.
pub fn native_package(id: &str, binary: &Path, required: &str, optional: &str) -> PathBuf {
    let p = temp("native").join(id);
    std::fs::create_dir_all(p.join("locales")).unwrap();
    std::fs::create_dir_all(p.join("bin")).unwrap();
    std::fs::write(p.join("locales/en.toml"), "name = \"Test\"\n").unwrap();
    std::fs::write(
        p.join("icon.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
    )
    .unwrap();
    std::fs::copy(binary, p.join("bin/addon"))
        .unwrap_or_else(|e| panic!("{}: {e}", binary.display()));
    let manifest = format!(
        "manifest_version = 1\nid = \"{id}\"\nversion = \"0.1.0\"\nname = \"name\"\ndescription = \"name\"\nicon = \"icon.svg\"\ntier = \"native\"\napi = \">=0.1.0, <0.2.0\"\n\
         [capabilities]\nrequired = [{required}]\noptional = [{optional}]\n\
         [[binaries]]\nos = \"macos\"\narch = \"arm64\"\npath = \"bin/addon\"\nentry = \"pandore-process-1\"\n\
         [localization]\ndefault_locale = \"en\"\nresources = \"locales\"\n"
    );
    std::fs::write(p.join("manifest.toml"), manifest).unwrap();
    p
}
