//! The native tier against the test addons in `src/bin`, built from source.
//! Each failure goes through the crash guard, and the core and the other
//! addons keep running. Run also with `cargo test --release`.
//!
//! What these tests show is listed with evidence in
//! docs/native/NATIVE-FINDINGS.md. None of it is a sandbox.

use std::path::Path;
use std::time::Duration;

use pandore_core::bus::{ConfirmationAnswer, Decision, ShellInput, ShellMessage};
use pandore_core::capabilities::Os;
use pandore_core::compatibility::BadgeState;
use pandore_core::lifecycle::AddonState;
use pandore_core::services::Signature;
use pandore_native::NativeSettings;
use pandore_testshell::*;

const FAST: NativeSettings = NativeSettings {
    handshake: Duration::from_secs(5),
    event_deadline: Duration::from_millis(1500),
    stop_deadline: Duration::from_secs(1),
    max_frame: 512 * 1024,
    memory_limit_bytes: Some(256 * 1024 * 1024),
};

fn harness() -> Harness {
    Harness::start(Options {
        native: Some(FAST),
        ..Options::default()
    })
}

fn fixture(name: &str) -> &'static Path {
    let path = match name {
        "conform" => env!("CARGO_BIN_EXE_fixture-conform"),
        "crash" => env!("CARGO_BIN_EXE_fixture-crash"),
        "hang" => env!("CARGO_BIN_EXE_fixture-hang"),
        "leak" => env!("CARGO_BIN_EXE_fixture-leak"),
        "bad-protocol" => env!("CARGO_BIN_EXE_fixture-bad-protocol"),
        "bad-api" => env!("CARGO_BIN_EXE_fixture-bad-api"),
        "undeclared" => env!("CARGO_BIN_EXE_fixture-undeclared"),
        "stdout-noise" => env!("CARGO_BIN_EXE_fixture-stdout-noise"),
        "exit-early" => env!("CARGO_BIN_EXE_fixture-exit-early"),
        "sandboxed" => env!("CARGO_BIN_EXE_fixture-sandboxed"),
        "silent" => env!("CARGO_BIN_EXE_fixture-silent"),
        _ => unreachable!(),
    };
    Path::new(path)
}

fn install(
    h: &Harness,
    id: &str,
    name: &str,
    required: &str,
    optional: &str,
) -> std::path::PathBuf {
    let p = native_package(id, fixture(name), required, optional);
    h.install(&p, &[]);
    p
}

const KV: &str = r#"{ name = "storage.kv" }"#;

/// Whether any process still runs the binary at `path` (pgrep on the path).
fn running(path: &Path) -> bool {
    std::process::Command::new("pgrep")
        .arg("-f")
        .arg(path)
        .output()
        .map(|o| !o.stdout.is_empty())
        .unwrap_or(false)
}

fn param<'a>(m: &'a pandore_core::UserMessage, name: &str) -> Option<&'a str> {
    m.params
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}

fn enable(h: &Harness, id: &str, warning_acknowledged: bool) {
    h.core.send(ShellInput::Enable {
        id: id.into(),
        warning_acknowledged,
    });
}

#[test]
fn a_conforming_addon_renders_handles_presses_timers_and_kv() {
    let h = harness();
    let id = "org.example.conform";
    install(&h, id, "conform", KV, "");
    h.state(id, AddonState::Running);
    h.tree_where(id, |t| t.contains("tick"));
    h.press(id, "inc");
    h.tree_where(id, |t| t.contains("count 1") && t.contains("pressed"));
    h.press(id, "inc");
    h.tree_where(id, |t| t.contains("count 2"));
    // Stop and start again: the count was stored through the host.
    h.core.send(ShellInput::Disable { id: id.into() });
    h.state(id, AddonState::Disabled);
    enable(&h, id, false);
    h.tree_where(id, |t| t.contains("count 2") && t.contains("started"));
}

#[test]
fn a_crash_ends_only_the_addon_and_three_lead_to_quarantine() {
    let h = harness();
    let ok = "org.example.ok";
    install(&h, ok, "conform", KV, "");
    h.state(ok, AddonState::Running);
    let id = "org.example.crash";
    install(&h, id, "crash", "", "");
    let m = h.notice(id, "addon.failure.signaled");
    assert_eq!(param(&m, "signal"), Some("6"), "SIGABRT");
    h.state(id, AddonState::Failed);
    // The core and the other addon still answer.
    h.press(ok, "inc");
    h.tree_where(ok, |t| t.contains("count 1"));
    enable(&h, id, false);
    h.notice(id, "addon.failure.signaled");
    enable(&h, id, false);
    h.notice(id, "addon.failure.signaled");
    h.state(id, AddonState::Quarantined);
    enable(&h, id, false);
    h.notice(id, "addon.warning.quarantined");
}

/// What a Gatekeeper block looks like from the core: no handshake at all.
/// The notice must not blame the addon for hanging (manual check 4).
#[test]
fn no_handshake_is_not_started_not_unresponsive() {
    let h = Harness::start(Options {
        native: Some(NativeSettings {
            handshake: Duration::from_millis(500),
            ..FAST
        }),
        ..Options::default()
    });
    let id = "org.example.silent";
    let p = install(&h, id, "silent", "", "");
    h.notice(id, "addon.failure.not-started");
    h.state(id, AddonState::Failed);
    wait_until("the silent child is gone", || {
        !running(&p.join("bin/addon"))
    });
}

#[test]
fn a_downloaded_binary_gets_the_may_be_blocked_notice() {
    let h = harness();
    let p = native_package("org.example.dl", fixture("conform"), "", "");
    let r = h.install(&p, &[]);
    assert!(r.quarantine_notice.is_none());
    h.shell
        .inspector
        .download_quarantine
        .store(true, std::sync::atomic::Ordering::Relaxed);
    let p = native_package("org.example.dl2", fixture("conform"), "", "");
    let r = h.install(&p, &[]);
    assert_eq!(
        r.quarantine_notice.map(|m| m.key),
        Some("import.notice.may-be-blocked".to_string())
    );
}

#[test]
fn a_hang_is_detected_and_the_process_is_killed() {
    let h = harness();
    let id = "org.example.hang";
    let p = install(&h, id, "hang", "", "");
    h.tree_where(id, |t| t.contains("hanging"));
    assert!(
        running(&p.join("bin/addon")),
        "the child runs while it hangs"
    );
    h.notice(id, "addon.failure.unresponsive");
    h.state(id, AddonState::Failed);
    wait_until("the hung child is gone", || !running(&p.join("bin/addon")));
}

/// N-T5. `setrlimit` (address space and data) is set before `exec`, but on
/// macOS 27.0.1 arm64 the child grows past it: memory is not guarded on this
/// OS. The test pins that outcome so a change is noticed.
#[test]
fn memory_growth_is_not_limited_on_this_os() {
    let h = harness();
    let id = "org.example.leak";
    install(&h, id, "leak", "", "");
    // Recorded outcome on macOS 27.0.1 arm64: see NATIVE-FINDINGS.md.
    let outcome = h.shell.wait("leak outcome", |m| match m {
        ShellMessage::Notice {
            id: Some(i),
            message,
        } if i == id && message.key.starts_with("addon.failure.") => {
            Some(format!("failure {}", message.key))
        }
        ShellMessage::Tree { id: i, tree } if i == id && render(tree).contains("leak-cap") => {
            Some("cap reached: limit not enforced".to_string())
        }
        _ => None,
    });
    eprintln!("N-T5 outcome: {outcome}");
    assert_eq!(outcome, "cap reached: limit not enforced");
}

#[test]
fn a_wrong_protocol_or_api_fails_the_handshake() {
    let h = harness();
    install(&h, "org.example.proto", "bad-protocol", "", "");
    h.notice("org.example.proto", "addon.failure.protocol");
    install(&h, "org.example.api", "bad-api", "", "");
    h.notice("org.example.api", "addon.failure.protocol");
    for id in ["org.example.proto", "org.example.api"] {
        assert!(
            !h.shell
                .has(|m| matches!(m, ShellMessage::Tree { id: i, .. } if i == id))
        );
    }
}

#[test]
fn undeclared_and_ungranted_calls_are_refused_and_the_addon_keeps_running() {
    let h = harness();
    let id = "org.example.undeclared";
    install(&h, id, "undeclared", "", r#"{ name = "clipboard.write" }"#);
    h.tree_where(id, |t| t.contains("kv -2 clip -2 bogus -7"));
    h.state(id, AddonState::Running);
}

#[test]
fn text_on_stdout_breaks_the_protocol() {
    let h = harness();
    let id = "org.example.noise";
    install(&h, id, "stdout-noise", "", "");
    h.notice(id, "addon.failure.protocol");
}

#[test]
fn an_addon_that_exits_on_its_own_is_a_failure() {
    let h = harness();
    let id = "org.example.exit";
    install(&h, id, "exit-early", "", "");
    let m = h.notice(id, "addon.failure.exited");
    assert_eq!(param(&m, "code"), Some("0"));
}

/// A thin x86_64 Mach-O header, never executed.
fn x86_64_header() -> Vec<u8> {
    let mut b = 0xfeed_facfu32.to_le_bytes().to_vec();
    b.extend(0x0100_0007u32.to_le_bytes());
    b.extend([0; 24]);
    b
}

#[test]
fn a_binary_for_another_architecture_never_runs() {
    let h = harness();
    let dir = temp("wrong-arch");
    let bin = dir.join("x86");
    std::fs::write(&bin, x86_64_header()).unwrap();
    // Declared arm64, but the file holds x86_64 code: does not work.
    let p = native_package("org.example.lie", &bin, "", "");
    let r = h.install(&p, &[]);
    assert_eq!(r.badges[&Os::Macos].state, BadgeState::DoesNotWork);
    assert_eq!(
        r.badges[&Os::Macos].reasons[0].key,
        "badge.reason.binary-wrong-arch"
    );
    h.notice("org.example.lie", "addon.notice.cannot-run-here");
    // Declared x86_64 only: no binary for this machine.
    let p = native_package("org.example.x86", &bin, "", "");
    let m = std::fs::read_to_string(p.join("manifest.toml")).unwrap();
    std::fs::write(
        p.join("manifest.toml"),
        m.replace("\"arm64\"", "\"x86_64\""),
    )
    .unwrap();
    let r = h.install(&p, &[]);
    assert_eq!(r.badges[&Os::Macos].state, BadgeState::NoBinary);
    h.notice("org.example.x86", "addon.notice.cannot-run-here");
}

#[test]
fn the_confirmation_shows_binaries_inspection_and_disclosed_capabilities() {
    let h = harness();
    let p = native_package(
        "org.example.pty",
        fixture("conform"),
        r#"{ name = "process.pty" }, { name = "storage.kv" }"#,
        "",
    );
    let r = h.install(&p, &[]);
    assert!(r.native_warning.is_some());
    assert_eq!(
        r.unsandboxed_warning.as_ref().map(|m| m.key.as_str()),
        Some("import.warning.native-unsandboxed")
    );
    assert_eq!(r.binaries.len(), 1);
    assert!(r.binaries[0].local);
    let inspection = r.inspection.expect("inspected");
    assert_eq!(inspection.signature, Signature::AdHoc);
    let pty = r
        .required
        .iter()
        .find(|l| l.capability == "process.pty")
        .unwrap();
    assert!(pty.disclosed_only);
    let kv = r
        .required
        .iter()
        .find(|l| l.capability == "storage.kv")
        .unwrap();
    assert!(!kv.disclosed_only);
    assert_eq!(r.badges[&Os::Macos].state, BadgeState::Works);
    h.state("org.example.pty", AddonState::Running);
}

#[test]
fn a_changed_binary_asks_again_and_never_runs_until_confirmed() {
    let h = harness();
    let id = "org.example.pinned";
    let p = install(&h, id, "conform", KV, "");
    h.state(id, AddonState::Running);
    h.core.send(ShellInput::Disable { id: id.into() });
    h.state(id, AddonState::Disabled);
    let bin = p.join("bin/addon");
    let mut bytes = std::fs::read(&bin).unwrap();
    bytes.push(0);
    std::fs::write(&bin, bytes).unwrap();
    enable(&h, id, false);
    h.notice(id, "addon.notice.binary-changed");
    let request = h.shell.wait("new confirmation", |m| match m {
        ShellMessage::ConfirmationRequest(r) => Some((**r).clone()),
        _ => None,
    });
    assert!(request.native_warning.is_some(), "the native warning again");
    assert!(!running(&bin), "not spawned before the answer");
    h.core.send(ShellInput::Answer(ConfirmationAnswer {
        token: request.token,
        decision: Decision::Cancel,
        optional_granted: vec![],
        native_acknowledged: false,
    }));
    h.state(id, AddonState::Disabled);
    assert!(!running(&bin));
    // Confirmed again: it runs, with the new binary pinned.
    enable(&h, id, false);
    let request = h.shell.wait("confirmation", |m| match m {
        ShellMessage::ConfirmationRequest(r) => Some((**r).clone()),
        _ => None,
    });
    h.core.send(ShellInput::Answer(ConfirmationAnswer {
        token: request.token,
        decision: Decision::Confirm,
        optional_granted: vec![],
        native_acknowledged: true,
    }));
    h.state(id, AddonState::Running);
}

/// Any file of the package counts, not only the binary: here a library the
/// addon would load, like the Music addon's Now Playing helper.
#[test]
fn a_changed_package_file_asks_again() {
    let h = harness();
    let id = "org.example.lib";
    let p = native_package(id, fixture("conform"), "", "");
    std::fs::create_dir_all(p.join("lib")).unwrap();
    std::fs::write(p.join("lib/helper.dylib"), b"first").unwrap();
    h.install(&p, &[]);
    h.state(id, AddonState::Running);
    h.core.send(ShellInput::Disable { id: id.into() });
    h.state(id, AddonState::Disabled);
    std::fs::write(p.join("lib/helper.dylib"), b"second").unwrap();
    enable(&h, id, false);
    h.notice(id, "addon.notice.binary-changed");
    assert!(!running(&p.join("bin/addon")));
}

#[test]
fn a_broken_signature_is_refused_at_import() {
    let h = harness();
    *h.shell.inspector.signature.lock().unwrap() = Signature::Invalid;
    let p = native_package("org.example.broken", fixture("conform"), "", "");
    h.core.send(ShellInput::Import {
        package: p,
        source: "test".into(),
    });
    let errors = h.shell.wait("rejection", |m| match m {
        ShellMessage::ImportRejected { errors } => Some(errors.clone()),
        _ => None,
    });
    assert_eq!(errors[0].key, "import.error.signature-invalid");
}

#[test]
fn a_worse_signature_asks_again() {
    let h = harness();
    let id = "org.example.worse";
    install(&h, id, "conform", "", "");
    h.state(id, AddonState::Running);
    h.core.send(ShellInput::Disable { id: id.into() });
    h.state(id, AddonState::Disabled);
    *h.shell.inspector.signature.lock().unwrap() = Signature::None;
    enable(&h, id, false);
    h.notice(id, "addon.notice.binary-changed");
}

/// N-T11: what macOS does with an ad hoc signed child that carries the App
/// Sandbox entitlement, started by a process that is not sandboxed. The
/// result is recorded, not assumed.
#[cfg(target_os = "macos")]
#[test]
fn sandbox_entitlement_on_a_child_process() {
    let dir = temp("sandboxed");
    let bin = dir.join("sandboxed");
    std::fs::copy(fixture("sandboxed"), &bin).unwrap();
    let ent = dir.join("ent.plist");
    std::fs::write(
        &ent,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>com.apple.security.app-sandbox</key><true/></dict></plist>
"#,
    )
    .unwrap();
    let signed = std::process::Command::new("codesign")
        .args(["--force", "--sign", "-", "--entitlements"])
        .arg(&ent)
        .arg(&bin)
        .status()
        .unwrap();
    assert!(signed.success(), "codesign");
    let home = std::env::var("HOME").unwrap();
    let probe = Path::new(&home).join(".pandore-sandbox-probe");
    std::fs::write(&probe, "probe").unwrap();
    let h = harness();
    let id = "org.example.sandboxed";
    let p = native_package(id, &bin, "", "");
    h.install(&p, &[]);
    let outcome = h.shell.wait("sandbox outcome", |m| match m {
        ShellMessage::Tree { id: i, tree } if i == id => Some(render(tree)),
        ShellMessage::Notice {
            id: Some(i),
            message,
        } if i == id => Some(format!("failure {} {:?}", message.key, message.params)),
        _ => None,
    });
    let _ = std::fs::remove_file(&probe);
    eprintln!("N-T11 outcome: {outcome}");
    // Observed on macOS 27.0.1 arm64: the child is ended by SIGTRAP at start,
    // before the handshake. No evidence that an ad hoc sandboxed child runs
    // confined, so nothing in Pandore claims it.
    assert!(outcome.contains("addon.failure.signaled"), "{outcome}");
}
