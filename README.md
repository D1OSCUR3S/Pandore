<p align="center">
  <img src="docs/assets/brand/pandore-logo-wordmark.svg" width="420" alt="Pandore logo">
</p>

# Pandore

A notch app where every feature is an addon. A Rust core shared by every OS,
native shells for rendering, and two kinds of addons: portable WASM addons and
complex native addons per OS.

## Status

Step status lives in [docs/ROADMAP.md](docs/ROADMAP.md). In short:

- Steps 3 to 6 exist: the Rust core, the WASM tier with three reference
  addons, the macOS shell, and the native tier with two reference addons
  (terminal in Rust, music in Swift). Steps 3 and 4 and the findings of
  Step 5 are reviewed. Step 6 awaits review.
- The shell and the native tier also await manual checks on a real Mac.
- Step 7 (Linux and Windows) is not started. What it has to build is in
  [docs/PORTING.md](docs/PORTING.md), and the look every shell keeps is in
  [docs/design/IDENTITY.md](docs/design/IDENTITY.md).
- The API and the addon ABI are unstable (0.x). Nothing is released.

The core builds and its tests pass on macOS 27.0.1,
arm64, rustc 1.97.1, with the `wasm32-unknown-unknown` target installed.
Other systems are not verified.
`cargo build` and `cargo test` also build the addons in `addons/`, the native
tier crates, its test addons and the terminal addon. From the
repository root:

```bash
cargo build
```

```bash
cargo test
```

```bash
cargo test --release
```

For the addons, from `addons/`:

```bash
cargo clippy --workspace --target wasm32-unknown-unknown -- -D warnings
```

The macOS shell, from the repository root (needs Xcode; tested on
macOS 27.0.1, arm64, Xcode 27.2): build `shells/macos/build/Pandore.app`, run it in the
terminal, or run its tests.

```bash
shells/macos/build.sh build
```

```bash
shells/macos/build.sh run
```

```bash
shells/macos/build.sh test
```

`build` and `test` also build the Swift music addon and assemble the native
packages in `shells/macos/build/native/`. To zip them for a browser download
check:

```bash
shells/macos/build.sh native-archive
```

Security note: a native addon is a program that runs with your rights. It can
read your files and use the network like any app you run. Pandore runs it in
a separate process, asks before installing it, checks that its binary did not
change, and stops it when it crashes or hangs, but none of that is a sandbox
([docs/specs/ADDON-ABI.md](docs/specs/ADDON-ABI.md)).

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

[docs/README.md](docs/README.md) lists every document. The main ones:

- [Decisions](docs/DECISIONS.md): source of truth, with the open questions.
- [Architecture](docs/ARCHITECTURE.md): what exists and how it fits.
- [Roadmap](docs/ROADMAP.md): order of work and step status.
- [Manifest and capabilities](docs/specs/MANIFEST.md) and
  [addon ABI](docs/specs/ADDON-ABI.md): how to write an addon.
- [Visual identity](docs/design/IDENTITY.md): how Pandore looks on every OS.
- [Porting](docs/PORTING.md): Linux and Windows.
- [Dependencies](docs/DEPENDENCIES.md): every dependency and its license.

## Clean-room policy

Never paste upstream code into this repository or into prompts. Implement from
Apple documentation and the reference notes. Write any exception in `docs/DECISIONS.md`.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Report security issues as described
in [SECURITY.md](SECURITY.md), not in public issues.

## License

[MIT](LICENSE). Copyright (c) 2026 D1OSCUR3S.
