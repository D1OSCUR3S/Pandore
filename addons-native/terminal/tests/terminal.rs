//! The terminal addon, built from source, through the native tier.

use std::path::{Path, PathBuf};

use pandore_core::bus::ShellInput;
use pandore_core::lifecycle::AddonState;
use pandore_testshell::*;

const ID: &str = "org.pandore.terminal";

/// The package: manifest and locales from the source folder, the binary
/// cargo built for this test.
fn package() -> PathBuf {
    let src = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dst = temp("pkg-terminal").join("terminal");
    std::fs::create_dir_all(dst.join("locales")).unwrap();
    std::fs::create_dir_all(dst.join("bin")).unwrap();
    std::fs::copy(src.join("manifest.toml"), dst.join("manifest.toml")).unwrap();
    std::fs::copy(src.join("icon.svg"), dst.join("icon.svg")).unwrap();
    for f in ["en.toml", "fr.toml"] {
        std::fs::copy(src.join("locales").join(f), dst.join("locales").join(f)).unwrap();
    }
    std::fs::copy(
        env!("CARGO_BIN_EXE_pandore-terminal"),
        dst.join("bin/pandore-terminal"),
    )
    .unwrap();
    dst
}

#[test]
fn runs_a_command_and_shows_its_output() {
    let h = Harness::start(Options::default());
    let request = h.install(&package(), &["clipboard.write"]);
    let pty = request
        .required
        .iter()
        .find(|l| l.capability == "process.pty")
        .unwrap();
    assert!(pty.disclosed_only, "Pandore cannot limit process.pty");
    h.state(ID, AddonState::Running);
    h.tree_where(ID, |t| t.contains("Interrupt"));
    // $((40+2)) is only 42 once the shell has run it.
    h.submit(ID, "line", "echo pandore-$((40+2))");
    h.tree_where(ID, |t| t.contains("pandore-42"));
    h.press(ID, "copy");
    wait_until("copied", || {
        h.shell
            .clipboard
            .writes
            .lock()
            .unwrap()
            .iter()
            .any(|t| t.contains("pandore-42"))
    });
    h.submit(ID, "line", "exit");
    h.tree_where(ID, |t| {
        t.contains("The shell ended.") && t.contains("Restart")
    });
    h.press(ID, "restart");
    h.submit(ID, "line", "echo again-$((1+1))");
    h.tree_where(ID, |t| t.contains("again-2"));
    h.core.send(ShellInput::Disable { id: ID.into() });
    h.state(ID, AddonState::Disabled);
}
