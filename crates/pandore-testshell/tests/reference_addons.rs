//! The reference addons of `addons/`, built from source by the build script,
//! driven through the headless shell.

use std::time::Duration;

use pandore_core::bus::{ConfirmationRequest, HttpFailure};
use pandore_core::capabilities::Os;
use pandore_core::compatibility::BadgeState;
use pandore_core::lifecycle::AddonState;
use pandore_core::services::{CpuSample, MetricKind, MetricsSample, UsedTotal};
use pandore_testshell::*;

const NOTES: &str = "org.pandore.notes";
const METRICS: &str = "org.pandore.metrics";
const CHAT: &str = "org.pandore.ai-chat";

fn badges(r: &ConfirmationRequest) -> [BadgeState; 3] {
    [Os::Macos, Os::Linux, Os::Windows].map(|os| r.badges[&os].state)
}

// ---- notes ----

#[test]
fn notes_edit_copy_and_survive_a_restart() {
    let h = Harness::start(Options::default());
    let request = h.install(&addon_package("notes"));
    assert_eq!(
        badges(&request),
        [BadgeState::Works, BadgeState::Unknown, BadgeState::Unknown]
    );
    assert_eq!(
        h.tree(NOTES),
        "column\n  row\n    text \"Notes\" large bold\n    text \"0\" secondary\n    spacer\n    button #new \"New note\" icon Add\n  text \"No notes yet. Press + to write one.\" secondary\n"
    );
    h.state(NOTES, AddonState::Running);

    h.press(NOTES, "new");
    let t = h.tree(NOTES);
    assert!(
        t.contains("text-input #editor \"\" placeholder \"Write here. The first line is the title.\" multiline"),
        "{t}"
    );
    assert!(t.contains("button #copy \"Copy\""), "{t}");

    h.change(NOTES, "editor", "\n  Groceries\nmilk");
    h.tree(NOTES);
    h.press(NOTES, "copy");
    let t = h.tree(NOTES);
    assert!(t.contains("text \"Copied.\" small secondary"), "{t}");
    assert_eq!(
        *h.shell.clipboard.writes.lock().unwrap(),
        ["\n  Groceries\nmilk"]
    );

    // Back in the list, titled by the first non-empty line.
    h.press(NOTES, "back");
    let t = h.tree(NOTES);
    assert!(t.contains("button #note-0 \"Groceries\""), "{t}");

    let root = h.root.clone();
    h.core.shutdown();
    let h = Harness::start_at(root, Options::default());
    let t = h.tree(NOTES);
    assert!(t.contains("button #note-0 \"Groceries\""), "{t}");
}

#[test]
fn notes_pin_shows_beside_the_housing_and_delete_asks_twice() {
    let h = Harness::start(Options::default());
    h.install(&addon_package("notes"));
    h.tree(NOTES);
    h.press(NOTES, "new");
    h.tree(NOTES);
    h.change(NOTES, "editor", "Call Sam");
    h.tree(NOTES);
    h.press(NOTES, "pin");
    let t = h.tree(NOTES);
    assert!(
        t.contains("header\n    leading\n      image \"pin.svg\""),
        "{t}"
    );
    assert!(t.contains("text \"Call Sam\" marquee"), "{t}");
    assert!(t.contains("button #pin \"Unpin\" icon Unpin"), "{t}");

    // A newer note goes on top; the pinned one stays first in the list.
    h.press(NOTES, "back");
    h.tree(NOTES);
    h.press(NOTES, "new");
    h.tree(NOTES);
    h.change(NOTES, "editor", "Later");
    h.tree(NOTES);
    h.press(NOTES, "back");
    let t = h.tree(NOTES);
    let (sam, later) = (
        t.find("#note-1 \"Call Sam\"").unwrap(),
        t.find("#note-0 \"Later\"").unwrap(),
    );
    assert!(sam < later, "{t}");

    // An empty new note is dropped when leaving it.
    h.press(NOTES, "new");
    h.tree(NOTES);
    h.press(NOTES, "back");
    let t = h.tree(NOTES);
    assert!(t.contains("text \"2\" secondary"), "{t}");

    // Delete needs a second press; the pin goes with the note.
    h.press(NOTES, "note-1");
    h.tree(NOTES);
    h.press(NOTES, "delete");
    let t = h.tree(NOTES);
    assert!(t.contains("Press Delete again"), "{t}");
    assert!(t.contains("#editor"), "{t}");
    h.press(NOTES, "delete");
    let t = h.tree(NOTES);
    assert!(!t.contains("header"), "{t}");
    assert!(t.contains("button #note-0 \"Later\""), "{t}");
    assert!(t.contains("text \"1\" secondary"), "{t}");
}

#[test]
fn notes_in_french() {
    let h = Harness::start(Options {
        locales: vec!["fr-FR".into()],
        ..Options::default()
    });
    h.install(&addon_package("notes"));
    let t = h.tree(NOTES);
    assert!(t.contains("button #new \"Nouvelle note\""), "{t}");
    h.press(NOTES, "new");
    let t = h.tree(NOTES);
    assert!(t.contains("button #delete \"Supprimer\""), "{t}");
    assert!(t.contains("button #copy \"Copier\""), "{t}");
}

#[test]
fn notes_cuts_a_paste_over_the_string_limit() {
    let h = Harness::start(Options::default());
    h.install(&addon_package("notes"));
    h.tree(NOTES);
    h.press(NOTES, "new");
    h.tree(NOTES);
    h.change(NOTES, "editor", &"x".repeat(70 * 1024));
    let t = h.tree(NOTES);
    assert!(
        t.contains(&"x".repeat(60 * 1024)),
        "kept to the addon's cap"
    );
    assert!(!t.contains(&"x".repeat(60 * 1024 + 1)));
}

// ---- metrics ----

fn sample(cpu: f64, used: u64, total: u64) -> MetricsSample {
    MetricsSample {
        cpu: Some(CpuSample { load: cpu }),
        memory: Some(UsedTotal { used, total }),
        // Not in the scope: must never reach the addon.
        disk: Some(UsedTotal { used: 1, total: 2 }),
        network: None,
    }
}

#[test]
fn metrics_sample_on_a_timer() {
    let h = Harness::start(Options::default());
    *h.shell.metrics.sample.lock().unwrap() = sample(0.25, 4, 16);
    let request = h.install(&addon_package("metrics"));
    assert_eq!(
        badges(&request),
        [
            BadgeState::Partial,
            BadgeState::Unknown,
            BadgeState::Unknown
        ]
    );
    assert_eq!(
        h.tree(METRICS),
        "column\n  header\n    leading\n      image data 760 bytes size 20\n    trailing\n      image data 744 bytes size 20\n  column\n    row\n      image data 376 bytes size 22\n      text \"25%\" large bold\n      spacer\n      text \"Processor\" small secondary\n    wave 0.25\n  column\n    row\n      image data 360 bytes size 22\n      text \"25%\" large bold\n      spacer\n      text \"Memory\" small secondary\n    wave 0.25\n"
    );
    assert_eq!(
        h.shell.metrics.asked.lock().unwrap()[0],
        [MetricKind::Cpu, MetricKind::Memory]
    );

    *h.shell.metrics.sample.lock().unwrap() = sample(0.5, 8, 16);
    let t = h.tree_where(METRICS, |t| t.contains("\"50%\""));
    assert_eq!(t.matches("\"50%\"").count(), 2, "{t}");
}

#[test]
fn metrics_settings_hide_the_rings() {
    let h = Harness::start(Options::default());
    *h.shell.metrics.sample.lock().unwrap() = sample(0.25, 4, 16);
    h.install(&addon_package("metrics"));
    assert!(h.tree(METRICS).contains("header"));
    h.set_setting(METRICS, "beside-notch", serde_json::json!(false));
    h.tree_where(METRICS, |t| !t.contains("header"));
}

#[test]
fn metrics_does_not_start_without_a_metrics_source() {
    let h = Harness::start(Options {
        metrics: false,
        ..Options::default()
    });
    let request = h.install(&addon_package("metrics"));
    assert_eq!(request.badges[&Os::Macos].state, BadgeState::DoesNotWork);
    let m = h.notice(METRICS, "addon.notice.cannot-run-here");
    assert_eq!(m.param("badge"), Some("badge.state.does-not-work"));
}

// ---- AI chat ----

fn chat_with_key(options: Options) -> Harness {
    let h = Harness::start(options);
    let request = h.install(&addon_package("ai-chat"));
    assert_eq!(
        badges(&request),
        [BadgeState::Works, BadgeState::Unknown, BadgeState::Unknown]
    );
    h.tree(CHAT);
    h.change(CHAT, "key", "sk-test");
    h.tree(CHAT);
    h.press(CHAT, "save-key");
    let t = h.tree(CHAT);
    assert!(
        t.contains("text-input #prompt \"\" placeholder \"Ask something\""),
        "{t}"
    );
    assert!(!t.contains("sk-test"), "the key never appears in the tree");
    h
}

#[test]
fn chat_streams_a_reply_and_copies_it() {
    let h = chat_with_key(Options::default());
    assert_eq!(
        h.shell
            .secrets
            .values
            .lock()
            .unwrap()
            .get(&(CHAT.into(), "api-key".into())),
        Some(&"sk-test".to_string())
    );
    h.shell.http.push(vec![
        Step::Head(200),
        Step::Chunk(b"Hel".to_vec()),
        Step::Chunk(b"lo, caf\xc3".to_vec()),
        Step::Chunk(b"\xa9.".to_vec()),
        Step::End,
    ]);
    h.submit(CHAT, "prompt", "Hi");
    let t = h.tree_where(CHAT, |t| {
        t.contains("\"Hello, café.\"") && t.contains("\"Send\"")
    });
    assert!(t.contains("text \"You\" bold\n        text \"Hi\""), "{t}");
    assert!(t.contains("button #copy \"Copy reply\""), "{t}");

    let req = h.shell.http.requests.lock().unwrap()[0].clone();
    assert_eq!(req.method, "POST");
    assert_eq!(req.url, "https://api.example.org/v1/chat");
    assert!(
        req.headers
            .contains(&("authorization".into(), "Bearer sk-test".into()))
    );
    assert!(req.body.contains("\"Hi\""), "{}", req.body);

    h.press(CHAT, "copy");
    wait_until("copy", || {
        !h.shell.clipboard.writes.lock().unwrap().is_empty()
    });
    assert_eq!(*h.shell.clipboard.writes.lock().unwrap(), ["Hello, café."]);
}

#[test]
fn chat_shows_service_errors() {
    let h = chat_with_key(Options::default());
    h.shell.http.push(vec![Step::Head(500)]);
    h.submit(CHAT, "prompt", "Hi");
    h.tree_where(CHAT, |t| {
        t.contains("text \"The service refused the request.\" error")
    });

    h.shell
        .http
        .push(vec![Step::Head(200), Step::Fail(HttpFailure::Network)]);
    h.submit(CHAT, "prompt", "Again");
    h.tree_where(CHAT, |t| {
        t.contains("text \"The connection failed.\" error")
    });
}

#[test]
fn chat_request_times_out() {
    let mut options = Options::default();
    options.settings.host.http_timeout = Duration::from_millis(300);
    let h = chat_with_key(options);
    h.shell.http.push(vec![Step::Head(200), Step::Hang]);
    h.submit(CHAT, "prompt", "Hi");
    let t = h.tree_where(CHAT, |t| t.contains("took too long"));
    assert!(t.contains("button #send \"Send\""), "{t}");
}

#[test]
fn chat_forgets_the_key() {
    let h = chat_with_key(Options::default());
    h.press(CHAT, "forget-key");
    let t = h.tree(CHAT);
    assert!(t.contains("text \"Enter your API key to start.\""), "{t}");
    assert!(h.shell.secrets.values.lock().unwrap().is_empty());
}

#[test]
fn chat_does_not_start_without_a_secret_store() {
    let h = Harness::start(Options {
        secrets: false,
        ..Options::default()
    });
    let request = h.install(&addon_package("ai-chat"));
    assert_eq!(request.badges[&Os::Macos].state, BadgeState::DoesNotWork);
    h.notice(CHAT, "addon.notice.cannot-run-here");
}

#[test]
fn an_api_range_the_host_does_not_meet_does_not_work() {
    let pkg = addon_package("notes");
    let manifest = std::fs::read_to_string(pkg.join("manifest.toml")).unwrap();
    let newer = manifest.replace(">=0.1.0, <0.2.0", ">=0.2.0, <0.3.0");
    assert_ne!(manifest, newer);
    std::fs::write(pkg.join("manifest.toml"), newer).unwrap();
    let h = Harness::start(Options::default());
    let request = h.install(&pkg);
    // Row 3 on the local OS; the others have no table entry (row 2 first).
    assert_eq!(
        badges(&request),
        [
            BadgeState::DoesNotWork,
            BadgeState::Unknown,
            BadgeState::Unknown
        ]
    );
}
