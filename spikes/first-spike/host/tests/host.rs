//! Host checks without UI. Needs the addon built first:
//! `cargo build --release -p addon-counter --target wasm32-unknown-unknown`
//! (run.sh test does it).

use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use pandore_spike_host::manifest;
use pandore_spike_host::runtime::{Addon, AddonError};
use pandore_spike_host::tree::ShellNode;
use pandore_spike_host::worker::{Host, Output};

const ADDON_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../addon-counter");
const WASM: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../target/wasm32-unknown-unknown/release/addon_counter.wasm"
);

/// Assembles a package (manifest, locales, module) in a fresh directory.
fn package(name: &str, edit: impl Fn(String) -> String) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("locales")).unwrap();
    let manifest = std::fs::read_to_string(Path::new(ADDON_DIR).join("manifest.toml")).unwrap();
    std::fs::write(dir.join("manifest.toml"), edit(manifest)).unwrap();
    std::fs::copy(Path::new(ADDON_DIR).join("locales/en.toml"), dir.join("locales/en.toml")).unwrap();
    std::fs::copy(WASM, dir.join("counter.wasm")).expect("addon not built, see the comment at the top");
    dir
}

fn tree(count: u64) -> ShellNode {
    ShellNode::Column {
        children: vec![
            ShellNode::Text { text: "Counter".into() },
            ShellNode::Text { text: count.to_string() },
            ShellNode::Button { id: "increment".into(), text: "Add one".into() },
        ],
    }
}

#[test]
fn counter_manifest_is_valid() {
    let v = manifest::load(&package("valid", |m| m), "en").unwrap();
    assert_eq!(v.manifest.id, "org.pandore.spike.counter");
    assert!(v.warnings.is_empty());
}

#[test]
fn invalid_manifests_are_rejected_with_a_key() {
    let cases: &[(&str, &str, &str, &str)] = &[
        ("bad-id", r#"id = "org.pandore.spike.counter""#, r#"id = "Counter""#, "manifest.error.bad-id"),
        ("unknown-field", "tier = \"wasm\"", "tier = \"wasm\"\ncolour = \"red\"", "manifest.error.syntax"),
        ("unbounded-api", r#"api = ">=1.0.0, <2.0.0""#, r#"api = ">=1.0.0""#, "manifest.error.api-unbounded"),
        ("api-mismatch", r#"api = ">=1.0.0, <2.0.0""#, r#"api = ">=1.5.0, <2.0.0""#, "manifest.error.api-mismatch"),
        ("escaping-path", r#"module = "counter.wasm""#, r#"module = "../counter.wasm""#, "manifest.error.bad-path"),
        ("missing-file", r#"module = "counter.wasm""#, r#"module = "other.wasm""#, "manifest.error.missing-file"),
        ("missing-key", r#"name = "addon.name""#, r#"name = "addon.title""#, "manifest.error.missing-string"),
        ("native", r#"tier = "wasm""#, r#"tier = "native""#, "manifest.error.native-unsupported"),
        (
            "unknown-required",
            "[entry]",
            "[[capabilities.required]]\nname = \"teleport.now\"\n\n[entry]",
            "manifest.error.needs-newer-pandore",
        ),
    ];
    for (name, from, to, key) in cases {
        let dir = package(name, |m| {
            assert!(m.contains(from), "{name}: pattern not in manifest");
            m.replace(from, to)
        });
        let e = manifest::load(&dir, "en").err().unwrap_or_else(|| panic!("{name}: accepted"));
        assert_eq!(e.key, *key, "{name}: {}", e.detail);
    }
}

#[test]
fn unknown_optional_capability_is_a_warning() {
    let dir = package("unknown-optional", |m| {
        m.replace("[entry]", "[[capabilities.optional]]\nname = \"teleport.now\"\n\n[entry]")
    });
    let v = manifest::load(&dir, "en").unwrap();
    assert_eq!(v.warnings.len(), 1);
}

#[test]
fn addon_loads_and_renders() {
    let v = manifest::load(&package("render", |m| m), "en").unwrap();
    let mut addon = Addon::load(v).unwrap();
    assert_eq!(addon.render().unwrap(), tree(0));
    addon.send_event("increment", "press").unwrap();
    assert_eq!(addon.render().unwrap(), tree(1));
}

#[test]
fn unknown_event_is_logged_through_the_base_api() {
    let v = manifest::load(&package("log", |m| m), "en").unwrap();
    let mut addon = Addon::load(v).unwrap();
    addon.send_event("nothing", "press").unwrap();
    assert_eq!(addon.logs(), ["unknown event, ignored"]);
    assert_eq!(addon.render().unwrap(), tree(0));
}

#[test]
fn runaway_loop_stops_on_fuel_and_host_survives() {
    let v = manifest::load(&package("fuel", |m| m), "en").unwrap();
    let mut addon = Addon::load(v).unwrap();
    let start = Instant::now();
    assert_eq!(addon.call_unit("pandore_spin"), Err(AddonError::OutOfFuel));
    println!("pandore_spin stopped by fuel after {:?}", start.elapsed());
    assert_eq!(addon.render().unwrap(), tree(0));
}

#[test]
fn round_trip_through_worker_runs_on_worker_thread() {
    const N: u64 = 1000;
    let (tx, rx) = channel();
    let host = Host::start(package("round-trip", |m| m), "en".into(), move |out| {
        let thread = std::thread::current().name().map(str::to_owned);
        let _ = tx.send((out, thread));
    });
    let recv = || rx.recv_timeout(Duration::from_secs(5)).expect("no output from worker");

    let (first, thread) = recv();
    assert_eq!(first, Output::Tree(tree(0)));
    assert_eq!(thread.as_deref(), Some("pandore-addon-worker"));
    assert_ne!(std::thread::current().name(), Some("pandore-addon-worker"));

    // One at a time: send, wait for the new tree. Measures a full round trip.
    let start = Instant::now();
    for i in 1..=N {
        host.send_event("increment", "press");
        assert_eq!(recv().0, Output::Tree(tree(i)));
    }
    let elapsed = start.elapsed();
    println!("{N} sequential round trips in {elapsed:?}, {:?} each", elapsed / N as u32);
    drop(host);
}

#[test]
fn load_error_arrives_through_the_sink() {
    let (tx, rx) = channel();
    let dir = package("load-error", |m| m.replace(r#"id = "org.pandore.spike.counter""#, r#"id = "x""#));
    let _host = Host::start(dir, "en".into(), move |out| {
        let _ = tx.send(out);
    });
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), Output::Error("manifest.error.bad-id"));
}
