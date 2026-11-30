# macOS shell: findings of Step 5

> Working file of Step 5, kept as history. Decisions:
> [DECISIONS.md](../DECISIONS.md). Step status: [ROADMAP.md](../ROADMAP.md).

What building the macOS shell showed. Everything here is a proposal. Nothing
in [../DECISIONS.md](../DECISIONS.md) or [../specs/MANIFEST.md](../specs/MANIFEST.md)
was changed by this step.

Plan: [SHELL-PLAN.md](SHELL-PLAN.md), validated by the owner on 2026-11-26
with every choice S1 to S16 and the core changes C0 to C2. Questions:
[OPEN-QUESTIONS-STEP5.md](OPEN-QUESTIONS-STEP5.md). Manual checks:
[SHELL-MANUAL-CHECKS.md](SHELL-MANUAL-CHECKS.md).

## Environment and evidence

Run on 2026-11-26: macOS 27.0.1 (26A434), arm64, Apple M5, one display (the
built-in Liquid Retina, with a notch), no external display. Swift 6.4.2, Xcode
27.2 (27B52), rustc and cargo 1.97.1. Nothing was installed.

Clean build (after `cargo clean`, and removing `addons/target`,
`shells/macos/.build` and `shells/macos/build`):

```text
$ shells/macos/build.sh build                                     (exit 0)
== core bridge (static library)
    Finished `release` profile [optimized] target(s) in 8.66s
== addons (wasm32-unknown-unknown)
    Finished `release` profile [optimized] target(s) in 3.17s
== shell (SwiftPM)
Build complete! (6,85 sec)
== bundle
built /Users/.../shells/macos/build/Pandore.app
```

No compiler warning in that build.

```text
$ cargo test --locked                                             (exit 0)
pandore_core unit tests            ok. 62 passed; 0 failed
pandore-core tests/core.rs         ok. 13 passed; 0 failed
pandore-core reference_addons.rs   ok. 1 passed; 0 failed
pandore-ffi tests/ffi.rs           ok. 6 passed; 0 failed; 1 ignored (fixture writer)
pandore-testshell capabilities.rs  ok. 7 passed; 0 failed
pandore-testshell failures.rs      ok. 9 passed; 0 failed
pandore-testshell reference_addons ok. 11 passed; 0 failed
pandore_wasm unit tests            ok. 1 passed; 0 failed
pandore-wasm tests/wasm.rs         ok. 9 passed; 0 failed

$ cargo test --locked --release                                   (exit 0)
same suites, all ok

$ cargo fmt --all --check                                         (exit 0)
$ cargo clippy --locked --workspace --all-targets -- -D warnings  (exit 0)
In addons/: cargo fmt --all --check (exit 0), cargo clippy ... -D warnings (exit 0)

$ shells/macos/build.sh test                                      (exit 0)
== core bridge tests
test result: ok. 6 passed; 0 failed; 1 ignored
== shell tests
Executed 20 tests, with 0 failures (0 unexpected)
== localization
localization ok: 159 keys, en and fr, no literal visible text
```

The localization check was also run once with a file containing
`Text("Hello")`: it failed and named the line, then passed once the file was
removed.

## What was built

- `crates/pandore-ffi` (C0): the C ABI, `include/pandore.h`. One JSON message
  channel each way, service callbacks, HTTP sink functions, a panic guard on
  every entry point. It starts the core with the WASM runtime and the default
  settings.
- Core changes C1 and C2: `Deserialize` on `ShellInput` and its parts, and
  `package` in `AddonSummary`. Then C3, asked for by the owner on 2026-11-26
  (see "The `header` node"): a new widget node.
- `shells/macos`: a SwiftPM package with three targets and a test target, and
  `build.sh build|run|test`.
  - `PandoreShellCore`: message decoding and input encoding, the `Node` tree,
    `AppModel`, notch geometry, the open and close state machine, host string
    lookup.
  - `PandoreShell`: the bridge, services, the notch panel and controller, the
    tree renderer, the addon list, the confirmation window, the status item
    (removed later, see "Owner feedback").
  - `Resources/Localizable.xcstrings`: 159 keys, en and fr, compiled into the
    app by `xcstringstool`. `Info.plist`. App and status icons are made from
    `docs/assets/brand` at build time.
  - `scripts/check-l10n.swift`: the completeness and literal-text check.
  - Fixtures for the Swift tests, written by the ignored test
    `write_shell_fixtures` in `pandore-ffi`.

### Departures from the plan

- **Localization**: compiled with `xcrun xcstringstool compile` into the
  bundle's `.lproj` folders instead of SwiftPM resources, so the app reads
  them from `Bundle.main`. The completeness check is a Swift script, not a
  shell script, so it needs only the Swift toolchain.
- **`system.metrics`** is provided since 2026-11-30, after the owner accepted
  `mach_host_self` (see "Unreachable with documented APIs"). It uses
  `host_statistics` for CPU ticks instead of `host_processor_info`: one
  aggregate over every core, nothing to deallocate. The metrics addon reads
  "partial" on macOS (no `power.battery`).
- **Clipboard writes are queued** to the main thread and reported as done
  without waiting, because AppKit does not document `NSPasteboard` off the main
  thread and waiting there could deadlock shutdown. A failed write is not
  reported to the addon (marked as a shortcut in the code).
- **Signals and terminate**: the terminate request from Ctrl-C is started from
  a run loop block, not a main-queue block, and the shutdown reply is posted to
  the run loop in the modal panel mode. Started from a main-queue block, the
  first build stopped forever in `terminate:` (seen with `sample`).
- **HTTP redirects** are refused with the delegate; the addon then receives
  the 3xx response itself and the request ends normally.

## Owner feedback, 2026-11-26, and what changed

After a first try on the notch Mac, the owner asked for:

1. **Opening animation**: it looked like the panel opened from the left, and
   not like the closing animation played backwards. Two causes, both fixed:
   the window grew and the shape started to animate in the same SwiftUI pass,
   so the change of window coordinates was animated and the shape's centre
   slid in from the left; and the content was only built and measured after
   opening, then reflowed while the shape grew. The animation now starts one
   run loop turn after the window has been drawn at its open size, and the
   content stays laid out at its open size even when closed, so the shape
   only reveals it. Six screenshots taken during an opening show the shape's
   centre at x 735, on the notch, in every frame where it is visible.
2. **Height follows the content**: the panel measures what it shows and is as
   tall as that, between a minimum and the old maximum (400 points, or half
   the screen); past that the content scrolls. The minimum leaves as much
   room under the second left circle as there is between the top of the
   screen and the first circle: 152 points on the notch Mac. Width is now
   480 points.
3. **Deleting a note made Notes vanish and come back**: the panel gave the
   keyboard back by ordering its window out and in again as soon as the tree
   lost its text field. It now keeps the keyboard while open and gives it
   back only after the close animation.
4. **No menu bar item**: removed, with its menu.
5. **Circles around the open panel**: three on the left, three on the right,
   three below, drawn only when assigned to a running module. The top left
   circle opens the settings window; the middle left circle shows the list of
   running modules in the panel. The seven other circles are
   assigned to modules in the settings window, stored in the app's user
   defaults (`circleSlots`), a shell preference, not core state. The settings
   window also holds the addon list with badges, Import and Quit.

The circle layout comes from the owner's description of the result wanted,
not from upstream code, which was not read. On 2026-11-30 the owner asked for
three circles per side, starting at the top of the screen, after the visual
notes in [../reference/vorssaint-visual-notes.md](../reference/vorssaint-visual-notes.md).

Consequence to decide: without the menu bar item, there is no way to open
the panel with the keyboard alone or with VoiceOver, which the Step 5
accessibility baseline requires (S7 used the menu for it). Options: a
keyboard shortcut (a global one needs the accessibility permission), a
setting to bring the menu bar item back, or accept the gap for now.

Seen by the agent after the change, with synthetic pointer moves to the notch
(the first hover check by the agent) and System Events clicks:

| Behaviour | Result |
|---|---|
| Hover opens the panel | window 560 x 152 at x 455 (shape 480 wide, minimum height), circles shown |
| Height follows content | before the minimum was raised: 112 with no note, 216 with a note and its text area, 112 again after Delete |
| No flash on Delete | window list polled every 20 ms during the Delete: on screen at every sample |
| List circle | the panel shows "Addons" and the running modules; picking one shows it |
| Settings circle | "Pandore Settings" window with the five circle pickers, the addon list, Import and Quit |
| Assigned circles | with Notes on "right, top" and "below, left": one circle top right, one centred below; empty slots not drawn |

The Delete check clicked through accessibility, which does not make the
panel key, so it does not prove the keyboard case the owner hit (manual check
15b). An extra Pandore window at the status bar level, 280 x 168 at the
bottom left of the screen, showed in the window list after a text area was
shown; it is created by AppKit, not by the shell, and was not investigated.

## The `header` node (C3)

The owner noticed that the open panel's top band, beside the camera housing,
was empty, and chose to let addons say what goes there, explicitly, over a
shell rule that would guess it. The owner also plans a "barely open" mode
(cover art and a visualizer on either side of the notch while music plays),
which this node is shaped for.

- Vocabulary: `{"type":"header","leading":[...],"trailing":[...]}`. Both lists
  are optional. At most one header, and only as a direct child of a root
  `column`; anywhere else the tree is refused with
  `tree.error.header-misplaced`. Its children follow the usual rules (ids,
  limits, keys).
- Core: `Node::Header` and `ShellNode::Header` in `tree.rs`, the placement
  rule, `has_id` through it, test
  `a_header_is_allowed_once_at_the_top_of_the_root_column`. The test shell
  renders it.
- Addons: helper `header(leading, trailing)`. Notes and AI chat put their
  title on the left and their first button on the right; metrics its title on
  the left. The two reference snapshots changed accordingly.
- macOS shell: the header is taken out of the tree and shown in the top band,
  leading nodes left of the camera housing, trailing nodes right of it, one
  line each and cut when longer than the space (about 134 points per side on
  the notch Mac). The rest of the tree starts under the band. Seen by the
  agent: "Notes" left of the notch, "New" right of it.

Applied on the owner's request (2026-11-26): the `header` row and its two
lines in spec section 5, and a "Widget tree" bullet in DECISIONS.md.

## What was verified, and how

| Behaviour | How | Result |
|---|---|---|
| Build, tests, lints, localization | commands above | pass |
| The core starts, bundled addons listed | `[pandore]` log | `addons: org.pandore.metrics=validated org.pandore.notes=validated` |
| Panel on the notch | log, system window list | 179 x 32 at x 645, layer 25, on screen (also closed frame 645.5, 924, 179, 32 in AppKit coordinates) |
| Status item menu (removed since, see above) | System Events | items "Open Panel", "Addons…", "Import Addon…", "Quit Pandore" |
| Addon list and badges | screenshot | rows and badges as in manual check 4 |
| Confirmation window | System Events click on Enable, screenshot | content as in manual check 6 |
| Install through the window | System Events click on Install | log `notes=awaiting-confirmation`, `starting`, `running` |
| Open from the menu | System Events, window list, screenshot | 560 x 400 at x 455, notes tree rendered |
| A press is routed | System Events click on "New", screenshot | the addon's new tree (note button, text area, Delete) |
| A change is routed | text set through accessibility on the text area | the note button shows the first line |
| Close from the menu | window list | back to 179 x 32 |
| Quit from the menu, and Ctrl-C | log | `[pandore] core stopped`, process gone |
| State survives a restart | relaunch, log | `notes=disabled`, `starting`, `running` |

Not verified: everything that needs a pointer or a keyboard in front of the
screen (hover, typing, Escape, click elsewhere, focus giving back), VoiceOver
speech, reduce motion, any external display, Spaces, full screen, sleep,
lock, user switching. They are in the manual checklist. The computer-use tool
could not target the app (an accessory app outside the application index),
so the agent used System Events and `screencapture` only.

## Unreachable with documented APIs

1. **`system.metrics`**: CPU and memory statistics come from
   `host_processor_info` and `host_statistics64`, which have Apple
   documentation pages in the Kernel framework. Both need a host port from
   `mach_host_self`, which has no Apple documentation page (it is declared in
   the SDK's `mach/mach_init.h`). The item was stopped as the rules require,
   then on 2026-11-30 the owner accepted `mach_host_self` as documented by the
   SDK header and the Kernel pages that take its result. Now provided.
2. **Screen lock and screen saver**: no notification is documented (the
   NSWorkspace list has none). The panel does nothing; the system lock screen
   is expected to cover it (manual check 34).
3. **Mission Control**: no notification is documented. Observation only
   (manual check 32).
4. **Keyboard focus without activation**: Apple documents that a
   non-activating panel "does not activate the owning app" and that
   `canBecomeKey` controls key status, but not that the two combine. The
   shell relies on that combination (S6). Unverified until manual checks 14
   to 16.

## Core and vocabulary problems the shell showed (proposed, not applied)

1. **Metrics kinds are all or nothing.** A shell that can read CPU but not
   disk must still claim or refuse the whole capability. Proposed: the
   provided set or the service reports kinds, and a missing kind becomes a
   badge reason.
2. **Badge reason parameters are raw values.** `os` is `macos`, `arch` is
   `arm64`, `capabilities` is a joined list of names. The shell shows them as
   they are. Proposed: keys for OS names, or a list parameter type.
3. **A failure reason loses its parameters.** `addon.failure.bad-tree` carries
   the tree error key as `reason`, without the tree error's own `limit` or
   `id`. The shell shows "{limit}" unreplaced. Proposed: nest the message, or
   flatten its parameters into the failure.
4. **No preferred size** in the tree (W7): the panel size is fixed per screen.
5. **No alt text for `image`**: the shell labels it with the addon name.
6. **Optional grants are not in `AddonSummary`**, so the addon list cannot
   show the toggles the spec asks for. Proposed: add the optional entries and
   their grant state.
7. **No `power.battery` host call or service**, so no shell can provide it.
8. **Two developer logs**: the core writes to standard error, the shell to the
   unified log and standard error. A log sink in `Platform` (CORE-FINDINGS gap
   17) is still the cleaner route; not needed while `build.sh run` is the way
   to run.
9. **Spec section 3 "OS-level permissions"**: on macOS none of the provided
   capabilities triggers a system privacy prompt. The keychain may ask for
   access after a rebuild (ad hoc signature), unverified.

## Bridge and threading lessons

- The decided rules held: every message arrived on a core thread and was moved
  to the main actor by the shell (`messages_arrive_as_json_on_a_core_thread`);
  free joined, no callback after (`no_callback_runs_after_free`).
- A generic JSON channel was enough for the whole shell: one start, one send,
  one free, plus service callbacks. Decoding and encoding are about 200 lines of Swift.
- Two deadlock traps found, both from blocking the main thread or the main
  queue: `pandore_free` must run off the main thread when a service could
  wait for it, and `terminate:` must not start inside a main-queue block when
  the reply comes back through the main queue.
- Swift 6 strict concurrency accepted the bridge with one `@unchecked
  Sendable` class (the handle is written once on the main actor) and C
  callbacks that only copy bytes and hop.
- A shell-supplied `os` and `arch` in the config keeps `pandore-ffi` free of
  platform conditionals.

## Proposed DECISIONS.md edits, one by one

Status, 2026-11-29: edits 1, 2, 3, 5 and 6 are recorded in DECISIONS.md ("macOS
shell from Step 5"). Edit 4 stays open until manual checks 14 to 16 pass, and
edit 7 is an open question ("`system.metrics` on macOS"). Edit 8: the palette
and the event list are in DECISIONS.md, alt text is an open point. Edit 9 waits
on the manual checks.

1. **Build entry point for the macOS shell** (from "Build entry point for the
   shells", open): "SwiftPM package in `shells/macos`, driven by
   `shells/macos/build.sh build|run|test`, which builds the `pandore-ffi`
   static library and the addons with cargo, builds the shell with SwiftPM,
   assembles `Pandore.app` and signs it ad hoc. Arm64 only." Keep open: CI,
   universal binary, distribution signing.
2. **Identity**: bundle identifier `io.github.d1oscur3s.pandore`, ad hoc
   signing for development, no entitlements, no sandbox, macOS 14 minimum.
3. **Bridge shape**: the C ABI of `crates/pandore-ffi/include/pandore.h`, one
   JSON channel each way, services as optional callbacks.
4. **Keyboard focus for `text-input`** (from "Widget vocabulary", open), after
   manual checks 14 to 16 pass: S6 as written.
5. **Widget tree in the macOS shell**: whole tree, SwiftUI identity by node
   `id`, the focused field is not overwritten by a new tree.
6. **HTTP redirects (W14)**: the transport refuses redirects.
7. **`system.metrics` on macOS**: the owner's choice among the three options
   above.
8. **Spec section 5**: write the four tree limits, the color palette and the
   event list (already proposed in Step 4), plus "an image has no alt text
   yet". The `header` node is already written (above).
9. **`data/platforms.toml`** gets a macOS entry once the manual checks pass:
   `api = "0.1.0"`, `capabilities = ["storage.kv", "ui.text-input",
   "clipboard.write", "storage.secret", "net.http"]`.

## What Step 6 (native tier) needs from the shell

- A place in the panel for a native addon's view: the shell owns the window,
  so a native contract must say whether it hands out an `NSView` or draws
  into a surface. `NotchRootView` shows one addon at a time, which a native
  view can slot into.
- The confirmation window already shows the native warning and requires the
  extra checkbox; the core installs native addons disabled.
- Loading code signed by someone else into an ad hoc signed app is unverified;
  hardened runtime and library validation will matter once distribution
  signing exists.
- The crash guard sees only what the core sees. A native addon in-process
  that crashes takes the shell down; the marker is then the only trace.
- Services are C callbacks into the shell. A native addon could call the same
  services directly, or the OS: that is the enforcement gap the spec already
  names.

## Risks

- Hover, focus and every reason to hide are unverified by a person. They were
  the main risk of the roadmap and they still are.
- `NSApp.currentSystemPresentationOptions` is documented as "from the active
  app"; whether it reports another app's full screen is unverified (S11).
- The Swift tests decode fixtures written by an ignored Rust test. If the core
  messages change and nobody reruns it, the fixtures go stale silently.
- The keychain may prompt on each rebuild while signing is ad hoc.
