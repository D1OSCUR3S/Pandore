# Windows shell

Step 7, Windows. The overlay spike is done and the toolkit is decided
(DECISIONS.md, "Windows shell"). No shell code exists yet. Start with
[../README.md](../README.md), then [docs/PORTING.md](../../docs/PORTING.md).

## Decided

- Toolkit: Win32 with Direct2D and DirectWrite, in Rust.
- Overlay: one layered topmost window (`WS_EX_LAYERED`, `WS_EX_TOPMOST`,
  `WS_EX_NOACTIVATE`, `WS_EX_TOOLWINDOW`). What the spike verified, and what it
  did not, is in PORTING.md section 3.6.
- Look: the closed state is a shadow in the Windows accent color, not the
  black shape of macOS, and the open panel follows the Windows theme, font
  and transparency setting. Its values are in
  [design/IDENTITY.md](../../docs/design/IDENTITY.md) section 9.

## Open for Windows

- Wings beyond one slot, how a wing takes its click, reading the desktop and
  the OS look, the binding crate and the cases not verified: DECISIONS.md,
  "Windows shell, left open".
- Packaging and signing: zip, MSI or MSIX; Authenticode or none (DECISIONS.md,
  "Build entry point for the shells").

## Core and addons on Windows

The CI job `core-windows` builds and tests the core on `windows-latest` and
passes, without the terminal addon and `pandore-native-tests`. That does not
cover this list, which is still to do (PORTING.md section 4):

- `crates/pandore-native`: process group, kill, exit report and `setrlimit`
  are `cfg(unix)`. Windows needs a job object, and its own environment allow
  list (`USERPROFILE`, `TEMP`, `TMP`, `SystemRoot`, `PATH`, to decide).
- `crates/pandore-core/src/binary.rs`: add the PE header check with the local
  architecture, with crafted-header tests.
- Storage writes by rename: test a rename over an open file.
- `addons-native/terminal` depends on `libc` and a POSIX pseudo-terminal: port
  it to ConPTY, or ship no Windows binary. The CI job excludes it for now.

When the terminal addon builds on Windows, remove `--exclude pandore-terminal`
from `core-windows` in `.github/workflows/ci.yml`.

## Files to add

- `build.ps1` with `build`, `test` and `package` (contract in
  [../README.md](../README.md)). CI turns on when it exists.
- The shell sources, its tests and its translations of the host keys
  (English and French), with a localization check.
- `.gitignore` entries for `shells/windows/build` and the toolkit's build
  folders, in the root `.gitignore`.
