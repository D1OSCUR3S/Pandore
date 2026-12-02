<p align="center">
  <img src="docs/assets/brand/pandore-logo-wordmark.png" width="420" alt="Pandore logo">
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
- Step 7 (Linux and Windows) is not started. Contributors start at
  [shells/README.md](shells/README.md). What it has to build is in
  [docs/PORTING.md](docs/PORTING.md), and the look every shell keeps is in
  [docs/design/IDENTITY.md](docs/design/IDENTITY.md).
- The API and the addon ABI are unstable (0.x). Releases, when published, are
  prereleases.

## Install (macOS)

Download `Pandore-vX.Y.Z-macos-arm64.dmg` from
[Releases](https://github.com/D1OSCUR3S/Pandore/releases), open it and drag
Pandore to Applications. Apple silicon and macOS 14 or later only. Each `.dmg`
has a `.sha256` file next to it to check the download.

The app is signed with a self-signed certificate, not with a Developer ID, and
is not notarized
([docs/DECISIONS.md](docs/DECISIONS.md)). macOS blocks it on first launch: open
System Settings, Privacy & Security, and click "Open Anyway" for Pandore. Or
remove the quarantine flag from a terminal, then open the app again:

```bash
xattr -dr com.apple.quarantine /Applications/Pandore.app
```

## Releasing

Push a tag `vX.Y.Z`. The tag must match `version` in `[workspace.package]` of
`Cargo.toml` and `CFBundleShortVersionString` in
`shells/macos/Resources/Info.plist`. The
[release workflow](.github/workflows/release.yml) builds `Pandore.app` in a
`.dmg`, and the Linux and Windows shells once their build scripts exist
([shells/README.md](shells/README.md)), then publishes one GitHub Release with
every file, its SHA-256 and generated notes. If one OS fails, nothing is
published. `v0.*` and
`-` suffixed tags are marked as prereleases.

```bash
git tag v0.1.0
```

```bash
git push origin v0.1.0
```

## Build from source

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
