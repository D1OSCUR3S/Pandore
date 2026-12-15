//! The core driven through its facade, with a fake shell and a fake runtime.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use pandore_core::bus::{
    AddonEvent, AddonReceiver, ConfirmationAnswer, ConfirmationRequest, Decision, ShellInput,
    ShellMessage, WidgetEvent, WidgetEventKind,
};
use pandore_core::capabilities::{Arch, Os};
use pandore_core::compatibility::BadgeState;
use pandore_core::lifecycle::AddonState;
use pandore_core::manifest::{MANIFEST_FILE, Tier};
use pandore_core::runtime::{
    AddonContext, AddonInstance, AddonRuntime, Failure, Report, ReportSink,
};
use pandore_core::tree::Node;
use pandore_core::{Core, Platform, Settings};

// ---- fake shell ----

struct FakeShell {
    data: PathBuf,
    bundled: Option<PathBuf>,
    now: AtomicU64,
    messages: Mutex<Vec<ShellMessage>>,
    /// The diagnostic log, through `Platform::log`.
    lines: Mutex<Vec<String>>,
    arrived: Condvar,
}

impl FakeShell {
    fn new(data: PathBuf, bundled: Option<PathBuf>) -> Arc<FakeShell> {
        Arc::new(FakeShell {
            data,
            bundled,
            now: AtomicU64::new(1_000),
            messages: Mutex::new(Vec::new()),
            lines: Mutex::new(Vec::new()),
            arrived: Condvar::new(),
        })
    }

    /// Waits for the first message matching `f` (and removes it and everything before it).
    fn wait<T>(&self, what: &str, mut f: impl FnMut(&ShellMessage) -> Option<T>) -> T {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut messages = self.messages.lock().unwrap();
        loop {
            if let Some(pos) = messages.iter().position(|m| f(m).is_some()) {
                let found = f(&messages[pos]).unwrap();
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

    fn state_of(&self, id: &str, state: AddonState) {
        self.wait(&format!("{id} {state:?}"), |m| match m {
            ShellMessage::Addons(list) => list
                .iter()
                .any(|a| a.id == id && a.state == state)
                .then_some(()),
            _ => None,
        });
    }

    fn notice(&self, key: &str) -> ShellMessage {
        self.wait(key, |m| {
            matches!(m, ShellMessage::Notice { message, .. } if message.key == key)
                .then(|| m.clone())
        })
    }

    fn confirmation(&self) -> ConfirmationRequest {
        self.wait("confirmation", |m| match m {
            ShellMessage::ConfirmationRequest(r) => Some((**r).clone()),
            _ => None,
        })
    }

    fn tree_text(&self, id: &str) -> String {
        self.wait("tree", |m| match m {
            ShellMessage::Tree { id: i, tree } if i == id => {
                Some(serde_json::to_string(tree).unwrap())
            }
            _ => None,
        })
    }
}

impl Platform for FakeShell {
    fn data_dir(&self) -> PathBuf {
        self.data.clone()
    }
    fn bundled_dir(&self) -> Option<PathBuf> {
        self.bundled.clone()
    }
    fn user_locales(&self) -> Vec<String> {
        vec!["fr-FR".into()]
    }
    fn local_target(&self) -> (Os, Arch) {
        (Os::Macos, Arch::Arm64)
    }
    fn provided_capabilities(&self) -> Vec<String> {
        vec!["ui.text-input".into(), "clipboard.write".into()]
    }
    fn now_unix_secs(&self) -> u64 {
        self.now.load(Ordering::SeqCst)
    }
    fn deliver(&self, message: ShellMessage) {
        assert_ne!(std::thread::current().name(), Some("main"));
        self.messages.lock().unwrap().push(message);
        self.arrived.notify_all();
    }
    fn log(&self, line: &str) {
        self.lines.lock().unwrap().push(line.to_string());
    }
}

// ---- fake runtime: a counter. Press "inc" adds one, "trap" fails, "bad" sends a bad tree. ----

#[derive(Default)]
struct Counters {
    loads: AtomicUsize,
    joins: AtomicUsize,
    grant_changes: AtomicUsize,
    settings: std::sync::Mutex<Vec<serde_json::Value>>,
    /// Milliseconds between the first tree and `Started`.
    start_gap_ms: AtomicU64,
}

struct FakeRuntime(Arc<Counters>);

struct FakeInstance(Option<std::thread::JoinHandle<()>>, Arc<Counters>);

impl AddonInstance for FakeInstance {
    fn join(mut self: Box<Self>) {
        if let Some(t) = self.0.take() {
            t.join().unwrap();
        }
        self.1.joins.fetch_add(1, Ordering::SeqCst);
    }
}

fn tree(count: u64) -> Node {
    serde_json::from_value(serde_json::json!({"type":"column","children":[
        {"type":"text","text":{"key":"title"}},
        {"type":"text","text":{"value": count.to_string()}},
        {"type":"button","id":"inc","label":{"key":"add"}},
        {"type":"button","id":"trap","label":{"value":"trap"}},
        {"type":"button","id":"bad","label":{"value":"bad"}}]}))
    .unwrap()
}

impl AddonRuntime for FakeRuntime {
    fn tier(&self) -> Tier {
        Tier::Wasm
    }

    fn load(
        &mut self,
        mut cx: AddonContext,
        events: AddonReceiver,
        sink: ReportSink,
    ) -> Result<Box<dyn AddonInstance>, String> {
        self.0.loads.fetch_add(1, Ordering::SeqCst);
        let counters = self.0.clone();
        let t = std::thread::spawn(move || {
            let mut count: u64 = cx
                .kv
                .as_ref()
                .and_then(|kv| kv.get("count"))
                .map_or(0, |v| v.parse().unwrap());
            while let Some(event) = events.recv() {
                match event {
                    AddonEvent::Start => {
                        sink.send(Report::Tree(tree(count)));
                        let gap = counters.start_gap_ms.load(Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(gap));
                        sink.send(Report::Started);
                    }
                    AddonEvent::Widget(w) if w.node == "inc" => {
                        count += 1;
                        if let Some(kv) = cx.kv.as_mut() {
                            kv.set("count", &count.to_string()).unwrap();
                        }
                        sink.send(Report::Tree(tree(count)));
                    }
                    AddonEvent::Widget(w) if w.node == "trap" => {
                        sink.send(Report::Failed(Failure::Trap("unreachable".into())));
                        return;
                    }
                    AddonEvent::Widget(_) => {
                        let bad = serde_json::json!({"type":"row","children":[
                            {"type":"button","id":"x","label":{"value":"a"}},
                            {"type":"button","id":"x","label":{"value":"b"}}]});
                        sink.send(Report::Tree(serde_json::from_value(bad).unwrap()));
                    }
                    AddonEvent::GrantsChanged(_) => {
                        counters.grant_changes.fetch_add(1, Ordering::SeqCst);
                    }
                    AddonEvent::Settings(v) => {
                        counters.settings.lock().unwrap().push(v["step"].clone());
                    }
                    AddonEvent::Timer(_) | AddonEvent::Http(_) => {}
                    AddonEvent::Stop => return,
                }
            }
        });
        Ok(Box::new(FakeInstance(Some(t), self.0.clone())))
    }
}

// ---- fixtures ----

fn temp(name: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join("pandore-core-it").join(format!(
        "{}-{name}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn package(dir: &Path, id: &str, tier: Tier) -> PathBuf {
    let p = dir.join(id);
    std::fs::create_dir_all(p.join("locales")).unwrap();
    std::fs::write(
        p.join("icon.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
    )
    .unwrap();
    std::fs::write(p.join("locales/en.toml"), "\"addon.name\" = \"Counter\"\ntitle = \"Counter\"\nadd = \"Add one\"\nwhy = \"Copy the count\"\n").unwrap();
    std::fs::write(
        p.join("locales/fr.toml"),
        "\"addon.name\" = \"Compteur\"\nadd = \"Ajouter\"\n",
    )
    .unwrap();
    let tier_fields = match tier {
        Tier::Wasm => {
            std::fs::write(p.join("addon.wasm"), b"").unwrap();
            "tier = \"wasm\"\n[entry]\nmodule = \"addon.wasm\"\n".to_string()
        }
        Tier::Native => {
            std::fs::write(p.join("addon.bin"), b"").unwrap();
            "tier = \"native\"\n[[binaries]]\nos = \"macos\"\narch = \"arm64\"\npath = \"addon.bin\"\nentry = \"main\"\n".to_string()
        }
    };
    let manifest = format!(
        "manifest_version = 1\nid = \"{id}\"\nversion = \"0.1.0\"\nname = \"addon.name\"\ndescription = \"addon.name\"\nicon = \"icon.svg\"\napi = \"^0.1\"\n\
         [capabilities]\nrequired = [{{ name = \"storage.kv\" }}]\n\
         optional = [{{ name = \"clipboard.write\", reason = \"why\" }}, {{ name = \"power.battery\" }}]\n\
         [localization]\ndefault_locale = \"en\"\nresources = \"locales\"\n\
         [[settings]]\nid = \"step\"\ntitle = \"add\"\nkind = \"number\"\nmin = 1\nmax = 5\ndefault = 1\n{tier_fields}"
    );
    // Tier fields must come after the root keys: put the root keys first.
    let (root, rest) = manifest.split_once("[capabilities]").unwrap();
    let (caps_and_loc, tier_part) = rest.split_once("tier = ").unwrap();
    let tier_line_end = tier_part.find('\n').unwrap();
    let text = format!(
        "{root}tier = {}\n[capabilities]{caps_and_loc}{}",
        &tier_part[..tier_line_end],
        &tier_part[tier_line_end + 1..]
    );
    std::fs::write(p.join(MANIFEST_FILE), text).unwrap();
    p
}

struct Setup {
    shell: Arc<FakeShell>,
    counters: Arc<Counters>,
    core: Core,
}

fn start(shell: Arc<FakeShell>, counters: Arc<Counters>) -> Setup {
    let core = Core::start(
        shell.clone(),
        vec![Box::new(FakeRuntime(counters.clone()))],
        Settings::new(16),
    )
    .unwrap();
    Setup {
        shell,
        counters,
        core,
    }
}

fn fresh() -> (Setup, PathBuf) {
    let root = temp("core");
    let s = start(
        FakeShell::new(root.join("data"), None),
        Arc::new(Counters::default()),
    );
    (s, root)
}

fn confirm(token: u64) -> ShellInput {
    ShellInput::Answer(ConfirmationAnswer {
        token,
        decision: Decision::Confirm,
        native_acknowledged: false,
    })
}

fn press(id: &str, node: &str) -> ShellInput {
    ShellInput::Widget {
        id: id.into(),
        event: WidgetEvent {
            node: node.into(),
            kind: WidgetEventKind::Press,
            value: None,
        },
    }
}

const ID: &str = "org.example.counter";

fn import_and_confirm(s: &Setup, root: &Path) {
    let p = package(root, ID, Tier::Wasm);
    s.core.send(ShellInput::Import {
        package: p,
        source: "file:///Downloads/counter".into(),
    });
    let r = s.shell.confirmation();
    s.core.send(confirm(r.token));
    s.shell.state_of(ID, AddonState::Running);
}

// ---- tests ----

#[test]
fn import_shows_the_sheet_and_loads_nothing_before_confirmation() {
    let (s, root) = fresh();
    let p = package(&root, ID, Tier::Wasm);
    s.core.send(ShellInput::Import {
        package: p,
        source: "file:///Downloads/counter".into(),
    });
    let r = s.shell.confirmation();
    assert_eq!(s.counters.loads.load(Ordering::SeqCst), 0);
    assert_eq!(
        (r.id.as_str(), r.version.as_str(), r.tier),
        (ID, "0.1.0", Tier::Wasm)
    );
    assert_eq!(
        r.name, "Compteur",
        "resolved with the user's locale, fr-FR then fr"
    );
    assert_eq!(r.source, "file:///Downloads/counter");
    assert_eq!(
        r.badges[&Os::Macos].state,
        BadgeState::Partial,
        "power.battery is not provided by this shell"
    );
    assert_eq!(r.badges[&Os::Linux].state, BadgeState::Unknown);
    assert_eq!(r.required[0].capability, "storage.kv");
    assert_eq!(r.required[0].title_key, "permission.storage.kv.title");
    assert_eq!(
        r.optional[0].addon_reason.as_deref(),
        Some("Copy the count")
    );
    assert!(r.native_warning.is_none());
    assert_eq!(r.unsigned_notice.key, "import.notice.unsigned");

    s.core.send(confirm(r.token));
    let tree = s.shell.tree_text(ID);
    assert!(
        tree.contains("\"Ajouter\"") && tree.contains("\"0\""),
        "{tree}"
    );
    s.shell.state_of(ID, AddonState::Running);
    assert_eq!(s.counters.loads.load(Ordering::SeqCst), 1);
}

#[test]
fn bad_answers_are_refused_and_the_request_stays_pending() {
    let (s, root) = fresh();
    s.core.send(ShellInput::Import {
        package: package(&root, ID, Tier::Wasm),
        source: "x".into(),
    });
    let r = s.shell.confirmation();
    s.core.send(confirm(r.token + 100));
    s.shell.notice("import.error.unknown-request");
    assert_eq!(s.counters.loads.load(Ordering::SeqCst), 0);
    s.core.send(confirm(r.token));
    s.shell.state_of(ID, AddonState::Running);
}

#[test]
fn cancel_drops_an_import_and_invalid_or_duplicate_imports_are_rejected() {
    let (s, root) = fresh();
    let p = package(&root, ID, Tier::Wasm);
    s.core.send(ShellInput::Import {
        package: p.clone(),
        source: "x".into(),
    });
    let r = s.shell.confirmation();
    s.core.send(ShellInput::Answer(ConfirmationAnswer {
        token: r.token,
        decision: Decision::Cancel,
        native_acknowledged: false,
    }));
    s.shell.wait("empty list", |m| {
        matches!(m, ShellMessage::Addons(l) if l.is_empty()).then_some(())
    });

    std::fs::write(p.join(MANIFEST_FILE), "id = 3").unwrap();
    s.core.send(ShellInput::Import {
        package: p.clone(),
        source: "x".into(),
    });
    let errors = s.shell.wait("rejection", |m| match m {
        ShellMessage::ImportRejected { errors } => Some(errors.clone()),
        _ => None,
    });
    assert_eq!(errors[0].key, "manifest.error.missing-field");

    let p = package(&root.join("again"), ID, Tier::Wasm);
    import_and_confirm(&s, &root);
    s.core.send(ShellInput::Import {
        package: p,
        source: "x".into(),
    });
    let errors = s.shell.wait("rejection", |m| match m {
        ShellMessage::ImportRejected { errors } => Some(errors.clone()),
        _ => None,
    });
    assert_eq!(errors[0].key, "import.error.already-installed");
}

#[test]
fn a_press_on_the_first_tree_is_not_lost_before_started() {
    let (s, root) = fresh();
    s.counters.start_gap_ms.store(300, Ordering::SeqCst);
    let p = package(&root, ID, Tier::Wasm);
    s.core.send(ShellInput::Import {
        package: p,
        source: "file:///Downloads/counter".into(),
    });
    let r = s.shell.confirmation();
    s.core.send(confirm(r.token));
    // The tree is shown before the addon reports `Started`: a press then
    // must still reach it.
    assert!(s.shell.tree_text(ID).contains("\"0\""));
    s.core.send(press(ID, "inc"));
    let t = s.shell.tree_text(ID);
    assert!(t.contains("\"1\""), "{t}");
}

#[test]
fn widget_events_reach_the_addon_in_order() {
    let (s, root) = fresh();
    import_and_confirm(&s, &root);
    for _ in 0..3 {
        s.core.send(press(ID, "inc"));
    }
    for n in 1..=3 {
        let t = s.shell.tree_text(ID);
        assert!(t.contains(&format!("\"{n}\"")), "{t}");
    }
}

#[test]
fn failures_lead_to_quarantine_and_back_only_after_the_warning() {
    let (s, root) = fresh();
    import_and_confirm(&s, &root);
    for i in 0..3 {
        s.core.send(press(ID, "trap"));
        s.shell.notice("addon.failure.trap");
        if i < 2 {
            s.shell.state_of(ID, AddonState::Failed);
            // No automatic restart: the user enables it again.
            s.core.send(ShellInput::Enable {
                id: ID.into(),
                warning_acknowledged: false,
            });
            s.shell.state_of(ID, AddonState::Running);
        }
    }
    s.shell.notice("addon.quarantined");
    s.shell.state_of(ID, AddonState::Quarantined);
    s.core.send(ShellInput::Enable {
        id: ID.into(),
        warning_acknowledged: false,
    });
    s.shell.notice("addon.warning.quarantined");
    s.core.send(ShellInput::Enable {
        id: ID.into(),
        warning_acknowledged: true,
    });
    s.shell.state_of(ID, AddonState::Running);
    assert_eq!(s.counters.loads.load(Ordering::SeqCst), 4);
}

#[test]
fn failures_outside_the_window_do_not_quarantine() {
    let (s, root) = fresh();
    import_and_confirm(&s, &root);
    for _ in 0..3 {
        s.core.send(press(ID, "trap"));
        s.shell.state_of(ID, AddonState::Failed);
        s.shell.now.fetch_add(601, Ordering::SeqCst);
        s.core.send(ShellInput::Enable {
            id: ID.into(),
            warning_acknowledged: false,
        });
        s.shell.state_of(ID, AddonState::Running);
    }
}

#[test]
fn a_bad_tree_is_a_failure() {
    let (s, root) = fresh();
    import_and_confirm(&s, &root);
    s.core.send(press(ID, "bad"));
    let n = s.shell.notice("addon.failure.bad-tree");
    let ShellMessage::Notice { id, message } = n else {
        unreachable!()
    };
    assert_eq!(id.as_deref(), Some(ID));
    assert_eq!(message.param("reason"), Some("tree.error.duplicate-id"));
    s.shell.state_of(ID, AddonState::Failed);
    assert!(
        s.counters.joins.load(Ordering::SeqCst) >= 1,
        "the instance was stopped and joined"
    );
}

#[test]
fn state_and_data_survive_a_restart() {
    let (s, root) = fresh();
    import_and_confirm(&s, &root);
    s.core.send(press(ID, "inc"));
    assert!(s.shell.tree_text(ID).contains("\"1\""));
    let Setup {
        shell,
        counters,
        core,
    } = s;
    core.shutdown();
    assert_eq!(
        counters.joins.load(Ordering::SeqCst),
        1,
        "shutdown joined the instance"
    );

    let s = start(
        FakeShell::new(shell.data.clone(), None),
        Arc::new(Counters::default()),
    );
    let t = s.shell.tree_text(ID);
    assert!(t.contains("\"1\""), "kv value restored: {t}");
    s.shell.state_of(ID, AddonState::Running);

    s.core.send(ShellInput::Disable { id: ID.into() });
    s.shell.state_of(ID, AddonState::Disabled);
    let data = s.shell.data.clone();
    s.core.shutdown();
    let s = start(FakeShell::new(data, None), Arc::new(Counters::default()));
    s.shell.state_of(ID, AddonState::Disabled);
    assert_eq!(s.counters.loads.load(Ordering::SeqCst), 0);
}

#[test]
fn a_marker_left_by_a_crash_skips_the_addon_at_next_launch() {
    let (s, root) = fresh();
    import_and_confirm(&s, &root);
    let data = s.shell.data.clone();
    s.core.shutdown();
    // Simulate the app dying while the addon was loading.
    std::fs::write(data.join("markers").join(ID), b"").unwrap();

    let s = start(FakeShell::new(data, None), Arc::new(Counters::default()));
    s.shell.notice("addon.failure.crashed-last-launch");
    s.shell.state_of(ID, AddonState::Failed);
    assert_eq!(s.counters.loads.load(Ordering::SeqCst), 0);
    assert!(!s.shell.data.join("markers").join(ID).exists());
}

#[test]
fn corrupt_state_is_reported() {
    let root = temp("corrupt");
    std::fs::create_dir_all(root.join("data")).unwrap();
    std::fs::write(root.join("data/state.json"), b"{{").unwrap();
    let s = start(
        FakeShell::new(root.join("data"), None),
        Arc::new(Counters::default()),
    );
    s.shell.notice("storage.corrupt");
    // The detail goes to the platform log, not to standard error.
    let lines = s.shell.lines.lock().unwrap();
    assert!(
        lines.iter().any(|l| l.contains("state.json is corrupt")),
        "{lines:?}"
    );
}

#[test]
fn bundled_addons_start_disabled_and_enable_without_confirmation() {
    let root = temp("bundled");
    let bundled = root.join("bundled");
    package(&bundled, ID, Tier::Wasm);
    let s = start(
        FakeShell::new(root.join("data"), Some(bundled)),
        Arc::new(Counters::default()),
    );
    s.shell.wait("bundled", |m| match m {
        ShellMessage::Addons(l) => l
            .iter()
            .any(|a| a.id == ID && a.bundled && a.state == AddonState::Validated)
            .then_some(()),
        _ => None,
    });
    assert_eq!(s.counters.loads.load(Ordering::SeqCst), 0);
    s.core.send(ShellInput::Enable {
        id: ID.into(),
        warning_acknowledged: false,
    });
    s.shell.state_of(ID, AddonState::Running);
    assert!(
        !s.shell
            .messages
            .lock()
            .unwrap()
            .iter()
            .any(|m| matches!(m, ShellMessage::ConfirmationRequest(_)))
    );
}

#[test]
fn bundled_addons_follow_the_running_app() {
    let root = temp("bundled-moved");
    let old = root.join("old");
    package(&old, ID, Tier::Wasm);
    let s = start(
        FakeShell::new(root.join("data"), Some(old.clone())),
        Arc::new(Counters::default()),
    );
    s.shell.state_of(ID, AddonState::Validated);
    s.core.send(ShellInput::Enable {
        id: ID.into(),
        warning_acknowledged: false,
    });
    s.shell.state_of(ID, AddonState::Running);
    s.core.shutdown();

    // Another copy of the app (a release next to a dev build): the old one is gone.
    std::fs::remove_dir_all(&old).unwrap();
    let new = root.join("new");
    let expected = package(&new, ID, Tier::Wasm).display().to_string();
    let s = start(
        FakeShell::new(root.join("data"), Some(new)),
        Arc::new(Counters::default()),
    );
    s.shell
        .wait("the addon from the new app, running", |m| match m {
            ShellMessage::Addons(l) => l
                .iter()
                .any(|a| a.id == ID && a.package == expected && a.state == AddonState::Running)
                .then_some(()),
            _ => None,
        });
}

#[test]
fn native_addons_need_the_extra_acknowledgement_and_do_not_start_yet() {
    let (s, root) = fresh();
    let id = "org.example.native";
    s.core.send(ShellInput::Import {
        package: package(&root, id, Tier::Native),
        source: "x".into(),
    });
    let r = s.shell.confirmation();
    assert_eq!(
        r.native_warning.as_ref().map(|m| m.key.as_str()),
        Some("import.warning.native")
    );
    s.core.send(confirm(r.token));
    s.shell.notice("import.error.native-not-acknowledged");
    s.core.send(ShellInput::Answer(ConfirmationAnswer {
        token: r.token,
        decision: Decision::Confirm,
        native_acknowledged: true,
    }));
    s.shell.notice("addon.notice.native-not-supported");
    s.shell.state_of(id, AddonState::Disabled);
    assert_eq!(s.counters.loads.load(Ordering::SeqCst), 0);
}

#[test]
fn settings_reach_the_addon_and_are_kept() {
    let (s, root) = fresh();
    import_and_confirm(&s, &root);
    let set = |v: serde_json::Value| {
        s.core.send(ShellInput::SetSetting {
            id: ID.into(),
            setting: "step".into(),
            value: v,
        })
    };
    // Out of range, wrong type, unknown setting: dropped.
    set(serde_json::json!(9));
    set(serde_json::json!("2"));
    s.core.send(ShellInput::SetSetting {
        id: ID.into(),
        setting: "nope".into(),
        value: serde_json::json!(1),
    });
    set(serde_json::json!(3));
    s.shell.wait("the new value in the list", |m| match m {
        ShellMessage::Addons(l) => l
            .iter()
            .find(|a| a.id == ID && a.settings[0].value == serde_json::json!(3))
            .map(|a| assert_eq!(a.settings[0].title, "Ajouter")),
        _ => None,
    });
    // The instance thread may still be reading its queue.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while s.counters.settings.lock().unwrap().len() < 2 && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(
        *s.counters.settings.lock().unwrap(),
        [serde_json::json!(1), serde_json::json!(3)]
    );
    let stored =
        std::fs::read_to_string(root.join("data/addons").join(ID).join("settings.json")).unwrap();
    assert!(stored.contains("\"step\": 3"), "{stored}");
}
