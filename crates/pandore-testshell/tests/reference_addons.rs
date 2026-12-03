//! The reference addons of `addons/`, built from source by the build script,
//! driven through the headless shell.

use pandore_core::bus::ConfirmationRequest;
use pandore_core::capabilities::Os;
use pandore_core::compatibility::BadgeState;
use pandore_core::lifecycle::AddonState;
use pandore_core::services::{CpuSample, MetricKind, MetricsSample, ProcessSample, UsedTotal};
use pandore_testshell::*;

const NOTES: &str = "org.pandore.notes";
const METRICS: &str = "org.pandore.metrics";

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
fn notes_pin_shows_in_a_wing_and_delete_asks_twice() {
    let h = Harness::start(Options::default());
    h.install(&addon_package("notes"));
    h.tree(NOTES);
    h.press(NOTES, "new");
    h.tree(NOTES);
    h.change(NOTES, "editor", "Call Sam");
    h.tree(NOTES);
    h.press(NOTES, "pin");
    let t = h.tree(NOTES);
    assert!(!t.contains("pin.svg"), "the page has no wing: {t}");
    assert!(t.contains("button #pin \"Unpin\" icon Unpin"), "{t}");
    // The manifest places it on the right, from slot 2; alone, it moves to slot 1.
    let w = h.wings_where(|w| w.contains("pinned"));
    assert_eq!(
        w,
        "left\nright\n  org.pandore.notes/pinned size 2\n    image \"pin.svg\" size 14\n    text \"Call Sam\" marquee\n"
    );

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
    h.wings_where(|w| w == "left\nright\n");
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
        processes: Some(vec![
            process("Safari", 0.12, 900 * 1024 * 1024),
            process("Xcode", 0.034, 3 * 1024 * 1024 * 1024),
        ]),
    }
}

fn process(name: &str, cpu: f64, memory: u64) -> ProcessSample {
    ProcessSample {
        name: name.into(),
        cpu,
        memory,
        icon: (name == "Safari").then(|| "iVBO".into()),
    }
}

#[test]
fn metrics_sample_on_a_timer() {
    let h = Harness::start(Options::default());
    *h.shell.metrics.sample.lock().unwrap() = sample(0.25, 4, 16);
    let request = h.install(&addon_package("metrics"));
    assert_eq!(
        badges(&request),
        [BadgeState::Works, BadgeState::Unknown, BadgeState::Unknown]
    );
    assert_eq!(
        h.tree(METRICS),
        "column\n  pressable #show-cpu\n    column\n      row\n        image data 376 bytes size 22\n        text \"25%\" large bold\n        spacer\n        text \"Processor\" small secondary\n        icon Expand\n      wave 0.25\n  pressable #show-memory\n    column\n      row\n        image data 360 bytes size 22\n        text \"25%\" large bold\n        spacer\n        text \"Memory\" small secondary\n        icon Expand\n      wave 0.25\n"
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
fn metrics_click_shows_a_gauge_alone_with_its_top_processes() {
    let h = Harness::start(Options::default());
    *h.shell.metrics.sample.lock().unwrap() = sample(0.25, 4, 16);
    h.install(&addon_package("metrics"));
    h.tree(METRICS);
    h.press(METRICS, "show-memory");
    let t = h.tree_where(METRICS, |t| t.contains("Xcode"));
    // Memory alone, selected, its processes largest first.
    let at = |s: &str| t.find(s).unwrap_or_else(|| panic!("{s} in {t}"));
    assert!(!t.contains("#show-cpu"), "{t}");
    assert!(at("#show-memory selected") < at("\"Xcode\""));
    assert!(at("\"Xcode\"") < at("\"Safari\""));
    assert!(t.contains("icon Collapse"), "{t}");
    assert!(
        t.contains("image data 4 bytes size 16"),
        "Safari's icon: {t}"
    );
    assert!(t.contains("text \"3.0 GB\" small secondary"), "{t}");
    assert!(t.contains("text \"900 MB\" small secondary"), "{t}");
    assert_eq!(
        h.shell.metrics.asked.lock().unwrap().last().unwrap(),
        &[MetricKind::Processes]
    );

    // Back to both, then the processor alone.
    h.press(METRICS, "show-memory");
    h.tree_where(METRICS, |t| t.contains("#show-cpu") && !t.contains("Xcode"));
    h.press(METRICS, "show-cpu");
    let t = h.tree_where(METRICS, |t| t.contains("#show-cpu selected"));
    assert!(!t.contains("#show-memory"), "{t}");
    assert!(t.find("\"Safari\"") < t.find("\"Xcode\""), "{t}");
    assert!(t.contains("text \"12%\" small secondary"), "{t}");
    assert!(t.contains("text \"3.4%\" small secondary"), "{t}");

    // The pin, left of the name, keeps the panel open while the gauge is.
    assert!(
        t.find("#keep-open \"Keep the panel open\"") < t.find("\"Processor\""),
        "{t}"
    );
    assert!(!t.contains("keep-open\n"), "{t}");
    h.press(METRICS, "keep-open");
    let t = h.tree_where(METRICS, |t| t.contains("  keep-open\n"));
    assert!(t.contains("icon Unpin"), "{t}");

    // A second click shows both again, and lets the panel close.
    h.press(METRICS, "show-cpu");
    h.tree_where(METRICS, |t| {
        t.contains("#show-memory") && !t.contains("Safari")
    });
}

#[test]
fn metrics_wings_show_above_the_threshold() {
    let h = Harness::start(Options::default());
    *h.shell.metrics.sample.lock().unwrap() = sample(0.9, 4, 16);
    h.install(&addon_package("metrics"));
    // Processor at 90 %, memory at 25 %: only the processor wing, placed at
    // left-2 by the manifest, shown next to the notch.
    h.wings_where(|w| {
        w == "left\n  org.pandore.metrics/cpu size 1\n    image data 760 bytes size 20\nright\n"
    });
    // The user moves it.
    h.set_wing_place(METRICS, "cpu", Some("right-3"));
    h.wings_where(|w| w.starts_with("left\nright\n  org.pandore.metrics/cpu"));
    // A higher threshold hides it.
    h.set_setting(METRICS, "alert", serde_json::json!(95));
    h.wings_where(|w| w == "left\nright\n");
}

#[test]
fn the_user_orders_conditional_wings_on_a_shared_slot() {
    let h = Harness::start(Options::default());
    *h.shell.metrics.sample.lock().unwrap() = sample(0.9, 15, 16);
    h.install(&addon_package("metrics"));
    h.wings_where(|w| w.contains("metrics/cpu") && w.contains("metrics/memory"));
    // Both on the same slot: the earlier one in the order shows.
    h.set_wing_place(METRICS, "cpu", Some("right-1"));
    h.set_wing_place(METRICS, "memory", Some("right-1"));
    h.wings_where(|w| w.contains("metrics/cpu") && !w.contains("metrics/memory"));
    h.set_wing_order(&[(METRICS, "memory"), (METRICS, "cpu")]);
    h.wings_where(|w| w.contains("metrics/memory") && !w.contains("metrics/cpu"));
    // A move keeps the priority: away, both show; back, memory still wins.
    h.set_wing_place(METRICS, "cpu", Some("right-2"));
    h.wings_where(|w| w.contains("metrics/memory") && w.contains("metrics/cpu"));
    h.set_wing_place(METRICS, "cpu", Some("right-1"));
    h.wings_where(|w| w.contains("metrics/memory") && !w.contains("metrics/cpu"));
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
