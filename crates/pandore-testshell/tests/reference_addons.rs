//! The reference addons of `addons/`, built from source by the build script,
//! driven through the headless shell.

use pandore_core::bus::ConfirmationRequest;
use pandore_core::capabilities::Os;
use pandore_core::compatibility::BadgeState;
use pandore_core::lifecycle::AddonState;
use pandore_core::services::{CpuSample, MetricKind, MetricsSample, UsedTotal};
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
        [BadgeState::Works, BadgeState::Unknown, BadgeState::Unknown]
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
