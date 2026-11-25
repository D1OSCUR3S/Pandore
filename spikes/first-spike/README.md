# First spike

Throwaway code for Step 2 of [../../docs/ROADMAP.md](../../docs/ROADMAP.md): a
Rust host, one WASM addon (a counter) and a minimal macOS notch shell. Plan:
[../../docs/spikes/first-spike-plan.md](../../docs/spikes/first-spike-plan.md).
Findings: [../../docs/spikes/first-spike-findings.md](../../docs/spikes/first-spike-findings.md).

To remove the spike, delete this folder.

## Needs

- macOS with Xcode (Swift 6) and Rust (cargo).
- The Rust target `wasm32-unknown-unknown` (`rustup target add wasm32-unknown-unknown`).

## Commands

- `./run.sh`: build the addon, the host and the shell, then start the shell.
  Stop it with Ctrl-C.
- `./run.sh build`: build only.
- `./run.sh test`: build the addon and run the host tests (no UI).

## Layout

- `host/`: Rust host. Manifest validation, wasmi runtime, worker thread, C ABI
  (`host/include/pandore_host.h`).
- `addon-counter/`: the WASM addon, its manifest and its strings.
- `shell-macos/`: SwiftPM executable. Notch panel, widget rendering, event
  forwarding.
