//! The Swift music addon speaks the protocol through the C ABI. It is built
//! by `shells/macos/build.sh`, which runs this test with `--ignored` and
//! `PANDORE_MUSIC_PACKAGE` set to the assembled package.
//!
//! The Apple Events it sends are not checked here: they need the user's
//! Automation consent (manual checklist).

use pandore_core::lifecycle::AddonState;
use pandore_testshell::*;

#[test]
#[ignore = "needs the Swift build: shells/macos/build.sh test"]
fn the_swift_addon_starts_renders_and_stops() {
    let package = std::env::var("PANDORE_MUSIC_PACKAGE").expect("PANDORE_MUSIC_PACKAGE");
    let h = Harness::start(Options::default());
    let id = "org.pandore.music";
    let request = h.install(std::path::Path::new(&package), &["media.control"]);
    assert!(request.required.iter().all(|l| l.disclosed_only));
    // The empty-state title, from the addon's own strings; the first tree
    // comes before the running state.
    h.tree_where(id, |t| t.contains("No music playing"));
    h.state(id, AddonState::Running);
    // Optional, for a person at the Mac: a title that is playing now, read
    // by the Music app or by the system Now Playing fallback.
    if let Ok(title) = std::env::var("PANDORE_MUSIC_EXPECT") {
        eprintln!("{}", h.tree_where(id, |t| t.contains(&title)));
    }
    h.core
        .send(pandore_core::bus::ShellInput::Disable { id: id.into() });
    h.state(id, AddonState::Disabled);
}
