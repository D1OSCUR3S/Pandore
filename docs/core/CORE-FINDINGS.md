# Rust core: findings of Step 3

> Working file of Step 3, kept as history. Decisions:
> [DECISIONS.md](../DECISIONS.md). Step status: [ROADMAP.md](../ROADMAP.md).

What building the core revealed about the specification and the decisions.
Everything here is a proposal. Nothing in [../DECISIONS.md](../DECISIONS.md) or
[../specs/MANIFEST.md](../specs/MANIFEST.md) was changed by this file.

Plan: [CORE-PLAN.md](CORE-PLAN.md). Questions and the owner's Step 3 answers:
[OPEN-QUESTIONS-STEP3.md](OPEN-QUESTIONS-STEP3.md).

## Environment and evidence

Run on 2026-11-25, macOS 27.0.1 (26A434), Darwin 27.0.0, arm64, rustc and cargo
1.97.1. Offline, from the local cargo registry.

From a clean state (`cargo clean` first):

```text
$ cargo build --offline --locked                          (exit 0)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 10.18s

$ cargo test --offline --locked                           (exit 0)
pandore_core unit tests     test result: ok. 55 passed; 0 failed
tests/core.rs               test result: ok. 13 passed; 0 failed
tests/reference_addons.rs   test result: ok. 1 passed; 0 failed
pandore_wasm unit tests     test result: ok. 1 passed; 0 failed
tests/wasm.rs               test result: ok. 9 passed; 0 failed

$ cargo test --offline --locked --release                 (exit 0)
same five suites, same counts, all ok

$ cargo fmt --all --check                                 (exit 0)
$ cargo clippy --offline --workspace --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s)
$ RUSTDOCFLAGS="-D warnings" cargo doc --offline --no-deps --workspace   (exit 0)
```

No lint is silenced. Clippy's suggestions were applied (collapsed `if`s, a boxed
large enum variant).

Failure timings, release build, `cargo test --release -p pandore-wasm --test wasm
-- --nocapture`, fuel 10,000,000 per call:

```text
addon.failure.stack: reported after 323.375µs
addon.failure.memory: reported after 503µs
addon.failure.too-slow: reported after 8.517875ms
```

In each case the other addon kept working after the failure (tested).

## What was built

- `crates/pandore-core`: l10n, capabilities (catalog and static table as data
  files), manifest, compatibility, storage, lifecycle, crash guard, tree, event
  bus, runtime interface, shell interface (`Platform` trait and `Core` facade).
- `crates/pandore-wasm`: the WASM tier on wasmi 2.0.3, its ABI documented in the
  crate root.
- Tests: table-driven manifest rules (43 rows plus separate cases), every worked
  badge example of the spec, the full lifecycle table, storage corruption, crash
  markers and quarantine, the import flow through `Core` with a fake shell, and
  WAT addons that trap, loop, grow memory, recurse, send bad trees, and a counter
  whose `storage.kv` value survives a restart.

## Verify checklist (Phase D)

| Check | Result |
|---|---|
| Clean build and full tests, debug and release | Passed, output above. |
| Formatting, lints, docs | Passed, output above. |
| No platform-specific API outside the platform trait | `grep` for `target_os`, `cfg(unix\|windows\|macos)`, `std::os::`, AppKit, objc: only two `cfg(unix)` tests (a symlink escape test and a read-only directory test). No production code. |
| Badge computation against every worked example | Passed: `compatibility::tests::spec_worked_examples` (notes, AI chat, music, terminal, metrics, on three OSes). |
| Five reference addons accepted | Passed: `tests/reference_addons.rs`. The terminal is accepted as a manifest; `binaries[].entry` still has no meaning (native contract open). |
| "Vorssaint" and em dashes in code and docs | None. |
| Only allowed paths modified | `Cargo.toml`, `Cargo.lock`, `.gitignore`, `crates/`, `docs/core/`, and the docs listed in Phase F, plus `docs/DECISIONS.md` and `docs/specs/MANIFEST.md` for the decisions the owner validated in this session. `spikes/` untouched. |
| Lock file against the dependency table | See below: passed for licenses, with crates the plan did not name. |

### Lock file check

Every package of `Cargo.lock` was listed with `cargo metadata --locked` and its
license files read from the local registry on 2026-11-25. All are
MIT-compatible under the decided list. Differences from the plan's table:

- `bumpalo` is 3.20.4 in the lock (the plan read 3.20.3 from the spike). MIT OR
  Apache-2.0, files present. Built only for tests, through `wat`.
- In the lock but never built (optional dependencies of wasmi and wasm-tools, as
  in the spike): `hashbrown` 0.15.5 and 0.17.2, `indexmap`, `equivalent`,
  `foldhash` (Zlib), `string-interner`, `wasmparser` 0.263.0. All with license
  files and an accepted license. They were not in the plan's table by name.
- `wasmi`, `wasmi_core`, `wasmi_ir`, `wasmi_collections`, `wasmparser` 0.228.0:
  no license file in the crate; verified in the source repositories at the
  released tags (Q17).

Proposed: the owner validates these lock-only crates, or a lock check that only
counts what is built. The decided rule checks every package in the lock file,
so they are listed here.

---

## Spec gaps and ambiguities (proposed changes, not applied)

To [../specs/MANIFEST.md](../specs/MANIFEST.md) unless noted.

1. **Manifest file name.** Not specified. The code uses `manifest.toml` at the
   package root. Proposed: write it in section 2, "Package".
2. **Where an imported package lives.** Not specified. The code keeps the path
   the user picked and loads from there, so moving or deleting the file breaks
   the addon (it shows `addon.notice.package-unreadable` at next launch).
   Options: copy the package into the data directory at install; keep it in
   place. Proposed: decide with the package format.
3. **Re-validation at launch.** The code reads the manifest again at each launch
   and refuses to start an addon whose required capabilities are no longer all
   granted (`addon.notice.package-changed`). The spec says nothing about a
   package that changes on disk. Tied to "Addon removal and update".
4. **Spec examples use `api` `>=1.0.0, <2.0.0`.** With the host API at `0.1.0`
   (Q2) those manifests get "does not work". Proposed: change the examples in
   sections 2 and 4 to `>=0.1.0, <0.2.0`, and write the 0.x rule for the upper
   bound in "Validation rules".
5. **Capability versioning, option 1.** "A capability added in API 1.3 is
   available to an addon whose `api` range starts at 1.3" is not checked: every
   capability is at the first API version, so it has no effect yet. Proposed:
   add the version per capability to the catalog data when the first one is
   added, and say whether a manifest naming a capability newer than its `api`
   range is invalid or only gets a badge reason.
6. **"Provided by core" versus implemented.** The catalog says `net.http` is
   provided by the core, but the core does not implement it yet, so it must not
   count as provided. The code adds only what it implements
   (`CORE_IMPLEMENTED`, today `storage.kv`). Proposed: the spec distinguishes
   where a capability belongs from whether a build provides it.
7. **Widget vocabulary details left out.** Not implemented because undefined:
   the named color palette for `text`, the preferred size the addon gives with
   its tree, `image` from bytes (only package paths are accepted), spacing of
   `row` and `column`. Proposed: define them in Step 4.
8. **Missing addon string in a tree.** The spec makes a missing key "a fallback
   otherwise" without saying what is shown. The code shows the key itself.
   Proposed: write that rule.
9. **`text-input` without `ui.text-input`.** The code treats it as a bad tree,
   which fails the addon. Alternative: drop the node and log. Proposed: say which.
10. **Silent optional capabilities.** A silent capability listed as optional is
    granted with the addon, with no toggle. The spec does not say whether it
    still appears in the optional list of the sheet. The code lists it.
11. **Lost state after corruption.** If `state.json` is corrupt, the core forgets
    every installed addon: bundled ones come back as "validated" and need a new
    confirmation; imported ones must be imported again. Grants never survive in a
    granted state (as planned). Proposed: accept, or keep a second copy of the
    install list.
12. **Quarantine and disable.** The code refuses "disable" on a quarantined
    addon, because "disable then enable" would skip the warning. The spec does
    not cover it.
13. **Cancel for a bundled addon.** The code returns it to "validated", not
    installed. The spec covers only imports.
14. **BCP 47 depth.** The check accepts language, script, region, variants,
    extensions and private use after a language. It rejects tags made only of
    private use (`x-...`) and grandfathered tags, and does not parse extlang.
    Proposed: accept as the rule for `default_locale`.
15. **Base API items not built.** Reading the addon's own manifest and strings,
    and timers, are in the spec's base API but not in this step (Q12 boundary).
    Proposed: Step 4.
16. **Event shape.** The WASM tier sends events as JSON with `type` first
    (`start`, `stop`, `grants-changed`, `widget` with `node`, `kind`, `value`).
    serde_json orders keys alphabetically by default, which broke the first
    version of the test addon. Proposed: write the event shape in section 5
    (spike gap 5), and keep the leading `type` as part of the ABI.
17. **Logging.** The core and the WASM tier write developer logs to standard
    error. Proposed for Step 5: a log sink in `Platform`, so the shell routes
    them to the system log.

## DECISIONS.md edits

The owner validated the five edits below together on 2026-11-25. They are written
in DECISIONS.md ("Addon specification", "Widget tree", "Build entry point for the
core", "First spike code", "Core rules from Step 3"). The spec changes and the
lock file question above are not part of them and stay proposals.

1. **Step 3 answers.** Move the owner's Step 3 answers from
   [OPEN-QUESTIONS-STEP3.md](OPEN-QUESTIONS-STEP3.md) into Decided, as the code
   now relies on them, with this evidence:
   - Q1 flat TOML locale files: `l10n::tests`, every manifest test.
   - Q2 host API `0.1.0` and the 0.x upper bound: `manifest::tests::api_bounds`,
     rows "api into next 0.x minor".
   - Q3 JSON tree and events, Q4 `key` or `value`: `tree::tests`,
     `pandore_wasm::tests::events_encode_with_type_first`.
   - Q5 JSON storage, atomic rename, `.corrupt`: `storage::tests`.
   - Q6 string kv with get, set, delete, keys: `storage::tests`,
     `tests/wasm.rs` counter.
   - Q7 3 failures in 10 minutes, Q8 no automatic restart: `crash_guard::tests`,
     `tests/core.rs` quarantine tests.
   - Q9 memory limit traps and counts: `memory_growth_past_the_limit_fails`.
   - Q10 bounded queue, widget events dropped when full:
     `bus::tests::widget_events_drop_when_full_lifecycle_waits`.
   - Q11 no addon-to-addon events, Q12 Step 3 builds the generic host, Q13 native
     installed disabled: `tests/core.rs`.
   - Q14 `net.http` exact host names, Q15 syntax-only checks:
     `capabilities::tests::scopes`, `manifest::tests`.
   - Q16 unsigned notice in every confirmation: `tests/core.rs`.
   - Q17 wasmi license verified from the source repositories.
   - Q18 spike gaps 3, 8, 9, 10: core resolves strings, 0.x bound, distinct
     unknown-field key, notice in place of the addon UI.
2. **Manifest file name** `manifest.toml` (gap 1).
3. **Widget tree**: add "a missing addon string shows its key" (gap 8) and the
   event shape (gap 16), if validated.
4. **Build entry point for the core**: add the commands run in this step:
   `cargo build`, `cargo test`, `cargo test --release`, `cargo fmt --check`,
   `cargo clippy --all-targets -- -D warnings`.
5. **First spike code**: Step 3 is implemented, so `spikes/first-spike/` can be
   deleted once the owner has reviewed Step 3, as already decided.

## Addon removal and update

Still open, and the code does not pick an option: importing a package whose `id`
is already installed is refused with `import.error.already-installed`. The three
options of [CORE-PLAN.md](CORE-PLAN.md) section 4 stay as they were. What the code
adds to the choice: stopping and joining an instance is built and tested
(disable, failure, shutdown), so options B and C need no new mechanism for WASM.
The owner's call is needed before anyone can update an addon.

## Risks for later steps

Step 4 (WASM tier):

- The ABI is hand-written and the tree is whole JSON on each render. Fine for a
  counter; not measured for large trees (terminal grid, logs).
- `net.http` with streamed responses needs host calls that return over time. The
  plain-module ABI has no async model yet.
- Timers and the addon's own strings are missing from the base API.
- The memory limit and fuel per call have no decided defaults.
- The fuel test passes in release with `opt-level = 3`; any profile change must
  keep `cargo test --release` in the routine.

Step 5 (macOS shell):

- The C ABI over `Core` is not written. `ShellMessage` derives `Serialize`, so a
  JSON channel like the spike's is possible; `ShellInput` has no decoder yet.
- `Platform::deliver` runs on the core thread and calls into the shell
  synchronously; the shell must hop to the main thread and never block there.
- Host string translations (permission, badge, notice keys) all live in the
  shell; the list of keys is in the code, not in one table yet.
- `Core::shutdown` joins every addon thread; the spike showed Ctrl-C skips the
  app's terminate path, so the shell needs its own signal handling.
