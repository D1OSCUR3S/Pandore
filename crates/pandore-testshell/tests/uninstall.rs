//! Uninstalling an imported addon: stopped, forgotten, its data deleted; the
//! folder it was imported from is left untouched. Bundled addons refuse, and
//! enable without a confirmation.

use pandore_core::bus::{ShellInput, ShellMessage};
use pandore_core::lifecycle::AddonState;
use pandore_testshell::*;

const ID: &str = "org.pandore.notes";

#[test]
fn an_imported_addon_is_forgotten_and_its_data_deleted() {
    let h = Harness::start(Options::default());
    let package = addon_package("notes");
    h.install(&package);
    h.state(ID, AddonState::Running);
    h.press(ID, "new");
    h.tree_where(ID, |t| t.contains("#editor"));
    let data = h.root.join("data/addons").join(ID);
    wait_until("notes stored data", || data.join("kv.json").exists());

    h.core.send(ShellInput::Uninstall { id: ID.into() });
    h.shell.wait("uninstalled", |m| match m {
        ShellMessage::Uninstalled { id } if id == ID => Some(()),
        _ => None,
    });
    assert!(!data.exists(), "its data is deleted");
    assert!(
        package.join("manifest.toml").exists(),
        "the import folder is kept"
    );
    h.shell.wait("list without notes", |m| match m {
        ShellMessage::Addons(l) => (!l.iter().any(|a| a.id == ID)).then_some(()),
        _ => None,
    });
    let state = std::fs::read_to_string(h.root.join("data/state.json")).unwrap();
    assert!(!state.contains(ID), "its grants and history are gone");

    // Importing it again asks again, and it starts empty.
    let request = h.install(&package);
    assert_eq!(request.id, ID);
    h.tree_where(ID, |t| !t.contains("Untitled"));
}

#[test]
fn a_bundled_addon_cannot_be_uninstalled() {
    let root = temp("bundled-uninstall");
    let bundled = root.join("bundled");
    std::fs::create_dir_all(&bundled).unwrap();
    let pkg = addon_package("notes");
    std::fs::rename(&pkg, bundled.join("notes")).unwrap();
    let h = Harness::start_at(
        root,
        Options {
            bundled: Some(bundled),
            ..Options::default()
        },
    );
    // Disabled by default; enabling it runs it with no confirmation, since
    // nobody answers one here.
    h.state(ID, AddonState::Validated);
    h.core.send(ShellInput::Uninstall { id: ID.into() });
    h.notice(ID, "addon.error.cannot-uninstall-bundled");
    h.core.send(ShellInput::Enable {
        id: ID.into(),
        warning_acknowledged: false,
    });
    h.state(ID, AddonState::Running);
}
