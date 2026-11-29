# First spike: findings

> Working file of Step 2, kept as history. Decisions:
> [DECISIONS.md](../DECISIONS.md). Step status: [ROADMAP.md](../ROADMAP.md).

Results of Step 2 of [../ROADMAP.md](../ROADMAP.md), built as validated in
[first-spike-plan.md](first-spike-plan.md). Code: `spikes/first-spike/`.
Manual checks for the owner: [FIRST-SPIKE-MANUAL-CHECKS.md](FIRST-SPIKE-MANUAL-CHECKS.md).

Everything here is a proposal. Nothing in [../DECISIONS.md](../DECISIONS.md) or
[../specs/MANIFEST.md](../specs/MANIFEST.md) was changed.

## Environment

Observed on 2026-11-25 with `sw_vers`, `uname -m`, `swift --version`,
`rustc --version`, `cargo --version`, `xcode-select -p`:

- macOS 27.0.1 (26A434), arm64, Apple M5.
- Swift 6.4.2, Xcode 27.2, rustc and cargo 1.97.1.
- Built-in display 1470 x 956 points with a notch: top safe-area inset 32,
  auxiliary top areas left and right of 645.5 points each, so a notch 179
  points wide. No external display attached.
- Installed during the spike, after validation: the Rust target
  `wasm32-unknown-unknown`.

What was verified on this machine:

- The clean build and the host tests, with the commands and output quoted below.
- The shell starts, receives the first tree, and places one window of 179 x 32
  points at the top of the built-in screen, centred on the notch, on window
  layer 25 (the status bar level), on screen. Read from the shell's log and from
  the system window list.
- The host callback runs on a thread that is not the main thread, in the host
  tests and in the running shell.

What was not verified: anything that needs a person in front of the screen.
Hover, clicks, focus, resolution and display changes, full screen, Spaces. All
of it is in the manual checklist and stays unverified until the owner fills it.

## Evidence

Clean build (`target/` and `shell-macos/.build/` removed first):

```text
$ spikes/first-spike/run.sh build        (exit 0)
== addon (wasm32-unknown-unknown)
    Finished `release` profile [optimized] target(s) in 0.42s
== host (static library)
    Finished `release` profile [optimized] target(s) in 16.93s
== shell (SwiftPM)
Build complete! (7,60 sec)
```

Host tests:

```text
$ spikes/first-spike/run.sh test         (exit 0)
test ffi::tests::guard_turns_a_panic_into_an_error_code ... ok
test ffi::tests::null_arguments_are_rejected ... ok
test result: ok. 2 passed; 0 failed
test addon_loads_and_renders ... ok
test counter_manifest_is_valid ... ok
test invalid_manifests_are_rejected_with_a_key ... ok
test load_error_arrives_through_the_sink ... ok
test round_trip_through_worker_runs_on_worker_thread ... 1000 sequential round trips in 7.618084ms, 7.618µs each
test runaway_loop_stops_on_fuel_and_host_survives ... pandore_spin stopped by fuel after 3.996584ms
test unknown_event_is_logged_through_the_base_api ... ok
test unknown_optional_capability_is_a_warning ... ok
test result: ok. 8 passed; 0 failed
```

Shell start, log of `PandoreSpikeShell target/package/counter`:

```text
[spike] panel frame (645.5, 924.0, 179.0, 32.0) on Built-in Retina Display, notch: true
[spike] host callback ran on main thread: false
[spike] tree: {"type":"column","children":[{"type":"text","text":"Counter"},{"type":"text","text":"0"},{"type":"button","id":"increment","text":"Add one"}]}
```

System window list for the shell process (`CGWindowListCopyWindowInfo`, from a
throwaway script outside the repo): one window, layer 25, bounds x 645, y 0,
179 x 32, on screen, alpha 1. A screenshot of the area could not show it: the
menu bar is black there, like the panel.

Sizes, release build: addon module 26,287 bytes; host static library 26 MB
(an archive with unused code, not what ships); shell executable with the host
linked in 3.4 MB.

---

## Bridge and callback threading

- **Evidence.** `host/src/ffi.rs`, `host/include/pandore_host.h`,
  `shell-macos/Sources/PandoreSpikeShell/HostBridge.swift`. Tests
  `round_trip_through_worker_runs_on_worker_thread`,
  `guard_turns_a_panic_into_an_error_code`, `null_arguments_are_rejected`. Shell
  log line "host callback ran on main thread: false".
- **What was built.** A hand-written C ABI of three functions and one callback
  type. A worker thread owns the runtime. `send_event` queues and returns.
  The callback runs on the worker thread with borrowed bytes; Swift copies them
  and moves to the main thread with `DispatchQueue.main.async`. Every entry
  point catches panics. `pandore_host_free` joins the worker, so no callback
  runs after it. The Swift context is retained until then.
- **Proposed answer.** Plain C ABI for the core-to-shell boundary, with these
  rules: callbacks run on a core thread, never the main thread; data crosses as
  borrowed bytes copied by the receiver; no panic crosses; free joins. UniFFI
  and cbindgen stay out because they are MPL-2.0. swift-bridge was not tried.
- **Confidence.** Medium-high for the threading and memory rules (tested without
  UI, observed once with UI). Medium for the ABI style at real scale: three
  functions are easy by hand, a full core API may justify generated bindings.
- **Open.** How the real core API is shaped (one generic message channel, as
  here, or many functions). Async on the Swift side. Whether a generated binding
  under a compatible license is worth it later.

## Widget round trip

- **Evidence.** `host/src/tree.rs`, `addon-counter/src/lib.rs`,
  `NotchView.swift`. Tests `addon_loads_and_renders`,
  `round_trip_through_worker_runs_on_worker_thread`.
- **What was built.** The addon returns the whole tree as JSON on each render.
  The core resolves string keys and sends a tree of display text to the shell,
  which decodes it with Foundation and maps nodes to SwiftUI controls. A press
  is sent back by node identifier.
- **Numbers.** 1000 sequential round trips through the worker, without UI:
  between 7.6 and 10.5 microseconds each over three runs in this session. The cost with UI is logged per
  press by the shell, for the owner to read (manual check 6).
- **Proposed answer.** Whole tree each time is enough for small trees. Events
  are delivered one at a time, in order, on the worker thread that owns the
  addon. Diffing is not needed for the first addons.
- **Confidence.** High for the counter. Low for large or fast-changing trees
  (a terminal grid, a log), which were not tried.
- **Open.** Diff or whole tree for large trees, image sizes, animation, text
  input and focus (not built).

## WASM runtime

- **Evidence.** `host/src/runtime.rs`, `host/Cargo.toml`. Test
  `runaway_loop_stops_on_fuel_and_host_survives`.
- **What was built.** wasmi 2.0.3, plain module, hand-written ABI
  (`pandore_alloc`, `pandore_event`, `pandore_render`), base API import
  `pandore.log`. Fuel of 10 million per call. An infinite loop in the addon is
  stopped after about 4 ms in a release build, returns "too slow", and the same
  instance keeps working.
- **Found.** With wasmi's default features off, two are still needed:
  `validate` (it gates `Module::new`) and, in practice, a build optimized with
  `opt-level = 3`. With the workspace at `opt-level = "s"`, the fuel test
  overflowed the host thread's stack and aborted the process, with and without
  the `auto-dispatch` feature. The same test passed in a debug build, with a
  256 MB stack, and at `opt-level = 3`. wasmi's build script selects a dispatch
  based on tail calls for optimized builds; it looks like LLVM did not turn
  those calls into jumps at `"s"` here. Not investigated further.
- **Proposed answer.** wasmi with plain modules works for the spike's needs and
  keeps the dependency tree small. The runtime choice should stay open until the
  component model question is settled, but wasmi is a valid default.
- **Confidence.** Medium. The stack overflow is a real risk: a build setting
  turned an addon's infinite loop into a crash of the whole app.
- **Open.** Component model (wasmtime) versus plain modules, not compared. A
  guard against the stack issue (for example the documented
  `portable-dispatch` feature, or a CI test that runs the fuel test in the
  shipping profile). Memory limits per addon.

## Notch window behaviours and APIs

| Behaviour | APIs used | Status |
|---|---|---|
| Borderless, transparent, no shadow, non-activating panel | `NSPanel` with `.borderless` and `.nonactivatingPanel`, `canBecomeKey` and `canBecomeMain` false, `hidesOnDeactivate = false`, accessory activation policy | Window observed on screen. Non-activation unverified (check 2). |
| Placement on the notch | `NSScreen.safeAreaInsets`, `auxiliaryTopLeftArea`, `auxiliaryTopRightArea` | Verified: 179 x 32 at x 645.5, matching the insets. |
| Fallback without a notch | `NSScreen.visibleFrame` for the menu bar height | Unverified (checks 11, 12). |
| Level | `NSWindow.Level.statusBar` | Verified: layer 25. Effect on menus unverified. |
| Spaces, window cycling | `.canJoinAllSpaces`, `.stationary`, `.ignoresCycle` | Owner: Control + arrow passes, Cmd-Tab passes. Cmd-` not reported. |
| Full screen | `.fullScreenAuxiliary` | **Issue**, owner: with the trackpad swipe between full-screen apps and the desktop, the black shape stays on the desktop. Not seen with Control + arrow. No private API used. |
| Hover expand and collapse | `NSTrackingArea` (`.mouseEnteredAndExited`, `.activeAlways`, `.inVisibleRect`), `setFrame(_:display:animate:)`, then `NSEvent.mouseLocation` polled while open | Tracking areas alone failed (loop, stuck open). With the pointer check: pass (owner retest). |
| First click | `acceptsFirstMouse(for:)` on the hosting view | Unverified (check 6). |
| Display change | `NSApplication.didChangeScreenParametersNotification` | Unverified (checks 9 to 12). |

- **Proposed answer.** The basic window is reachable with documented APIs only.
  The hard cases (full screen, Mission Control, sleep and lock) were left out or
  only observed, so the question "documented APIs only" is not answered for
  them.
- **Owner's manual checks, 2026-11-25.** Hover is unreliable: open and close in
  a loop, or stuck open. A trackpad swipe between full-screen apps and the
  desktop leaves the black shape on the desktop; Control + arrow does not.
  Cmd-Tab and Ctrl-C pass. Checks 10 to 12 were not run. See
  [FIRST-SPIKE-MANUAL-CHECKS.md](FIRST-SPIKE-MANUAL-CHECKS.md).
- **Likely causes, not confirmed.** Hover: the window is resized under the
  pointer, which moves the tracking area during the animation and can report
  exit and enter in turn. This matches the reference notes' warning that
  tracking areas alone are not enough. Swipe residue: unknown.
- **Hover fix applied after the owner's checks, retest passed** (owner,
  2026-11-25: "hover works now", checks 3b to 5b). Only the
  "entered" event is used. Once open, the shell polls `NSEvent.mouseLocation`
  every 0.2 s and closes when the pointer is outside the expanded frame (with 1
  point of slack at the edges). The expanded frame contains the notch, so a
  close cannot leave the pointer inside the collapsed shape. The swipe residue
  was not touched. Proposed for the real shell: hover needs the pointer
  position as the source of truth, with tracking areas only as a trigger. It may come from `.stationary` or
  `.fullScreenAuxiliary` during the interactive Space transition, or from the
  shape staying where it is while the Space slides. Not investigated.
- **Confidence.** High for placement and level. Medium for hover: it works
  with the pointer check, after failing with tracking areas alone.
- **Open.** Everything in the reference notes' list of reasons to hide. Keyboard
  focus for text input (not built). Whether `setFrame(..., animate: true)`,
  which blocks the main thread during the animation, is acceptable.

## Build entry point

- **Evidence.** `spikes/first-spike/run.sh`, `Package.swift`, `module.modulemap`.
  Clean build above.
- **What was built.** A script: cargo for the addon (WASM) and the host (static
  library), then `swift build` with the library path passed through `-Xlinker`.
  SwiftPM finds the C header through a system library target. The shell's
  string resources are a SwiftPM resource bundle, produced next to the
  executable and found at run time from a plain executable (no `.app`).
- **Proposed answer.** For the spike, the script is enough. For Step 3 and 5 the
  question stays open: an `.app` bundle with signing will be needed, which points
  to an Xcode project or a packaging step, still driven by one command.
- **Confidence.** High that the pieces link and run together. Low as an answer
  for the real build.
- **Open.** `.app` bundle, signing, CI, universal binary (x86_64 not built).

## Dependency licenses

- **Evidence.** `cargo metadata --locked` on `spikes/first-spike/Cargo.lock`:
  34 locked packages, every one with an MIT-compatible license or license
  branch (MIT, Apache-2.0, Zlib, Unlicense OR MIT, and Unicode-3.0 together with
  MIT OR Apache-2.0 for unicode-ident). `cargo tree -e normal,build` lists the
  26 crates actually built besides the host, all in the plan's table.
- **Found.** The lock file also holds crates that are not built (wat, wast,
  wasm-encoder, leb128fmt, bumpalo, unicode-width, string-interner, hashbrown
  0.15, indexmap, equivalent, foldhash), because they are optional
  dependencies of wasmi. All have an MIT-compatible license. A check based on
  the lock file is stricter than one based on what is built.
- **Proposed answer.** Accepted licenses: MIT, Apache-2.0, Apache-2.0 WITH
  LLVM-exception, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0, and any
  expression with at least one accepted branch. MPL, LGPL and GPL are refused
  unless the owner decides otherwise per crate. Check every package in the lock
  file, from `cargo metadata`. A tool that enforces it in CI is still open.
- **Confidence.** High for the spike's set.
- **Open.** The enforcing tool, Swift dependencies (none here), and whether
  Apache-2.0 WITH LLVM-exception is accepted (it was not needed).

---

## Spec gaps (proposed changes, not applied)

To [../specs/MANIFEST.md](../specs/MANIFEST.md):

1. **Node identifier.** Section 5 says events return "by node identifier" but
   defines no field. Proposed: an `id` attribute, set by the addon, required on
   every node that sends events, unique in the tree.
2. **String key versus runtime text.** Section 5 says a visible string is either
   a key or runtime text, without saying how a node marks which. The spike used
   two attributes, `key` and `value`, exactly one present. Proposed as is.
3. **Who resolves addon strings.** Not stated. The spike resolves them in the
   core and sends display text to the shell. Proposed: the core resolves, so
   every shell gets the same lookup order.
4. **Addon locale resource format.** `localization.resources` is a directory,
   with no file format. The spike used one flat TOML file per locale,
   `<locale>.toml`. Proposed as a starting point.
5. **Event shape and encoding.** Not defined. The spike used `node` and `kind`,
   JSON. Proposed: write the event shape in section 5, and leave the encoding to
   the runtime interface.
6. **Event delivery.** Section 5 asks on which thread events reach the addon.
   Proposed answer: one at a time, in order, on the thread that owns the addon
   instance, never on a shell thread.
7. **Runaway limit.** Section 7 leaves the mechanism to the spike. Proposed: a
   fuel budget per call into the addon; running out counts as a failure for the
   crash guard. The value is a host setting, not part of the spec.
8. **`api` upper bound.** "An upper bound below the next major version" does not
   say which major. The spike reads it as: the range must not match the next
   major after the lowest major it names. Proposed wording to that effect.
9. **Unknown fields error.** The spike reports unknown fields as a syntax error
   with no field name for the user. Proposed: a distinct host string key for
   "unknown field", so typos are clear.
10. **Errors shown to the user.** Not defined how an addon trap, an out-of-fuel
    stop or a bad tree is shown. The spike shows a host string in place of the
    addon UI. Proposed: say so in section 5 or 7.
11. **Package assembly.** The spike builds the module outside the package and
    copies it in. The spec's package section could say a package is the
    assembled result, not the source tree.

Still not validated, unchanged: section 3 OS-level permissions, streamed HTTP,
`media.*` on macOS, keyboard focus for `text-input`, image limits, quarantine
thresholds.

## Risks that showed up

- **A build setting turned an addon loop into an app crash** (see WASM runtime).
  Any profile change can bring it back silently. Needs a test in the shipping
  profile.
- **Space transitions by trackpad swipe** leave the shape on the desktop (owner's
  check). Cause unknown.
- **Full screen and the other reasons to hide** were not reached. Whether
  documented APIs are enough is still the main macOS risk.
- **Hover by resizing the window** failed with tracking areas alone (loop,
  stuck open). It works with a pointer position check (retest passed), but it
  still blocks the main thread during the animation. The reference notes' approach (a fixed large window, animated
  shape) needs click-through handling, also not tried.
- **wasmi 2.0.3 was one day old** when pinned. Patch releases may follow.
- **Ctrl-C** ends the shell without `applicationWillTerminate`, so the worker is
  not joined. Harmless here, wrong for a real app.
- Nothing found needed an undocumented API so far, but the items most likely to
  need one were out of scope.

## Keep or discard the spike code

Recommended: **discard**, once the owner has run the manual checks and these
findings are reviewed. Reasons:

- The shape the core needs (manifest model, event bus, storage, permissions) is
  not in the spike, and the spike's modules would bend the core toward its
  shortcuts: exact byte match of events in the addon, partial SPDX and scope
  checks, BCP 47 shape check only.
- The parts worth keeping are small and are described here: the C ABI rules,
  the manifest validation cases (as test cases to rewrite), and the wasmi
  feature and profile settings.
- Until Step 3 starts, the folder can stay as a runnable reference. Deleting
  `spikes/first-spike/` removes it entirely.

## Proposed edits to DECISIONS.md

For the owner to validate one by one. None is applied.

1. **Rust to Swift bridge.** Move to Decided: "Plain C ABI between the core and
   the macOS shell. Callbacks run on a core thread, never the main thread; the
   shell moves to the main thread. Data crosses as borrowed bytes that the
   receiver copies. No panic crosses the boundary. Freeing the host joins its
   threads." Remove the open question, or keep only "async on the Swift side"
   and "generated bindings later".
2. **WASM runtime and module format.** Keep open, narrowed: "wasmi with plain
   modules works (first spike). Open: component model versus plain modules, and
   with it wasmtime versus wasmi."
3. **Dependency licenses.** Move to Decided: the accepted list and the lock file
   check proposed above. Keep open: the enforcing tool.
4. **Build entry point.** Keep open, add: "A script over cargo and SwiftPM works
   for development. An `.app` bundle with signing is still needed."
5. **Widget vocabulary.** Keep open, narrowed: whole tree per render and events
   by node `id` are enough for small trees (first spike).
6. **First spike.** Remove the open question once the owner has reviewed the
   findings and decided to keep or discard the code. Record the decision.
7. **Other documents.** Add [specs/MANIFEST.md](../specs/MANIFEST.md) to the
   list, and update "Kept from the earlier design": the details are now written
   in the specification.

Also outside DECISIONS.md, for the owner: Step 1 in ROADMAP.md and the README
still say "awaiting review", while the owner said in this session that the
specification is reviewed.
