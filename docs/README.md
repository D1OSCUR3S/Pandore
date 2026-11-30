# Documentation index

Where each document lives and what it is for.

- [DECISIONS.md](DECISIONS.md) decides. It holds what is decided and what is
  open.
- [ROADMAP.md](ROADMAP.md) holds the status of each step.
- [ARCHITECTURE.md](ARCHITECTURE.md) describes what exists and how it fits.
- [specs/MANIFEST.md](specs/MANIFEST.md) is the addon specification.
- The files under `spikes/`, `core/`, `wasm/`, `shell/` and `native/` are the
  working files of each step: plans, open questions, findings and manual
  checklists. Plans, questions and findings are history. A decision in them
  counts only once it is written in DECISIONS.md.

## Reading order

1. [../README.md](../README.md): the project and its commands.
2. [DECISIONS.md](DECISIONS.md).
3. [ARCHITECTURE.md](ARCHITECTURE.md).
4. [specs/MANIFEST.md](specs/MANIFEST.md).
5. [ROADMAP.md](ROADMAP.md).
6. [../CLAUDE.md](../CLAUDE.md): rules for agents working in this repository.

## Steps

Status copied from [ROADMAP.md](ROADMAP.md). If the two differ, ROADMAP.md
applies.

| Step | Status | Plan | Questions | Findings | Manual checks |
|---|---|---|---|---|---|
| 0. Documentation baseline | Reviewed by the owner | | | | |
| 1. Specification | Reviewed by the owner on 2026-11-25 | | | [specs/MANIFEST.md](specs/MANIFEST.md) | |
| 2. First spike | Findings reviewed by the owner on 2026-11-25 | [plan](spikes/first-spike-plan.md) | | [findings](spikes/first-spike-findings.md) | [checks](spikes/FIRST-SPIKE-MANUAL-CHECKS.md) |
| 3. Rust core | Implemented, reviewed by the owner on 2026-11-29 | [plan](core/CORE-PLAN.md) | [Q1 to Q18](core/OPEN-QUESTIONS-STEP3.md) | [findings](core/CORE-FINDINGS.md) | |
| 4. WASM tier | Implemented, reviewed by the owner on 2026-11-29 | [plan](wasm/WASM-PLAN.md) | [W1 to W16](wasm/OPEN-QUESTIONS-STEP4.md) | [findings](wasm/WASM-FINDINGS.md) | |
| 5. macOS shell | Implemented, findings reviewed by the owner on 2026-11-29; awaiting manual verification | [plan](shell/SHELL-PLAN.md) | [S1 to S17](shell/OPEN-QUESTIONS-STEP5.md) | [findings](shell/SHELL-FINDINGS.md) | [checks](shell/SHELL-MANUAL-CHECKS.md) |
| 6. Native tier | Implemented, awaiting manual verification and review by the owner | [plan](native/NATIVE-PLAN.md) | [N1 to N16](native/OPEN-QUESTIONS-STEP6.md) | [findings](native/NATIVE-FINDINGS.md) | [checks](native/NATIVE-MANUAL-CHECKS.md) |
| 7. Linux and Windows | Not started | | | | |

The first spike code was deleted on 2026-11-29 (DECISIONS.md "First spike
code"); it stays in the git history.

## Status words

- **Proposed**: written by an agent, not validated.
- **Validated by the owner**: the owner said yes, recorded in a working file.
  Not a decision until it is in DECISIONS.md.
- **Decided**: written in DECISIONS.md.
- **Implemented**: the code exists.
- **Run by the agent**: an agent ran the command; the output and the machine
  are in the step's findings.
- **Checked by the owner**: a result the owner filled in a manual checklist.
- **Not started**: no work on the step.

## Terms

- **Addon**: a feature loaded by the host. The docs do not use "plugin" or
  "module" for it. A "module" is a WASM file.
- **Tier**: WASM (portable) or native (one build per OS).
- **Capability provider**: where a capability comes from. The spec names core
  and shell (spec section 3); the catalog data also uses `open` and `os`
  (`crates/pandore-core/data/catalog.toml`).
- **Badge states**: works, partial, does not work, no binary, unknown (spec
  section 4).
- **Addon states**: the spec names enabled, disabled and quarantined (section
  7). The code has nine (`crates/pandore-core/src/lifecycle.rs`).
- **Crash-guard quarantine** versus **download quarantine**: the addon state
  after repeated failures, versus the `com.apple.quarantine` attribute that
  macOS puts on downloaded files.
- **Confirmation**: what the user sees before an imported addon is installed
  (spec section 6).

## Reference notes and clean-room policy

[reference/vorssaint-notch.md](reference/vorssaint-notch.md) describes in prose
how another project handles the notch, and
[reference/vorssaint-visual-notes.md](reference/vorssaint-visual-notes.md) how
its notch and settings look. The clean-room policy is in
[DECISIONS.md](DECISIONS.md), "Project and license".

## Assets

`assets/brand/` holds the logo files. `shells/macos/build.sh` reads this folder
when it builds the app: do not move it.
