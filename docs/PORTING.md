# Porting Pandore to Linux and Windows

What Step 7 has to build, what already works on every OS, and what is still
open. The Windows toolkit is decided (DECISIONS.md, "Windows shell"). The
Linux toolkit is not (DECISIONS.md, "Linux shell"): for Linux this file names
options and decides nothing. The look is fixed: every shell follows
[design/IDENTITY.md](design/IDENTITY.md), and the closed state on Windows is
its section 9.

Nothing on Linux has been built or run. On Windows only the overlay spike of
2026-12-15 has run (section 3.6); the core, the services and the shell are
unverified there. Every other statement about those systems below is
unverified until a step's findings say otherwise.

## 1. What is shared and what a shell owns

| Part | Where | Portable today |
|---|---|---|
| Core: manifest, grants, badges, storage, bus, lifecycle, crash guard, host calls | `crates/pandore-core` | Yes, plain Rust. No OS API. |
| WASM tier | `crates/pandore-wasm` | Yes |
| Reference WASM addons | `addons/` | Yes, one build for every OS |
| C ABI for shells | `crates/pandore-ffi`, `include/pandore.h` | Yes. The shell passes `os` and `arch` in, so the crate has no platform code. |
| Native tier host | `crates/pandore-native` | Unix only in part (section 4) |
| Native SDK | `crates/pandore-native-sdk` | Yes (pipes and JSON) |
| Terminal addon | `addons-native/terminal` | Unix only (POSIX pseudo-terminal) |
| Music addon | `addons-native/music` | macOS only, by design |
| Shell: window, input, drawing, services, translations, settings window | `shells/<os>/` | Written once per OS |

A shell draws what the core tells it and reports input back. It holds no addon
logic. If a port needs a rule that is not OS-specific, the rule goes in the
core, not in the shell.

## 2. Order of work

1. **Overlay spike, per desktop.** Can a borderless, always-on-top,
   non-activating window sit flush on the top edge, over the top bar, on every
   workspace, without taking focus? Wayland first (least certain), then X11,
   then Windows. Record per compositor what works. A system where it cannot
   work gets "does not work" or a fallback, shown by its badge, never hidden.
   Done for Windows on 2026-12-15.
2. **Choose the toolkits** with the owner and write the answer in
   DECISIONS.md. The rule "rendering is native per OS" applies. Done for
   Windows on 2026-12-15.
3. **Core changes** of section 4, each with tests, run on the target OS.
   Done for Windows on 2026-12-15, on Windows 11 x86_64: the PE binary check,
   the storage rename test, the log sink, OS name keys, and the Windows CI job
   (format, lints, debug and release tests). Not done: the native process
   (job object, environment) and the test shell, whose host OS and
   architecture are fixed to macOS arm64, so `pandore-native-tests` still runs
   on macOS only.
4. **The shell**, section 3, in `shells/linux/` and `shells/windows/`, with a
   build script like `shells/macos/build.sh`.
5. **Badge table**: fill `crates/pandore-core/data/platforms.toml` for the OS,
   once its provided set is verified.
6. **Manual checks**: on-screen behaviour checked by the owner, plus the
   identity checks of [design/IDENTITY.md](design/IDENTITY.md) section 8.

## 3. The shell contract

### 3.1 Linking the core

A shell written in Rust (Windows) depends on `pandore-core` and implements
`Platform`: no JSON, no C ABI (DECISIONS.md, "Windows shell"). The rest of
this section is for the shells in other languages.

Build `pandore-ffi` as a static library (as macOS does) or a shared one, and
call the functions of `crates/pandore-ffi/include/pandore.h`:

- `pandore_start(config, callbacks)`. `config` is JSON: `data_dir`,
  `bundled_dir` (or null), `user_locales`, `os` (`macos`, `linux`,
  `windows`), `arch` (`arm64`, `x86_64`), `provided` (capability names the
  shell implements).
- `pandore_send(handle, input)`: one `ShellInput` as JSON. Never blocks.
- `pandore_free(handle)`: stops every addon and joins every thread.

Rules (DECISIONS.md, "Rust to Swift bridge", they hold for every shell):

- Callbacks run on core or addon threads, never on the UI thread, possibly
  several at once. Copy the bytes, hop to the UI thread, return. Never wait
  for the UI thread inside a callback.
- Call `pandore_free` off the UI thread: a service callback may be waiting
  for it. macOS hit two deadlocks this way.
- Handle termination signals (Ctrl-C, logout, shutdown) so `pandore_free`
  runs.

Data locations, chosen by the shell:

| | macOS | Linux (proposal) | Windows (proposal) |
|---|---|---|---|
| `data_dir` | `~/Library/Application Support/io.github.d1oscur3s.pandore` | `$XDG_DATA_HOME/pandore` | `%APPDATA%\pandore` |
| `bundled_dir` | `Pandore.app/Contents/Resources/addons` | next to the binary or under `/usr/share/pandore/addons` | next to the executable |
| Shell-only settings | `UserDefaults` | `$XDG_CONFIG_HOME/pandore` | `%APPDATA%\pandore` |

Shell-only settings are the circle assignments and "what opens" (DECISIONS.md,
"macOS shell from Step 5"). The core does not store them.

### 3.2 Messages

The source of truth is `crates/pandore-core/src/bus.rs`. JSON is serde's
externally tagged form. `shells/macos/Sources/PandoreShellCore/Messages.swift`
is a working decoder to copy the logic from.

- From the core (`ShellMessage`): `Addons` (the full list with states, badges,
  settings, icon path), `ConfirmationRequest`, `ImportRejected`, `Tree`,
  `Notice`, `Uninstalled`, and for the store `Store`, `SourceConfirmation`,
  `StoreError`.
- To the core (`ShellInput`): `Import`, `Answer`, `Enable`, `Disable`,
  `Uninstall`, `SetSetting`, `Widget`, and for the store `StoreOpen`,
  `StoreRefresh`, `SourceAdd`, `SourceAnswer`,
  `SourceRemove`, `SourceSetEnabled`, `SourceRestoreOfficial`,
  `StoreInstall`.

### 3.3 Platform services

Each is an optional callback in `PandoreCallbacks`. Null means "not
provided": the capability leaves the provided set and badges say so. Start
with none, add them one by one.

| Service | Capability | macOS | Linux options | Windows options |
|---|---|---|---|---|
| `clipboard_write` | `clipboard.write` | `NSPasteboard` | toolkit clipboard; Wayland needs a focused surface | Win32 clipboard |
| `secret_get/set/delete` | `storage.secret` | Keychain, service `io.github.d1oscur3s.pandore.addon.<id>` | Secret Service (libsecret), not always running | Credential Manager |
| `metrics_sample` | `system.metrics` | Mach host statistics, `cpu` and `memory` only | `/proc/stat`, `/proc/meminfo` | `GetSystemTimes`, `GlobalMemoryStatusEx` |
| `metrics_processes` | `system.metrics`, kind `processes` | libproc: `proc_listallpids`, `proc_pid_rusage`, `proc_name` | `/proc/<pid>/stat`, `/proc/<pid>/status` | `CreateToolhelp32Snapshot`, `GetProcessTimes`, `GetProcessMemoryInfo` |
| `http_start` | `net.http` | `URLSession`, no redirects | libcurl or toolkit HTTP, redirects off | WinHTTP, redirects off |
| `fetch_start` | addon store downloads, no capability | `URLSession`, redirects to `https` only | libcurl or toolkit HTTP, redirects to `https` only | WinHTTP, redirects to `https` only |
| `inspect_binary` | native confirmation and pins | code signature, Hardened Runtime, App Sandbox, download quarantine, SHA-256 | no common signature; SHA-256 only | Authenticode, Mark of the Web, SHA-256 |

Rules that hold for every shell:

- The HTTP transport never follows a redirect: the addon gets the 3xx.
- `system.metrics` is all or nothing: a shell provides every kind the addon's
  scope names or the call is a service error.
- Without `inspect_binary`, nothing is pinned. A shell that ships the native
  tier must provide it, at least for the SHA-256 of the binary and the package.
- A service may block; it runs on an addon thread, never the UI thread.

`ui.text-input` needs no callback: the shell lists it in `provided` when it
can type into the panel.

### 3.4 Host strings

The core sends keys plus parameters, never sentences. The shell owns the
translations of host keys, in English and French today
(`shells/macos/Resources/Localizable.xcstrings`). A port reuses the same keys
and texts in its own format and runs a check like
`shells/macos/scripts/check-l10n.swift`: every key the core can send has a
translation, `{name}` placeholders match, a parameter that is a host key is
translated too, and no text says a native addon is sandboxed.

### 3.5 Widget tree

Node types (`crates/pandore-core/src/tree.rs`, `ShellNode`): `column`, `row`,
`scroll`, `pressable` (one clickable child), `text`, `button` (label or named icon), `text-input`, `image`,
`meter`, `visualizer`, `wave`, `spacer`, `terminal`, `icon`. Wings come apart
from the tree, in the `Wings` message.

- The tree is replaced whole; keep widget identity by node `id`, so a focused
  text field is not overwritten while the user types.
- Events go back by node `id`: `press`, `change`, `submit` (Return, or
  Control-Return for multiline), `focus`, `blur`.
- `terminal` needs a terminal emulator view (macOS: SwiftTerm). Feed it the
  `Terminal` messages in order, send what the user types as `input` and the
  size as `resize`, keep the view per addon and node while the addon runs,
  and refuse clipboard writes from programs.
- The `Wings` message lists the wings to draw on each side, from the housing
  outward, with their `size` in slots. Draw them beside the housing, closed
  and open; a click opens the page of the wing's addon. A transient hides
  them while closed. The settings window has a Wings page that sends
  `SetWingPlace` and `SetWingOrder` (docs/DECISIONS.md, "Wings").
- `visualizer` and `wave` are animated by the shell, not the addon.
- Sizes, colors and motion: [design/IDENTITY.md](design/IDENTITY.md).

### 3.6 Notch behaviour

What the user must get, whatever the API. The macOS column says how macOS
does it; the Linux column is candidates to try in the spike. The Windows
column is what the spike of 2026-12-15 did, run by the agent on Windows 11
(build 26200, x86_64, 2880 x 1800 at 200 %) with the owner watching the
screen. A cell that says "not run" was not tried.

| Behaviour | Expected | macOS | Linux candidates | Windows |
|---|---|---|---|---|
| Placement | On the notch if the screen has one, else a 180 wide notch-like shape, top centre (Windows: the shadow) | safe area and auxiliary top areas | layer-shell anchored top (wlroots, KDE); override-redirect on X11; GNOME has no layer-shell | layered topmost window drawn with Direct2D into a bitmap with per-pixel alpha, shown with `UpdateLayeredWindow`. Works. The closed state is the shadow of IDENTITY.md section 9, not a notch-like shape |
| Which screen | First screen with a notch, else the primary one | `NSScreen` | output list | `MonitorFromPoint` for the primary monitor. Ran with two monitors connected and used the primary. The DPI of a second monitor: not run |
| Window | Above the top bar, no focus taken, no taskbar or dock entry | non-activating panel, status bar level, accessory app | layer `overlay` or `top`, keyboard interactivity on demand | `WS_EX_LAYERED`, `WS_EX_TOPMOST`, `WS_EX_NOACTIVATE`, `WS_EX_TOOLWINDOW`. Takes no focus when shown, no taskbar button |
| Every workspace | Stays on every workspace and over full-screen apps on a notch screen | `canJoinAllSpaces`, `fullScreenAuxiliary` | layer-shell surfaces are per output | stays on every virtual desktop and over a full-screen browser or video, with no workaround (`IsWindowOnCurrentVirtualDesktop` never reported false). Direct3D exclusive full screen: not run |
| Open and close | Hover 0.1 s or click opens; leaving 0.3 s closes unless typing | tracking area, pointer sampling | pointer enter and leave on the surface | pointer sampled on each timer tick (`GetCursorPos`). Opens when it rests 0.35 s in a 6 px strip at the top edge, closes 0.3 s after it leaves. Works |
| First click | One click works on a closed or inactive panel | `acceptsFirstMouse` | default | `WM_MOUSEACTIVATE` returns `MA_NOACTIVATE`. Works |
| Keep open | While the shown page has a `keep-open` node, the pointer leaving, clicks elsewhere and a Space change (a full-screen app included) do not close the panel; Escape still does | shell state | same | not run (the spike has no `keep-open` node) |
| Click elsewhere | Closes the panel | global mouse-down monitor | not possible on Wayland without focus; to study | low-level mouse hook (`WH_MOUSE_LL`) posts to the UI thread. Works |
| Keyboard | Only while open with a text field; Escape closes | `canBecomeKey` while a text field is shown | `keyboard_interactivity` on demand | on a click in the open panel, drop `WS_EX_NOACTIVATE`, take the foreground, and put both back on Escape or on losing activation. Typed characters arrived and the previous foreground window came back |
| Displays change | Recompute and collapse | screen parameters notification | output added or removed | `WM_DISPLAYCHANGE`, `WM_DPICHANGED`. Handlers written, not triggered |
| Sleep, session switch | Collapse and hide; back on return | workspace notifications | logind signals | `WM_WTSSESSION_CHANGE`: lock hides, unlock shows again, works. `WM_POWERBROADCAST` (sleep): handler written, not run |
| Reduced motion | No animation | accessibility setting | toolkit or portal setting | `SPI_GETCLIENTAREAANIMATION`, read again on `WM_SETTINGCHANGE`. Works, also while running |
| No menu bar item | The panel is the only entry point | accessory app | no tray icon | no tray icon |

Keyboard and screen reader access to the panel is an open question for every
OS (DECISIONS.md, "Keyboard and VoiceOver access to the panel").

On Linux there is no notch: the closed shape is always the fallback shape. Its
height on macOS is the menu bar height; on a desktop without a top bar (some
Linux desktops), the height is to decide in the spike (IDENTITY.md keeps 180
wide, radius 10). On Windows the closed state is the shadow of IDENTITY.md
section 9, with no closed height to decide.

### 3.7 Settings, import and confirmation

- Settings window: the structure of [design/IDENTITY.md](design/IDENTITY.md)
  section 7, with native controls.
- Import: a folder picker; `source` is the path the user picked.
- Confirmation: every field of `ConfirmationRequest` is shown. The native
  warning needs the extra acknowledgement. What the author declared is marked
  as declared.
- Uninstall deletes the secret store items of that addon on `Uninstalled`.
- Store page ([specs/SOURCES.md](specs/SOURCES.md) section 9): sends
  `StoreOpen` when shown, draws `Store` (listed addons, one line per source
  and addon with its source name and badges, then the sources), asks the user on `SourceConfirmation` with the source
  name and the warning, and shows `StoreError`. Sources are shown by `name`
  (`owner/repo`), never by URL. Entries with `update` offer "Update"
  (`StoreUpdate`), and two switches send `StoreSetUpdates`. The confirmation
  shows `origin` and `update_from` when set. The logic is in the core: a
  shell adds no check of its own and skips none.

## 4. Core changes Linux and Windows need

Found while building the native tier. Done for Windows: the binary check, the
storage rename and the log sink; the rest is not done.

- **Binary check** (`crates/pandore-core/src/binary.rs`): checks Mach-O and,
  for Windows, PE (the `MZ` header, the PE signature, the machine, and that
  the image is an executable and not a DLL), with crafted-header tests. For
  Linux it still returns "ok" without reading the file: add an ELF check with
  the local architecture, from the format specification, so no foreign binary
  ever runs.
- **Native process** (`crates/pandore-native/src/lib.rs`): process group,
  group kill, signal report, executable bit and `setrlimit` are under
  `cfg(unix)`. Windows needs a job object to kill the addon and what it
  started, and reports exit codes only. Whether `setrlimit` is enforced on
  Linux is untested (on macOS it was not).
- **Environment allow list**: `HOME`, `TMPDIR`, `USER`, `LOGNAME`, `SHELL` are
  Unix names. Windows needs its own list (`USERPROFILE`, `TEMP`, `TMP`,
  `SystemRoot`, `PATH`, and so on), to decide.
- **Terminal addon**: POSIX pseudo-terminal. Windows needs ConPTY, or the
  addon ships no Windows binary and reads "no binary" there.
- **Storage**: atomic write by rename. Tested on Windows 11: a rename over a
  file that another handle of the same process holds open works. A file held
  open by another program without delete sharing (a virus scanner, an
  indexer) was not tested and can still make the rename fail.
- **Badge reason parameters**: the `os` parameter is a host key
  (`shell.os.macos`, `shell.os.linux`, `shell.os.windows`), so a shell
  translates it like any parameter that is a key and must have those three
  strings. `arch` stays a raw value (`arm64`, `x86_64`).
- **Logging**: `Platform::log` receives every diagnostic line of the core and
  of the addons. It writes to standard error by default. A shell with no
  standard error overrides it: the Windows shell writes a file. The FFI
  layer's own messages (bad config, cannot start the core) still go to
  standard error.

## 5. Build, signing, distribution

The build script contract that CI and releases call is in
[../shells/README.md](../shells/README.md).

Open for Linux and Windows (DECISIONS.md, "Build entry point for the shells"):
build script, CI, packaging (AppImage, Flatpak, distribution packages; MSI or
MSIX), signing, and how non-Rust dependencies are checked against the license
list ([DEPENDENCIES.md](DEPENDENCIES.md)). A Flatpak sandbox would conflict
with native addons and with an overlay window; weigh it before choosing.

The app icon is built from `docs/assets/brand/pandore-logo.png`
([design/IDENTITY.md](design/IDENTITY.md) section 2).

## 6. Before calling a port done

- `cargo build`, `cargo test`, `cargo test --release`, `cargo fmt --all
  --check` and `cargo clippy --workspace --all-targets -- -D warnings` run on
  that OS, with the output and the machine recorded.
- The shell's tests and localization check pass.
- The manual checks and the identity checks have results from the owner.
- `platforms.toml` has the verified entry.
- The roadmap and DECISIONS.md are updated.
