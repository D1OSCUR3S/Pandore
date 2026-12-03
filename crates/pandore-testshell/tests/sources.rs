//! Addon sources end to end: the store lists what enabled sources index,
//! installs through the usual confirmation, records where an addon came
//! from, fails closed on a bad download, and updates an addon from the
//! source it came from.

use pandore_core::bus::{
    ConfirmationAnswer, ConfirmationRequest, Decision, ShellInput, ShellMessage, StoreView,
};
use pandore_core::lifecycle::AddonState;
use pandore_core::sources::{OFFICIAL_SOURCE_ID, OFFICIAL_SOURCE_URL, Source, sha256_hex};
use pandore_testshell::*;

const ID: &str = "org.pandore.notes";
const ARTIFACT: &str = "https://example.org/releases/notes-0.1.0.tar.gz";
const OTHER_INDEX: &str = "https://example.com/pandore/index.json";

fn notes_entry(url: &str, sha: &str) -> String {
    notes_entry_at("0.1.0", url, sha, false)
}

/// `battery`: the version also declares the optional `power.battery`.
fn notes_entry_at(version: &str, url: &str, sha: &str, battery: bool) -> String {
    let extra = if battery {
        r#", {"name": "power.battery"}"#
    } else {
        ""
    };
    format!(
        r#"{{"id": "{ID}", "version": "{version}", "tier": "wasm", "api": ">=0.1.0, <0.2.0",
            "capabilities": {{"required": [{{"name": "storage.kv"}}, {{"name": "ui.text-input"}}],
                              "optional": [{{"name": "clipboard.write"}}{extra}]}},
            "artifacts": [{{"platform": "any", "url": "{url}", "sha256": "{sha}"}}],
            "origin": "https://example.org/notes"}}"#
    )
}

fn index(entries: &[String]) -> Vec<u8> {
    format!(
        r#"{{"index_version": 1, "addons": [{}]}}"#,
        entries.join(",")
    )
    .into_bytes()
}

/// Serves the notes package and an official index that lists it.
fn serve_notes(h: &Harness) -> String {
    let artifact = tar_gz(&addon_package("notes"));
    let sha = sha256_hex(&artifact);
    h.shell.fetch.serve(ARTIFACT, 200, artifact);
    h.shell.fetch.serve(
        OFFICIAL_SOURCE_URL,
        200,
        index(&[notes_entry(ARTIFACT, &sha)]),
    );
    sha
}

fn store_where(h: &Harness, f: impl Fn(&StoreView) -> bool) -> StoreView {
    h.shell.wait("store", |m| match m {
        ShellMessage::Store(v) if f(v) => Some((**v).clone()),
        _ => None,
    })
}

fn listed(h: &Harness) -> StoreView {
    store_where(h, |v| {
        !v.entries.is_empty() && v.sources.iter().all(|s| !s.fetching)
    })
}

fn confirmation(h: &Harness) -> ConfirmationRequest {
    h.shell.wait("confirmation", |m| match m {
        ShellMessage::ConfirmationRequest(r) => Some((**r).clone()),
        _ => None,
    })
}

fn store_error(h: &Harness) -> String {
    h.shell.wait("store error", |m| match m {
        ShellMessage::StoreError { message } => Some(message.key.clone()),
        _ => None,
    })
}

fn answer(h: &Harness, token: u64, decision: Decision) {
    h.core.send(ShellInput::Answer(ConfirmationAnswer {
        token,
        decision,
        native_acknowledged: false,
    }));
}

fn staged_files(h: &Harness) -> usize {
    let dir = h.root.join("data/staging");
    std::fs::read_dir(dir).map_or(0, |d| d.count())
}

#[test]
fn nothing_is_fetched_before_the_store_is_opened() {
    let h = Harness::start(Options::default());
    serve_notes(&h);
    h.shell.wait("addon list", |m| {
        matches!(m, ShellMessage::Addons(_)).then_some(())
    });
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(h.shell.fetch.asked.lock().unwrap().is_empty());
    assert!(!h.shell.has(|m| matches!(m, ShellMessage::Store(_))));

    // Opening the store fetches the enabled sources, and only them.
    h.core.send(ShellInput::StoreOpen);
    listed(&h);
    assert_eq!(*h.shell.fetch.asked.lock().unwrap(), [OFFICIAL_SOURCE_URL]);
}

#[test]
fn install_from_the_official_source_uses_the_import_confirmation() {
    let h = Harness::start(Options::default());
    serve_notes(&h);
    h.core.send(ShellInput::StoreOpen);
    let v = listed(&h);
    let e = &v.entries[0];
    assert_eq!((e.source.as_str(), e.id.as_str()), (OFFICIAL_SOURCE_ID, ID));
    assert!(e.official && e.installable_here && !e.installed);

    h.core.send(ShellInput::StoreInstall {
        source: OFFICIAL_SOURCE_ID.into(),
        id: ID.into(),
    });
    let request = confirmation(&h);
    // Same sheet as a folder import, with the source shown.
    let origin = request.origin.clone().expect("origin shown");
    assert_eq!(origin.source_id, OFFICIAL_SOURCE_ID);
    assert!(origin.official);
    assert_eq!(request.source, ARTIFACT);
    assert_eq!(request.unsigned_notice.key, "import.notice.unsigned");
    assert_eq!(request.required.len(), 2);
    assert!(
        !h.shell.has(|m| matches!(m, ShellMessage::Tree { .. })),
        "nothing runs before the confirmation"
    );
    assert!(
        !h.shell
            .has(|m| matches!(m, ShellMessage::Store(v) if v.entries.iter().any(|e| e.installed))),
        "not installed before the confirmation"
    );
    assert!(
        !h.shell
            .has(|m| matches!(m, ShellMessage::Addons(list) if list.iter().any(|a| a.id == ID))),
        "not listed before the confirmation"
    );

    answer(&h, request.token, Decision::Confirm);
    let v = store_where(&h, |v| v.entries.iter().any(|e| e.installed));
    assert_eq!(
        v.entries[0].installed_from.as_deref(),
        Some(OFFICIAL_SOURCE_ID)
    );
    h.state(ID, AddonState::Running);
    let package = h.root.join("data/packages").join(ID);
    assert!(package.join("manifest.toml").exists());
    assert_eq!(staged_files(&h), 0);
    let state = std::fs::read_to_string(h.root.join("data/state.json")).unwrap();
    assert!(state.contains(OFFICIAL_SOURCE_URL), "provenance recorded");

    // Uninstalling deletes the package the store wrote.
    h.core.send(ShellInput::Uninstall { id: ID.into() });
    h.shell.wait("uninstalled", |m| {
        matches!(m, ShellMessage::Uninstalled { .. }).then_some(())
    });
    assert!(!package.exists());
}

#[test]
fn a_hash_mismatch_aborts_before_anything_is_written() {
    let h = Harness::start(Options::default());
    let artifact = tar_gz(&addon_package("notes"));
    h.shell.fetch.serve(ARTIFACT, 200, artifact);
    let wrong = "1".repeat(64);
    h.shell.fetch.serve(
        OFFICIAL_SOURCE_URL,
        200,
        index(&[notes_entry(ARTIFACT, &wrong)]),
    );
    h.core.send(ShellInput::StoreOpen);
    listed(&h);
    h.core.send(ShellInput::StoreInstall {
        source: OFFICIAL_SOURCE_ID.into(),
        id: ID.into(),
    });
    assert_eq!(store_error(&h), "store.error.hash-mismatch");
    assert_eq!(staged_files(&h), 0);
    assert!(!h.root.join("data/packages").join(ID).exists());
    assert!(
        !h.shell
            .has(|m| matches!(m, ShellMessage::ConfirmationRequest(_)))
    );
}

#[test]
fn a_package_that_differs_from_its_entry_is_refused() {
    let h = Harness::start(Options::default());
    let artifact = tar_gz(&addon_package("notes"));
    let sha = sha256_hex(&artifact);
    h.shell.fetch.serve(ARTIFACT, 200, artifact);
    // The index hides the optional clipboard capability.
    let entry = notes_entry(ARTIFACT, &sha).replace(r#"{"name": "clipboard.write"}"#, "");
    h.shell
        .fetch
        .serve(OFFICIAL_SOURCE_URL, 200, index(&[entry]));
    h.core.send(ShellInput::StoreOpen);
    listed(&h);
    h.core.send(ShellInput::StoreInstall {
        source: OFFICIAL_SOURCE_ID.into(),
        id: ID.into(),
    });
    assert_eq!(store_error(&h), "store.error.manifest-mismatch");
    assert_eq!(staged_files(&h), 0);
}

#[test]
fn cancelling_deletes_the_staged_package() {
    let h = Harness::start(Options::default());
    serve_notes(&h);
    h.core.send(ShellInput::StoreOpen);
    listed(&h);
    h.core.send(ShellInput::StoreInstall {
        source: OFFICIAL_SOURCE_ID.into(),
        id: ID.into(),
    });
    let request = confirmation(&h);
    assert_eq!(staged_files(&h), 1);
    answer(&h, request.token, Decision::Cancel);
    wait_until("staging emptied", || staged_files(&h) == 0);
    assert!(
        !h.root.join("data/state.json").exists() || {
            let s = std::fs::read_to_string(h.root.join("data/state.json")).unwrap();
            !s.contains(ID)
        }
    );
}

#[test]
fn the_same_id_from_two_sources_is_two_entries_and_never_overridden() {
    let h = Harness::start(Options::default());
    let sha = serve_notes(&h);
    let other_artifact = "https://example.com/notes.tar.gz";
    h.shell.fetch.serve(
        OTHER_INDEX,
        200,
        index(&[notes_entry(other_artifact, &sha)]),
    );
    h.core.send(ShellInput::StoreOpen);
    listed(&h);

    // A custom source needs a confirmation that says it is not reviewed.
    h.core.send(ShellInput::SourceAdd {
        url: OTHER_INDEX.into(),
    });
    let token = h.shell.wait("source confirmation", |m| match m {
        ShellMessage::SourceConfirmation {
            token,
            name,
            url,
            warning,
        } => {
            assert_eq!(url, OTHER_INDEX);
            assert_eq!(name, "example.com/pandore/index.json");
            assert_eq!(warning.key, "store.warning.unreviewed");
            Some(*token)
        }
        _ => None,
    });
    h.core.send(ShellInput::SourceAnswer {
        token,
        decision: Decision::Confirm,
    });
    let other = Source::custom(OTHER_INDEX).id;
    let v = store_where(&h, |v| {
        v.entries.len() == 2 && v.sources.iter().all(|s| !s.fetching)
    });
    let sources: Vec<_> = v
        .entries
        .iter()
        .map(|e| (e.source.clone(), e.id.clone()))
        .collect();
    assert!(sources.contains(&(OFFICIAL_SOURCE_ID.into(), ID.into())));
    assert!(sources.contains(&(other.clone(), ID.into())));

    // Installed from the official source; the other one cannot replace it.
    h.core.send(ShellInput::StoreInstall {
        source: OFFICIAL_SOURCE_ID.into(),
        id: ID.into(),
    });
    answer(&h, confirmation(&h).token, Decision::Confirm);
    let v = store_where(&h, |v| v.entries.iter().all(|e| e.installed));
    assert!(
        v.entries
            .iter()
            .all(|e| e.installed_from.as_deref() == Some(OFFICIAL_SOURCE_ID))
    );
    h.core.send(ShellInput::StoreInstall {
        source: other,
        id: ID.into(),
    });
    assert_eq!(store_error(&h), "import.error.already-installed");
    assert!(
        !h.shell
            .fetch
            .asked
            .lock()
            .unwrap()
            .iter()
            .any(|u| u == other_artifact)
    );
}

#[test]
fn offline_the_store_works_from_its_cache() {
    let root = temp("sources-offline");
    {
        let h = Harness::start_at(root.clone(), Options::default());
        serve_notes(&h);
        h.core.send(ShellInput::StoreOpen);
        listed(&h);
    }
    let h = Harness::start_at(root, Options::default());
    // Nothing served: every fetch fails as a network error.
    h.core.send(ShellInput::StoreOpen);
    let v = store_where(&h, |v| v.sources.iter().any(|s| s.error.is_some()));
    assert_eq!(v.entries.len(), 1, "the cached index is listed");
    let s = &v.sources[0];
    assert_eq!(s.error.as_ref().unwrap().key, "store.error.network");
    assert!(s.fetched_at.is_some());
}

#[test]
fn the_official_source_can_be_removed_and_restored() {
    let h = Harness::start(Options::default());
    serve_notes(&h);
    h.core.send(ShellInput::StoreOpen);
    h.core.send(ShellInput::SourceRemove {
        source: OFFICIAL_SOURCE_ID.into(),
    });
    store_where(&h, |v| !v.official_present && v.sources.is_empty());
    h.core.send(ShellInput::SourceRestoreOfficial);
    let v = store_where(&h, |v| v.official_present);
    assert_eq!(v.sources[0].url, OFFICIAL_SOURCE_URL);
    assert_eq!(v.sources[0].name, "D1OSCUR3S/Pandore-Marketplace");
    h.core.send(ShellInput::SourceAdd {
        url: "http://example.com/index.json".into(),
    });
    assert_eq!(store_error(&h), "store.error.bad-url");
}

// ---- updates ----

/// The notes package at another version, optionally declaring the optional
/// `power.battery` too.
fn notes_package_at(version: &str, battery: bool) -> std::path::PathBuf {
    let dir = addon_package("notes");
    let path = dir.join("manifest.toml");
    let mut m = std::fs::read_to_string(&path)
        .unwrap()
        .replace(r#"version = "0.1.0""#, &format!(r#"version = "{version}""#));
    if battery {
        m = m.replace(
            r#"reason = "reason.copy-note" }]"#,
            r#"reason = "reason.copy-note" }, { name = "power.battery" }]"#,
        );
    }
    std::fs::write(&path, m).unwrap();
    dir
}

/// Serves an official index listing `version` of notes, and its package.
fn serve_notes_at(h: &Harness, version: &str, battery: bool) {
    let url = format!("https://example.org/releases/notes-{version}.tar.gz");
    let artifact = tar_gz(&notes_package_at(version, battery));
    let sha = sha256_hex(&artifact);
    h.shell.fetch.serve(&url, 200, artifact);
    h.shell.fetch.serve(
        OFFICIAL_SOURCE_URL,
        200,
        index(&[notes_entry_at(version, &url, &sha, battery)]),
    );
}

/// Installs notes 0.1.0 from the official source and writes one note.
fn install_notes(h: &Harness) {
    serve_notes(h);
    h.core.send(ShellInput::StoreOpen);
    listed(h);
    h.core.send(ShellInput::StoreInstall {
        source: OFFICIAL_SOURCE_ID.into(),
        id: ID.into(),
    });
    answer(h, confirmation(h).token, Decision::Confirm);
    h.tree(ID);
    h.state(ID, AddonState::Running);
    h.press(ID, "new");
    h.tree_where(ID, |t| t.contains("#editor"));
    h.change(ID, "editor", "kept across updates");
    h.tree(ID);
    h.press(ID, "back");
    h.tree_where(ID, |t| t.contains("kept across updates"));
}

/// The note written by `install_notes` is still there: a new empty note,
/// dropped on the way back, makes the list render again.
fn note_kept(h: &Harness) {
    h.press(ID, "new");
    h.tree_where(ID, |t| t.contains("#editor"));
    h.press(ID, "back");
    h.tree_where(ID, |t| t.contains("kept across updates"));
}

fn running_version(h: &Harness, version: &str) {
    h.shell.wait(version, |m| match m {
        ShellMessage::Addons(l) => l
            .iter()
            .any(|a| a.id == ID && a.version == version && a.state == AddonState::Running)
            .then_some(()),
        _ => None,
    });
}

fn notice(h: &Harness, key: &str) {
    h.shell.wait(key, |m| match m {
        ShellMessage::Notice { message, .. } if message.key == key => Some(()),
        _ => None,
    });
}

#[test]
fn an_update_from_the_same_source_keeps_the_data() {
    let h = Harness::start(Options::default());
    install_notes(&h);

    serve_notes_at(&h, "0.2.0", false);
    h.core.send(ShellInput::StoreRefresh);
    // Automatic updates are off: the user is told, nothing is downloaded.
    notice(&h, "addon.notice.update-available");
    let v = store_where(&h, |v| v.entries.iter().any(|e| e.update));
    let e = &v.entries[0];
    assert_eq!(e.installed_version.as_deref(), Some("0.1.0"));
    assert_eq!(e.version, "0.2.0");
    assert!(!e.update_asks && v.check_updates && !v.auto_update);

    h.core.send(ShellInput::StoreUpdate { id: ID.into() });
    notice(&h, "addon.notice.updated");
    let v = store_where(&h, |v| v.entries.iter().all(|e| !e.update));
    assert_eq!(v.entries[0].installed_version.as_deref(), Some("0.2.0"));
    running_version(&h, "0.2.0");
    note_kept(&h);
    let package = h.root.join("data/packages").join(ID);
    let manifest = std::fs::read_to_string(package.join("manifest.toml")).unwrap();
    assert!(manifest.contains(r#"version = "0.2.0""#));
    let state = std::fs::read_to_string(h.root.join("data/state.json")).unwrap();
    assert!(state.contains("notes-0.2.0.tar.gz"), "provenance updated");
    wait_until("staging emptied", || staged_files(&h) == 0);

    // Never down: an older version listed is no update.
    serve_notes_at(&h, "0.1.5", false);
    h.core.send(ShellInput::StoreRefresh);
    store_where(&h, |v| v.entries.iter().any(|e| e.version == "0.1.5"));
    h.core.send(ShellInput::StoreUpdate { id: ID.into() });
    assert_eq!(store_error(&h), "store.error.no-update");
}

#[test]
fn automatic_updates_are_checked_without_opening_the_store() {
    let root = temp("sources-auto-update");
    {
        let h = Harness::start_at(root.clone(), Options::default());
        install_notes(&h);
        h.core.send(ShellInput::StoreSetUpdates {
            check: true,
            auto_update: true,
        });
        store_where(&h, |v| v.auto_update);
    }
    let mut options = Options::default();
    options.settings.update_check = std::time::Duration::from_millis(100);
    let h = Harness::start_at(root, options);
    serve_notes_at(&h, "0.2.0", false);
    // The store is never opened: the periodic check finds and applies it.
    running_version(&h, "0.2.0");
    note_kept(&h);
    assert!(!h.shell.has(|m| matches!(m, ShellMessage::Store(_))));
    assert!(
        h.shell
            .fetch
            .asked
            .lock()
            .unwrap()
            .iter()
            .all(|u| u == OFFICIAL_SOURCE_URL || u.ends_with("notes-0.2.0.tar.gz"))
    );
}

#[test]
fn an_update_that_asks_for_more_waits_for_the_confirmation() {
    let h = Harness::start(Options::default());
    install_notes(&h);
    h.core.send(ShellInput::StoreSetUpdates {
        check: true,
        auto_update: true,
    });
    serve_notes_at(&h, "0.2.0", true);
    h.core.send(ShellInput::StoreRefresh);
    // Automatic updates never install it: the user is told instead.
    notice(&h, "addon.notice.update-available");
    let v = store_where(&h, |v| v.entries.iter().any(|e| e.update));
    assert!(v.entries[0].update_asks);
    assert!(
        !h.shell
            .fetch
            .asked
            .lock()
            .unwrap()
            .iter()
            .any(|u| u.ends_with("notes-0.2.0.tar.gz"))
    );

    h.core.send(ShellInput::StoreUpdate { id: ID.into() });
    let request = confirmation(&h);
    assert_eq!(request.update_from.as_deref(), Some("0.1.0"));
    assert_eq!(request.version, "0.2.0");
    assert_eq!(request.optional.len(), 2);
    answer(&h, request.token, Decision::Cancel);
    wait_until("staging emptied", || staged_files(&h) == 0);
    let v = store_where(&h, |v| v.entries.iter().any(|e| e.update));
    assert_eq!(v.entries[0].installed_version.as_deref(), Some("0.1.0"));

    h.core.send(ShellInput::StoreUpdate { id: ID.into() });
    answer(&h, confirmation(&h).token, Decision::Confirm);
    running_version(&h, "0.2.0");
    let state = std::fs::read_to_string(h.root.join("data/state.json")).unwrap();
    assert!(
        state.contains("power.battery"),
        "the new capability is granted"
    );
}

#[test]
fn an_addon_imported_from_a_folder_is_never_updated_by_a_source() {
    let h = Harness::start(Options::default());
    h.install(&addon_package("notes"));
    h.state(ID, AddonState::Running);
    serve_notes_at(&h, "0.2.0", false);
    h.core.send(ShellInput::StoreOpen);
    let v = listed(&h);
    assert!(v.entries[0].installed && !v.entries[0].update);
    h.core.send(ShellInput::StoreUpdate { id: ID.into() });
    assert_eq!(store_error(&h), "store.error.no-update");
}
