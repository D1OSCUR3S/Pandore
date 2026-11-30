# Documentation index

| Document | What it is for |
|---|---|
| [DECISIONS.md](DECISIONS.md) | What is decided and what is open. Source of truth. |
| [ROADMAP.md](ROADMAP.md) | Order of work and the status of each step. |
| [ARCHITECTURE.md](ARCHITECTURE.md) | What exists and how it fits. |
| [specs/MANIFEST.md](specs/MANIFEST.md) | Addon specification: manifest, capabilities, badges, widgets, import, crash guard. |
| [specs/ADDON-ABI.md](specs/ADDON-ABI.md) | How addons of both tiers talk to the host. |
| [design/IDENTITY.md](design/IDENTITY.md) | The visual identity every shell follows. |
| [PORTING.md](PORTING.md) | What a Linux or Windows shell must build. |
| [DEPENDENCIES.md](DEPENDENCIES.md) | Every dependency and its license. |
| [checks/SHELL-MANUAL-CHECKS.md](checks/SHELL-MANUAL-CHECKS.md) | Manual checks of the macOS shell, filled by the owner. |
| [checks/NATIVE-MANUAL-CHECKS.md](checks/NATIVE-MANUAL-CHECKS.md) | Manual checks of the native tier, filled by the owner. |
| [reference/vorssaint-notch.md](reference/vorssaint-notch.md) | How another project handles the notch, in prose. |
| [reference/vorssaint-visual-notes.md](reference/vorssaint-visual-notes.md) | How that project looks, in prose. Decides nothing for Pandore. |

The step plans, questions and findings of Steps 2 to 6 were deleted on
2026-11-30 and stay in git; DECISIONS.md, "How this file is maintained", says
how to read them.

## Reading order

1. [../README.md](../README.md): the project and its commands.
2. [DECISIONS.md](DECISIONS.md).
3. [ARCHITECTURE.md](ARCHITECTURE.md).
4. [specs/MANIFEST.md](specs/MANIFEST.md), then
   [specs/ADDON-ABI.md](specs/ADDON-ABI.md).
5. [ROADMAP.md](ROADMAP.md).
6. For a new shell: [PORTING.md](PORTING.md) and
   [design/IDENTITY.md](design/IDENTITY.md).
7. [../CLAUDE.md](../CLAUDE.md): rules for agents working in this repository.

## Status words

- **Proposed**: written by an agent, not validated.
- **Decided**: written in DECISIONS.md.
- **Implemented**: the code exists.
- **Run by the agent**: an agent ran the command, on a machine it names.
- **Checked by the owner**: a result the owner filled in a manual checklist.
- **Not started**: no work on the step.

## Terms

- **Addon**: a feature loaded by the host. The docs do not use "plugin" or
  "module" for it. A "module" is a WASM file; in the shell's UI, "module" is
  what the panel shows for one addon.
- **Tier**: WASM (portable) or native (one build per OS).
- **Shell**: the native app for one OS: window, input, drawing, services.
- **Capability provider**: where a capability comes from: `core`, `shell`,
  `open` or `os` (`crates/pandore-core/data/catalog.toml`).
- **Badge states**: works, partial, does not work, no binary, unknown (spec
  section 4).
- **Addon states**: discovered, validated, rejected, awaiting confirmation,
  starting, running, disabled, failed, quarantined
  (`crates/pandore-core/src/lifecycle.rs`).
- **Crash-guard quarantine** versus **download quarantine**: the addon state
  after repeated failures, versus the attribute an OS puts on downloaded
  files (`com.apple.quarantine` on macOS).
- **Confirmation**: what the user sees before an imported addon is installed
  (spec section 6).

## Assets

`assets/brand/` holds the logo files (see
[design/IDENTITY.md](design/IDENTITY.md) section 2). `shells/macos/build.sh`
reads this folder when it builds the app: do not move it.
