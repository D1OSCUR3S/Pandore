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

Other documents:

- [ARCHITECTURE.md](ARCHITECTURE.md): target architecture.
- [ROADMAP.md](ROADMAP.md): proposed order of work.
- [reference/vorssaint-notch.md](reference/vorssaint-notch.md): reference notes on
  how another project handles the notch.

---

## Decided

Stated by the project owner, 2026-11-25.

### Project and license

- Pandore is an independent project, not a fork. No upstream code is reused.
- License: MIT. All GPL-3.0 material, GPL notices and fork-related obligations are
  removed, because no upstream code remains. The copyright holder is D1OSCUR3S.
- Pandore started as a fork of vorssaint-utils (GPL-3.0-or-later). That project is
  kept in one place only, [reference/vorssaint-notch.md](reference/vorssaint-notch.md),
  as a prose description in our own words of how it handles the notch. No code and
  no verbatim text. A pointer to its URL is allowed.
- Pandore uses its own branding only: no upstream name, logo, icon, bundle
  identifier, signing identity or update feed.
- Clean-room policy: upstream code is never pasted into this repository or into
  prompts. Implementation starts from Apple documentation and the reference notes.
  Any exception is written here first.

### Technology

- Core logic is written in Rust: addon host, manifest, event bus, storage,
  permissions, lifecycle and crash guard.
- Rendering is native per OS. The macOS shell is written in Swift. The Linux and
  Windows shells are not chosen yet.
- Cargo is required. The earlier constraint "Xcode Command Line Tools only, no
  external dependencies" no longer holds.

### Addons

- Two tiers: portable WASM addons, and complex native addons per OS.
- The host shows a compatibility badge per OS next to each addon.
- Both tiers use one manifest, one capability list and one permission model.
- Official addons have no back door: they use the same manifest, capabilities and
  permissions as any other addon.
- The confirmation before an imported addon is installed shows a stronger warning
  for native addons.
- Reference addons planned to test the specification against: terminal, notes,
  metrics, music, AI chat.

### Kept from the earlier design, to be restated in the addon specification

These ideas are still valid. Their details are not written yet. How the crash
guard applies to each tier is open.

- A manifest declaring identity, version, compatibility, capabilities and
  permissions.
- A set of capabilities offered by the host. An addon gets only what it declared.
- A crash guard based on per-addon markers.
- An explicit user confirmation, showing source and permissions, before an imported
  addon is installed.
- A semver-versioned public API that only grows within a major version.
- One loading path for bundled and external addons.

Nothing is built, run or tested. This repository has no code.

---

## Open questions

Nothing below is decided. Options are listed to frame the choice.

### Widget vocabulary for WASM addons

How WASM addons describe their UI, and what they cannot do.

- Options: a declarative widget tree that the shell renders; a list of draw
  commands for a surface the shell owns; a mix of both.
- To define in either case: the vocabulary, text input and keyboard focus, drag and
  drop, animation, how events return to the addon.
- What addons cannot do is undefined: direct access to system APIs, ownership of
  windows, custom rendering outside the vocabulary, network access, file access.
  Each needs a yes or no, tied to capabilities.

### Rust to Swift bridge

- Options: UniFFI, swift-bridge, a hand-written C ABI.
- Open points: who owns memory across the boundary, which thread each callback runs
  on, how callbacks reach the main thread that AppKit requires, how errors and
  panics cross the boundary, how async work is expressed.

### Native addon contract

How native addons work, and how Swift native addons fit.

- Options: a C ABI loaded as a dynamic library; a separate process with IPC; a
  Swift module that only the macOS shell loads and that talks to the core through
  the bridge.
- Open points: how a native addon declares what it needs, how it is isolated or
  not, and how it is signed and loaded on each OS. Earlier notes flagged that
  hardened-runtime builds restrict loading code signed by another party. That has
  not been verified for this design.

### Compatibility badges

- Inputs: capabilities that the manifest requires and optionally uses, capabilities
  that each shell provides on each platform, and for native addons the binaries
  actually shipped per OS.
- Open points: the badge states (for example compatible, partial, incompatible),
  whether a shell reports its capabilities at runtime or the project keeps a static
  table, how versions of capabilities are compared, and where the badge is shown
  before installation.

### Linux and Windows shells

- Linux options: GTK, Qt, another toolkit. Windows options: Win32, WinUI, another
  toolkit. A cross-platform Rust UI toolkit goes against "native per OS" and is
  listed only to record that it was considered.
- Wayland, top-of-screen overlay. Options: the layer-shell protocol where the
  compositor supports it; a normal window, which may not stay on top or be placed
  at the screen edge; X11 through a compatibility layer; a compositor-specific
  extension. Whether it works is unknown. A spike is needed, per compositor.

### Build entry point

- Options: a Cargo workspace at the root that drives the shells; a shell project
  (for example a Swift package or an Xcode project) that calls Cargo; a task runner
  on top of both.
- Open points: how the macOS shell consumes the core, what the single command for
  contributors is, where continuous integration runs.

### Dependency licenses

Each dependency has to be checked for MIT compatibility before it is adopted,
including WASM runtimes, bridge tools and UI toolkits. Open points: the accepted
license list, how transitive dependencies are checked, and whether a tool enforces
it.

### First spike

Rust host, one WASM addon, minimal macOS notch shell.

- Open points: which questions the spike must answer (bridge viability, callback
  threading, widget round trip, notch window behaviour according to the reference
  notes), which addon it uses, which WASM runtime, and whether the spike code is
  thrown away or kept.

### Addon removal and update

Whether a WASM addon can be unloaded or replaced while the app runs, and what a
native addon needs, is open.

### WASM runtime and module format

Not chosen. Options include the existing Rust runtimes, and the choice between
plain modules and the component model. It depends on the widget vocabulary, the
dependency licenses and the spike.
