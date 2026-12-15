<p align="center">
  <img src="docs/assets/brand/pandore-logo-wordmark.png" width="420" alt="Pandore logo">
</p>

<p align="center">
  <strong>A notch app where every feature is an addon.</strong><br>
  A Rust core shared by every OS, native shells for rendering,<br>
  portable WASM addons and native addons per OS.
</p>

<p align="center">
  <a href="https://github.com/D1OSCUR3S/Pandore/releases"><img alt="Release" src="https://img.shields.io/github/v/release/D1OSCUR3S/Pandore?include_prereleases&style=flat-square&label=release"></a>
  <a href="https://github.com/D1OSCUR3S/Pandore/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/D1OSCUR3S/Pandore/ci.yml?style=flat-square&label=CI"></a>
  <img alt="Platform" src="https://img.shields.io/badge/macOS-14%2B%20·%20Apple%20silicon-black?style=flat-square&logo=apple">
  <img alt="Rust" src="https://img.shields.io/badge/core-Rust-B7410E?style=flat-square&logo=rust">
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue?style=flat-square"></a>
</p>

<p align="center">
  <a href="#install-macos">Install</a> ·
  <a href="#addons-and-the-marketplace">Addons</a> ·
  <a href="#build-from-source">Build</a> ·
  <a href="#documents">Docs</a> ·
  <a href="CONTRIBUTING.md">Contributing</a> ·
  <a href="https://github.com/D1OSCUR3S/Pandore-Marketplace"><strong>Marketplace</strong></a>
</p>

---

## Addons and the Marketplace

Pandore ships empty: every feature is an addon you install from the store.
The official addon source is
**[Pandore Marketplace](https://github.com/D1OSCUR3S/Pandore-Marketplace)**.
None is bundled or installed by default.

| Tier | Runs as | Portable |
| --- | --- | --- |
| **WASM** | WebAssembly module run by the host | every OS |
| **Native** | separate process, per OS binary | one OS per binary |

The host shows a compatibility badge per OS next to each addon. To publish
your own addon, see the
[Marketplace README](https://github.com/D1OSCUR3S/Pandore-Marketplace#readme),
the [manifest spec](docs/specs/MANIFEST.md) and the
[addon ABI](docs/specs/ADDON-ABI.md).

> [!WARNING]
> A native addon is a program that runs with your rights. It can read your
> files and use the network like any app you run. Pandore runs it in a
> separate process, asks before installing it, checks that its binary did not
> change, and stops it when it crashes or hangs, but none of that is a sandbox
> ([docs/specs/ADDON-ABI.md](docs/specs/ADDON-ABI.md)).

## Status

Step status lives in [docs/ROADMAP.md](docs/ROADMAP.md). In short:

- Steps 3 to 6 exist: the Rust core, the WASM tier with three reference
  addons, the macOS shell, and the native tier with two reference addons
  (terminal in Rust, music in Swift). Steps 3 and 4 and the findings of
  Step 5 are reviewed. Step 6 awaits review.
- The shell and the native tier also await manual checks on a real Mac.
- Step 7 (Linux and Windows): Windows has an overlay spike and a toolkit
  (Win32 with Direct2D, in Rust) and no shell code yet; Linux is not started.
  Contributors start at
  [shells/README.md](shells/README.md). What it has to build is in
  [docs/PORTING.md](docs/PORTING.md), and the look every shell keeps is in
  [docs/design/IDENTITY.md](docs/design/IDENTITY.md).

> [!NOTE]
> The API and the addon ABI are unstable (0.x). Releases, when published, are
> prereleases.

## Install (macOS)

Download `Pandore-vX.Y.Z-macos-arm64.dmg` from
[Releases](https://github.com/D1OSCUR3S/Pandore/releases), open it and drag
Pandore to Applications. Apple silicon and macOS 14 or later only. Each `.dmg`
has a `.sha256` file next to it to check the download.

> [!IMPORTANT]
> The app is signed with a self-signed certificate, not with a Developer ID,
> and is not notarized ([docs/DECISIONS.md](docs/DECISIONS.md)). macOS blocks
> it on first launch: open **System Settings**, **Privacy & Security**, and click
> **Open Anyway** for Pandore. Or remove the quarantine flag from a terminal,
> then open the app again:
>
> ```bash
> xattr -dr com.apple.quarantine /Applications/Pandore.app
> ```

## Build from source

The core builds and its tests pass on macOS 27.0.1, arm64, rustc 1.97.1, with
the `wasm32-unknown-unknown` target installed. Other systems are not verified.
`cargo build` and `cargo test` also build the addons in `addons/`, the native
tier crates, its test addons and the terminal addon.

**Core**, from the repository root:

```bash
cargo build
```

```bash
cargo test
```

```bash
cargo test --release
```

**WASM addons**, from `addons/`:

```bash
cargo clippy --workspace --target wasm32-unknown-unknown -- -D warnings
```

**macOS shell**, from the repository root (needs Xcode; tested on macOS
27.0.1, arm64, Xcode 27.2). Build `shells/macos/build/Pandore.app`, run it in
the terminal, or run its tests:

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

<details>
<summary><strong>Releasing</strong></summary>

<br>

Push a tag `vX.Y.Z`. The tag must match `version` in `[workspace.package]` of
`Cargo.toml` and `CFBundleShortVersionString` in
`shells/macos/Resources/Info.plist`. The
[release workflow](.github/workflows/release.yml) builds `Pandore.app` in a
`.dmg`, and the Linux and Windows shells once their build scripts exist
([shells/README.md](shells/README.md)), then publishes one GitHub Release with
every file, its SHA-256 and generated notes. If one OS fails, nothing is
published. `v0.*` and `-` suffixed tags are marked as prereleases.

```bash
git tag v0.1.0
```

```bash
git push origin v0.1.0
```

</details>

## Direction

- **Core logic in Rust**: addon host, manifest, event bus, storage,
  permissions, lifecycle, crash guard.
- **Rendering is native per OS**: the macOS shell is Swift. The Windows shell
  will be Rust with Win32 and Direct2D. The Linux shell is not chosen yet.
- **Compatibility badges**: the host shows one per OS next to each addon.

## Documents

[docs/README.md](docs/README.md) lists every document. The main ones:

| Document | What it covers |
| --- | --- |
| [Decisions](docs/DECISIONS.md) | Source of truth, with the open questions |
| [Architecture](docs/ARCHITECTURE.md) | What exists and how it fits |
| [Roadmap](docs/ROADMAP.md) | Order of work and step status |
| [Manifest and capabilities](docs/specs/MANIFEST.md) | How to write an addon manifest |
| [Addon ABI](docs/specs/ADDON-ABI.md) | How addons talk to the host |
| [Visual identity](docs/design/IDENTITY.md) | How Pandore looks on every OS |
| [Porting](docs/PORTING.md) | Linux and Windows |
| [Dependencies](docs/DEPENDENCIES.md) | Every dependency and its license |

## Clean-room policy

Never paste upstream code into this repository or into prompts. Implement from
Apple documentation and the reference notes. Write any exception in
`docs/DECISIONS.md`.

Pandore is an independent project. Notch handling was studied from
[vorssaint-utils](https://github.com/vorssaint/vorssaint-utils); see
[docs/reference/vorssaint-notch.md](docs/reference/vorssaint-notch.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Report security issues as described
in [SECURITY.md](SECURITY.md), not in public issues.

## License

[MIT](LICENSE). Copyright (c) 2026 D1OSCUR3S.
