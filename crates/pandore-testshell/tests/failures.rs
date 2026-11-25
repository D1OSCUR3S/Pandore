//! Misbehaving addons in WAT: each failure goes through the crash guard and
//! the lifecycle, and the other addons keep running. Run also with
//! `cargo test --release` (the fuel limit must hold in the shipping profile).

use pandore_core::bus::ShellInput;
use pandore_core::lifecycle::AddonState;
use pandore_core::tree::TreeLimits;
use pandore_testshell::*;

const GO: &str = r#"{"type":"button","id":"go","label":{"value":"go"}}"#;

/// An addon that renders `tree` and runs `body` on any widget event.
fn addon(tree: &str, body: &str, imports: &str) -> String {
    format!(
        r#"(module
  {imports}
  (memory (export "memory") 1)
  (data (i32.const 0) "{escaped}")
  (func $deep (param i32) (result i32) (call $deep (i32.add (local.get 0) (i32.const 1))))
  (func (export "pandore_alloc") (param i32) (result i32) (i32.const 8192))
  (func (export "pandore_event") (param $p i32) (param $l i32)
    (if (i32.eq (i32.load8_u (i32.add (local.get $p) (i32.const 9))) (i32.const 119))
      (then {body})))
  (func (export "pandore_render") (result i64) (i64.const {len})))"#,
        escaped = tree.replace('"', "\\\""),
        len = tree.len()
    )
}

fn install(h: &Harness, id: &str, wat: &str) {
    h.install(&wat_package(id, wat, "", ""), &[]);
}

/// A healthy addon next to the failing one, to show it keeps running.
fn bystander(h: &Harness) {
    install(h, "org.example.ok", &addon(GO, "", ""));
    h.state("org.example.ok", AddonState::Running);
}

fn fails_with(body: &str, key: &str) {
    let h = Harness::start(Options::default());
    bystander(&h);
    install(&h, "org.example.bad", &addon(GO, body, ""));
    h.state("org.example.bad", AddonState::Running);
    h.press("org.example.bad", "go");
    h.notice("org.example.bad", key);
    h.state("org.example.bad", AddonState::Failed);
    // The other addon still answers.
    h.press("org.example.ok", "go");
    assert!(!h.shell.has(|m| matches!(
        m,
        pandore_core::bus::ShellMessage::Notice { id: Some(i), .. } if i == "org.example.ok"
    )));
}

#[test]
fn a_trap_fails_the_addon() {
    fails_with("unreachable", "addon.failure.trap");
}

#[test]
fn an_infinite_loop_is_stopped_by_fuel() {
    fails_with("(loop $l (br $l))", "addon.failure.too-slow");
}

#[test]
fn unbounded_allocation_hits_the_memory_limit() {
    fails_with(
        "(loop $l (drop (memory.grow (i32.const 1))) (br $l))",
        "addon.failure.memory",
    );
}

#[test]
fn deep_recursion_hits_the_stack_limit() {
    fails_with("(drop (call $deep (i32.const 0)))", "addon.failure.stack");
}

fn bad_tree(tree: &str, limits: TreeLimits, reason: &str) {
    let mut options = Options::default();
    options.settings.tree = limits;
    let h = Harness::start(options);
    install(&h, "org.example.bad", &addon(tree, "", ""));
    let m = h.notice("org.example.bad", "addon.failure.bad-tree");
    assert_eq!(m.param("reason"), Some(reason), "{tree}");
    h.state("org.example.bad", AddonState::Failed);
}

#[test]
fn invalid_trees_fail_the_addon() {
    let d = TreeLimits::DEFAULT;
    bad_tree("not json", d, "tree.error.decode");
    bad_tree(r#"{"type":"canvas"}"#, d, "tree.error.decode");
    bad_tree(
        r#"{"type":"row","children":[{"type":"button","id":"a","label":{"value":"x"}},{"type":"button","id":"a","label":{"value":"y"}}]}"#,
        d,
        "tree.error.duplicate-id",
    );
    // text-input without ui.text-input declared (G3).
    bad_tree(
        r#"{"type":"text-input","id":"t"}"#,
        d,
        "tree.error.text-input-not-available",
    );
}

#[test]
fn each_tree_limit_is_enforced_by_the_host() {
    let d = TreeLimits::DEFAULT;
    let spacers = r#"{"type":"column","children":[{"type":"spacer"},{"type":"spacer"}]}"#;
    bad_tree(
        spacers,
        TreeLimits {
            max_encoded_bytes: spacers.len() - 1,
            ..d
        },
        "tree.error.too-large",
    );
    bad_tree(
        spacers,
        TreeLimits { max_nodes: 2, ..d },
        "tree.error.too-many-nodes",
    );
    bad_tree(
        spacers,
        TreeLimits { max_depth: 1, ..d },
        "tree.error.too-deep",
    );
    bad_tree(
        r#"{"type":"text","text":{"value":"abc"}}"#,
        TreeLimits {
            max_string_bytes: 2,
            ..d
        },
        "tree.error.string-too-long",
    );
}

#[test]
fn the_default_encoded_size_limit_holds() {
    let big = format!(
        r#"{{"type":"text","text":{{"value":"{}"}}}}"#,
        "x".repeat(TreeLimits::DEFAULT.max_encoded_bytes)
    );
    // The tree does not fit one page of the test module, so grow it.
    let wat = addon(&big, "", "").replace(
        "(memory (export \"memory\") 1)",
        "(memory (export \"memory\") 8)",
    );
    let h = Harness::start(Options::default());
    install(&h, "org.example.big", &wat);
    let m = h.notice("org.example.big", "addon.failure.bad-tree");
    assert_eq!(m.param("reason"), Some("tree.error.too-large"));
}

#[test]
fn an_unknown_import_fails_the_load() {
    let h = Harness::start(Options::default());
    let imports = r#"(import "pandore" "draw_pixels" (func (param i32)))"#;
    install(&h, "org.example.newer", &addon(GO, "", imports));
    h.notice("org.example.newer", "addon.failure.load");
}

#[test]
fn three_failures_quarantine_the_addon() {
    let h = Harness::start(Options::default());
    let id = "org.example.bad";
    install(&h, id, &addon(GO, "unreachable", ""));
    for round in 1..=3 {
        h.state(id, AddonState::Running);
        h.press(id, "go");
        h.notice(id, "addon.failure.trap");
        if round < 3 {
            h.state(id, AddonState::Failed);
            h.core.send(ShellInput::Enable {
                id: id.into(),
                warning_acknowledged: false,
            });
        }
    }
    h.notice(id, "addon.quarantined");
    h.state(id, AddonState::Quarantined);
    // Enabling again needs the warning first.
    h.core.send(ShellInput::Enable {
        id: id.into(),
        warning_acknowledged: false,
    });
    h.notice(id, "addon.warning.quarantined");
}
