<p align="center">
  <img src="docs/assets/brand/pandore-logo-wordmark.svg" width="420" alt="Pandore logo">
</p>

# Pandore

A notch app where every feature is an addon. A Rust core shared by every OS,
native shells for rendering, and two kinds of addons: portable WASM addons and
complex native addons per OS.

## Status

Design phase. There is no code yet, only documentation. Nothing is built, run or
tested, and nothing is released.

Pandore is an independent project. Notch handling was studied from
[vorssaint-utils](https://github.com/vorssaint/vorssaint-utils); see
[docs/reference/vorssaint-notch.md](docs/reference/vorssaint-notch.md).

## Direction

- Core logic in Rust: addon host, manifest, event bus, storage, permissions,
  lifecycle, crash guard.
- Rendering is native per OS. The macOS shell is Swift. The Linux and Windows
  shells are not chosen yet.
- The host shows a compatibility badge per OS next to each addon.

## Documents

- [Decisions](docs/DECISIONS.md): source of truth, with the open questions.
- [Architecture](docs/ARCHITECTURE.md): the target architecture.
- [Roadmap](docs/ROADMAP.md): proposed order of work.
- [Manifest and capabilities](docs/specs/MANIFEST.md): addon specification, awaiting review.
- [Reference notes](docs/reference/vorssaint-notch.md): how another project
  handles the notch, in prose.

## Clean-room policy

Never paste upstream code into this repository or into prompts. Implement from
Apple documentation and the reference notes. Write any exception in `docs/DECISIONS.md`.

## License

[MIT](LICENSE). Copyright (c) 2026 D1OSCUR3S.
