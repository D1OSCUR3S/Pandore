# Roadmap

Proposed order of work for Pandore. The order is a proposal, not a decision:
the decisions are in [DECISIONS.md](DECISIONS.md), and the architecture is in
[ARCHITECTURE.md](ARCHITECTURE.md). There are no dates. This file is the
source of truth for step status.

A step ends when its outputs are reviewed. A step that needs an open question
answered writes the answer in DECISIONS.md first, and removes the question.

Every step states what was verified and on which machine, and what was not.
Nothing is reported as built or tested unless it was.

The plans, questions and findings of Steps 2 to 6, with the commands and
outputs behind the statuses below, were deleted on 2026-11-30 and stay in git
(DECISIONS.md, "How this file is maintained"). What is still true from them
is in DECISIONS.md, ARCHITECTURE.md and the specs.

## Status

| Step | Status |
|---|---|
| 0. Documentation baseline | Reviewed by the owner |
| 1. Specification | Reviewed by the owner on 2026-11-25 |
| 2. First spike | Findings reviewed by the owner on 2026-11-25; code and documents deleted |
| 3. Rust core | Implemented, reviewed by the owner on 2026-11-29 |
| 4. WASM tier | Implemented, reviewed by the owner on 2026-11-29 |
| 5. macOS shell | Implemented, findings reviewed by the owner on 2026-11-29; awaiting manual verification |
| 6. Native tier | Implemented, awaiting manual verification and review by the owner |
| 7. Linux and Windows | Windows: overlay spike and toolkit done on 2026-12-15, no shell code yet. Linux: not started |

---

## Step 0: Documentation baseline

Independent project, MIT license, decisions file, architecture, reference
notes, clean-room policy.

## Step 1: Specification

The addon specification: [specs/MANIFEST.md](specs/MANIFEST.md), sections 2 to
7 decided.

## Step 2: First spike

A Rust host, one WASM addon and a minimal macOS notch shell, to see whether the
architecture holds. It settled the bridge, the WASM runtime and the build entry
point (DECISIONS.md). Its code was discarded, as decided.

## Step 3: Rust core

Manifest, storage, permissions, event bus, lifecycle, crash guard, addon host.

- Run by the agent on macOS 27.0.1, arm64: clean build, `cargo test` and
  `cargo test --release` pass, formatting and lints clean. Linux and Windows
  not verified.
- Addon update from a source: decided and implemented on 2026-12-01
  (DECISIONS.md, "Addon update").

## Step 4: WASM tier

Loading WASM addons, their host capabilities and the widget tree. Reference
addons: notes, metrics.

- Run by the agent on macOS 27.0.1, arm64: clean build, `cargo test` and
  `cargo test --release` pass with the reference addons built from source,
  formatting and lints clean in both workspaces. Linux and Windows not
  verified.

## Step 5: macOS shell

The Swift shell: notch window and behaviours, widget rendering, input, system
events, settings and confirmation windows, badges.

- Run by the agent on macOS 27.0.1, arm64, Apple M5, notch display only:
  clean build, Rust and Swift tests, localization check. The agent saw
  placement, the addon list, install and a press through accessibility.
- Not verified: hover, typing, displays, Spaces, full screen, sleep and lock.
- Risk: the many cases where the notch has to hide or stay.

## Step 6: Native tier

The contract for native addons ([specs/ADDON-ABI.md](specs/ADDON-ABI.md)),
Swift native addons, loading, isolation and signing, import with
confirmation. Reference addons: terminal (Rust) and music (Swift).

- Run by the agent on macOS 27.0.1, arm64, Apple M5: clean build, `cargo
  test` and `cargo test --release`, `shells/macos/build.sh test`, formatting
  and lints. One process per addon; crash, hang, protocol, undeclared call
  and changed binary handled; memory not limited on macOS; no OS sandbox.
- Added since: uninstall of imported addons (both tiers), a pin over every
  package file, the Now Playing exception of DECISIONS.md.
- Owner's manual results (2026-11-28 and 2026-11-29): the download quarantine
  stays on an extracted binary, the terminal runs commands, and media control
  works with Spotify, Music and Deezer. Gatekeeper blocked the downloaded
  terminal; the notice it gave is fixed and not checked again.
- Not verified: Gatekeeper, download quarantine, on-screen behaviour, Linux
  and Windows.
- Risk: third-party native code is the weakest point for safety. The
  confirmation and the crash guard are mitigations, not a sandbox.

## Step 7: Linux and Windows

Spikes on the overlay window, Wayland first, then the choice of toolkits, the
core changes, the shells and their badges. The work list is
[PORTING.md](PORTING.md); the look is [design/IDENTITY.md](design/IDENTITY.md).
The Windows overlay spike and the Windows toolkit are done (2026-12-15,
DECISIONS.md, "Windows shell"); the core changes and the shell are next there.

- Needs: the core and the capability model stable enough to be implemented a
  second and third time.
- Risk: a top-of-screen overlay may not be available on some systems. The
  compatibility badge makes that visible instead of hiding it.
