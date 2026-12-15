# Decisions

What is decided about Pandore, and what is still open. This file is the source of
truth for the project's direction. It holds current information only, not a
history: git keeps the history.

## How this file is maintained

- Anything here that is valid today stays. Anything that is no longer valid is
  deleted, not marked.
- If a request, a document or a piece of work contradicts something written here,
  the agent working on it does not pick a side. It points out the conflict to the
  user.
- If the user confirms the change, the old information is deleted and the new one
  is written, in the same change.
- Do not invent decisions. What is not decided goes under "Open questions" with the
  options considered.
- The plans, open questions and findings of Steps 2 to 6 were deleted on
  2026-11-30. They hold the evidence behind the entries below (commands,
  outputs, machines) and explain the question ids that code comments still
  use (Q for Step 3, W for Step 4, S and C for Step 5, N, NC and NS for
  Step 6). Read them in git: `git show 11ab0e1:docs/<folder>/<file>.md`,
  folders `spikes`, `core`, `wasm`, `shell`, `native`.

Other documents:

- [ARCHITECTURE.md](ARCHITECTURE.md): architecture as it exists.
- [ROADMAP.md](ROADMAP.md): proposed order of work, and step status.
- [specs/MANIFEST.md](specs/MANIFEST.md): addon specification (manifest,
  capabilities, badges, widget vocabulary, import flow, crash guard).
- [specs/ADDON-ABI.md](specs/ADDON-ABI.md): how addons of both tiers talk to
  the host.
- [specs/SOURCES.md](specs/SOURCES.md): addon sources, the index format and
  the store install pipeline.
- [design/IDENTITY.md](design/IDENTITY.md): the visual identity every shell
  follows.
- [PORTING.md](PORTING.md): what Linux and Windows shells must build.
- [DEPENDENCIES.md](DEPENDENCIES.md): every dependency and its license.
- [reference/vorssaint-notch.md](reference/vorssaint-notch.md): reference notes on
  how another project handles the notch.
- [reference/vorssaint-visual-notes.md](reference/vorssaint-visual-notes.md):
  visual notes on how that project's notch and settings look.

---

## Decided

Stated by the project owner on 2026-11-25, unless an entry gives another date.

### Project and license

- Pandore is an independent project, not a fork. No upstream code is reused.
- License: MIT. All GPL-3.0 material, GPL notices and fork-related obligations are
  removed, because no upstream code remains. The copyright holder is D1OSCUR3S.
- Pandore started as a fork of vorssaint-utils (GPL-3.0-or-later). That project is
  kept in two places only, as prose descriptions in our own words:
  [reference/vorssaint-notch.md](reference/vorssaint-notch.md) for how it handles
  the notch, and [reference/vorssaint-visual-notes.md](reference/vorssaint-visual-notes.md)
  for how its notch and settings look. No code and no verbatim text. A pointer to its
  URL is allowed.
- Pandore uses its own branding only: no upstream name, logo, icon, bundle
  identifier, signing identity or update feed.
- Clean-room policy: upstream code is never pasted into this repository or into
  prompts. Implementation starts from Apple documentation and the reference notes.
  Any exception is written here first.
- Reading upstream source, decided by the owner on 2026-12-01: the agent may
  read the vorssaint-utils source code (GPL-3.0-or-later) to understand how a
  feature works. Nothing is taken from it: no code, constant set, view
  structure, name or string. What is learned is written in prose in the
  reference notes, and Pandore code is written from those notes and Apple
  documentation. A private API found this way still needs its own exception
  here before Pandore uses it.
- Exception, decided by the owner on 2026-11-29: the Music reference native
  addon (`addons-native/music`) may read the system Now Playing through the
  private framework MediaRemote, loaded by Apple's `/usr/bin/perl` (a process
  macOS still answers), as a fallback when neither the Music app nor Spotify
  has something to show. Through the same route it may send play or pause,
  next and previous to that player, only when `media.control` is granted
  (extended by the owner on 2026-11-29). The code is
  written for Pandore, nothing is taken from another project. The core and the
  shells stay on documented APIs, except the notch overlay Space below. It
  reads what any app plays, and Apple can
  close the route in any update. The route borrows the access of an
  Apple-signed tool, which weakens a macOS restriction; the owner accepted that
  cost (evidence in git: NATIVE-FINDINGS.md of Step 6).
- Exception, decided by the owner on 2026-12-01: a native addon that replaces
  the system volume and brightness popup may read and set the built-in display
  brightness through the private framework DisplayServices, loaded at runtime,
  so that it can take the brightness keys from macOS. It stops handling those
  keys where the framework or its symbols are missing, and leaves them to the
  system. The code is written for Pandore, nothing is taken from another
  project. The core and the shells stay on documented APIs, except the
  notch overlay Space below. Apple can remove
  or change the framework in any update. The keyboard light (CoreBrightness)
  is not covered.
- Exception, decided by the owner on 2026-12-03: the macOS shell may place the
  notch panel in its own overlay Space through the private framework SkyLight,
  loaded at runtime, so the notch stays fixed on screen while the user swipes
  between Spaces and full-screen apps. With documented APIs only, the panel
  leaves with the old Space and comes back with the new one. Where the
  framework or its symbols are missing, the panel keeps the documented
  behaviour. This is the only private API in the shell. The code is written
  for Pandore, nothing is taken from another project. Apple can remove or
  change the framework in any update.
- Exception, decided by the owner on 2026-11-29 and extended to the settings
  window on 2026-11-30: to redo the look of the Pandore notch and of its
  settings window, the agent may observe how the vorssaint-utils notch looks and
  behaves, from public screenshots, README images, release media and the
  running app. Extended by the owner on 2026-12-01 to the volume and
  brightness HUD: from the running app, the agent may observe whether the
  system popup still shows, which permissions the app asks for, and how its HUD
  looks and moves. It does not read the contents of the app bundle. What it
  sees is written in prose in
  [reference/vorssaint-visual-notes.md](reference/vorssaint-visual-notes.md),
  with approximate measurements taken by eye. The licensing constraint is
  unchanged: no code, constant set, view structure, name, asset or string is
  taken.

### Visual identity

Decided by the owner on 2026-11-30.

- [design/IDENTITY.md](design/IDENTITY.md) is the visual identity of Pandore:
  brand files and colors, notch geometry, colors on the notch surface, shapes,
  type, named icons, motion, and the structure of the settings and
  confirmation windows. Every shell follows it, so Pandore looks the same on
  macOS, Linux and Windows.
- Its values were taken from the macOS shell of 2026-11-30, which stays the
  reference implementation. A change to a value is made in IDENTITY.md and in
  the macOS shell in the same change.
- The open notch surface is identical on every OS. The closed state is not:
  on Microsoft Windows it is a shadow ("Windows shell" below). The settings
  and confirmation windows use each OS's native controls and fonts, with the
  structure IDENTITY.md gives.
- Colors come from the D1OSCUR3S palette everywhere (owner, 2026-12-01).
  Backgrounds are pure black `#000000`, on the notch and in the windows. No
  shell uses the OS accent color or the OS system colors, except the notch on
  Microsoft Windows ("Windows shell" below). Pandore's accent is Aegean blue
  `#1E4A5F`. The settings and confirmation windows are always dark, whatever
  the OS appearance.

### Technology

- Core logic is written in Rust: addon host, manifest, event bus, storage,
  permissions, lifecycle and crash guard.
- Rendering is native per OS. The macOS shell is written in Swift. The Windows
  shell is Win32 with Direct2D and DirectWrite, written in Rust ("Windows
  shell" below). The Linux shell is not chosen yet.
- Cargo is required. The earlier constraint "Xcode Command Line Tools only, no
  external dependencies" no longer holds.

### Windows shell

Decided by the owner on 2026-12-15, after a spike on Windows 11 (x86_64,
2880 x 1800 at 200 %). The spike code is not in the repository.

- Toolkit: Win32 with Direct2D and DirectWrite, in Rust. The panel is one
  layered window (`WS_EX_LAYERED`, `WS_EX_TOPMOST`, `WS_EX_NOACTIVATE`,
  `WS_EX_TOOLWINDOW`) drawn into a bitmap with per-pixel alpha and shown with
  `UpdateLayeredWindow`. No private API.
- Closed state: a shadow, not the black shape
  ([design/IDENTITY.md](design/IDENTITY.md) section 9). On a PC the camera
  sits in the bezel, so a black block has nothing to merge with.
- A floating island that reserves a band at the top of the screen (an app bar)
  was tried and rejected by the owner: the band shrinks every maximized
  window over the full screen width, 80 px at 192 DPI as measured. The shadow
  reserves nothing.
- The shadow takes no clicks, except on the icons of shown wings. A click on
  a wing opens the page of its addon and does not reach the app below.
- The panel opens only when the pointer rests in a thin strip at the top
  edge, and a click in that strip goes to the app below, so tabs and title
  bars stay usable.
- The notch passes for a part of Windows (owner, 2026-12-15, after trying
  inverse colors that follow the background). It takes the app theme, the
  accent color, the UI font and the "Transparency effects" setting from the
  OS. The shadow is in the accent color. The open panel is the grey of a
  Windows flyout (dark `#2D2E30`, light `#ECECEE`) with a 1 px stroke, its
  text in the system message font and the Windows 11 text colors. This
  replaces the rule that shells use no OS color, for the Windows notch only.
  Values and measures: [design/IDENTITY.md](design/IDENTITY.md) section 9.
- Transparency effects on: the tint is at 88 % over a blurred copy of the
  desktop under the panel, taken once as it opens, without Pandore's own
  window. Off: solid, nothing copied. Documented APIs only, so this is not the
  system Acrylic.
- No halo, soft rim or shadow around the open panel (owner, 2026-12-15, after
  trying a feathered rim): the 1 px stroke is its only edge.
- The shell links the core as a Rust crate: it depends on `pandore-core` and
  implements `Platform`, so it receives `ShellMessage` values and sends
  `ShellInput` values without JSON and without the C ABI of `pandore-ffi`
  (owner, 2026-12-15, to use as few resources as possible). The rules of the
  bridge about threads still hold: `deliver` runs on the core thread and the
  shell hops to its UI thread, and `Core` is dropped off the UI thread.
- Resource rule for the Windows shell: nothing runs while nothing changes. No
  timer at rest, frames only while the shape moves (the spring is solved in
  closed form, so a frame costs a few operations), no polling of the screen.
- Layout (the owner asked the agent to choose, 2026-12-15; to review): the
  shell is a member of the root Cargo workspace, `shells/windows`, with one
  `Cargo.lock` and the pinned versions of the core. Its logic outside Win32 is
  plain Rust that tests on every OS; Win32 code is under `cfg(windows)`. The
  macOS shell stays Swift and uses `pandore-ffi`. When the Linux shell needs
  the same logic (panel state, hover rules, widget tree model), it moves to a
  shared crate then, not before.
- Binding crate: `windows` and `windows-numerics`, both `=0.101.0` (MIT OR
  Apache-2.0), validated by the owner on 2026-12-15. They are listed in
  [DEPENDENCIES.md](DEPENDENCIES.md) with the change that first uses them.
- What the spike showed (PORTING.md section 3.6): the window shows on every
  virtual desktop and over a full-screen browser or video without any
  workaround, takes no focus, and takes the keyboard after a click in the
  panel; `WH_MOUSE_LL` reports a click elsewhere.

### Addons

- Two tiers: portable WASM addons, and complex native addons per OS.
- The host shows a compatibility badge per OS next to each addon.
- Both tiers use one manifest, one capability list and one permission model.
- Official addons have no back door: they use the same manifest, capabilities and
  permissions as any other addon. The one difference: a bundled addon asks for
  no confirmation (below).
- The confirmation before an imported addon is installed shows a stronger warning
  for native addons.
- Permissions: an addon asks for its capabilities, and confirming it grants all
  of them, required and optional together. No per-capability toggle, at
  confirmation or later; disabling or uninstalling is the way to withdraw them.
  `capabilities.optional` only means the addon works where the platform does
  not provide it. A package that declares a capability its stored grants lack
  is confirmed again before it starts. Decided by the owner on 2026-11-30.
- Addon settings: a manifest declares `[[settings]]` (`toggle`, `choice`,
  `number`, `text`, `font`), each with a required default (specs/MANIFEST.md
  section 2). A `font` setting is drawn as a menu of the monospaced font
  families installed, after the shell's own font (an empty value); added by
  the owner on 2026-12-03. The core checks and stores the values per addon, and sends them to the
  addon in a `settings` event after `start` and after each change. The shell
  draws them on the addon's page in the settings window. Decided by the owner
  on 2026-11-30.
- Every manifest declares a `description` (a localized string key). The shell
  shows it under a "Description" title on the addon's page, and marked as
  declared by the author in the confirmation window. Decided by the owner on 2026-11-30.
- Reference addons to test the specification against: notes and metrics
  (WASM), terminal and music (native). All four exist. The AI chat addon was
  removed by the owner on 2026-12-01; `net.http` and `storage.secret` stay in
  the specification and are exercised by the test probe only.

### Kept from the earlier design

These ideas are still valid. Their details are written in
[specs/MANIFEST.md](specs/MANIFEST.md).

- A manifest declaring identity, version, compatibility, capabilities and
  permissions.
- A set of capabilities offered by the host. An addon gets only what it declared.
- A crash guard based on per-addon markers.
- An explicit user confirmation, showing source and permissions, before an imported
  addon is installed.
- A semver-versioned public API that only grows within a major version.
- One loading path for bundled and external addons.

### Addon specification

- [specs/MANIFEST.md](specs/MANIFEST.md) is decided for sections 2 to 7:
  manifest fields and validation, capability model and initial catalog,
  compatibility badges, widget vocabulary, import and confirmation flow, crash
  guard per tier. What it marks "proposed" in those sections is decided.
- The manifest file format is TOML. The manifest is `manifest.toml` at the root
  of the package.
- Every addon ships an icon: the required manifest field `icon` names a
  monochrome SVG file inside the package, at most 64 KiB. Shells draw it as a
  template in the addon's circle.
- Still open: what the spec marks "to validate by spike" or "unverified", and the
  questions in its section 8 other than the manifest file format.

### Rust to Swift bridge

- A hand-written C ABI between the core and the macOS shell.
- Callbacks run on a core thread, never on the main thread. The shell moves to the
  main thread itself.
- Data crosses as borrowed bytes that the receiver copies.
- No panic crosses the boundary.
- Freeing the host joins its threads, so no callback runs after it.

### WASM runtime

- wasmi 2.0.3, plain modules, with a hand-written ABI. Decided for Step 3 and
  kept for Step 4 and after (owner, 2026-11-25).
- A fuel budget per call into the addon stops runaway code. Running out counts as
  a failure for the crash guard. The budget is a host setting, not part of the
  spec.
- Builds that run addons use `opt-level = 3`, and a test runs the fuel limit in
  the shipping profile. In the first spike, `opt-level = "s"` turned an addon's
  infinite loop into a stack overflow of the whole process.
- The core workspace release profile also uses `lto = true` and
  `codegen-units = 1` (owner, 2026-12-02): faster shipped code for a slower
  release build.

### Widget tree

- An addon sends the whole tree on each render. Enough for small trees.
- Every node that sends events has an `id` attribute, set by the addon, unique in
  the tree. Events return by that `id`.
- Events reach the addon one at a time, in order, on the thread that owns the
  addon instance, never on a shell thread.
- A page has only the space under the notch. What shows beside the notch is a
  wing, separate from the page ("Wings" below).
- A visible string in a node is either `key` (an addon string key) or `value`
  (runtime text), exactly one. The core resolves keys and sends display text to
  the shell. A key missing in every locale is shown as the key itself.
- The tree and the events cross the WASM boundary as JSON. Events have `type`
  first: `start`, `stop`, `grants-changed`, `settings` (with `values`), or
  `widget` with `node`, `kind`
  (`press`, `change`, `submit`, `focus`, `blur`, and for a `terminal`
  `input`, `resize` and `shortcut`) and `value` for text. Step 4
  adds `timer` and, for `net.http`, `http-head`, `http-chunk`, `http-end` and
  `http-error`, also with `type` first.
- An identical tree is not sent to the shell again. An event for an `id` that
  is not in the current tree is dropped.
- `text` takes a `color`: `default`, `secondary` or `error`.
- A `pressable` node (`id`, one `child`, `selected`) makes its child one
  clickable card that sends `press`; `selected` draws it as the chosen one.
  The child may hold buttons, not a text field, terminal or `pressable`, and
  a wing holds no `pressable`. The button icon set gains `expand` and
  `collapse`, so a card shows that it opens without text. Decided by the
  owner on 2026-12-03, for the metrics gauges.
- A `keep-open` node draws nothing; while the shown page has one, the open
  panel does not close when the pointer leaves, the user clicks elsewhere
  or the Space changes (a full-screen app included), and a wing holds none. Metrics shows a pin for it while a
  gauge is open. Decided by the owner on 2026-12-03.
- A `wave` node (`level` 0 to 1) draws a line the shell animates, wider,
  faster and warmer in colour as the level rises (specs/MANIFEST.md section
  5). The shell animates it, not the addon, since a WASM timer cannot go
  under 250 ms. Decided by the owner on 2026-11-30.
- A `text-input` node in the tree of an addon without `ui.text-input` is a bad
  tree.
- Terminal addon: one tab per shell, at most 5, in a row at the top of its
  page (arrows and `2/3` on the left, to go to the terminal on either side, with
  wrap-around, then a dot when another tab has output not seen yet; new
  terminal and closing the shown one on the right). It has no wing. A new terminal starts in the shown shell's
  folder, and a restart in the folder the ended shell was last seen in
  (checked each second). A shell runs a command when its terminal's
  foreground process group is not the shell's or when the shell has a child
  process (a job in the background or stopped). Closing a tab whose shell
  runs a command asks for a confirmation first. A tab that is not shown,
  whose shell runs no command and that has no command output written while
  it was hidden and not shown since, closes after the `idle-close` setting,
  a choice of never, 1, 5, 10, 30 or 60 minutes, 10 by default. Closing the last tab opens
  a new one. Decided by the owner on 2026-11-30, changed by the owner on
  2026-12-03.
- A `terminal` node is a terminal the shell draws (decided by the owner on
  2026-11-30). The addon owns the program and its pseudo-terminal; it streams
  the program's output as text with the host call `terminal_write` (node,
  data, at most 64 KiB per call, native tier only today), ends it with
  `terminal_close`, has at most 8 open at once, and gets the keys
  as `input` events and the size as `resize` events (`<columns>x<rows>`).
  The shell keeps one terminal view per addon and node until it is closed or
  the addon stops, so the screen survives a closed panel or another tab. The program always gets the full
  size; the panel shows only the top rows in use and grows when there is more
  (design/IDENTITY.md section 4), so it does not open at its largest. Like `text-input`, it needs
  `ui.text-input`. A program cannot set the clipboard through it (OSC 52 is
  refused). Command-K clears its history and sends Control-L to the program,
  which redraws its screen. Command-T, Command-W, Command-Shift-[ and
  Command-Shift-] typed in it reach the addon as a `shortcut` event with the
  value `new`, `close`, `previous` or `next`, for its tabs; the terminal
  addon treats them as its buttons (a close still asks first when a command
  runs). Decided by the owner on 2026-12-03. Its optional `font` names an
  installed font family (absent, empty or not installed: the shell's own
  monospaced font), so a prompt that needs a Nerd Font can be drawn; the
  terminal addon takes it from its `font` setting, empty by default.
  Decided by the owner on 2026-12-03.

### Wings

Decided by the owner on 2026-12-01. Wings replace the `header` node, which
no longer exists.

- An addon declares its wings in the manifest (`[[wings]]`: `id`, `name` key,
  `size` 1 to 3 slots, `conditional`, optional default `place`,
  specs/MANIFEST.md section 2). At runtime it sends a `wing` node per wing it
  shows, as a direct child of its root `column`, separate from its page. A
  declared wing missing from the tree is not shown.
- There are 3 square slots on each side of the notch, slot 1 nearest to it.
  A wing takes 1, 2 or 3 adjacent slots on one side.
- In the app settings, the Wings page shows the 6 slots around the notch as
  buttons. Under them, for the slot clicked, it lists the wings already
  there, which the user removes or reorders by drag and drop, and the wings
  available from that slot, which a click puts there. Two non-conditional wings cannot share a slot. The core
  stores the places and their order in its state.
- A conditional wing shows only while its addon puts it in the tree (music
  playing, load above a threshold the addon reads from its settings). It may
  share slots with other wings. While shown, it replaces in full every wing it
  covers. When two shown conditional wings cover the same slot, the one the
  user ordered first wins and the other waits. A moved wing keeps its rank; a
  newly placed one comes last.
- The shown wings close the gaps: on each side they sit next to each other
  from the notch outward, in slot order.
- An addon's default `place` is applied once, the first time the core sees
  the addon installed, if it fits (for a non-conditional wing, without
  sharing a slot with another non-conditional one).
- Wings show while the panel is closed and while it is open, beside the
  notch. A click on a wing opens the panel on the page of its addon (or just
  the panel for an addon without a page). Nodes inside a wing send no events:
  `button`, `text-input` and `terminal` are refused there.
- A transient (`ui.transient`, "Volume and brightness HUD") hides every wing
  for its duration.
- The core computes the shown wings and sends them to the shell, which only
  draws them (design/IDENTITY.md section 3).

### Dependency licenses

- The list of dependencies with their licenses is
  [DEPENDENCIES.md](DEPENDENCIES.md), updated with every lock file change.
- Accepted licenses: MIT, Apache-2.0, Apache-2.0 WITH LLVM-exception,
  BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0, and any license expression
  with at least one accepted branch.
- MPL, LGPL and GPL are refused, unless the owner decides otherwise for one crate.
- Every package in the lock file is checked, from `cargo metadata`, not only the
  crates that are built. This covers `addons/Cargo.lock` as well.

### Build entry point for the core

- A Cargo workspace at the repository root holds the core. Its commands are
  `cargo build`, `cargo test`, `cargo test --release` (the fuel limit must hold
  in the shipping profile), `cargo fmt --all --check` and
  `cargo clippy --workspace --all-targets -- -D warnings`.
- `cargo build` and `cargo test` also build the WASM addons in `addons/`,
  through the build script of `crates/pandore-testshell`. The `addons/`
  workspace has two more commands, run in `addons/`: `cargo fmt --all --check`
  and `cargo clippy --workspace --target wasm32-unknown-unknown -- -D warnings`.
- Continuous integration runs on GitHub Actions. The core checks
  (`.github/workflows/ci.yml`) run on `ubuntu-latest` for every pull request
  and push to `main`, without `pandore-native-tests` and the terminal addon's
  stream test, which need a macOS host and run locally only. A `vX.Y.Z` tag
  runs `.github/workflows/release.yml` on `macos-latest`: it builds
  `Pandore.app` with `shells/macos/build.sh build`, packs it in a styled
  drag-to-install `.dmg` with `shells/macos/build.sh dmg` (Finder lays out the
  window, so the job needs a macOS host), with its SHA-256, and publishes a
  GitHub Release, signed as in macOS signing (below). Decided by the owner
  on 2026-12-01.
- Linux and Windows shells plug into the same CI and release through one
  script each, `shells/linux/build.sh` and `shells/windows/build.ps1`, with the
  commands `build`, `test` and `package` (contract in `shells/README.md`).
  Their jobs are skipped until the script exists. A `core-windows` job builds
  and tests the core on `windows-latest`, without `pandore-terminal` and
  `pandore-native-tests`, and must pass. The release publishes only
  if every OS that has a script built. Decided by the owner on 2026-12-01.

### First spike code

- The spike code is discarded. The core is written from the specification and the
  spike findings, not by promoting spike code.
- `spikes/first-spike/` was deleted on 2026-11-29, after the owner reviewed
  Step 3, and its documents on 2026-11-30. Both stay in the git history.

### Core rules from Step 3

Validated by the owner for Step 3 and used by the code in `crates/`.

- Diagnostic lines of the core and of the addons go through `Platform::log`,
  which writes to standard error by default. A shell with no standard error
  overrides it (the Windows shell, which writes a file in its data directory).
  Added for Step 7.
- The native binary check reads a PE header on Windows (signature, machine,
  executable and not a DLL), as it reads a Mach-O on macOS. ELF on Linux is
  not checked yet.
- Addon strings: one flat TOML file per locale, `<locale>.toml`, in
  `localization.resources`, string values only.
- Host API for addons starts at `0.1.0`. For a 0.x lowest version, the `api`
  upper bound must be below the next minor (`>=0.1.0, <0.2.0`); otherwise below
  the next major after the lowest major the range names.
- Manifest checks: SPDX expressions, BCP 47 tags and `https` URLs are checked for
  syntax only. An unknown manifest field has its own host string key.
- `net.http` scope: exact lowercase host names, no wildcard, port or IP address.
- Storage: JSON files under the platform's data directory (`state.json`,
  `markers/<id>`, `addons/<id>/kv.json`), written to a temporary file then
  renamed. A file that does not parse is renamed to `.corrupt`, replaced by an
  empty value, and reported to the user. Lost grants never come back as granted.
- `storage.kv`: string keys and string values; get, set, delete, list keys.
- Crash guard: quarantine after 3 failures in 10 minutes by default, as host
  settings. No automatic restart: a failed addon stays failed until the next
  launch or until the user enables it again. A quarantined addon is enabled again
  only after the warning.
- WASM limits: exceeding the memory cap traps and counts as a failure. Fuel per
  call and the memory cap are host settings, with the defaults of "WASM tier
  from Step 4".
- Event bus: one bounded queue per addon. Lifecycle events are never dropped;
  widget events are dropped when the queue is full. Its size is a host setting,
  with the default of "WASM tier from Step 4". Addons cannot send events to
  other addons.
- Step 3 builds the generic addon host and `storage.kv`; the other capabilities
  and the reference addons are Step 4.
- A native addon runs when a runtime for the native tier is registered.
  Without one, it validates, gets badges and can be confirmed, but is installed
  disabled with a notice (changed by NC2, Step 6).
- Every confirmation request carries a notice that the package is not signed.
- An addon failure is shown as a host string in place of the addon's UI.

### WASM tier from Step 4

Validated by the owner on 2026-11-25 (W1 to W13), written here on
2026-11-29.

- Platform services (clipboard, secret store, metrics, HTTP transport) sit
  behind traits that a shell implements. A capability backed by a service is
  provided only when the shell supplies that service. For `net.http`, the core
  owns the policy (scope, limits, events) and the shell the transport.
- Base API timers: `timer_set` and `timer_clear`, at most 4 per addon, an
  interval of at least 250 ms.
- The host API version is the Pandore version. An addon that needs a node,
  field or call added in Pandore `0.1.x` names `>=0.1.x` as its lowest `api`
  version, so an older Pandore shows it as incompatible instead of refusing
  its tree.
- `clipboard.write` works only while the addon handles a `press` event.
- HTTP bodies are text only.
- No spacing property and no preferred size in the tree: the shell chooses.
  No label parameters yet: a number with a unit is not localizable.
- `system.metrics` sample: one JSON entry per granted kind: `cpu` (`load` 0 to
  1), `memory` (`used`, `total` bytes), `network` (`rx`, `tx` bytes per second),
  `disk` (`used`, `total` bytes), `processes` (a list of `name`, `cpu` share
  of the whole processor 0 to 1, `memory` bytes, optional `icon` as a base64
  PNG). For `processes` the core
  keeps the 5 busiest by processor, then the 5 largest by memory among the
  rest. Process names are a new kind of data: the user grants `processes`
  in the scope like any other kind. Decided by the owner on 2026-12-03.
- `power.battery`, `media.now-playing`, `media.control` and `process.pty` have no
  host call in the WASM tier.
- Defaults, all host settings: fuel 10,000,000 per call, memory 32 MiB, queue
  64 events, 200 host calls per second per addon; tree 256 KiB encoded, 1,000
  nodes, depth 32, 64 KiB per string; HTTP 2 open requests, 64 KiB request
  body, 4 MiB response, 16 KiB chunks, 60 s timeout.

### macOS shell from Step 5

Validated by the owner on 2026-11-26 (S1 to S16 of
Step 5, C0 to C3), with
the owner's feedback of the same day, written here on 2026-11-29. Evidence per
rule in git (SHELL-FINDINGS.md of Step 5). On-screen behaviour
is unverified until the owner checks it on a real Mac.

- Swift package: SwiftTerm 1.99.3 (MIT), pinned exactly, draws the
  `terminal` node. Validated by the owner on 2026-11-30. Its own package
  dependencies are resolved in `shells/macos/Package.resolved`; on macOS
  only SwiftTerm is linked (DEPENDENCIES.md).
- Build entry point: a SwiftPM package in `shells/macos`, driven by
  `shells/macos/build.sh build|run|test`. It builds the `pandore-ffi` static
  library and the addons with cargo, builds the shell with SwiftPM, assembles
  `Pandore.app` and signs it (macOS signing, below). Arm64 only.
- Identity: bundle identifier `io.github.d1oscur3s.pandore`, no entitlements,
  no App Sandbox, macOS 14 or later.
- macOS signing: local builds are signed ad hoc. Releases are signed with one
  self-signed code signing certificate, "Pandore Self-Signed", made by
  `shells/macos/scripts/make-signing-cert.sh` and kept by the owner; the
  release workflow reads it from the secrets `MACOS_SIGN_P12` and
  `MACOS_SIGN_P12_PASSWORD` and fails on a tag without them. The designated
  requirement is the bundle identifier plus the certificate, so macOS keeps
  the permissions (Accessibility, Automation) across updates. It is not a
  Developer ID: Gatekeeper still warns on first launch. Whoever holds the key
  can sign an app that macOS treats as Pandore for those permissions. A new
  certificate is a new identity. Decided by the owner on 2026-12-02.
- Bridge shape: the C ABI of `crates/pandore-ffi/include/pandore.h`, one JSON
  message channel each way, platform services as optional callbacks.
- Widget tree in the shell: the whole tree is replaced on each render, SwiftUI
  identity follows the node `id`, and a focused text field is not overwritten
  by a new tree.
- The HTTP transport refuses redirects; the addon receives the 3xx response.
  The store download (`fetch_start`, "Addon sources") is a separate
  transport that follows redirects to `https` only.
- The panel opens on hover or on a click on the notch. There is no menu bar
  item. Circles around the open panel open the settings, the list of running
  addons, and the addons the user assigns to them. A circle shows the addon's
  icon. Only an enabled addon can be assigned to a circle.
- What the panel shows when it opens is a setting on the Notch page: the last
  module shown (default), the module list, or one module. With a list or a
  module chosen, a reopen within a chosen delay (off, 5 s to 5 min) shows the
  last one instead. A module that is not running is skipped. Stored by the
  shell. Decided by the owner on 2026-11-30.
- Full screen: the panel hides only on a display without a notch.
- Screen lock, screen saver and Mission Control get no handling: no documented
  notification exists.
- Bundled addons: notes, metrics, music and terminal (both native, decided by
  the owner on 2026-11-30), and hud (native, decided by the owner on
  2026-12-01). Every addon is disabled until the user enables it.
  A bundled addon shows no confirmation: enabling it grants what it declares,
  and a changed binary or package after an app update is accepted the same
  way. A broken signature is still refused. Decided by the owner on
  2026-11-30.
- `storage.secret`: one keychain item per addon key, service
  `io.github.d1oscur3s.pandore.addon.<addon id>`.
- Host strings: translations use `{name}` for parameters; a parameter that is a
  host key is translated too.
- The set of capabilities macOS provides is reported at runtime only.
- `system.metrics` (decided by the owner on 2026-11-30): `mach_host_self` is
  accepted as documented by the SDK header and the Kernel pages that take its
  result. `cpu` is the share of non-idle ticks from `host_statistics`
  (`HOST_CPU_LOAD_INFO`) since the previous sample; `memory` is app pages
  (internal minus purgeable), wired and compressed pages from
  `host_statistics64` (`HOST_VM_INFO64`), out of
  `ProcessInfo.physicalMemory`. `processes` comes from libproc, declared in
  the SDK header `libproc.h` and accepted on the same ground as
  `mach_host_self`: `proc_listallpids`, `proc_pid_rusage` (`RUSAGE_INFO_V2`:
  processor time since the previous sample, or since launch for a new
  process, over every core; `ri_phys_footprint` for memory) and `proc_name`.
  The icon is the outermost app bundle around `proc_pidpath` (a helper shows
  its app's icon), from `NSWorkspace`, or the generic executable icon, drawn
  for the kept processes only.
  Only the user's own processes are readable without privileges, so system
  daemons are left out. `network` and `disk` are not read: a request
  for them is a service error. The capability stays all or nothing, a shell
  cannot provide some kinds only.

### Native tier from Step 6

Validated by the owner on 2026-11-26 (N1 to N16 of
Step 6, `libc`, NC1 to
NC6, NS1 to NS3), with the owner's choices of 2026-11-28, written here on
2026-11-29.

- Not a sandbox: a native addon is a program that runs with the user's rights.
  No code, document or UI string says otherwise. The process boundary, the
  confirmation, the pins and the crash guard are mitigations.
- Contract: one child process per native addon. Frames on its stdin and
  stdout: a 4-byte little-endian length, then UTF-8 JSON. Standard error is the
  addon's log. The stable surface for authors is the C ABI
  `crates/pandore-native-sdk/include/pandore_native.h`. `binaries[].entry` names
  the contract; `pandore-process-1` is the only one, any other value reads "does
  not work". The UI is the widget tree, with the WASM vocabulary and limits; no
  native view is embedded.
- Host calls go through the same checks as WASM, with the same codes, plus -11
  when the host is gone.
- Swift native addons are Swift executables that link
  `libpandore_native_sdk.a` and no shell module.
- Before anything runs, the binary for the local OS and architecture must be a
  regular file with code for them (Mach-O, thin or universal, on macOS);
  otherwise the addon reads "does not work".
- Signing: the confirmation shows the signature state as reported, the
  Hardened Runtime and App Sandbox flags and the download quarantine. A broken
  signature is refused. The SHA-256 of the binary and of every package file is
  pinned at confirmation; a change, or a worse signature, asks again before
  anything runs. Pandore never removes the download quarantine, never re-signs
  and never adds entitlements. An OS sandbox is not required.
- A binary that carries the download quarantine gets a notice that macOS may
  block it. No answer to the handshake reads "did not start in time", not as a
  hang (owner, 2026-11-28).
- The child starts with a cleared environment plus `HOME`, `PATH`, `LANG`,
  `LC_ALL`, `LC_CTYPE`, `TMPDIR`, `USER`, `LOGNAME` and `SHELL`, in its own
  process group, which is killed as a whole.
- Limits, host settings: handshake 5 s, `done` for an event 5 s (time waiting on
  a host reply not counted), stop 2 s then kill, frame 512 KiB. No memory limit
  on macOS: `setrlimit` was not enforced there.
- Failures counted by the crash guard: exited (also with code 0 without
  `stop`), signaled, unresponsive, protocol, OS refused, not started. A new
  confirmation keeps the failure history.
- Capability provider `os` for `process.pty`, `media.now-playing` and
  `media.control`: provided for a native addon wherever it ships a binary,
  never for a WASM addon unless a shell provides it. The confirmation says that
  Pandore cannot limit it.
- Native packages are folders. Music and terminal are bundled in the app;
  other native packages are imported.
- Pandore.app carries `NSCalendarsFullAccessUsageDescription`, so a native
  addon it starts can read calendars with EventKit: macOS asks in Pandore's
  name, once, and the access then covers every native addon. Decided by the
  owner on 2026-12-03 for the Apple Calendar addon of the marketplace.
- Dependency: `libc` 0.2.191 (`MIT OR Apache-2.0`), native tier only.
- Reference addon ids: `org.pandore.terminal`, `org.pandore.music`. The
  `org.pandore` prefix assumes a domain the project is not known to own.
- Build: `cargo build` and `cargo test` also build the native crates, their test
  addons and `addons-native/terminal`. `shells/macos/build.sh build` and `test`
  also build the Swift music addon and the native packages; `build` copies
  music and terminal into the app, and `shells/macos/build.sh native-archive`
  zips the terminal package.

### Volume and brightness HUD

Decided by the owner on 2026-12-01.

- `ui.transient`, provider shell: the host call `transient_show` takes
  `leading` and `trailing` nodes, checked as a wing's, and `duration_ms`
  (500 to 5000). The shell shows them beside the closed notch, on the left
  and on the right, in place of every wing for that time; a new call replaces
  the shown one. Nothing is shown while the panel is open. Native tier only
  today.
- An `icon` node draws a named symbol from the button icon set, which gains
  `volume`, `volume-low`, `volume-high`, `volume-mute` and `brightness`.
- `input.media-keys` (catch the volume, mute and brightness keys, which needs
  the Accessibility permission), `audio.volume` (read and set the output
  volume and mute) and `display.brightness` (read and set the built-in display
  brightness, through the DisplayServices exception above): provider os,
  taken by a native addon and disclosed.
- The HUD reference addon is `addons-native/hud`, in Swift, bundled and off
  until the user enables it. It has no page while the keys work: an addon
  whose tree is an empty root `column` gets no tab, circle or module list
  entry (specs/MANIFEST.md section 5). It shows a page only to ask for the
  Accessibility permission.

### Addon sources

Decided by the owner on 2026-12-01. Details in
[specs/SOURCES.md](specs/SOURCES.md).

- A source is a versioned JSON index (`index_version` 1), usually
  `index.json` at the root of a GitHub repository, with packages as GitHub
  Releases assets. The user types and sees a GitHub source as `owner/repo`
  (owner, 2026-12-01); the core fetches it from
  `raw.githubusercontent.com` on the default branch (`HEAD`). An index
  elsewhere is added by its `https` URL. The
  store lists what enabled sources index and installs one addon on a click,
  through the existing import confirmation.
- One built-in source: the official source of the Pandore team, a
  compile-time URL. Its addons are optional, never bundled or installed by
  default. Maintainers can keep personal addons in their own source.
- The user adds, removes, enables and disables sources, the official one
  included, and can restore it. Adding a source asks for a confirmation that
  shows its name and says its addons are not reviewed by the Pandore team.
- "Official" is a label only: every source goes through the same hash check,
  archive checks, manifest validation, import confirmation and native
  warning.
- Indexes are fetched when the user opens or refreshes the store; a package
  when the user installs or updates an addon. At launch and every 6 hours,
  the sources that installed addons came from are fetched to find updates,
  while the user keeps that on ("Addon update"); with no addon from a source,
  nothing is fetched at startup. There is no separate switch for network
  access: using the store means going online (owner, 2026-12-01); disabling
  every source stops it. The last good index of each source is cached and
  shown offline.
- Package archive: `.tar.gz`, `manifest.toml` at its root. Folder import
  stays as it is. Only regular files and directories are unpacked; a link,
  an absolute path, a `..` segment or a duplicate file rejects it.
- Install: download into memory, compare the SHA-256 with the index before
  anything is written, unpack into `staging/`, validate the manifest and
  check it matches the index entry (id, version, tier, capability names),
  then the usual confirmation, which also shows the source. On confirm the
  package moves to `packages/<id>` in the data directory; on cancel or any
  failure it is deleted.
- Provenance: an addon installed from a source records `source_id`,
  `source_url` and `artifact_url` in `state.json`.
- The same id from two sources is shown twice, each with its source; the
  user chooses. An install never replaces an addon that is installed, from
  any source, a folder or the bundle; only an update from the source it came
  from does ("Addon update").
- The index has a reserved `signature` field. Nothing verifies it yet.
- Dependencies: `sha2` 0.11.3, `tar` 0.4.46 (defaults off) and `flate2`
  1.1.11 (Rust backend), all `MIT OR Apache-2.0`, in the core.

### Addon removal

Decided by the owner on 2026-11-28, for both tiers
(N8).

- An imported addon can be uninstalled: it is stopped, its grants, pins and
  failure history are forgotten, its `storage.kv` data is deleted, and the
  shell deletes its keychain items. The folder it was imported from is never
  touched. An addon installed from a source also has its package in
  `packages/<id>` deleted (owner, 2026-12-01).
- A bundled addon cannot be uninstalled, only disabled.
- Importing an addon whose `id` is installed is refused.

### Addon update

Decided by the owner on 2026-12-01. Details in
[specs/SOURCES.md](specs/SOURCES.md) section 6.

- Only an addon installed from a source is updated, from that same enabled
  source, to a strictly higher version. A bundled addon or a folder import
  is not updated; no downgrade; no move to another source.
- Checks: at launch and every 6 hours, behind "Check for updates
  automatically", on by default. Opening or refreshing the store checks too.
- "Install updates automatically", off by default, one global switch: an
  update that asks for nothing new (same tier, same capabilities and scopes)
  installs without asking, native addons included. Any other update waits
  for the user and goes through the usual confirmation, which grants what
  the new version declares. The user is told about an available update once
  per version and run, and after an update.
- An update goes through the same checks as an install (hash, archive,
  manifest, match with the index entry), then replaces the package while the
  app runs: the addon stops, the package is swapped, the addon starts again
  if it was enabled. If the swap fails, the installed version stays.
- Kept: `storage.kv` data, settings, keychain items, and the grants of an
  update that asks for nothing new. Cleared: the crash-guard quarantine and
  failure history, so the new version starts fresh. The native binary pin
  becomes the new binary's.

### App update

Decided by the owner on 2026-12-02.

- The macOS shell updates Pandore itself from the GitHub Releases of
  `D1OSCUR3S/Pandore`, the releases `release.yml` publishes. It checks at
  launch and every 6 hours, and from the "Check for updates" button on the
  General settings page.
- Only a non-draft `vX.Y.Z` release strictly above the running version, with
  the `-macos-arm64.dmg` asset and its `.sha256`, counts. Pre-release tags
  (`-rc1`) are skipped. No downgrade.
- An available update shows a badge on the settings circle of the notch, on
  the General sidebar entry and on the update card, until it is installed.
- "Install updates automatically", off by default: when on, an update found
  by a check installs without asking. Otherwise the user clicks "Install and
  restart".
- An install downloads the disk image, checks it against the published
  SHA-256, mounts it read-only, checks that `Pandore.app` inside has the same
  bundle identifier and the release's version, copies it next to the
  running app, swaps the bundles, then relaunches. If any step fails, the
  running version stays. An app in a read-only place (App Translocation, a
  mounted image) is not updated; the user is asked to move it to
  Applications.
- The checksum comes from the same release as the disk image: it catches a
  broken download, not a tampered release. See "App update, left open".

---

## Open questions

Nothing below is decided. Options are listed to frame the choice.

### Widget vocabulary for WASM addons

The model and the node list are decided in [specs/MANIFEST.md](specs/MANIFEST.md)
section 5, with the widget tree rules above. The limits and the color palette
are decided under "WASM tier from Step 4". Still open:

- A diff or the whole tree for large or fast-changing trees (a terminal grid, a
  log), and the update rate the round trip supports.
- How keyboard focus moves into the panel for `text-input`, given the focus rules
  of a non-activating panel on macOS. The macOS shell lets the panel
  become key only while it is open with a text field; it is unverified until the owner
  checks typing in the panel.
- Animation and image size limits.
- Later additions: drag and drop, rich text, charts, alt text for `image`.
  A full-screen terminal is the shell-drawn `terminal` node (above), not a
  character grid in the vocabulary.
- Label parameters, so that a number with a unit can be localized (W9).

### Linux shell

What a shell must build, and the per-OS options for each part, are in
[PORTING.md](PORTING.md).

- Toolkit options: GTK, Qt, another toolkit. A cross-platform Rust UI toolkit
  goes against "native per OS" and is listed only to record that it was
  considered.
- Wayland, top-of-screen overlay. Options: the layer-shell protocol where the
  compositor supports it; a normal window, which may not stay on top or be placed
  at the screen edge; X11 through a compatibility layer; a compositor-specific
  extension. Whether it works is unknown. A spike is needed, per compositor.

### Windows shell, left open

Left open after the spike ("Windows shell" above).

- Wings beyond one slot. The wing model has 3 slots per side and wings of 1 to
  3 slots. The spike tried one icon per side. Options: the shadow widens by
  the slots shown, as the closed shape does on macOS; one slot per side on
  Windows; stacked icons.
- How a wing takes its click. The spike intercepts it with a low-level mouse
  hook (`WH_MOUSE_LL`), while the shadow stays transparent to the mouse. A
  screen reader cannot see such a wing, and a slow hook slows the mouse of the
  whole system. The option is one small window per wing, which gives the right
  pointer and accessibility, for more code. The pointer stays an arrow over a
  wing until then.
- How the pointer reaches the shell. To follow the pointer with no polling,
  the window layer uses the same low-level mouse hook as the wings: the hook
  only compares the position with a few rectangles and posts a message when
  the pointer enters or leaves one (and for each move inside the hot strip).
  The shell is not woken for any other move. The cost is the one of the hook
  above, a context switch per mouse event. Options: keep it; drop the hover
  and open only by a wing click or a hot key; a small window over the hot
  strip, which takes the click and has to forward it to the app below.
- Reading the desktop. With transparency effects on, the shell copies the
  zone under the open panel once per opening, with Pandore's own window
  excluded from the capture (`WDA_EXCLUDEFROMCAPTURE`, Windows 10 version 2004
  and later). Security software may flag a screen capture. Options: keep it;
  drop the blur and use the flat tint. The documented backdrop types of
  `DwmSetWindowAttribute` were not tried; they cover a whole rectangular
  window.
- Reading the OS look. The spike reads the app theme (`AppsUseLightTheme`),
  the transparency setting (`EnableTransparency`) and the accent color
  (`DWM\AccentColor`) from the registry. These values are not a documented
  contract. The documented route is the WinRT `UISettings`, which needs more
  code and may need another binding. The light tint and the text colors are
  not measured on a real Windows light flyout, and the cell surfaces and the
  Aegean blue of section 4 were not tried on the Windows panel.
- Not verified: Direct3D exclusive full screen, sleep and resume, a display or
  DPI change while running, a second monitor with another DPI, a taskbar at
  the top of the screen, a high-contrast theme, Windows 10, ARM64.
- Keyboard access to the panel is the existing open question below. Windows
  has no tray icon in this design.

### Build entry point for the shells

The core's workspace, the macOS shell's build and continuous integration are
decided above, with the build script contract of the Linux and Windows
shells. Still open: universal binaries, distribution signing (Developer ID,
notarization, Authenticode), the toolkit of the Linux shell, and
their packaging formats (AppImage, distribution packages, Flatpak; zip, MSI,
MSIX).

### Dependency licenses: enforcement

The accepted list and the lock file check are decided above. Still open: the tool
that enforces it in continuous integration, how Swift dependencies are
checked, and whether crates that are in a lock file but never built need the
owner's validation by name. The packages are listed in
[DEPENDENCIES.md](DEPENDENCIES.md).

### WASM runtime and module format, long term

wasmi with plain modules is decided (above). Still open: the component
model versus plain modules, and with it wasmtime versus wasmi.

### Keyboard and VoiceOver access to the panel

Without a menu bar item, the panel cannot be opened with the keyboard alone or
with VoiceOver (S17). Options: a global keyboard shortcut (needs the
accessibility permission); a setting that brings back a menu bar item; accept
the gap for now.

### HTTP response headers and blocking services

- Which response headers an addon sees: all, an allow list, or none (W15).
  Today the transport passes all of them.
- A secret store or metrics service that blocks (a keychain prompt) stalls the
  addon's thread, and the fuel limit does not count that time (W16). Options:
  accept and document; a per-call time limit; make these calls asynchronous.

### Package format and trust

- Package format for a folder import: a folder. Packages from addon sources
  are `.tar.gz` (decided above). Still open: whether folder import also
  accepts an archive, or an installer package (spec section 8, N11).
- Trust for WASM addons: no signing today; the confirmation says the package is
  not signed. Options are in spec section 8.

### Limits and versioning left open

- No size limit for an addon's storage (Q5). Options: none;
  a fixed cap; a host setting.
- Capabilities are versioned by the host API version, but the catalog records
  no version per capability yet. Open: whether a manifest naming a capability
  newer than its `api` range is invalid or only gets a badge reason
  (Step 3 findings, gap 5).
- Spec section 8 also leaves open the capability granularity and how optional
  capabilities degrade; both have a proposed answer there, not validated.

### Gaps found while building Steps 3 to 6

Reported in the findings of those steps, not decided, not re-checked since.

- Where a folder-imported package lives: today the core loads it from the
  folder the user picked, so moving that folder breaks the addon. Options:
  copy the package into the data directory at install; keep it in place.
  Packages from addon sources are copied (decided above).
- A corrupt `state.json` makes the core forget every installed addon:
  bundled ones are disabled again, imported ones need a new import. Options:
  accept; keep a second copy of the install list.
- Badge reason parameters reach the user as raw values for the architecture
  (`arm64`) and for a joined capability list. Option: a list parameter type.
  OS names are host keys (`shell.os.macos`, `shell.os.linux`,
  `shell.os.windows`), which a shell translates as any parameter that is a
  key.
- A failure reason can lose its own parameters (a bad tree's `limit` or
  `id`), so the shell shows the placeholder.
- `power.battery` is in the catalog but has no host call or service, so no
  shell can provide it.
- The messages of `pandore-ffi` itself (bad config, cannot start the core, bad
  input, cannot encode) still go to standard error: no core exists yet to
  route them. Option: a log callback in the start configuration.

### Addon sources, left open

- Signature verification of index entries or packages, how keys are
  managed, and where the official source's public key is pinned.
- A signal for available updates outside the store page (badge, menu).
- macOS: Pandore writes downloaded packages itself, so they carry no download
  quarantine attribute. What Gatekeeper, code signing and notarization do
  with a native binary installed this way is unverified. Options: leave it;
  set the quarantine attribute on unpacked binaries; require a signed binary
  for native addons from sources.
- The official source is the repository `D1OSCUR3S/Pandore-Marketplace`
  (owner, 2026-12-01), index `index.json` on its default branch. It is public
  since 2026-12-01; a GitHub Action builds its index and Releases.
- Caps (index 1 MiB, package 64 MiB, 256 MiB unpacked) are constants, not
  host settings yet.

### App update, left open

- Authenticity of an app update. Nothing checks it yet. Options: check
  that the new app has the release certificate (macOS signing) before the
  swap; a Developer ID signature; a signature of the checksum file with a
  key pinned in the app.
- The first release signed with the self-signed certificate (macOS signing)
  is a new identity for macOS, so its permissions are asked once more.

### Visual identity: accent color

The settings windows use the OS accent color today; the brand colors
([design/IDENTITY.md](design/IDENTITY.md) section 2) appear only in the logo.
Options: keep the OS accent; use Pandore's accent from the D1OSCUR3S accent
palette on every OS, once that accent is chosen.
