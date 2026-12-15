# CLAUDE.md

Guidance for agents working in this repository. Read it fully before changing
anything.

## What this repository is

Pandore is an independent project under the MIT license: a notch app with a Rust
core, native shells per OS and two addon tiers. The Rust core exists in
`crates/` and the WASM tier with reference addons in `addons/` (unstable 0.x
API and ABI), the macOS shell in `shells/macos/` (Step 5, awaiting manual
checks), and the native tier in `crates/pandore-native*` with reference addons
in `addons-native/` (Step 6, awaiting manual checks). Step 7 (Linux and
Windows) is not started. A native addon runs with
the user's rights: the native tier is not a sandbox, and no code, document or
UI string may say it is. Notch handling was studied from
[vorssaint-utils](https://github.com/vorssaint/vorssaint-utils); see
[docs/reference/vorssaint-notch.md](docs/reference/vorssaint-notch.md).

## Source of truth

`docs/DECISIONS.md` holds what is decided and what is open. It contains current
information only, no numbered entries and no history (git keeps it).

If a request or a file contradicts something written there, do not pick a side:
point out the conflict to the user. If the user confirms the change, delete the
information that is no longer valid and write the new one, in the same change.

Do not invent decisions. What is not decided goes under "Open questions", with the
options considered.

Other documents (index: `docs/README.md`):

- `docs/ARCHITECTURE.md`: current and target architecture.
- `docs/ROADMAP.md`: proposed order of work, and the source of truth for step
  status.
- `docs/specs/MANIFEST.md`: addon specification.
- `docs/specs/ADDON-ABI.md`: how addons of both tiers talk to the host.
- `docs/specs/SOURCES.md`: addon sources, the index format and the store.
- `docs/design/IDENTITY.md`: the visual identity. Every shell follows it; a
  change to a value is made there and in the macOS shell together.
- `docs/PORTING.md`: what a Linux or Windows shell must build (Step 7).
- `docs/DEPENDENCIES.md`: every dependency with its license.
- `docs/reference/vorssaint-notch.md`: reference notes in prose.
- `docs/reference/vorssaint-visual-notes.md`: visual notes in prose, observed
  from the running app under the 2026-11-29 exception in `docs/DECISIONS.md`.

## Clean-room policy

- Never paste upstream code into this repository or into prompts.
- Implement from Apple documentation and the reference notes.
- Write any exception in `docs/DECISIONS.md` before it happens.
- The upstream source code may be read to understand a feature
  (`docs/DECISIONS.md`, "Reading upstream source"). Nothing from it is copied;
  what is learned goes into the reference notes in prose.
- The reference notes stay in prose: no code, no file paths, no quotes.

## Rules

- Code is allowed only where a decision allows it: today the core workspace
  (root `Cargo.toml`, `Cargo.lock`, `crates/`), `addons/`, `addons-native/`
  (DECISIONS.md "Native tier from Step 6"), and the macOS shell in
  `shells/macos/` (DECISIONS.md "macOS shell from Step 5"). Code in
  `shells/linux/` and `shells/windows/` is allowed once DECISIONS.md records
  that shell's toolkit; until then only the READMEs exist there
  (`shells/README.md`).
- The macOS shell uses documented Apple APIs only, no private API other than
  the exceptions in `docs/DECISIONS.md` (the notch overlay Space), and no
  Swift package without the owner's validation.
- Never claim that something was built, run or tested unless it was run in the
  same session, with the command, its output and the machine.
- Dependencies follow the decided license list in `docs/DECISIONS.md`, pinned
  exactly, each listed with its license in `docs/DEPENDENCIES.md`.
- Step plans, questions and findings are not kept in `docs/` once a step is
  reviewed: what stays true goes into DECISIONS.md, ARCHITECTURE.md or the
  specs, and git keeps the rest.
- Every string the core shows to users is a localization key plus parameters.

## Commands

Run from the repository root (run by the agent on macOS 27.0.1, arm64, rustc
1.97.1):

- `cargo build`
- `cargo test`, and `cargo test --release` (the fuel limit must hold in the
  shipping profile)
- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets -- -D warnings`

`cargo build` and `cargo test` also build `addons/` for `wasm32-unknown-unknown`
(target must be installed), and the native tier: `crates/pandore-native*`, its
test addons and `addons-native/terminal`. From `addons/`:

- `cargo fmt --all --check`
- `cargo clippy --workspace --target wasm32-unknown-unknown -- -D warnings`

The macOS shell, from the repository root (run by the agent on macOS 27.0.1,
arm64, Xcode 27.2, Swift 6.4.2):

- `shells/macos/build.sh build`: core bridge, addons, shell, `Pandore.app`
- `shells/macos/build.sh run`: build, then run in the terminal
- `shells/macos/build.sh test`: `pandore-ffi` tests, Swift tests, localization
  check, then the Swift music addon and its protocol test
- `shells/macos/build.sh dmg OUT.dmg`: pack the built `Pandore.app` in the
  styled install disk image (drives Finder, run from a logged-in session)
- `shells/macos/build.sh native-archive`: build, then zip the terminal package
  in `shells/macos/build/native/`

Other rules:

- Do not use any upstream branding for Pandore: name, logo, icon, bundle
  identifier, signing identity or update feed.
- Write in English. No em dashes: use "-" or ",".
- Documentation tone: plain, no marketing language.

## Git

- Commit messages follow conventional commits, in English, small and focused.
  Example: `docs(roadmap): rewrite around the Rust core`.
- Branch names follow conventional branches, for example `docs/clean-break`.
- Do not commit unless asked. Do not add a co-author trailer.
- Work goes through `dev`: no commit on `main` except a hotfix, no merge
  without a pull request, and nothing is written directly on `dev`. Each topic
  has its own branch, started from `dev`, never from another topic branch.
  The pull request targets `dev`; once merged, the next branch starts from
  `dev` again. Several topic branches may be open at once if their subjects
  differ, to avoid conflicts.
