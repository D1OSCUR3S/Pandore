# Architecture

Target architecture of Pandore. There is no code yet, so this document describes
what is intended, not what exists. Every choice here comes from
[DECISIONS.md](DECISIONS.md). Anything not decided there is marked open and is
listed with its options in its open questions.

## Status

Design phase. Nothing is built, run or tested.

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
|                              |  Windows: not chosen          |
+------------------------------+-------------------------------+
| Core (Rust, shared)                                          |
|   addon host, manifest, event bus, storage, permissions,     |
|   lifecycle, crash guard                                     |
+--------------------------------------------------------------+
```

How the layers talk to each other is open. In particular the Rust to Swift bridge
and its threading rules are not chosen.

## Core (Rust)

The core owns logic that does not depend on the OS:

- **Addon host.** Discovers, validates, loads and runs addons.
- **Manifest.** Reads and validates what an addon declares about itself.
- **Event bus.** Delivers events between the host, the shell and addons.
- **Storage.** Persistent data per addon.
- **Permissions.** Checks what an addon declared against what the user allowed.
- **Lifecycle.** Tracks the state of each addon.
- **Crash guard.** Keeps an addon that failed from taking the app down again.

The core does not draw anything and does not call OS windowing APIs.

## Shells (native, per OS)

A shell owns everything that is specific to a platform: the notch window and its
behaviour, input, system services, and drawing. It asks the core what to show and
reports user input and system events back.

- **macOS:** Swift. The notch window behaviour is the main risk. Reference notes
  on how another project handles it are in
  [reference/vorssaint-notch.md](reference/vorssaint-notch.md).
- **Linux and Windows:** not chosen. Whether a top-of-screen overlay is possible
  on Wayland is unknown.

## Addon tiers

| | WASM tier | Native tier |
|---|---|---|
| Portability | One build for every OS | One build per OS |
| Use | Portable addons | Complex addons that need OS-specific code |
| Rendering | Described to the shell, which draws it (vocabulary open) | Contract open |
| Access to the system | Only through host capabilities | Contract open |

Both tiers are discovered through the same host and described by the same kind of
manifest. How a Swift native addon on macOS fits is open.

## Compatibility badges

The host shows a badge per OS next to each addon, so the user sees where it
works. How badges are computed is open. The inputs under consideration are the
capabilities an addon requires, the capabilities each shell provides, and, for
native addons, the binaries that are shipped.

## Kept from the earlier design

These ideas are kept, and will be written down precisely in the addon
specification ([specs/MANIFEST.md](specs/MANIFEST.md), awaiting review):

- A manifest declaring identity, version, compatibility, required and optional
  capabilities, and permissions.
- A set of capabilities that the host offers to addons. An addon gets only what
  it declared.
- A crash guard based on per-addon markers. Whether it applies the same way to
  both tiers is open.
- An explicit confirmation before an imported addon is installed. It shows the
  source, the identity and the permissions.
- A semver-versioned public API that only grows within a major version.
- One loading path for bundled and external addons.

## Open points

See the open questions in [DECISIONS.md](DECISIONS.md). They cover the widget
vocabulary for WASM addons, the Rust to Swift bridge, the native addon contract,
badge computation, the Linux and Windows shells, the build entry point, the
license check for dependencies, the first spike, and addon removal and update.
