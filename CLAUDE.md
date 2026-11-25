# CLAUDE.md

Guidance for agents working in this repository. Read it fully before changing
anything.

## What this repository is

Pandore is an independent project under the MIT license: a notch app with a Rust
core, native shells per OS and two addon tiers. It is in the design phase. There
is no code yet, only documentation. Notch handling was studied from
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

Other documents:

- `docs/ARCHITECTURE.md`: target architecture.
- `docs/ROADMAP.md`: proposed order of work.
- `docs/reference/vorssaint-notch.md`: reference notes in prose.

## Clean-room policy

- Never paste upstream code into this repository or into prompts.
- Implement from Apple documentation and the reference notes.
- Write any exception in `docs/DECISIONS.md` before it happens.
- Do not fetch or read the upstream source code.
- The reference notes stay in prose: no code, no file paths, no quotes.

## Rules

- Until a decision allows it, only documentation changes. Do not create source
  code, build files or configs.
- Never claim that something was built, run or tested unless it was. There is no
  code, so nothing is.
- Do not use any upstream branding for Pandore: name, logo, icon, bundle
  identifier, signing identity or update feed.
- Write in English. No em dashes: use "-" or ",".
- Documentation tone: plain, no marketing language.

## Git

- Commit messages follow conventional commits, in English, small and focused.
  Example: `docs(roadmap): rewrite around the Rust core`.
- Branch names follow conventional branches, for example `docs/clean-break`.
- Do not commit unless asked. Do not add a co-author trailer.
