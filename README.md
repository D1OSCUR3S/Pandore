<p align="center">
  <img src="docs/assets/brand/pandore-logo-wordmark.svg" width="420" alt="Pandore logo">
</p>

# Pandore

A notch app where every feature is an addon. A Rust core shared by every OS,
native shells for rendering, and two kinds of addons: portable WASM addons and
complex native addons per OS.

## Status

The Rust core exists (Step 3 of the roadmap), the WASM tier with three
reference addons exists (Step 4), and a macOS shell exists (Step 5); all three
await review by the owner, and the shell awaits manual checks on a real Mac
([docs/shell/SHELL-MANUAL-CHECKS.md](docs/shell/SHELL-MANUAL-CHECKS.md)). The
API and the addon ABI are unstable (0.x). Nothing is released.

The core builds and its tests pass on macOS 27.0.1, arm64, rustc 1.97.1, with
the `wasm32-unknown-unknown` target installed. Other systems are not verified.
`cargo build` and `cargo test` also build the addons in `addons/`. From the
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

The macOS shell, from the repository root (needs Xcode; verified on macOS
27.0.1, arm64, Xcode 27.2): build `shells/macos/build/Pandore.app`, run it in the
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

`spikes/first-spike/` is the first spike, kept read-only as a reference until
Step 3 is reviewed.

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
- [Manifest and capabilities](docs/specs/MANIFEST.md): addon specification.
- [Core plan](docs/core/CORE-PLAN.md) and [core findings](docs/core/CORE-FINDINGS.md):
  Step 3.
- [WASM plan](docs/wasm/WASM-PLAN.md) and [WASM findings](docs/wasm/WASM-FINDINGS.md):
  Step 4.
- [Shell plan](docs/shell/SHELL-PLAN.md), [shell findings](docs/shell/SHELL-FINDINGS.md)
  and [manual checks](docs/shell/SHELL-MANUAL-CHECKS.md): Step 5.
- [Reference notes](docs/reference/vorssaint-notch.md): how another project
  handles the notch, in prose.

## Clean-room policy

Never paste upstream code into this repository or into prompts. Implement from
Apple documentation and the reference notes. Write any exception in `docs/DECISIONS.md`.

## License

[MIT](LICENSE). Copyright (c) 2026 D1OSCUR3S.
