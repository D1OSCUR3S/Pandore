# First spike: plan

> Working file of Step 2, kept as history. Decisions:
> [DECISIONS.md](../DECISIONS.md). Step status: [ROADMAP.md](../ROADMAP.md).

Proposal for Step 2 of [../ROADMAP.md](../ROADMAP.md): a Rust host, one WASM
addon and a minimal macOS notch shell. Everything below is proposed and waits
for the owner's validation. Nothing is installed, built or run yet.

The spike code is treated as throwaway. All of it lives under
`spikes/first-spike/`, so deleting that folder removes it.

## 0. Starting point

### Environment, observed on 2026-11-25

| Item | Value | Command |
|---|---|---|
| macOS | 27.0.1 (26A434) | `sw_vers` |
| Architecture | arm64, Apple M5 | `uname -m`, `sysctl -n machdep.cpu.brand_string` |
| Swift | 6.4.2 (swiftlang-6.4.2.1.9) | `swift --version` |
| Rust | rustc 1.97.1, cargo 1.97.1 | `rustc --version`, `cargo --version` |
| Developer dir | `/Applications/Xcode.app/Contents/Developer`, Xcode 27.2 | `xcode-select -p`, `xcodebuild -version` |
| Rust targets | `aarch64-apple-darwin` only. No WASM target. | `rustup target list --installed` |
| Main display | Built-in, 1470 x 956 points, has a notch: top safe-area inset 32, left and right auxiliary top areas present | a throwaway Swift script reading `NSScreen`, run outside the repo |

Missing for the spike: a WASM compile target for Rust. Nothing was installed.
See section 7.

### Status checks

- Step 1 (the specification) is reviewed according to the owner in this
  session. [../ROADMAP.md](../ROADMAP.md) and the README still say "awaiting
  review". This spike does not edit them. The findings will propose the edit.
- No contradiction was found between [../DECISIONS.md](../DECISIONS.md) and
  [../specs/MANIFEST.md](../specs/MANIFEST.md). Two stale points in
  DECISIONS.md: "Other documents" does not list the specification, and "Kept
  from the earlier design" says the details are not written yet.

### Open questions the spike touches

| Open question (DECISIONS.md) | Options written down |
|---|---|
| Rust to Swift bridge | UniFFI, swift-bridge, hand-written C ABI. Open: memory ownership, callback thread, reaching the main thread, errors and panics, async. |
| WASM runtime and module format | Existing Rust runtimes; plain modules or the component model. |
| Widget vocabulary for WASM addons | Declarative tree, draw commands, or a mix. The spec proposes the tree. |
| Build entry point | Cargo workspace at the root driving the shells; a shell project calling Cargo; a task runner on top of both. |
| Dependency licenses | Accepted list, transitive check, enforcing tool. |
| First spike | Which questions, which addon, which runtime, keep or discard. |

### Spec items marked "to validate by spike"

1. WASM runtime, module format, interface description (sections 1 and 8).
2. Rust to Swift bridge (section 1).
3. Which capabilities also need an OS-level permission on macOS (section 3).
4. Streamed HTTP responses through the WASM interface (sections 3 and 9).
5. Keyboard focus for `text-input` in a non-activating panel (sections 3 and 5).
6. `media.now-playing` and `media.control` with public APIs on macOS (section 3,
   "by spike or a dedicated check").
7. Whole tree or diff, and the update rate of the round trip (sections 5 and 9).
8. Animation (section 5).
9. How events are queued and on which thread they reach the addon (section 5).
10. Image size and memory limits (section 5).
11. The runtime limit for a module that does not return (section 7).
12. Quarantine thresholds (section 7).

This plan covers 1, 2, 7, 9 and 11. It covers 8 only for the window, not
addon-driven animation. It leaves 3, 4, 5, 6, 10 and 12 out, because they need
a second capability, text input, networking or persistence, which the task
excludes. Section 5 lists 5 as an optional extension for the owner to choose.

---

## 1. Build entry point

| Option | How | For | Against |
|---|---|---|---|
| A. Shell script | `run.sh` runs `cargo build` for the host (static library) and the addon (WASM), then `swift build` for the shell, then starts it. | One command, no extra tool, each tool used as documented. Easy to read and to delete. | Not a real build system: no incremental graph across tools. Does not scale to CI as is. |
| B. Makefile | Same steps as make targets. | Incremental by file dates, familiar. | Make syntax for little gain at this size. Dependency tracking across Cargo and SwiftPM is still manual. |
| C. Xcode project | An Xcode project with a build phase that calls Cargo. | Matches how a shipped `.app` is likely built (signing, bundle, entitlements). | Project files are hard to review and diff. Needs Xcode, which is now allowed, but it is heavy for a spike. |
| D. Cargo only | A `build.rs` or an xtask that runs `swiftc` or `swift build`. | One entry point, Cargo, which is required anyway. | Builds Swift from Rust tooling, against the grain of both. An xtask is extra code. |
| E. SwiftPM calling Cargo | A SwiftPM build plugin runs Cargo. | `swift build` alone. | SwiftPM plugins run sandboxed; whether Cargo works there (network, target dir) is unverified. |

The constraint "Command Line Tools only" no longer holds (decided), so C is
possible. It is still not needed to answer the spike's questions.

**Recommended for the spike: A.** A SwiftPM executable package for the shell,
linking a Rust static library through a C module map. The shell runs as a plain
executable with an accessory activation policy, no `.app` bundle, no bundle
identifier, no signing. The findings will say what the real build (Step 3 and 5)
needs, likely C or E, without deciding it.

## 2. WASM runtime

Metadata read from the crates.io API in this session, for the latest stable
version of each crate.

| | wasmi | wasmtime | wasmer |
|---|---|---|---|
| Version | 2.0.3 (published 2026-11-24) | 51.0.0 (2026-11-20) | 7.5.0 (2026-10-01) |
| License (crate metadata) | `MIT/Apache-2.0` (old syntax for MIT OR Apache-2.0) | `Apache-2.0 WITH LLVM-exception` | `MIT` |
| Crate size | 307 KB | 1.1 MB | 235 KB |
| Direct normal deps (non-optional) | 6 (5) | 49 (14) | not checked |
| Recent downloads | 7.3 M | 13.7 M | 1.0 M |
| Minimum Rust | 1.86 | 1.97.0 | 1.96 |
| Execution | Interpreter | JIT compiler (Cranelift), or Pulley interpreter | Several compiler backends |
| Component model | No, plain modules | Yes | Not checked |
| Runaway limit | Fuel: `Config::consume_fuel`, `Store::set_fuel`, trap `TrapCode::OutOfFuel` (read on docs.rs for 2.0.3 in this session) | Fuel and epoch interruption (not re-read in this session) | Not checked |

How each exposes host capabilities to an addon:

- **wasmi, plain module.** The host defines host functions in a `Linker` under
  import names. The addon imports them. A module that imports a function the
  linker does not define fails to instantiate. So a capability can map to a set
  of import names, linked only when granted. Data crosses as pointers and
  lengths into the module's linear memory, with a small hand-written ABI.
- **wasmtime, component model.** Capabilities become WIT interfaces, imported by
  the component. Types (records, lists, strings) are generated. A WIT type
  cannot refer to itself, so a widget tree has to be flattened (a list of nodes
  with parent indices) or serialized. Larger dependency tree and binary.
- **wasmer.** Same import model as plain modules. Fewer downloads and not
  checked further. Not recommended.

`Apache-2.0 WITH LLVM-exception` is permissive and compatible with MIT
distribution as far as I know, but it is not in the example list of the task.
Flagged for the owner, not used by the recommendation.

**Recommended for the spike: wasmi 2.0.3, plain module, hand-written ABI.**
Smallest dependency tree, all licenses MIT or Apache-2.0 or both, fuel answers
item 11. It does not answer the component model question. The findings will
record that as still open, with what a wasmtime comparison would cost.

Note: wasmi 2.0.3 was published the day before this plan. Pinning `=2.0.3` in
`Cargo.toml` and committing `Cargo.lock` keeps the license check exact.

### Proposed addon ABI (spike only)

Addon exports:

- `memory`
- `pandore_alloc(len: i32) -> i32`: the host writes event bytes there.
- `pandore_render() -> i64`: returns pointer and length (packed) of the tree
  bytes, valid until the next call.
- `pandore_event(ptr: i32, len: i32)`: an event, encoded like the tree.

Host imports offered (base API, no capability): `pandore.log(ptr, len)`. No
capability import is offered, since the counter needs none.

## 3. Rust to Swift bridge

| | UniFFI | swift-bridge | Plain C ABI |
|---|---|---|---|
| Version | 0.32.2 | 0.1.59 (plus `swift-bridge-build`, `swift-bridge-macro` 0.1.59) | none |
| License (crate metadata) | **`MPL-2.0`, flagged** | `Apache-2.0/MIT` | n/a |
| Last release | 2026-09-23 | 2026-01-06 | n/a |
| Code | Generated Swift, header and module map from an interface definition or macros | Generated by a `build.rs` from a bridge module in Rust | Hand-written header and Swift wrapper |
| Rust to Swift callbacks | Callback interfaces, called on whatever Rust thread calls them (not re-read in this session) | Boxed closures `Box<dyn FnOnce(...)>` passed to Swift, Swift types marked `Sendable` (read in this session); async Rust runs on a Tokio runtime on a dedicated thread | A C function pointer plus a context pointer, registered once |
| Threading | Swift must hop to the main thread itself | Same | Same, but fully explicit |

UniFFI is MPL-2.0, which the task asks to flag. It is out unless the owner
decides otherwise. cbindgen (header generator, 0.29.4) is also MPL-2.0 and is
not used: the header is written by hand.

**Recommended primary: plain C ABI, no dependency.** It answers the open points
directly, because each one is written down instead of hidden in generated code.
No second bridge: swift-bridge is cheap to add, but a real comparison needs the
same callback path built twice, and nothing in the spike depends on it. The
findings will compare on paper. The owner can ask for a swift-bridge variant.

### Proposed threading and memory rules

- The host owns one worker thread. That thread alone owns the wasmi `Store` and
  the addon instance.
- Swift calls `pandore_host_send_event(host, bytes, len)` from the main thread.
  The host copies the bytes into a channel and returns at once. The main thread
  never waits on the addon.
- The worker calls the addon, gets the new tree, and calls the registered
  callback `on_tree(context, bytes, len)` **on the worker thread**. The bytes
  are borrowed for the duration of the call only. Swift copies them, then moves
  to the main thread with `DispatchQueue.main.async` (or the main actor) before
  touching AppKit or SwiftUI.
- Every `extern "C"` function catches panics with `std::panic::catch_unwind` and
  returns an error code. A trap or out-of-fuel in the addon becomes an error
  event through the same callback, never a crash.
- Host handle: created with `pandore_host_new(package_path, callback, context)`,
  freed with `pandore_host_free`. Swift keeps its context alive with
  `Unmanaged` until free returns.
- Tree format across the bridge: JSON bytes, decoded in Swift with Foundation's
  `JSONDecoder`. No Swift dependency.
- Async: not used. The channel and callback replace it.

## 4. Widget round trip

Smallest tree, from the spec's vocabulary (section 5):

```text
column
  text   key "counter.title"
  text   runtime text "0"
  button key "counter.increment"   events: press
```

Flow:

1. The host loads the package, validates the manifest, instantiates the module
   with fuel, calls `pandore_render`, resolves addon string keys from the
   addon's locale file, and sends the resolved tree to Swift.
2. The shell renders it in SwiftUI. A press on the button calls
   `pandore_host_send_event` with the node identifier and `press`.
3. The worker writes the event into addon memory, calls `pandore_event`, then
   `pandore_render`, and sends the new tree back.
4. The addon sends the whole tree each time. A host test times N round trips
   without UI, to give a first number for item 7.

Not defined by the spec, needed by the spike (spike-local choices, recorded as
gaps, not applied to the spec):

- The node identifier field, and who assigns it.
- How a node marks a string key versus runtime text.
- The encoding of the tree and of events.
- The event payload shape.
- Who resolves addon string keys (core or shell). The spike resolves them in
  the core.
- The format of addon locale resources. The spike uses one TOML file per
  locale.
- How the preferred size is expressed. Not used by the spike.
- Spacing units and the named color palette. Not used by the spike.
- How an addon error or trap is reported to the shell and the user.

## 5. Notch shell scope

APIs named from Apple's documentation. The reference notes only say which
problems to expect. No upstream code was read.

| Behaviour | In scope | Apple APIs |
|---|---|---|
| Borderless, non-activating panel at the top centre of the screen with the notch | yes | `NSPanel` with `.borderless` and `.nonactivatingPanel`, `isOpaque = false`, `backgroundColor = .clear`, `hasShadow = false`, `NSHostingView` for SwiftUI content, `NSApplication.setActivationPolicy(.accessory)` |
| Size and place around the notch, fallback shape when there is no notch | yes | `NSScreen.safeAreaInsets`, `NSScreen.auxiliaryTopLeftArea`, `auxiliaryTopRightArea`, `NSScreen.frame` |
| Level and Spaces | yes, observe only | `NSWindow.level` (documented levels only, the one used is recorded), `collectionBehavior` with `.canJoinAllSpaces`, `.stationary`, `.ignoresCycle`, `.fullScreenAuxiliary` |
| Expand on hover, collapse on exit | yes | `NSTrackingArea` with `.mouseEnteredAndExited` and `.activeAlways`, `NSWindow.setFrame(_:display:animate:)`. Resizing the window, not a fixed large window, so empty space never blocks clicks on the menu bar. |
| Click on the button without activating the app | yes | `NSView.acceptsFirstMouse(for:)` on the hosting view |
| Display change (resolution, display added or removed, lid) | yes | `NSApplication.didChangeScreenParametersNotification`, then recompute the screen and frame |
| A full-screen app | yes, observe only | Behaviour with and without `.fullScreenAuxiliary` is recorded. No private API. If hiding over full screen needs undocumented behaviour, that is recorded and the item stops. |
| Keyboard focus for text input | optional, owner's choice | `NSPanel.canBecomeKey` override, `becomesKeyOnlyIfNeeded`. Needs a `text-input` node, so a change to the addon. Off by default. |
| Mission Control, sleep, lock, screen saver, several displays at once, click-away, fast pointer monitors, drag and drop, keyboard shortcuts, separate shape animation layer, lock screen | no | |

Localization: shell strings in `Resources/en.lproj/Localizable.strings` with
`defaultLocalization: "en"` in `Package.swift`, read with
`String(localized:bundle: .module)`. Addon strings come resolved from the core.
No visible text is hard-coded. Whether a SwiftPM resource bundle is found when
the shell runs as a plain executable is to check in Phase C.

## 6. Layout and command

```text
spikes/first-spike/
  README.md               how to build, run and delete
  run.sh                  build and run; `run.sh test` runs the Rust tests
  Cargo.toml              workspace: host, addon-counter
  Cargo.lock
  host/                   crate pandore-spike-host (lib + staticlib)
    src/                  manifest, runtime, worker, ffi
    include/pandore_host.h
    tests/                manifest validation, load, round trip without UI
  addon-counter/          crate, cdylib for wasm32-unknown-unknown, no deps
    manifest.toml
    locales/en.toml
  shell-macos/            SwiftPM executable package
    Package.swift
    Sources/CPandoreHost/module.modulemap
    Sources/PandoreSpikeShell/
    Sources/PandoreSpikeShell/Resources/en.lproj/Localizable.strings
```

Commands:

- `spikes/first-spike/run.sh`: builds the addon, the host and the shell, then
  starts the shell.
- `spikes/first-spike/run.sh test`: builds the addon and runs `cargo test`.

Build output stays in `spikes/first-spike/target/` and
`spikes/first-spike/shell-macos/.build/`, ignored by a `.gitignore` inside
`spikes/first-spike/`. The manifest is TOML, as the spec proposes. That does not
decide the file format.

## 7. Dependencies

### Toolchain

| Item | Purpose | Status |
|---|---|---|
| `rustup target add wasm32-unknown-unknown` | Build the addon | Not installed. Needs the owner's go. Rust's own target, same license as the toolchain. |

### Crates (Rust host only; the addon has none; the shell has none)

Licenses read from the crates.io API, per exact version, in this session.

| Crate | Version | License | Purpose | MIT-compatible |
|---|---|---|---|---|
| wasmi | 2.0.3 | MIT OR Apache-2.0 | WASM runtime | yes |
| serde | 1.0.229 (feature `derive`) | MIT OR Apache-2.0 | Manifest and tree types | yes |
| toml | 1.2.3+spec-1.1.0 | MIT OR Apache-2.0 | Manifest and addon locale files | yes |
| serde_json | 1.0.154 | MIT OR Apache-2.0 | Tree and events encoding | yes |
| semver | 1.0.28 | MIT OR Apache-2.0 | `version` and `api` validation | yes |

Expected transitive crates, licenses read for their latest versions in this
session. The exact versions come from `Cargo.lock` in Phase C, and each is
checked again there.

| Crate | License | MIT-compatible |
|---|---|---|
| wasmi_core, wasmi_ir, wasmi_collections | MIT OR Apache-2.0 | yes |
| wasmparser | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | yes (MIT branch) |
| spin | MIT (latest versions; wasmi needs 0.9, to recheck) | yes, to recheck |
| libm | MIT | yes |
| bitflags, hashbrown, itoa, serde_core, serde_derive, serde_spanned, toml_datetime, toml_parser, toml_writer, proc-macro2, quote, syn | MIT OR Apache-2.0 | yes |
| indexmap, equivalent | Apache-2.0 OR MIT | yes |
| unicode-ident | (MIT OR Apache-2.0) AND Unicode-3.0 | yes |
| winnow, zmij | MIT | yes |
| memchr | Unlicense OR MIT | yes (MIT branch) |
| foldhash | Zlib | yes |

Flagged, not used: uniffi 0.32.2 (MPL-2.0), cbindgen 0.29.4 (MPL-2.0).
Considered, not used: wasmtime 51.0.0 (Apache-2.0 WITH LLVM-exception),
wasmer 7.5.0 (MIT), swift-bridge 0.1.59 (Apache-2.0/MIT).

Proposed rule for Phase C: the validated set is the five crates above and their
transitive closure in `Cargo.lock`, provided each crate's license, read from
`cargo metadata` for its exact version, is MIT-compatible. Any crate outside
that rule stops the work and goes back to the owner.

## 8. Test plan

Run by me, output quoted in the findings:

1. `run.sh` from a clean state (`target/` and `.build/` removed).
2. `cargo test` in the host:
   - manifest validation: the counter manifest passes; cases that must fail
     (bad `id`, unknown field, `api` without an upper bound, `entry.module`
     outside the package, missing default-locale key);
   - load the addon, render, check the tree;
   - send N `press` events through the same worker and callback path the shell
     uses, check the counter value and time the round trips;
   - an addon call that runs out of fuel returns an error and the host keeps
     running (with a test-only export in the counter addon, `pandore_spin`, a
     loop, if the owner accepts it; otherwise this item is not covered);
   - a panic inside the FFI layer is caught (test-only hook).
3. Checks: `cargo metadata` licenses against section 7, grep for "Vorssaint"
   and em dashes, `git status` shows changes only under `spikes/first-spike/`
   and the listed docs.
4. Start the shell and confirm the process stays up and logs the first tree.
   I can see logs, not the screen behaviour.

Manual checklist for the owner (written in full in
`FIRST-SPIKE-MANUAL-CHECKS.md` in Phase D, all "unverified" until confirmed):

- The panel sits centred on the notch, same height, no visible border or shadow.
- Clicking the panel does not change the frontmost app (watch the menu bar app
  name).
- Hover expands it, leaving collapses it. Note any flicker.
- Press the button: the counter increases by one each time, no lag you notice.
- The menu bar around the panel stays clickable when collapsed and expanded.
- Change the display resolution in System Settings: the panel moves back to the
  notch.
- Plug or unplug an external display, or close the lid with one attached: note
  where the panel goes.
- Put an app in full screen: note whether the panel shows above it, and whether
  it looks right.
- Switch Spaces: note whether the panel follows.
- With no notch (external display as main): note the fallback shape.

## 9. Time-box and stop conditions

- Each item stops when it needs an undocumented API or behaviour. It is
  recorded, not worked around.
- If linking the Rust static library into the SwiftPM package needs more than
  documented SwiftPM settings, stop that item and record it.
- If a SwiftPM resource bundle is not found from a plain executable, stop and
  ask, do not hard-code strings.
- If any crate in `Cargo.lock` fails the license rule, stop and ask.
- If the spike needs a dependency not in section 7, stop and ask.
- Budget: one working session per phase (C, D, E). Past that, I stop, write
  what was reached, and ask.

## Decisions asked of the owner

1. Build entry point for the spike: script (A).
2. Runtime: wasmi 2.0.3, plain module. Or wasmtime with the component model.
3. Bridge: plain C ABI, no second bridge.
4. The five crates and the transitive rule in section 7.
5. Installing the `wasm32-unknown-unknown` target.
6. A test-only `pandore_spin` export in the counter addon, for the fuel test.
7. Keyboard focus extension (text input): in or out. Default out.
