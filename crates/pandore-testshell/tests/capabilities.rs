//! Each capability rule, through the `probe` fixture addon: granted,
//! not granted, not provided, scope, limits, rate limit, timers.

use pandore_core::services::{CpuSample, MetricsSample, UsedTotal};
use pandore_testshell::*;

const PROBE: &str = "org.pandore.test.probe";
const ALL: &[&str] = &[
    "clipboard.write",
    "storage.secret",
    "system.metrics",
    "net.http",
    "power.battery",
];

fn probe(options: Options, grants: &[&str]) -> Harness {
    let h = Harness::start(options);
    h.install(&addon_package("probe"), grants);
    h.tree(PROBE);
    h
}

/// Presses `cmd` and returns what the probe shows for it.
fn run(h: &Harness, cmd: &str) -> String {
    h.press(PROBE, cmd);
    line(h, &format!("{cmd}="))
}

/// The last line of the probe starting with `prefix`, once it appears.
fn line(h: &Harness, prefix: &str) -> String {
    let quoted = format!("\"{prefix}");
    let t = h.tree_where(PROBE, |t| t.contains(&quoted));
    let at = t.rfind(&quoted).unwrap() + quoted.len();
    // The renderer quotes with Rust escapes: read up to the closing quote.
    let mut out = String::new();
    let mut chars = t[at..].chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => break,
            '\\' => out.extend(chars.next()),
            c => out.push(c),
        }
    }
    out
}

#[test]
fn granted_capabilities_work_and_keep_their_rules() {
    let h = probe(Options::default(), ALL);
    *h.shell.metrics.sample.lock().unwrap() = MetricsSample {
        cpu: Some(CpuSample { load: 0.5 }),
        memory: Some(UsedTotal { used: 1, total: 2 }),
        ..MetricsSample::default()
    };
    assert_eq!(run(&h, "kv"), "ok");
    assert_eq!(run(&h, "clip"), "ok");
    assert_eq!(*h.shell.clipboard.writes.lock().unwrap(), ["x"]);
    assert_eq!(run(&h, "secret-set"), "ok");
    assert_eq!(run(&h, "secret-get"), "ok");
    // Scope is cpu only: memory never leaves the host, disk is refused.
    assert_eq!(run(&h, "metrics-cpu"), r#"{"cpu":{"load":0.5}}"#);
    assert_eq!(run(&h, "metrics-all"), r#"{"cpu":{"load":0.5}}"#);
    assert_eq!(run(&h, "metrics-disk"), "-7");
    // https only, exact host, no port.
    assert_eq!(run(&h, "http-plain"), "-7");
    assert_eq!(run(&h, "http-other-host"), "-7");
    assert_eq!(run(&h, "http-port"), "-7");
    assert!(h.shell.http.requests.lock().unwrap().is_empty());
    h.shell.http.push(vec![
        Step::Head(200),
        Step::Chunk(b"hi".to_vec()),
        Step::End,
    ]);
    assert_eq!(run(&h, "http-ok"), "ok");
    let t = h.tree_where(PROBE, |t| t.contains("\"end 1\""));
    let order = ["\"head 1 200\"", "\"chunk 1 hi\"", "\"end 1\""].map(|l| t.find(l).unwrap());
    assert!(order.is_sorted(), "{t}");
    // Declared, granted, but no shell builds it yet.
    assert_eq!(run(&h, "battery"), "false");
}

#[test]
fn clipboard_needs_a_press() {
    let h = probe(Options::default(), ALL);
    h.change(PROBE, "clip-input", "a");
    assert_eq!(line(&h, "clip-change="), "-8");
    assert!(h.shell.clipboard.writes.lock().unwrap().is_empty());
}

#[test]
fn optional_capabilities_not_granted_are_refused_and_can_be_granted_later() {
    let h = probe(Options::default(), &[]);
    for cmd in ["clip", "secret-set", "metrics-cpu", "http-ok"] {
        assert_eq!(run(&h, cmd), "-2", "{cmd}");
    }
    assert!(h.shell.clipboard.writes.lock().unwrap().is_empty());
    assert!(h.shell.http.requests.lock().unwrap().is_empty());
    h.set_optional(PROBE, "clipboard.write", true);
    // The grant change reaches the instance before the next press.
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert_eq!(run(&h, "clip"), "ok");
}

#[test]
fn granted_capabilities_without_a_service_are_not_provided() {
    let h = probe(
        Options {
            clipboard: false,
            secrets: false,
            metrics: false,
            http: false,
            ..Options::default()
        },
        ALL,
    );
    for cmd in ["clip", "secret-set", "metrics-cpu", "http-ok"] {
        assert_eq!(run(&h, cmd), "-3", "{cmd}");
    }
}

#[test]
fn open_requests_are_bounded() {
    let h = probe(Options::default(), ALL);
    // No script: the requests stay open.
    assert_eq!(run(&h, "http-many"), "ok,ok,-9");
}

#[test]
fn host_calls_are_rate_limited() {
    let mut options = Options::default();
    options.settings.host.calls_per_second = 50;
    let h = probe(options, ALL);
    let got = run(&h, "flood");
    let (code, n) = got.split_once(" after ").unwrap();
    assert_eq!(code, "-6", "{got}");
    let n: u32 = n.parse().unwrap();
    assert!((49..=52).contains(&n), "{got}");
}

#[test]
fn timers_fire_and_are_bounded() {
    let h = probe(Options::default(), ALL);
    assert_eq!(run(&h, "timer-fast"), "-7");
    assert_eq!(run(&h, "timer"), "ok");
    assert_eq!(line(&h, "timer "), "2");

    let h = probe(Options::default(), ALL);
    assert_eq!(run(&h, "timers-many"), "ok,ok,ok,ok,-9");
}

/// The addon list carries each optional capability and its grant, and a
/// change is published, so a shell can offer a toggle after installation.
#[test]
fn the_addon_list_shows_optional_grants_and_their_changes() {
    use pandore_core::bus::ShellMessage;
    let h = probe(Options::default(), &["clipboard.write"]);
    let granted = |cap: &str, on: bool| {
        h.shell.wait("optional grant in the list", |m| match m {
            ShellMessage::Addons(l) => l
                .iter()
                .find(|a| a.id == PROBE)
                .and_then(|a| a.optional.iter().find(|o| o.capability == cap))
                .filter(|o| o.granted == on && o.title_key == format!("permission.{cap}.title"))
                .map(|_| ()),
            _ => None,
        })
    };
    h.set_optional(PROBE, "storage.secret", true);
    granted("storage.secret", true);
    h.set_optional(PROBE, "clipboard.write", false);
    granted("clipboard.write", false);
}
