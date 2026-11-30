//! The terminal addon, built from source, through the native tier.

use std::path::{Path, PathBuf};

use pandore_core::bus::{ShellInput, ShellMessage};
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

fn closed(h: &Harness, node: &str) {
    h.shell.wait(&format!("{node} closed"), |m| match m {
        ShellMessage::TerminalClosed { node: n, .. } if n == node => Some(()),
        _ => None,
    });
}

#[test]
fn streams_shells_to_terminal_tabs() {
    // A plain shell, so the user's own configuration does not shape the test.
    // SAFETY: the only test in this binary, set before any thread starts.
    unsafe { std::env::set_var("SHELL", "/bin/sh") };
    let h = Harness::start(Options::default());
    let request = h.install(&package());
    let pty = request
        .required
        .iter()
        .find(|l| l.capability == "process.pty")
        .unwrap();
    assert!(pty.disclosed_only, "Pandore cannot limit process.pty");
    // The first tree comes before the running state. The header shows only
    // in the open panel, so the notch gets no wings.
    h.tree_where(ID, |t| {
        t.contains("terminal #term-1") && t.contains("header open-only")
    });
    h.state(ID, AddonState::Running);
    h.resize(ID, "term-1", 100, 30);
    // $((40+2)) is only 42 once the shell has run it; `stty size` shows the
    // size the shell got.
    h.input(ID, "term-1", "echo pandore-$((40+2)); stty size\r");
    let out = h.terminal_output(ID, "30 100");
    assert!(out.contains("pandore-42"), "{out}");

    // A second terminal; the arrows go back to the first.
    h.press(ID, "add");
    h.tree_where(ID, |t| {
        t.contains("terminal #term-2") && t.contains("\"2/2\"") && t.contains("button #prev")
    });
    h.press(ID, "prev");
    h.tree_where(ID, |t| {
        t.contains("terminal #term-1") && t.contains("\"1/2\"")
    });

    // Closing the shown terminal shows its neighbour; closing the last one
    // opens a new one.
    h.press(ID, "close");
    closed(&h, "term-1");
    h.tree_where(ID, |t| {
        t.contains("terminal #term-2") && t.contains("\"1/1\"") && !t.contains("#prev")
    });
    h.press(ID, "close");
    closed(&h, "term-2");
    h.tree_where(ID, |t| t.contains("terminal #term-3"));

    // A shell that ends offers a restart in the same tab.
    h.input(ID, "term-3", "exit\r");
    h.tree_where(ID, |t| {
        t.contains("The shell ended.") && t.contains("Restart")
    });
    h.press(ID, "restart");
    closed(&h, "term-3");
    h.tree_where(ID, |t| {
        t.contains("terminal #term-4") && !t.contains("The shell ended.")
    });
    h.input(ID, "term-4", "echo again-$((1+1))\r");
    h.terminal_output(ID, "again-2");
    h.core.send(ShellInput::Disable { id: ID.into() });
    h.state(ID, AddonState::Disabled);
}
