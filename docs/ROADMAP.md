# Roadmap

Proposed order of work for Pandore. The order is a proposal, not a decision:
the decisions are in [DECISIONS.md](DECISIONS.md), and the architecture is in
[ARCHITECTURE.md](ARCHITECTURE.md). There are no dates. Each step has a status
line, and this file is the source of truth for step status.

A step ends when its outputs are reviewed. A step that needs an open question
answered writes the answer in DECISIONS.md first, and removes the question.

Every step states what was verified and on which machine, and what was not.
Nothing is reported as built or tested unless it was.

---

## Step 0: Documentation baseline

Independent project, MIT license, decisions file, target architecture, reference notes,
clean-room policy.

- Status: reviewed by the owner.

## Step 1: Specification of the manifest and capabilities

Write the addon specification, from the ideas kept in DECISIONS.md.

- Status: reviewed by the owner on 2026-11-25; sections 2 to 7 decided
  ([specs/MANIFEST.md](specs/MANIFEST.md)).

- Manifest: fields, validation rules, versioning, how it differs between tiers.
- Capabilities: the list the host offers, how an addon requires or optionally
  uses each one, and how permissions relate to capabilities.
- Compatibility badges: the computation (now decided in specs/MANIFEST.md
  section 4).
- Widget vocabulary and limits for WASM addons (open question "Widget vocabulary for WASM addons"), at least at the level
  needed for the first spike.
- Import and confirmation flow, and the crash guard rules per tier.

Outputs: the specification document, and the answers to the open questions it settles, written in DECISIONS.md.

Risk: specifying too much before anything runs. Keep the spike in view and mark
what only the spike can answer.

## Step 2: First spike

A Rust host, one WASM addon and a minimal macOS notch shell.

- Status: findings reviewed by the owner on 2026-11-25, answers written in
  DECISIONS.md ([spikes/first-spike-findings.md](spikes/first-spike-findings.md)).

- Goal: find out whether the architecture holds, before the core is built for
  real.
- Questions it can answer: the bridge choice and callback threading (now decided: DECISIONS.md "Rust to Swift bridge"),
  the widget round trip, the WASM runtime (now decided: DECISIONS.md "WASM runtime for Step 3"; long term
  still open), and which notch window
  behaviours need which APIs.
- Needs first: build entry point (now decided: DECISIONS.md "Build entry point for the core") and dependency license check
  (now decided: DECISIONS.md "Dependency licenses") for what the spike uses.
- Decided: the spike code is discarded (DECISIONS.md "First spike code").

Risk: notch window behaviour that cannot be reached with documented APIs only.

## Step 3: Rust core

The core as a real component: manifest handling, storage, permissions, event bus,
lifecycle, crash guard, addon host.

- Status: implemented, awaiting review by the owner
  ([core/CORE-PLAN.md](core/CORE-PLAN.md), [core/CORE-FINDINGS.md](core/CORE-FINDINGS.md)).
  Run by the agent on macOS 27.0.1, arm64 (commands and output in the
  findings): clean build, `cargo test` and `cargo test --release` pass,
  formatting and lints clean. Linux and Windows not
  verified.
- Needs: answers from the spike, the specification from Step 1.
- Open: addon removal and update (open question "Addon removal and update").
  Removal was answered by the owner on 2026-11-28
  ([native/OPEN-QUESTIONS-STEP6.md](native/OPEN-QUESTIONS-STEP6.md), N8), not yet
  in DECISIONS.md.

Risk: freezing an interface to the shells too early.

## Step 4: WASM tier

The portable tier: loading WASM addons, the host capabilities they can call, and
the UI description they produce.

- Status: implemented, awaiting review by the owner
  ([wasm/WASM-PLAN.md](wasm/WASM-PLAN.md), [wasm/WASM-FINDINGS.md](wasm/WASM-FINDINGS.md)).
  Run by the agent on macOS 27.0.1, arm64 (commands and output in the
  findings): clean build, `cargo test` and `cargo test --release` pass with the
  reference addons built from source,
  formatting and lints clean in both workspaces. Rendering, input and timing
  need a real shell (Step 5). Linux and Windows not verified.
- Needs: widget vocabulary decided, runtime chosen.
- Output: a small set of reference addons, written to prove the capabilities:
  notes, metrics and AI chat. Terminal does not fit the WASM tier; music was
  not built as a WASM addon (it is a native addon, Step 6).

Risk: a vocabulary too small to be useful, or too large to keep portable.

## Step 5: macOS shell

The Swift shell: the notch window and its behaviours (see the reference notes),
rendering of the widget description, input, system events, and the compatibility
badge in the addon list.

- Status: implemented, awaiting manual verification and review by the owner
  ([shell/SHELL-PLAN.md](shell/SHELL-PLAN.md),
  [shell/SHELL-FINDINGS.md](shell/SHELL-FINDINGS.md),
  [shell/SHELL-MANUAL-CHECKS.md](shell/SHELL-MANUAL-CHECKS.md)). Run by the
  agent on macOS 27.0.1, arm64, Apple M5, notch display only: clean build, Rust and
  Swift tests, localization check; the agent saw placement, the addon list,
  install and a press through accessibility. Hover, typing, displays, Spaces,
  full screen, sleep and lock are not verified.
- Needs: the bridge from the spike.
- Verification needs a real Mac. Compiling is not proof that an interaction
  works.

Risk: the many cases where the notch has to hide or stay (full screen, display
changes, sleep and lock, among others).

## Step 6: Native tier

The contract for native addons (open question "Native addon contract"), how Swift native addons fit, loading,
isolation and signing, and the import flow with confirmation.

- Status: implemented, awaiting manual verification and review by the owner
  ([native/NATIVE-PLAN.md](native/NATIVE-PLAN.md),
  [native/NATIVE-FINDINGS.md](native/NATIVE-FINDINGS.md),
  [native/NATIVE-MANUAL-CHECKS.md](native/NATIVE-MANUAL-CHECKS.md)). Run by
  the agent on macOS 27.0.1, arm64, Apple M5: clean build, `cargo test` and
  `cargo test --release`, `shells/macos/build.sh test`, formatting and lints.
  One process per addon; crash, hang, protocol, undeclared call and changed
  binary handled; memory not limited on macOS; no evidence of an OS sandbox.
  Gatekeeper, download quarantine and on-screen behaviour are not verified.
  Linux and Windows not verified.
  Added since: uninstall of imported addons (both tiers), a pin over every
  package file, optional grant toggles in the addon list, and the Now Playing
  exception of DECISIONS.md. Owner's manual results (2026-11-28 and
  2026-11-29): checks 2, 5 and 17 have a result, check 4 is partial and is to
  run again, the other checks have none.
- Needs: the core and the macOS shell.

Risk: loading third-party native code is the weakest point for safety. The
confirmation sheet and the crash guard are mitigations, not a sandbox.

## Step 7: Linux and Windows

Choose the shells (open question "Linux and Windows shells"), starting with spikes on the overlay behaviour:
Wayland first, since it is the least certain. Then the shells, and the
compatibility badges for these systems.

- Status: not started.
- Needs: the core and the capability model stable enough to be implemented a
  second and third time.

Risk: a top-of-screen overlay may not be available on some systems. The
compatibility badge exists to make that visible instead of hiding it.
