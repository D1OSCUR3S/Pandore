//! The Swift volume and brightness addon speaks the protocol through the C
//! ABI. It is built by `shells/macos/build.sh`, which runs this test with
//! `--ignored` and `PANDORE_HUD_PACKAGE` set to the assembled package.
//!
//! The keys are not pressed here: catching them needs the Accessibility
//! permission for the app, so a person checks them.

use pandore_core::lifecycle::AddonState;
use pandore_testshell::*;

#[test]
#[ignore = "needs the Swift build: shells/macos/build.sh test"]
fn the_swift_hud_addon_starts_renders_and_stops() {
    let package = std::env::var("PANDORE_HUD_PACKAGE").expect("PANDORE_HUD_PACKAGE");
    let mut options = Options::default();
    options.reported.push("ui.transient".into());
    let h = Harness::start(options);
    let id = "org.pandore.hud";
    let request = h.install(std::path::Path::new(&package));
    // Every capability but ui.transient is taken from the OS.
    assert!(
        request
            .required
            .iter()
            .filter(|l| !l.disclosed_only)
            .count()
            == 1
    );
    // No page while the keys work (the process running the test has the
    // Accessibility permission); otherwise the page asking for it.
    h.tree_where(id, |t| {
        t.trim() == "column" || t.contains("Volume and brightness")
    });
    h.state(id, AddonState::Running);
    h.core
        .send(pandore_core::bus::ShellInput::Disable { id: id.into() });
    h.state(id, AddonState::Disabled);
}
