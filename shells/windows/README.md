# Windows shell

Not started (Step 7). Start with [../README.md](../README.md), then
[docs/PORTING.md](../../docs/PORTING.md).

## Open for Windows

- Toolkit: Win32, WinUI or another native one (DECISIONS.md, "Linux and
  Windows shells").
- Overlay: a layered topmost popup at the top edge (`WS_EX_TOPMOST`,
  `WS_EX_NOACTIVATE`, `WS_EX_TOOLWINDOW`). Whether it shows on every virtual
  desktop is unverified. Windows has no top bar: the closed height is to decide
  in the spike (IDENTITY.md keeps 180 wide, radius 10).
- Packaging and signing: zip, MSI or MSIX; Authenticode or none.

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
