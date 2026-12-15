# Windows shell

Step 7, Windows. The overlay spike is done and the toolkit is decided
(DECISIONS.md, "Windows shell"). The shell crate has its logic outside Win32,
and the window with its drawing. The core is linked and runs; the widget tree and the
`Addons` page are still to do. The core runs behind the window with the WASM runtime only; the native tier waits for the job object (below). Start with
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
  the OS look and the cases not verified: DECISIONS.md, "Windows shell, left
  open".
- Packaging and signing: zip, MSI or MSIX; Authenticode or none (DECISIONS.md,
  "Build entry point for the shells").

## Core and addons on Windows

The CI job `core-windows` checks the format and the lints, and tests the core
in debug and release on `windows-latest`, without the terminal addon and
`pandore-native-tests`. The PE binary check, the storage rename and the log
sink are done. That does not cover this list, which is still to do
(PORTING.md section 4):

- `crates/pandore-native`: process group, kill, exit report and `setrlimit`
  are `cfg(unix)`. Windows needs a job object, and its own environment allow
  list (`USERPROFILE`, `TEMP`, `TMP`, `SystemRoot`, `PATH`, to decide).
- `addons-native/terminal` depends on `libc` and a POSIX pseudo-terminal: port
  it to ConPTY, or ship no Windows binary. The CI job excludes it for now.

When the terminal addon builds on Windows, remove `--exclude pandore-terminal`
from `core-windows` in `.github/workflows/ci.yml`.

## The crate

`pandore-shell-windows` is a member of the root workspace. The logic outside
Win32 is plain Rust and tests on every OS:

- `spring`: the closed-form spring that moves the shape.
- `geometry`: sizes, the hot strip, wing slots, the fade between shadow and
  panel.
- `hover`: when the panel opens and closes, and when a timer is needed.
- `palette`: the colors from the Windows theme, accent and transparency.
- `panel`: the shape's state and its size at each frame.
- `blur`: the blur of the desktop copy under the open panel.
- `platform`: `Platform` for the core, which the shell links as a Rust crate,
  the data folder (`%APPDATA%\pandore`) and the bundled addons folder.
- `inbox`: the core's messages, queued for the UI thread (one wake per batch).
- `model`: the addon list, pages, wings and notices, and what each message
  changed.
- `log`: the diagnostic log, a file of at most two parts of 512 KiB.

`win32/` holds what calls Windows, under `cfg(windows)`:

- `system`: reads the theme, accent, transparency, message font and the
  animation setting.
- `render`: draws the shadow, the wings and the panel with Direct2D, and gives
  the pixels to the layered window.
- `window`: the window, the mouse hook, the frame and hover timers, and the
  message loop.

The executable takes `--demo-wings` (show the wings with placeholder icons),
`--seconds N` (quit after N seconds), `--log FILE`, `--data-dir DIR` and
`--addons DIR` (the folder of bundled addon packages). It has no other way to
quit yet.

The resource rule is in DECISIONS.md: nothing runs while nothing changes.

## Files to add

- `build.ps1` with `build`, `test` and `package` (contract in
  [../README.md](../README.md)). CI turns on when it exists.
- The widget tree and the `Addons` page; the tests and the translations of the host keys
  (English and French), with a localization check.
- `.gitignore` entries for `shells/windows/build` and the toolkit's build
  folders, in the root `.gitignore`.
