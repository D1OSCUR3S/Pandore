# Roadmap

Proposed order of work for Pandore. This is a proposal, not a decision: the
decisions are in [DECISIONS.md](DECISIONS.md), and the architecture is in
[ARCHITECTURE.md](ARCHITECTURE.md). There are no dates. Nothing has started.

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

- Status: written, awaiting review by the owner
  ([specs/MANIFEST.md](specs/MANIFEST.md)).

- Manifest: fields, validation rules, versioning, how it differs between tiers.
- Capabilities: the list the host offers, how an addon requires or optionally
  uses each one, and how permissions relate to capabilities.
- Compatibility badges: the computation (open question "Compatibility badges").
- Widget vocabulary and limits for WASM addons (open question "Widget vocabulary"), at least at the level
  needed for the first spike.
- Import and confirmation flow, and the crash guard rules per tier.

Outputs: the specification document, and the answers to the open questions it settles, written in DECISIONS.md.

Risk: specifying too much before anything runs. Keep the spike in view and mark
what only the spike can answer.

## Step 2: First spike

A Rust host, one WASM addon and a minimal macOS notch shell (open question "First spike").

- Status: implemented, findings awaiting review by the owner
  ([spikes/first-spike-findings.md](spikes/first-spike-findings.md)).

- Goal: find out whether the architecture holds, before the core is built for
  real.
- Questions it can answer: the bridge choice and callback threading (open question "Rust to Swift bridge"),
  the widget round trip, the WASM runtime (open question "WASM runtime"), and which notch window
  behaviours need which APIs.
- Needs first: build entry point (open question "Build entry point") and dependency license check
  (open question "Dependency licenses") for what the spike uses.
- Open: whether the spike code is kept or discarded.

Risk: notch window behaviour that cannot be reached with documented APIs only.

## Step 3: Rust core

The core as a real component: manifest handling, storage, permissions, event bus,
lifecycle, crash guard, addon host.

- Needs: answers from the spike, the specification from Step 1.
- Open: addon removal and update (open question "Addon removal and update").

Risk: freezing an interface to the shells too early.

## Step 4: WASM tier

The portable tier: loading WASM addons, the host capabilities they can call, and
the UI description they produce.

- Needs: widget vocabulary decided, runtime chosen.
- Output: a small set of reference addons, written to prove the capabilities.

Risk: a vocabulary too small to be useful, or too large to keep portable.

## Step 5: macOS shell

The Swift shell: the notch window and its behaviours (see the reference notes),
rendering of the widget description, input, system events, and the compatibility
badge in the addon list.

- Needs: the bridge from the spike.
- Verification needs a real Mac. Compiling is not proof that an interaction
  works.

Risk: the many cases where the notch has to hide or stay (full screen, display
changes, sleep and lock, among others).

## Step 6: Native tier

The contract for native addons (open question "Native addon contract"), how Swift native addons fit, loading,
isolation and signing, and the import flow with confirmation.

- Needs: the core and the macOS shell.

Risk: loading third-party native code is the weakest point for safety. The
confirmation sheet and the crash guard are mitigations, not a sandbox.

## Step 7: Linux and Windows

Choose the shells (open question "Linux and Windows shells"), starting with spikes on the overlay behaviour:
Wayland first, since it is the least certain. Then the shells, and the
compatibility badges for these systems.

- Needs: the core and the capability model stable enough to be implemented a
  second and third time.

Risk: a top-of-screen overlay may not be available on some systems. The
compatibility badge exists to make that visible instead of hiding it.
