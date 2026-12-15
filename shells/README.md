# Shells: start here

A shell is the native app of one OS. It links the Rust core through the C ABI,
draws what the core sends, reports input back and provides platform services.
It holds no addon logic. The macOS shell (`macos/`) exists and is the working
reference. The Linux (`linux/`) and Windows (`windows/`) shells are Step 7. The Windows
toolkit is decided and it has no shell code yet; Linux is not started.

## Read first, in this order

1. [docs/DECISIONS.md](../docs/DECISIONS.md): what is decided. It wins over
   every other file. Open questions are at the end.
2. [docs/PORTING.md](../docs/PORTING.md): the work list of a port, the shell
   contract (section 3) and the core changes (section 4).
3. [docs/design/IDENTITY.md](../docs/design/IDENTITY.md): the look. Every value
   (sizes, colors, motion) comes from there, not from the macOS code.
4. [CLAUDE.md](../CLAUDE.md) and [CONTRIBUTING.md](../CONTRIBUTING.md): rules
   for every contributor, human or agent.

## The order of work

Each step ends with a pull request to `main`.

1. **Overlay spike** (PORTING.md section 2.1). Throwaway code, outside the
   repository or in a draft pull request that is not merged. Write what works,
   per desktop or compositor, in the pull request description.
2. **Toolkit decision**. Propose the toolkit and the overlay approach to the
   owner. Once agreed, write it in DECISIONS.md: move that shell's entry
   from "Open questions" to "Decided", with the date (done for Windows, "Windows
   shell"). Code in
   `shells/linux/` or `shells/windows/` is allowed only after that entry
   exists (CLAUDE.md, "Rules").
3. **Core changes** of PORTING.md section 4 that the OS needs, with tests,
   run on that OS. Add the Windows tests to what `core-windows` runs
   (see "CI and releases" below).
4. **The shell**, PORTING.md section 3, with its build script (contract below).
5. **Badges**: the OS entry in `crates/pandore-core/data/platforms.toml`.
6. **Manual checks** by the owner (PORTING.md section 6).

## What the UI must do

The full contract is PORTING.md section 3. In short, and where to look in the
macOS shell for a working example:

| Part | Contract | macOS reference |
|---|---|---|
| Link the core, start, stop | PORTING 3.1, `crates/pandore-ffi/include/pandore.h` | `macos/Sources/PandoreShell/Bridge.swift` |
| Decode and send messages | PORTING 3.2, `crates/pandore-core/src/bus.rs` | `macos/Sources/PandoreShellCore/Messages.swift` |
| App state from messages | | `macos/Sources/PandoreShellCore/AppModel.swift` |
| Platform services | PORTING 3.3 | `macos/Sources/PandoreShell/Services.swift` |
| Host strings | PORTING 3.4 | `macos/Resources/Localizable.xcstrings`, `macos/scripts/check-l10n.swift`, `PandoreShellCore/Localizer.swift` |
| Widget tree | PORTING 3.5, `crates/pandore-core/src/tree.rs` | `PandoreShellCore/Node.swift`, `PandoreShell/TreeView.swift`, `PandoreShell/TerminalNode.swift` |
| Notch window, open and close | PORTING 3.6, IDENTITY 3 and 6 | `PandoreShell/NotchPanel.swift`, `NotchController.swift`, `NotchRootView.swift`, `PandoreShellCore/Geometry.swift` |
| Wings | PORTING 3.5, DECISIONS "Wings" | `PandoreShell/WingsPage.swift` |
| Settings window | PORTING 3.7, IDENTITY 7 | `PandoreShell/SettingsView.swift`, `AddonsView.swift` |
| Import and confirmation | PORTING 3.7 | `PandoreShell/ConfirmationView.swift` |
| Store | PORTING 3.7, `docs/specs/SOURCES.md` section 9 | `PandoreShell/StorePage.swift` |
| Shell tests | | `macos/Tests/PandoreShellTests/` |

Read the macOS code to understand the logic. Write the port from the contract
and IDENTITY.md, with the toolkit's own idioms.

A first milestone that is useful on its own: the closed and open notch, the
`Addons` list, the widget tree for the bundled WASM addons (`notes`,
`metrics`), and no platform service. Services and the native tier come after.

## Build script contract

CI and releases call one script per OS, from the repository root. The jobs
stay skipped until the script exists, so adding it is what turns them on.

| | Linux | Windows |
|---|---|---|
| Script | `shells/linux/build.sh` (POSIX sh, executable) | `shells/windows/build.ps1` (PowerShell 7) |
| Runner | `ubuntu-latest` | `windows-latest` |

Commands, as the first argument:

- `build`: build the core bridge (`cargo build --release --locked -p
  pandore-ffi`), the WASM addons, the shell, and assemble the app in
  `shells/<os>/build/`.
- `test`: the shell's tests and its localization check. Must exit non-zero on
  any failure. Runs on every pull request.
- `package`: `build`, then write the release files to `shells/<os>/build/dist/`
  and nothing else there. Read the version from the environment variable
  `PANDORE_VERSION` (the tag without `v`, for example `0.2.0`). Name the files
  `Pandore-v<version>-<os>-<arch>.<ext>`, for example
  `Pandore-v0.2.0-linux-x86_64.AppImage` or
  `Pandore-v0.2.0-windows-x86_64.zip`. The release workflow adds a `.sha256`
  file next to each one.

The script installs or checks its own system dependencies (packages, SDKs)
and says what is missing. The packaging format (AppImage, .deb, Flatpak; zip,
MSI, MSIX) is open in DECISIONS.md, "Build entry point for the shells":
decide it with the owner, like the toolkit.

## CI and releases

- `.github/workflows/ci.yml`, on every pull request:
  - `rust`: the core checks on Linux. Must stay green.
  - `core-windows`: builds and tests the core on Windows, without
    `pandore-terminal` and `pandore-native-tests`. Must stay green. It passes
    today, but the Windows core changes of PORTING.md section 4 are not done:
    they have no Windows tests yet.
  - `shell-linux`, `shell-windows`: run `<script> test` once the script
    exists.
- `.github/workflows/release.yml`, on a `vX.Y.Z` tag: builds macOS, Linux and
  Windows in parallel, each OS whose script exists, then publishes one GitHub
  Release with every file and its SHA-256. A failing OS fails the release:
  nothing is published.

To test a release without publishing, run the workflow by hand on a branch
(Actions, "release", "Run workflow"): it builds and uploads the files as
workflow artifacts and publishes nothing.
