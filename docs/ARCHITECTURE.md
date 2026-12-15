# Architecture

Architecture of Pandore: what exists today, and what is intended where nothing
exists yet. How addons talk to the host is in
[specs/ADDON-ABI.md](specs/ADDON-ABI.md); what a new shell must build is in
[PORTING.md](PORTING.md); how every shell looks is in
[design/IDENTITY.md](design/IDENTITY.md). Every choice here comes from
[DECISIONS.md](DECISIONS.md). Anything not decided there is marked open and is
listed with its options in its open questions.

## Status

The core and the WASM tier exist (Steps 3 and 4, reviewed). The macOS shell
exists (Step 5, findings reviewed, awaiting manual checks) and the native tier
exists (Step 6, awaiting manual checks and review). The Linux and Windows shells do not
(Step 7: Windows has a spike and a toolkit, no shell code; Linux is not started). See "Core crates", "WASM tier",
"macOS shell" and "Native tier" below for what is true today.

## Goals

- A notch app where every feature is an addon.
- Core logic written once, in Rust, and shared by every OS.
- Rendering that is native on each OS.
- Addons that can be portable (one build runs on every OS) or, when they need
  it, native to one OS.

## Layers

```text
+--------------------------------------------------------------+
| Addons                                                       |
|   WASM tier (portable)        Native tier (per OS)           |
+------------------------------+-------------------------------+
| Shell (native, one per OS)   |                               |
|   macOS: Swift               |  Linux: not chosen            |
|                              |  Windows: Rust, Win32+Direct2D|
+------------------------------+-------------------------------+
| Core (Rust, shared)                                          |
|   addon host, manifest, event bus, storage, permissions,     |
|   lifecycle, crash guard                                     |
+--------------------------------------------------------------+
```

The core and the macOS shell talk through a hand-written C ABI (decided, see
DECISIONS.md "Rust to Swift bridge"): callbacks on a core thread, data copied by
the receiver, no panic across, freeing joins. It is `crates/pandore-ffi` (Step 5).

## Core (Rust)

The core owns logic that does not depend on the OS:

- **Addon host.** Discovers, validates, loads and runs addons.
- **Manifest.** Reads and validates what an addon declares about itself.
- **Event bus.** Delivers events between the host, the shell and addons.
- **Storage.** Persistent data per addon.
- **Permissions.** Checks what an addon declared against what the user allowed.
- **Lifecycle.** Tracks the state of each addon.
- **Crash guard.** Keeps an addon that failed from taking the app down again.
- **Addon sources.** The user's sources, index fetching and caching, and the
  store install pipeline (hash, unpack, check, then the import confirmation),
  and updates of addons installed from a source (periodic checks, automatic
  or confirmed install), in `sources.rs` and `shell/store.rs`. The download itself is a shell
  callback. See [specs/SOURCES.md](specs/SOURCES.md).

The core does not draw anything and does not call OS windowing APIs.

### Core crates

Built in Step 3. Unstable 0.x API.

- `crates/pandore-core`: manifest, capabilities and grants, compatibility
  badges, storage, event bus, lifecycle, crash guard, widget tree. Platform
  behaviour reaches it only through the `Platform` trait; the capability catalog
  and the per-OS table are data files. It does not depend on any addon tier.
- `crates/pandore-wasm`: the WASM tier on wasmi, implementing the core's
  `AddonRuntime` trait. One thread per addon, fuel per call, a memory cap.
- Addon states: discovered, validated, rejected, awaiting confirmation,
  starting, running, disabled, failed, quarantined. Every transition is in
  the table of `crates/pandore-core/src/lifecycle.rs`; any pair not in it is
  refused.
- Storage under the shell's data directory: `state.json`, `markers/<id>`,
  `addons/<id>/kv.json` and `settings.json`, written to a temporary file then
  renamed.
- One core thread owns all state. The shell receives messages on that thread,
  never on the main thread.
- `crates/pandore-ffi`: the C ABI for the macOS shell (Step 5), header
  `include/pandore.h`. JSON messages each way, platform services as optional
  callbacks.
- `crates/pandore-testshell`: a headless shell for tests only. Nothing in the
  product depends on it.

### WASM tier

Built in Step 4. Unstable 0.x ABI.

- An addon is a plain WASM module. It exports `pandore_alloc`, `pandore_event`
  and `pandore_render` and imports host functions from module `pandore`. Data
  crosses as JSON in addon memory.
- Every rule behind a host call is in `pandore-core` (`host`): capability
  check, rate limit, argument limits, timers, HTTP requests. The WASM crate
  only moves bytes.
- Clipboard, secret store, metrics and HTTP transport are traits
  (`services`) that a shell implements. A capability backed by one is
  provided only when the shell supplies the service.
- The tree is replaced whole on each render, limited in size, nodes, depth
  and string length. A bad tree fails the addon.
- `addons/` is a separate Cargo workspace built for `wasm32-unknown-unknown`:
  a small helper library and two reference addons (notes, metrics).

### macOS shell

Built in Step 5. Its on-screen behaviour is not verified by a person.
Its look is the reference for [design/IDENTITY.md](design/IDENTITY.md).

- `shells/macos`: a SwiftPM package (SwiftUI and AppKit), built into
  `Pandore.app` by `shells/macos/build.sh`. Accessory app: no Dock icon,
  no menu bar item.
- One non-activating panel at the status bar level, on the notch or, on a
  screen without one, as a notch-like shape at the top centre. It opens on
  hover or click, grows to fit its content, shows circles around it (settings,
  addon list, and addons the user assigns), and hides on sleep, user switching and
  full screen on a screen without a notch. Documented APIs only, except the
  SkyLight overlay Space that keeps the panel fixed during Space swipes
  (DECISIONS.md), with the documented behaviour as fallback.
- It renders the resolved widget tree in SwiftUI under the notch and the
  wings the core places beside the camera housing, sends widget events back by
  node `id`, and provides `ui.text-input`, `clipboard.write`, `storage.secret`
  (keychain), `net.http` (`URLSession`, no redirects) and `system.metrics`
  (`cpu` and `memory` from Mach host statistics).
- A settings window (the Notch page with circle assignments and what opens, the Wings page,
  the addon list with import, the Store page with listed addons
  and sources, and one page per addon with its description,
  badges per OS, settings and uninstall; quit at the bottom of the sidebar) and the import confirmation window.
- Store downloads go through `fetch_start` (`URLSession`, redirects to
  `https` only). The confirmation shows the source of a store install.
- Uninstall applies to imported addons of both tiers: the addon is stopped,
  its data and keychain items are deleted, its import folder is never touched.
  The package of an addon installed from a source is deleted.
  Bundled addons can only be disabled.
- Host strings come from a String Catalog in English and French.

### Native tier

Built in Step 6. Unstable 0.x ABI. Not a sandbox: a native addon runs with the user's rights.

- An addon is an executable (`binaries[].entry = "pandore-process-1"`). The
  core checks the binary (Mach-O, architecture) and starts it as a child
  process in its own process group, with a cleared environment.
- `crates/pandore-native` talks to it over stdin and stdout with framed JSON;
  every host call goes through the same `AddonHost` checks as WASM. A crash,
  a hang past the deadline, or a protocol error ends only the child and counts
  for the crash guard. Memory is not limited on macOS.
- `crates/pandore-native-sdk` is the addon side: a Rust API and the C ABI
  `include/pandore_native.h` (`libpandore_native_sdk.a`). Swift addons link it
  and nothing of the shell.
- The UI is the widget tree, as for WASM. No native view is embedded.
- The macOS shell inspects the binary (signature, Hardened Runtime, App
  Sandbox entitlement, download quarantine, SHA-256 of the binary and of every package file)
  for the confirmation; the core pins the hash and asks again when it changes.
- `addons-native/`: terminal (Rust) and music (Swift).

## Shells (native, per OS)

A shell owns everything that is specific to a platform: the notch window and its
behaviour, input, system services, and drawing. It asks the core what to show and
reports user input and system events back.

- **macOS:** Swift. The notch window behaviour is the main risk. Reference notes
  on how another project handles it are in
  [reference/vorssaint-notch.md](reference/vorssaint-notch.md).
- **Windows:** Rust with Win32, Direct2D and DirectWrite (DECISIONS.md,
  "Windows shell"). A spike showed the overlay window works; the closed state
  is a shadow, not the black shape. No shell code yet.
- **Linux:** not chosen. Whether a top-of-screen overlay is possible on Wayland
  is unknown. [PORTING.md](PORTING.md) lists the contract and the options.

## Addon tiers

| | WASM tier | Native tier |
|---|---|---|
| Portability | One build for every OS | One build per OS |
| Use | Portable addons | Complex addons that need OS-specific code |
| Rendering | Widget tree described to the shell, which draws it | The same widget tree |
| Access to the system | Only through host capabilities | Host capabilities, checked, plus the OS directly, not checked |

Both tiers are discovered through the same host and described by the same kind of
manifest. A Swift native addon is an executable that links the native SDK's
C ABI.

## Compatibility badges

The host shows a badge per OS next to each addon, so the user sees where it
works. Badges are computed as in [specs/MANIFEST.md](specs/MANIFEST.md) section 4
(decided), from the capabilities an addon requires or uses optionally, the
capabilities each shell provides, the host API version and, for native addons,
the binaries shipped. The code is `crates/pandore-core/src/compatibility.rs`.
The static table for other OSes (`crates/pandore-core/data/platforms.toml`) has
no entry yet, so every OS other than the running one reads "unknown".

## Kept from the earlier design

These ideas are kept, and are written down precisely in the addon
specification ([specs/MANIFEST.md](specs/MANIFEST.md), sections 2 to 7 decided):

- A manifest declaring identity, version, compatibility, required and optional
  capabilities, and permissions.
- A set of capabilities that the host offers to addons. An addon gets only what
  it declared.
- A crash guard based on per-addon markers, with rules per tier in the
  specification.
- An explicit confirmation before an imported addon is installed. It shows the
  source, the identity and the permissions.
- A semver-versioned public API that only grows within a major version.
- One loading path for bundled and external addons.

## Open points

See the open questions in [DECISIONS.md](DECISIONS.md). They cover the widget
vocabulary details for WASM addons, the Linux shell and the Windows wings, what is left
of the build entry point for the shells, license enforcement, the
long-term WASM runtime, keyboard access to the
panel, HTTP headers and blocking services, package format and trust, and a few
limits.
