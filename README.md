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
  (terminal in Rust, music in Swift). The owner reviewed Steps 3 and 4 and the
  findings of Step 5 on 2026-11-29. Step 6 awaits review.
- The shell and the native tier also await manual checks on a real Mac
  ([docs/shell/SHELL-MANUAL-CHECKS.md](docs/shell/SHELL-MANUAL-CHECKS.md),
  [docs/native/NATIVE-MANUAL-CHECKS.md](docs/native/NATIVE-MANUAL-CHECKS.md)).
- Step 7 (Linux and Windows) is not started.
- The API and the addon ABI are unstable (0.x). Nothing is released.

The core builds and its tests pass when run by the agent on macOS 27.0.1,
arm64, rustc 1.97.1, with the `wasm32-unknown-unknown` target installed
(output in the findings of each step). Other systems are not verified.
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

The macOS shell, from the repository root (needs Xcode; run by the agent on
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
([docs/native/NATIVE-FINDINGS.md](docs/native/NATIVE-FINDINGS.md)).

The first spike's code was deleted after the Step 3 review; it stays in the git
history, and its documents are in `docs/spikes/`.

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

- [Documentation index](docs/README.md): every document, the step table and
  the status words.
- [Decisions](docs/DECISIONS.md): source of truth, with the open questions.
- [Architecture](docs/ARCHITECTURE.md): what exists and the target.
- [Roadmap](docs/ROADMAP.md): proposed order of work, and step status.
- [Manifest and capabilities](docs/specs/MANIFEST.md): addon specification.
- [First spike plan](docs/spikes/first-spike-plan.md),
  [findings](docs/spikes/first-spike-findings.md) and
  [manual checks](docs/spikes/FIRST-SPIKE-MANUAL-CHECKS.md): Step 2.
- [Core plan](docs/core/CORE-PLAN.md) and [core findings](docs/core/CORE-FINDINGS.md):
  Step 3.
- [WASM plan](docs/wasm/WASM-PLAN.md) and [WASM findings](docs/wasm/WASM-FINDINGS.md):
  Step 4.
- [Shell plan](docs/shell/SHELL-PLAN.md), [shell findings](docs/shell/SHELL-FINDINGS.md)
  and [manual checks](docs/shell/SHELL-MANUAL-CHECKS.md): Step 5.
- [Native plan](docs/native/NATIVE-PLAN.md), [native findings](docs/native/NATIVE-FINDINGS.md)
  and [manual checks](docs/native/NATIVE-MANUAL-CHECKS.md): Step 6.
- [Reference notes](docs/reference/vorssaint-notch.md): how another project
  handles the notch, in prose.

## Clean-room policy

Never paste upstream code into this repository or into prompts. Implement from
Apple documentation and the reference notes. Write any exception in `docs/DECISIONS.md`.

## License

[MIT](LICENSE). Copyright (c) 2026 D1OSCUR3S.
