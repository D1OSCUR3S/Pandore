//! WASM addons written in WAT, run through the core with a fake shell.
//! Run also with `cargo test --release`: the fuel limit must hold in the
//! shipping profile (decided).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use pandore_core::bus::{
    ConfirmationAnswer, Decision, ShellInput, ShellMessage, WidgetEvent, WidgetEventKind,
};
use pandore_core::capabilities::{Arch, Os};
use pandore_core::lifecycle::AddonState;
use pandore_core::{Core, Platform, Settings};
use pandore_wasm::{WasmRuntime, WasmSettings};

struct Shell {
    data: PathBuf,
    messages: Mutex<Vec<ShellMessage>>,
    arrived: Condvar,
}

impl Shell {
    fn wait<T>(&self, what: &str, mut f: impl FnMut(&ShellMessage) -> Option<T>) -> T {
        let deadline = Instant::now() + Duration::from_secs(20);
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

    fn tree(&self, id: &str) -> String {
        self.wait("tree", |m| match m {
            ShellMessage::Tree { id: i, tree } if i == id => {
                Some(serde_json::to_string(tree).unwrap())
            }
            _ => None,
        })
    }

    fn notice(&self, id: &str, key: &str) {
        self.wait(key, |m| {
            matches!(m, ShellMessage::Notice { id: Some(i), message } if i == id && message.key == key).then_some(())
        })
    }

    fn state(&self, id: &str, state: AddonState) {
        self.wait(&format!("{state:?}"), |m| match m {
            ShellMessage::Addons(l) => l
                .iter()
                .any(|a| a.id == id && a.state == state)
                .then_some(()),
            _ => None,
        })
    }
}

impl Platform for Shell {
    fn data_dir(&self) -> PathBuf {
        self.data.clone()
    }
    fn bundled_dir(&self) -> Option<PathBuf> {
        None
    }
    fn user_locales(&self) -> Vec<String> {
        vec!["en".into()]
    }
    fn local_target(&self) -> (Os, Arch) {
        (Os::Macos, Arch::Arm64)
    }
    fn provided_capabilities(&self) -> Vec<String> {
        vec![]
    }
    fn now_unix_secs(&self) -> u64 {
        1_000
    }
    fn deliver(&self, message: ShellMessage) {
        self.messages.lock().unwrap().push(message);
        self.arrived.notify_all();
    }
}

fn temp(name: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join("pandore-wasm-it").join(format!(
        "{}-{name}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const SETTINGS: WasmSettings = WasmSettings {
    fuel_per_call: 10_000_000,
    memory_limit_bytes: 1 << 20,
};

struct Setup {
    shell: Arc<Shell>,
    core: Core,
    root: PathBuf,
}

fn setup() -> Setup {
    let root = temp("t");
    let shell = Arc::new(Shell {
        data: root.join("data"),
        messages: Mutex::new(vec![]),
        arrived: Condvar::new(),
    });
    let core = Core::start(
        shell.clone(),
        vec![Box::new(WasmRuntime::new(SETTINGS))],
        Settings::new(16),
    )
    .unwrap();
    Setup { shell, core, root }
}

fn setup_at(data: PathBuf) -> Setup {
    let shell = Arc::new(Shell {
        data: data.clone(),
        messages: Mutex::new(vec![]),
        arrived: Condvar::new(),
    });
    let core = Core::start(
        shell.clone(),
        vec![Box::new(WasmRuntime::new(SETTINGS))],
        Settings::new(16),
    )
    .unwrap();
    Setup {
        shell,
        core,
        root: data,
    }
}

/// A package with `wat` compiled to `addon.wasm`.
fn package(root: &Path, id: &str, wat: &str, required: &str) -> PathBuf {
    let p = root.join(id);
    std::fs::create_dir_all(p.join("locales")).unwrap();
    std::fs::write(
        p.join("icon.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
    )
    .unwrap();
    std::fs::write(
        p.join("locales/en.toml"),
        "name = \"Test\"\ntitle = \"Counter\"\nadd = \"Add one\"\n",
    )
    .unwrap();
    std::fs::write(p.join("addon.wasm"), wat::parse_str(wat).unwrap()).unwrap();
    let manifest = format!(
        "manifest_version = 1\nid = \"{id}\"\nversion = \"0.1.0\"\nname = \"name\"\nicon = \"icon.svg\"\ntier = \"wasm\"\napi = \"^0.1\"\n\
         [capabilities]\nrequired = [{required}]\n[entry]\nmodule = \"addon.wasm\"\n\
         [localization]\ndefault_locale = \"en\"\nresources = \"locales\"\n"
    );
    std::fs::write(p.join("manifest.toml"), manifest).unwrap();
    p
}

fn install(s: &Setup, id: &str, wat: &str, required: &str) {
    s.core.send(ShellInput::Import {
        package: package(&s.root, id, wat, required),
        source: "test".into(),
    });
    let token = s.shell.wait("confirmation", |m| match m {
        ShellMessage::ConfirmationRequest(r) => Some(r.token),
        _ => None,
    });
    s.core.send(ShellInput::Answer(ConfirmationAnswer {
        token,
        decision: Decision::Confirm,
        optional_granted: vec![],
        native_acknowledged: false,
    }));
}

fn press(id: &str) -> ShellInput {
    ShellInput::Widget {
        id: id.into(),
        event: WidgetEvent {
            node: "inc".into(),
            kind: WidgetEventKind::Press,
            value: None,
        },
    }
}

/// Counter addon: one digit, kept in `storage.kv` under "count". Any widget
/// event adds one. The tree is a template with the digit patched in.
fn counter() -> String {
    let template = r#"{"type":"column","children":[{"type":"text","text":{"key":"title"}},{"type":"text","text":{"value":"0"}},{"type":"button","id":"inc","label":{"key":"add"}}]}"#;
    let digit = template.find("\"0\"").unwrap() + 1;
    let escaped = template.replace('"', "\\\"");
    format!(
        r#"(module
  (import "pandore" "kv_get" (func $kv_get (param i32 i32 i32 i32) (result i32)))
  (import "pandore" "kv_set" (func $kv_set (param i32 i32 i32 i32) (result i32)))
  (import "pandore" "log" (func $log (param i32 i32)))
  (memory (export "memory") 1)
  (data (i32.const 0) "{escaped}")
  (data (i32.const 512) "count")
  (func (export "pandore_alloc") (param i32) (result i32) (i32.const 1024))
  (func (export "pandore_event") (param $p i32) (param $l i32)
    ;; byte 9 of {{"type":"...: s(tart|top), w(idget), g(rants)
    (if (i32.eq (i32.load8_u (i32.add (local.get $p) (i32.const 9))) (i32.const 115))
      (then
        ;; start: read the stored digit, if any, into the template
        (if (i32.eq (call $kv_get (i32.const 512) (i32.const 5) (i32.const 600) (i32.const 1)) (i32.const 1))
          (then (i32.store8 (i32.const {digit}) (i32.load8_u (i32.const 600)))))))
    (if (i32.eq (i32.load8_u (i32.add (local.get $p) (i32.const 9))) (i32.const 119))
      (then
        (i32.store8 (i32.const {digit}) (i32.add (i32.load8_u (i32.const {digit})) (i32.const 1)))
        (drop (call $kv_set (i32.const 512) (i32.const 5) (i32.const {digit}) (i32.const 1)))
        (call $log (i32.const 512) (i32.const 5)))))
  (func (export "pandore_render") (result i64)
    (i64.const {len})))"#,
        len = template.len()
    )
}

/// An addon whose widget handler runs `body`.
fn misbehaving(body: &str) -> String {
    format!(
        r#"(module
  (memory (export "memory") 1)
  (data (i32.const 0) "{{\"type\":\"button\",\"id\":\"inc\",\"label\":{{\"value\":\"x\"}}}}")
  (func $deep (param i32) (result i32) (call $deep (i32.add (local.get 0) (i32.const 1))))
  (func (export "pandore_alloc") (param i32) (result i32) (i32.const 1024))
  (func (export "pandore_event") (param $p i32) (param $l i32)
    (if (i32.eq (i32.load8_u (i32.add (local.get $p) (i32.const 9))) (i32.const 119))
      (then {body})))
  (func (export "pandore_render") (result i64) (i64.const 50)))"#
    )
}

const KV: &str = r#"{ name = "storage.kv" }"#;

#[test]
fn counter_round_trip_and_storage_survives_a_restart() {
    let s = setup();
    install(&s, "org.example.counter", &counter(), KV);
    let t = s.shell.tree("org.example.counter");
    assert!(
        t.contains("\"Counter\"") && t.contains("\"0\"") && t.contains("\"Add one\""),
        "{t}"
    );
    s.shell.state("org.example.counter", AddonState::Running);
    for n in 1..=3 {
        s.core.send(press("org.example.counter"));
        let t = s.shell.tree("org.example.counter");
        assert!(t.contains(&format!("\"{n}\"")), "{t}");
    }
    let data = s.shell.data.clone();
    s.core.shutdown();

    let s = setup_at(data);
    let t = s.shell.tree("org.example.counter");
    assert!(t.contains("\"3\""), "restored from storage.kv: {t}");
}

fn failure_case(body: &str, key: &str) {
    let s = setup();
    install(&s, "org.example.counter", &counter(), KV);
    s.shell.state("org.example.counter", AddonState::Running);
    install(&s, "org.example.bad", &misbehaving(body), "");
    s.shell.state("org.example.bad", AddonState::Running);
    let started = Instant::now();
    s.core.send(press("org.example.bad"));
    s.shell.notice("org.example.bad", key);
    s.shell.state("org.example.bad", AddonState::Failed);
    eprintln!("{key}: reported after {:?}", started.elapsed());
    // The host and the other addon keep working.
    s.core.send(press("org.example.counter"));
    assert!(s.shell.tree("org.example.counter").contains("\"1\""));
}

#[test]
fn a_trap_fails_only_that_addon() {
    failure_case("unreachable", "addon.failure.trap");
}

#[test]
fn an_infinite_loop_is_stopped_by_fuel() {
    failure_case("(loop $l (br $l))", "addon.failure.too-slow");
}

#[test]
fn memory_growth_past_the_limit_fails() {
    failure_case(
        "(loop $l (drop (memory.grow (i32.const 1))) (br $l))",
        "addon.failure.memory",
    );
}

#[test]
fn deep_recursion_fails_on_the_stack_limit() {
    failure_case("(drop (call $deep (i32.const 0)))", "addon.failure.stack");
}

#[test]
fn a_tree_that_does_not_decode_fails() {
    let wat = r#"(module
  (memory (export "memory") 1)
  (data (i32.const 0) "not json")
  (func (export "pandore_alloc") (param i32) (result i32) (i32.const 1024))
  (func (export "pandore_event") (param i32 i32))
  (func (export "pandore_render") (result i64) (i64.const 8)))"#;
    let s = setup();
    install(&s, "org.example.bad", wat, "");
    s.shell.notice("org.example.bad", "addon.failure.bad-tree");
    s.shell.state("org.example.bad", AddonState::Failed);
}

#[test]
fn a_tree_outside_memory_fails() {
    let wat = r#"(module
  (memory (export "memory") 1)
  (func (export "pandore_alloc") (param i32) (result i32) (i32.const 1024))
  (func (export "pandore_event") (param i32 i32))
  (func (export "pandore_render") (result i64) (i64.const 0x7fff000000000010)))"#;
    let s = setup();
    install(&s, "org.example.bad", wat, "");
    s.shell.notice("org.example.bad", "addon.failure.bad-tree");
}

#[test]
fn a_module_without_the_abi_fails_to_load() {
    let s = setup();
    install(
        &s,
        "org.example.bad",
        r#"(module (memory (export "memory") 1))"#,
        "",
    );
    s.shell.notice("org.example.bad", "addon.failure.load");
    s.shell.state("org.example.bad", AddonState::Failed);
}

/// Renders "yes" or "no" depending on whether kv_get was refused with -2 and
/// whether `granted("storage.kv")` said 0.
#[test]
fn storage_is_refused_when_not_declared() {
    let ok = r#"{"type":"text","text":{"value":"yes"}}"#;
    let no = r#"{"type":"text","text":{"value":"no!"}}"#;
    let wat = format!(
        r#"(module
  (import "pandore" "kv_get" (func $kv_get (param i32 i32 i32 i32) (result i32)))
  (import "pandore" "granted" (func $granted (param i32 i32) (result i32)))
  (memory (export "memory") 1)
  (data (i32.const 0) "{ok}")
  (data (i32.const 100) "{no}")
  (data (i32.const 200) "storage.kv")
  (global $which (mut i32) (i32.const 100))
  (func (export "pandore_alloc") (param i32) (result i32) (i32.const 1024))
  (func (export "pandore_event") (param i32 i32)
    (if (i32.and
          (i32.eq (call $kv_get (i32.const 200) (i32.const 1) (i32.const 300) (i32.const 10)) (i32.const -2))
          (i32.eqz (call $granted (i32.const 200) (i32.const 10))))
      (then (global.set $which (i32.const 0)))))
  (func (export "pandore_render") (result i64)
    (i64.or (i64.shl (i64.extend_i32_u (global.get $which)) (i64.const 32)) (i64.const {len}))))"#,
        ok = ok.replace('"', "\\\""),
        no = no.replace('"', "\\\""),
        len = ok.len()
    );
    let s = setup();
    install(&s, "org.example.nokv", &wat, "");
    assert!(s.shell.tree("org.example.nokv").contains("\"yes\""));
}
