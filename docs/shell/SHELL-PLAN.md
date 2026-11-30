# Step 5: macOS shell plan

> Working file of Step 5, kept as history. Decisions:
> [DECISIONS.md](../DECISIONS.md). Step status: [ROADMAP.md](../ROADMAP.md).

Plan for Step 5 of [../ROADMAP.md](../ROADMAP.md). Everything here is a
proposal for the owner to validate. Nothing in [../DECISIONS.md](../DECISIONS.md)
or [../specs/MANIFEST.md](../specs/MANIFEST.md) is changed by it. No shell file
exists yet.

Choices that DECISIONS.md leaves open are answered here with a recommendation,
as the owner asked on 2026-11-26 ("decide what is best"). Each one is listed
with its options in [OPEN-QUESTIONS-STEP5.md](OPEN-QUESTIONS-STEP5.md) (S1 to
S16) and stays a proposal until validated.

## 0. Gate check and environment

| Gate item | Status | Where |
|---|---|---|
| Rust to Swift bridge | Decided: hand-written C ABI | DECISIONS.md "Rust to Swift bridge" |
| Callback threading | Decided: core thread, shell hops to main, receiver copies, no panic across, free joins | same |
| Widget vocabulary | Node list, `id`, `key`/`value`, JSON events decided. Open: diff for large trees, `text-input` focus, animation and image limits | DECISIONS.md "Widget tree", "Widget vocabulary for WASM addons"; spec section 5 |
| Build entry point for the shell | Open | DECISIONS.md "Build entry point for the shells" |
| Step 2 findings | Reviewed by the owner on 2026-11-25 | ROADMAP.md Step 2 |
| Step 3 and Step 4 | Implemented, awaiting review (plans W1 to W13 validated) | ROADMAP.md Steps 3 and 4 |

The open items are answered below as proposals (S1, S6, S7). This plan assumes
the Step 3 and Step 4 code is the base the shell builds on. If the owner's
review of those steps changes the core API, the bridge (section 2) changes with
it.

Environment, observed on 2026-11-26 with `sw_vers`, `uname -m`,
`swift --version`, `rustc --version`, `cargo --version`, `xcode-select -p`,
`xcodebuild -version`, `system_profiler SPDisplaysDataType`:

- macOS 27.0.1 (26A434), arm64, Apple M5.
- Swift 6.4.2, Xcode 27.2 (27B52), at `/Applications/Xcode.app/Contents/Developer`.
- rustc 1.97.1, cargo 1.97.1, targets `aarch64-apple-darwin` and
  `wasm32-unknown-unknown` installed.
- One display: built-in Liquid Retina, 2560 x 1664 pixels, main display, with
  a notch (179 x 32 points measured in Step 2). No external display.

Nothing was installed.

## 1. What the core exposes to the shell

From `crates/pandore-core` as of commit 58c455c. All of it is unstable 0.x.

| Item | Kind | Shell's part |
|---|---|---|
| `Platform` | trait | Implement: `data_dir`, `bundled_dir`, `user_locales`, `local_target`, `provided_capabilities`, `now_unix_secs`, `deliver` (called on the core thread), `services` |
| `Core::start`, `Core::send`, `Core::shutdown` | functions | Start with a `WasmRuntime`, send inputs, shut down (joins every thread) |
| `ShellInput` | message, shell to core | `Import`, `Answer`, `Enable`, `Disable`, `SetOptional`, `Widget` |
| `ShellMessage` | message, core to shell | `Addons`, `ConfirmationRequest`, `ImportRejected`, `Tree`, `Notice` |
| `ShellNode` | resolved tree | Render (section 4) |
| `UserMessage` | host key and named params | Translate (section 4.5) |
| `Badge`, `BadgeState` | per OS, with reasons | Show in the list and the sheet |
| `AddonState` | 9 states with keys | Show in the list |
| `Clipboard` | service trait | `clipboard.write` |
| `SecretStore` | service trait | `storage.secret` |
| `MetricsSource` | service trait | `system.metrics` |
| `HttpTransport`, `HttpSink` | service trait | `net.http` transport |
| `data/platforms.toml` | static table | No macOS entry yet; the local badge uses the runtime set |

`ShellMessage` derives `Serialize`. `ShellInput` has no decoder (see C1).

Capabilities and who implements what on macOS:

| Capability | Provider | Needed by | Shell work |
|---|---|---|---|
| `storage.kv` | core | notes, metrics, AI chat | none |
| `ui.text-input` | shell | notes, AI chat | report it, and make focus work (S6) |
| `clipboard.write` | shell service | notes, AI chat (optional) | `Clipboard` |
| `storage.secret` | shell service | AI chat | `SecretStore` |
| `system.metrics` | shell service | metrics | `MetricsSource` |
| `net.http` | core policy, shell transport | AI chat | `HttpTransport` |
| `power.battery` | shell | metrics (optional) | no core hook exists: not provided (section 5) |
| `process.pty`, `media.*` | | no WASM reference addon | not provided |

## 2. Project structure and build entry point (S1 to S5)

### Layout

```text
crates/pandore-ffi/          new crate in the core workspace: the C ABI
  Cargo.toml                 crate-type staticlib + rlib, publish = false
  include/pandore.h          hand-written header
  src/lib.rs                 Platform impl over C callbacks, JSON channel
shells/macos/                the shell (new folder)
  Package.swift              SwiftPM: CPandore (system library), PandoreShell
                             (executable), PandoreShellCore (library, tested),
                             PandoreShellTests
  Sources/CPandore/module.modulemap
  Sources/PandoreShellCore/  models, geometry, decoding, l10n lookup
  Sources/PandoreShell/      AppKit and SwiftUI
  Resources/Localizable.xcstrings   String Catalog, en and fr
  Resources/Info.plist
  build.sh                   the single command
  scripts/check-l10n.sh      localization completeness
```

Two targets for the Swift code so the logic (geometry, tree models, message
decoding, key lookup) is testable without a window.

### Build entry point (S1)

One script, `shells/macos/build.sh`, with subcommands:

- `build`: `cargo build --release -p pandore-ffi`, then
  `cargo build --release --target wasm32-unknown-unknown` in `addons/` (the
  existing build script only runs for the test shell), then
  `swift build -c release`, then assembles `build/Pandore.app`:
  `Contents/MacOS/Pandore`, `Contents/Info.plist`, `Contents/Resources/`
  (compiled strings, the Pandore logo, `addons/notes` and `addons/metrics`
  packages with their `.wasm`), then signs it.
- `run`: `build`, then runs `build/Pandore.app/Contents/MacOS/Pandore` in the
  terminal so the core's standard error and the shell's log stay visible.
- `test`: `cargo test -p pandore-ffi`, `swift test`, `scripts/check-l10n.sh`.

Why not an Xcode project: a `.pbxproj` is hard to review in a diff, and
SwiftPM already built the spike. Why not plain SwiftPM: it does not make an
`.app`, which `LSUIElement`, the bundle identifier and the keychain need.

Risk to check first in Phase C step 1: whether `swift build` compiles a
String Catalog (`.xcstrings`) into `.lproj` tables. If it does not, the
fallback is `.strings` files per locale (as the spike did), still with en and
fr, and the completeness script reads those instead.

### Identity, signing, entitlements, target (S2 to S5)

- Bundle identifier: `io.github.d1oscur3s.pandore` (S2). It is derived from
  the GitHub owner name, which the project controls. `org.pandore.*`, used by
  the reference addon ids, assumes a domain nobody has said the project owns.
- Name `Pandore`, icon from `docs/assets/brand/pandore-logo.svg` (status item
  image as a template image). No upstream branding.
- Signing for local development: ad hoc (`codesign --force --sign -`) (S3). No
  developer identity is needed. Known cost: the keychain may ask again after
  each rebuild, because an ad hoc signature changes with the binary.
- Entitlements: none (S4). No App Sandbox in this step: the sandbox changes
  keychain and file access, and needs its own check. Hardened runtime: not
  enabled for local builds; it matters for notarization, which is out of scope.
- Deployment target: macOS 14 (S5), for the Observation framework in SwiftUI.
  Every notch API used is macOS 12 or later.
- `Info.plist`: `LSUIElement` true (no Dock icon, accessory policy),
  `CFBundleDevelopmentRegion` en, `CFBundleLocalizations` en and fr.
- Architecture: arm64 only. A universal binary stays open.
- No update feed.

## 3. Shell architecture

### Pieces

| Piece | Owns |
|---|---|
| `Bridge` | the C handle, the callback, JSON encode and decode, shutdown |
| `AppModel` (`@MainActor`, `@Observable`) | addon list, trees by addon id, notices, pending confirmation, selected addon |
| `NotchController` | the panel, its geometry, the expand and collapse state, the reasons to hide |
| `NotchPanel` (`NSPanel`) | window flags, `canBecomeKey` |
| `TreeView` (SwiftUI) | rendering of one `ShellNode` |
| `StatusItem` | menu: open panel, addons, import, quit |
| `AddonsWindow` | addon list with badges, enable, disable |
| `ConfirmationWindow` | import confirmation |
| `Services` | clipboard, keychain, metrics, HTTP |

Each piece talks to the others through `AppModel` or a small protocol, not by
knowing their internals (reference notes, pitfall 7).

### Threading (decided bridge rules, applied)

1. `Platform::deliver` runs on the core thread. `pandore-ffi` serializes the
   `ShellMessage` to JSON and calls the Swift callback with borrowed bytes.
2. The Swift callback copies the bytes into `Data` and hops with
   `DispatchQueue.main.async` to the main actor, where it decodes and updates
   `AppModel`. It never blocks the core thread.
3. Inputs go the other way: the main actor encodes a `ShellInput` as JSON and
   calls `pandore_send`, which decodes and calls `Core::send` (a channel send,
   it never blocks).
4. Service calls (`Clipboard`, `SecretStore`, `MetricsSource`,
   `HttpTransport::start`) run on addon threads. The Swift side does the work
   on that thread, or on its own queue, and never waits on the main thread.
5. Shutdown: `applicationShouldTerminate` returns `.terminateLater`, calls
   `pandore_free` on a background queue (it joins every thread), then replies
   on the main thread. Calling it on the main thread could deadlock if an
   addon thread were waiting for the main thread; rule 4 avoids that, and this
   keeps the UI alive while addons stop. `SIGINT` and `SIGTERM` are caught with
   a dispatch signal source and turned into `NSApp.terminate`, because the
   spike showed Ctrl-C skipped the terminate path.
6. Every `extern "C"` function catches panics and returns an error code.
   `pandore_free` joins, so no callback runs after it returns.

### C ABI (in `pandore-ffi`)

```text
pandore_start(config_json, len, callbacks, ctx) -> handle or null
pandore_send(handle, input_json, len) -> status
pandore_free(handle)
pandore_http_head / _chunk / _end / _error(sink, ...) -> bool
pandore_http_sink_free(sink)
```

`callbacks` is a struct of C function pointers: `deliver`, `clipboard_write`,
`secret_get`, `secret_set`, `secret_delete`, `metrics_sample`, `http_start`,
`free_string`. A null pointer means the service is not provided, so the core's
`Services::adjust` removes the capability from the provided set. `config_json`
carries `data_dir`, `bundled_dir`, `user_locales` and `provided_capabilities`.
One generic message channel, as in the spike, keeps the ABI small.

### Platform data on macOS

- `data_dir`: `~/Library/Application Support/io.github.d1oscur3s.pandore`.
- `bundled_dir`: `Pandore.app/Contents/Resources/addons`.
- `user_locales`: `Locale.preferredLanguages`.
- `local_target`: macOS, arm64 (compiled in).
- `provided_capabilities`: `["ui.text-input"]`, plus the four service-backed
  ones, which the core keeps only if the callback is present.

### Settings surface

None in this step besides the addon list. Timings below are constants in the
code, not user settings.

## 4. Notch behaviours

Apple pages read on 2026-11-26 (JSON form of the documentation pages). Pages
that returned 404 are marked "page not read" and are read again in Phase C
before the code depends on them.

| Behaviour | Documented APIs | Expected | Scope | Verified by |
|---|---|---|---|---|
| Placement on a notch display | [`NSScreen.safeAreaInsets`](https://developer.apple.com/documentation/appkit/nsscreen/safeareainsets), [`auxiliaryTopLeftArea`](https://developer.apple.com/documentation/appkit/nsscreen/auxiliarytopleftarea-uglc), [`auxiliaryTopRightArea`](https://developer.apple.com/documentation/appkit/nsscreen/auxiliarytoprightarea-gr2n) (macOS 12) | Collapsed shape covers the notch exactly: width from the gap between the two areas, height from the top inset | now | unit test with fake screens; manual |
| Display without a notch | [`NSScreen.visibleFrame`](https://developer.apple.com/documentation/appkit/nsscreen/visibleframe), `NSStatusBar.system.thickness` | Notch-like shape, 180 points wide, menu bar height, top centre | now | unit test; manual (external display) |
| Which display | `NSScreen.screens`, `safeAreaInsets` | The first screen with a notch; otherwise the first screen (the one with the menu bar). One panel only. | now | unit test; manual |
| Window | `NSPanel` with `.borderless`, `.nonactivatingPanel` (page not read), level [`.statusBar`](https://developer.apple.com/documentation/appkit/nswindow/level-swift.struct), [accessory policy](https://developer.apple.com/documentation/appkit/nsapplication/activationpolicy-swift.enum/accessory), `hidesOnDeactivate` false, no shadow, clear background, dark appearance | Above menu bar items, does not activate the app | now | manual |
| Spaces, window cycling | [`collectionBehavior`](https://developer.apple.com/documentation/appkit/nswindow/collectionbehavior-swift.struct): `.canJoinAllSpaces`, `.fullScreenAuxiliary`, `.ignoresCycle`; [`activeSpaceDidChangeNotification`](https://developer.apple.com/documentation/appkit/nsworkspace/activespacedidchangenotification) | Stays on the notch in every Space; collapses on a Space change | now | manual (Control + arrow and trackpad swipe) |
| Expand and collapse | [`NSTrackingArea`](https://developer.apple.com/documentation/appkit/nstrackingarea) as a trigger only, `NSEvent.mouseLocation` polled every 0.1 s while open, click on the notch, status item | Opens on hover after 0.1 s or on click; closes when the pointer leaves, after 0.3 s, unless the panel is key (S7) | now | unit test of the state machine; manual |
| First click | [`acceptsFirstMouse(for:)`](https://developer.apple.com/documentation/appkit/nsview/acceptsfirstmouse(for:)) on the hosting view | One click on a button works on a closed or inactive panel | now | manual |
| Click elsewhere | [`NSEvent.addGlobalMonitorForEvents`](https://developer.apple.com/documentation/appkit/nsevent/addglobalmonitorforevents(matching:handler:)) for mouse down only | A click in another app closes the panel. Mouse events need no accessibility permission; key events would, so none are monitored globally. | now | manual |
| Keyboard in the panel | `canBecomeKey` override, [`canBecomeKey`](https://developer.apple.com/documentation/appkit/nswindow/canbecomekey), local monitor for Escape | See S6 | now | manual |
| Display change, resolution, scale, plug and unplug, lid | [`didChangeScreenParametersNotification`](https://developer.apple.com/documentation/appkit/nsapplication/didchangescreenparametersnotification) (posted on the main actor) | Recompute screen and geometry, collapse | now | unit test of the choice; manual |
| Full-screen app | `.fullScreenAuxiliary`; [`currentSystemPresentationOptions`](https://developer.apple.com/documentation/appkit/nsapplication/currentsystempresentationoptions) observed by KVO | Notch display: stays, the notch band is outside the app's content. Display without a notch: hidden while `.fullScreen` is in the options. | now, the hide rule unverified | manual |
| Trackpad swipe residue (Step 2 issue) | same as Spaces, without `.stationary` | No black shape left on the desktop | now, as a retest | manual |
| Sleep and wake | [`willSleepNotification`](https://developer.apple.com/documentation/appkit/nsworkspace/willsleepnotification), [`didWakeNotification`](https://developer.apple.com/documentation/appkit/nsworkspace/didwakenotification), [`screensDidSleepNotification`](https://developer.apple.com/documentation/appkit/nsworkspace/screensdidsleepnotification), [`screensDidWakeNotification`](https://developer.apple.com/documentation/appkit/nsworkspace/screensdidwakenotification) | Collapse and order out on sleep; place again on wake | now | manual |
| Fast user switching | [`sessionDidResignActiveNotification`](https://developer.apple.com/documentation/appkit/nsworkspace/sessiondidresignactivenotification), [`sessionDidBecomeActiveNotification`](https://developer.apple.com/documentation/appkit/nsworkspace/sessiondidbecomeactivenotification) | Collapse and order out; back on return. Addons keep running. | now | manual |
| Screen lock | none: the NSWorkspace page lists no lock or unlock notification | The shell does nothing; the system lock screen covers the panel. Expected, to confirm by hand. | unreachable as a signal | manual observation |
| Screen saver | none documented | Same as lock | unreachable as a signal | manual observation |
| Mission Control | none documented | No special handling | unreachable as a signal | manual observation |
| Menu bar auto-hide | `NSStatusBar.system.thickness` for the fallback height | Notch display: unchanged. Other display: same shape, shown over the desktop. | now | manual |
| Reduce motion | [`accessibilityDisplayShouldReduceMotion`](https://developer.apple.com/documentation/appkit/nsworkspace/accessibilitydisplayshouldreducemotion), its change notification | No shape animation; instant change | now | manual |
| Copy on every display, lock screen scene, drag and drop | | | deferred: not needed by the reference addons; drag and drop is not in the vocabulary | |

Expand animation: the window is set to the expanded frame at once, without
`animate:` (which blocked the main thread in the spike), and SwiftUI animates
the visible shape from the notch size. On collapse the shape animates first,
then the window shrinks. The transparent part of the frame takes clicks only
for the animation time (about 0.25 s). The reference notes' other approach, a
fixed large window with click-through, is not used: it needs pointer
pass-through that was not tried.

## 5. Widget rendering

### Node mapping

| Node | SwiftUI | Accessibility |
|---|---|---|
| `column` | `VStack(alignment: .leading, spacing: 8)` | container, children in order |
| `row` | `HStack(spacing: 8)` | container |
| `scroll` | `ScrollView(.vertical)` | scroll area |
| `text` | `Text`, size small, normal, large to `.caption`, `.body`, `.title3`; weight; `.monospaced()`; color default, secondary, error to `.primary`, `.secondary`, `Color(nsColor: .systemRed)` | static text, label is the text |
| `button` | `Button` | button, label is the label |
| `text-input` | `TextField`, `SecureField` (`secure`), `TextEditor` (`multiline`), placeholder as prompt | text field; label is the placeholder, or the addon name if none |
| `image` | `Image(nsImage:)` from the package directory (needs C2), at most the panel width | image, label from the addon name (no alt text in the vocabulary: gap) |
| `meter` | `ProgressView(value:)` | progress indicator, value as a percentage |
| `spacer` | `Spacer()` | hidden |

Spacing is the shell's choice (W7). No animation of tree changes.

### Tree replacement

The whole tree replaces the previous one in `AppModel`. Identity in SwiftUI:
the node `id` where there is one, the index path otherwise, so a text field
keeps its focus and its cursor across renders. No diff in this step (S8).

### Layout and overflow

The expanded panel is at most 560 points wide and the smaller of 400 points
and half the visible height of the screen. The addon content sits in a
vertical `ScrollView` inside that frame, so anything taller scrolls. The
vocabulary has no preferred size (W7), so the size is fixed per screen.

Several running addons: a row of buttons at the top of the expanded panel, one
per running addon (its resolved name), selects which tree is shown. The choice
is remembered for the session only.

### Events and text input

- `button`: `press` with the node `id`.
- `text-input`: `change` with the full text on each edit; `submit` on Return
  (single line) or Command + Return (multiline); `focus` and `blur` from
  `@FocusState`. While a field has focus, an incoming tree does not overwrite
  what the user is typing; the addon's value is applied when the field is not
  focused, or when it equals the local text. This avoids the cursor jumping
  while the round trip runs.
- No throttling of `change`. The core drops widget events when the addon queue
  is full (decided); a typing burst on a slow addon could lose a `change`, but
  the next one carries the full text, and `submit` carries the text too.

### Localization

- Host keys (`UserMessage`, `permission.<cap>.title`, badge and state keys):
  `Localizable.xcstrings`, en and fr, every key. Named parameters are written
  as `{name}` in the translation and replaced by the shell. A parameter whose
  value is itself a host key (for example `badge` in
  `addon.notice.cannot-run-here`) is translated too.
- A key missing from the catalog is shown as the key itself, like the core's
  rule for addon strings, and is caught by `check-l10n.sh` before that.
- Addon strings are resolved by the core with the user's locales; the shell
  shows them as given.
- Shell strings (menu items, window titles, buttons) are keys in the same
  catalog. No literal visible text in Swift.

## 6. Platform capabilities on macOS

| Capability | Implementation | OS prompt | Badge on macOS |
|---|---|---|---|
| `ui.text-input` | panel focus rule S6 | none | provided |
| `clipboard.write` | `NSPasteboard.general`, `clearContents` then `setString(_:forType: .string)` | none | provided |
| `storage.secret` | Keychain Services generic password items, service `io.github.d1oscur3s.pandore.addon.<addon id>`, account the key (S9) | may ask "allow access" after a rebuild (ad hoc signature) | provided |
| `system.metrics` | Mach `host_statistics` with `HOST_CPU_LOAD_INFO` (CPU load from tick deltas) and `host_statistics64` plus `ProcessInfo.physicalMemory` (memory) (S10). `network` and `disk` return a service error. | none | provided |
| `net.http` | `URLSession` with an ephemeral configuration and a delegate; redirects refused (`completionHandler(nil)`) so the scope holds (answers W14); every response header passed on (W15 unchanged); body streamed to `HttpSink`; task cancelled when the sink returns false | none without sandbox | provided |
| `power.battery` | not built: the core has no host call or service for it | | missing, so metrics reads "partial" |
| `process.pty`, `media.now-playing`, `media.control` | not built | | missing |

Expected badges on macOS: notes "works", metrics "partial", AI chat "works".
Linux and Windows read "unknown" (empty static table).

Pages not read yet, to read before coding the service: `SecItemAdd`, Mach
`host_statistics64` and `host_processor_info`, `URLSessionDataDelegate`
`didReceive data`, `NSPasteboard.clearContents`. If one of them turns out not
to be documented API, that service is stopped and recorded.

## 7. Addon list and badges

- A normal titled window, opened from the status item.
- One row per addon: resolved name, version, tier, state (host key), and one
  badge per OS: macOS, Linux, Windows.
- A badge shows an SF Symbol and the translated state text, so colour is never
  the only signal. Its accessibility label is "<OS>: <state>", and its
  reasons (translated) are in a disclosure under the row and in the
  accessibility hint.
- Enable and Disable buttons send `Enable` or `Disable`. On a quarantined
  addon, Enable first shows an alert with `addon.warning.quarantined`, then
  sends `Enable` with `warning_acknowledged` true.
- Optional permission toggles are not in the list: `AddonSummary` does not
  carry the grants (gap, section 10).

## 8. Import and confirmation

In scope. The status item's "Import addon" opens an `NSOpenPanel` for a
directory (the package is a directory today) and sends `Import` with the path
as `source`. A `ConfirmationRequest` opens a window (the app activates to show
it) with:

- name and description, marked as declared by the author;
- `id`, version, tier; authors and homepage, marked unverified;
- source, as the host observed it;
- badges per OS with reasons;
- required permissions (title, description, scope, addon reason), granted
  together;
- optional permissions, one toggle each, off by default;
- the unsigned notice;
- for a native addon, the native warning above the permission list and a
  checkbox that repeats it, required before Install is enabled. The core then
  installs it disabled with a notice. Nothing more for the native tier.

Cancel sends `Answer` with `Cancel`. `ImportRejected` shows its errors in an
alert.

## 9. Crash guard surface

- `Notice` with an addon id: the panel shows the translated notice in place of
  that addon's UI, and the addon list shows the state.
- `Notice` without an id: shown in the addon list window and logged.
- Quarantined: state text, and the alert of section 7 before enabling.
- Failed: state text; Enable starts it again (no automatic restart, decided).

## 10. Tests

Automated:

- `cargo test -p pandore-ffi`: JSON decode of every `ShellInput`, callback
  thread is not the calling thread, `pandore_free` joins (no callback after),
  null arguments refused, panic turned into an error code, a service callback
  that is null removes its capability.
- `swift test`, `PandoreShellTests`:
  - decoding of `ShellMessage` JSON fixtures, including trees of the three
    reference addons produced by a Rust test through the headless test shell
    and written to `shells/macos/Tests/Fixtures`;
  - tree to view model: every node, ids kept, the focused field rule;
  - event routing: a press, change, submit encodes the expected `ShellInput`;
  - geometry with fake screens: notch, no notch, two screens, notch screen not
    main, lid closed (no notch screen), auto-hidden menu bar;
  - expand and collapse state machine with a fake clock;
  - host key lookup with `{name}` parameters and nested keys.
- `scripts/check-l10n.sh`: extracts every host key from `crates/` (string
  literals in `UserMessage::new` and the key functions, plus
  `permission.<capability>.title` and `.description` for every catalog entry)
  and from the Swift sources, and fails if one has no en or no fr value. It
  also fails on a string literal passed to `Text`, `Button`, `Label` or
  `NSMenuItem(title:)` in the Swift sources.

Manual, in `SHELL-MANUAL-CHECKS.md`, each with setup, steps, expected result
and an empty result: notch placement, no Dock icon and no focus change, hover
and click open and close, fast pointer moves, first click, click elsewhere,
text input in notes and AI chat (focus in, typing, secure field, Escape, focus
back to the previous app), metrics updating every second, clipboard copy,
keychain prompt, external display and fallback shape, plug and unplug,
clamshell, resolution change, Spaces with Control + arrow and swipe, full-screen
app on both displays, Mission Control (observation), sleep and wake, lock and
unlock (observation), fast user switching, menu bar auto-hide, VoiceOver on the
status item, panel, list and sheet, keyboard only use, reduce motion, import
and confirmation, quarantine after three failures (with the probe addon), quit
with Cmd-Q and Ctrl-C.

## 11. Core changes needed (each to approve)

| # | Change | Reason | Impact |
|---|---|---|---|
| C0 | New crate `crates/pandore-ffi` in the core workspace, members list and `Cargo.lock` updated | The C ABI must live somewhere; `pandore-core` stays free of `extern "C"` | New crate, no change to existing crates. Uses `serde`, `serde_json`, already locked. |
| C1 | `#[derive(Deserialize)]` on `ShellInput`, `ConfirmationAnswer`, `Decision`, `WidgetEvent`, `WidgetEventKind` | The shell sends inputs as JSON | Additive. Alternative: mirror types in `pandore-ffi`, no core change, more code. |
| C2 | `AddonSummary` gains `package` (the package directory) | `image` paths are relative to the package and the shell has no way to find it | Additive field. Alternative: leave `image` unrendered until a later step. |

Recorded, not proposed for this step: optional grants in `AddonSummary` (for
toggles in the list), a log sink in `Platform` (CORE-FINDINGS gap 17; the run
command keeps standard error visible), a `power.battery` host call, a
metrics service that can report only some kinds, the macOS entry in
`data/platforms.toml` (after the manual checks).

## 12. Dependencies

| Dependency | Version | License | MIT-compatible | Purpose | Why not the SDK |
|---|---|---|---|---|---|
| none new | | | | | |

The Swift side uses the macOS SDK only: AppKit, SwiftUI, Foundation,
Observation, Security, os. `pandore-ffi` uses crates already in `Cargo.lock`.

## 13. Order of implementation

Each step builds and is checked before the next.

1. Skeleton: `shells/macos`, `build.sh build|run|test`, `.app` assembly, ad
   hoc signing, String Catalog en and fr, status item with Quit. Check: build
   output, `codesign -dv`, `plutil -lint`, the app starts and quits from the log.
2. Bridge: C0, C1, `pandore-ffi`, `Bridge.swift`, start with the bundled
   addons, hop to main, shutdown and signals. Check: `cargo test -p
   pandore-ffi`, log of the first `Addons` message and of a clean quit.
3. Geometry and panel on notch and non-notch screens. Check: unit tests,
   window list (layer, frame) from a script outside the repo.
4. Expand and collapse. Check: state machine tests; manual.
5. Renderer with accessibility. Check: view model tests on the fixtures.
6. Events, then each service: clipboard, keychain, metrics, HTTP. Check: tests,
   log of service calls; manual.
7. Addon list and badges, crash guard surface, import sheet. Check: tests;
   manual.
8. System events, one at a time: display changes, Spaces and full screen,
   sleep and wake, session switching. Check: manual.

## 14. Out of scope

Native tier and its loading (Step 6), Linux and Windows shells (Step 7), update
feed, distribution, notarization, Developer ID signing, App Sandbox, universal
binary, continuous integration, the lock screen scene, a copy of the panel on
every display, drag and drop, settings beyond the addon list, a global keyboard
shortcut (it would need accessibility permission or an old API).
