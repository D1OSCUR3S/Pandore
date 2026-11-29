# Native tier: findings of Step 6

> Working file of Step 6, kept as history. Decisions:
> [DECISIONS.md](../DECISIONS.md). Step status: [ROADMAP.md](../ROADMAP.md).

What building the native tier showed. Everything here is a proposal. Nothing
in [../DECISIONS.md](../DECISIONS.md) or [../specs/MANIFEST.md](../specs/MANIFEST.md)
was changed by this step.

Plan: [NATIVE-PLAN.md](NATIVE-PLAN.md), validated by the owner on 2026-11-26
with every proposal (N1 to N16, `libc`, NC1 to NC6, NS1 to NS3). Questions:
[OPEN-QUESTIONS-STEP6.md](OPEN-QUESTIONS-STEP6.md). Manual checks:
[NATIVE-MANUAL-CHECKS.md](NATIVE-MANUAL-CHECKS.md).

**The native tier is not a sandbox.** A native addon is a program that runs
with the user's rights. The process boundary, the confirmation sheet, the
hash pin and the crash guard are mitigations. The tests below show what they
cover and what they do not.

## Environment and evidence

Run on 2026-11-28: macOS 27.0.1 (26A434), arm64, Apple M5, Swift 6.4.2,
Xcode 27.2, rustc and cargo 1.97.1. No signing identity (`security
find-identity -v -p codesigning`: 0). Nothing installed. `libc` 0.2.191 was
taken from the local cargo cache.

From a clean state (`cargo clean`, and `addons/target`, `shells/macos/.build`,
`shells/macos/build` removed):

```text
$ cargo build --offline --locked                                  (exit 0)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.58s

$ cargo test --offline --locked                                   (exit 0)
pandore_core unit tests              ok. 69 passed
pandore-core tests/core.rs           ok. 13 passed
pandore-core reference_addons.rs     ok. 1 passed
pandore-ffi tests/ffi.rs             ok. 6 passed; 1 ignored (fixture writer)
pandore_native unit tests            ok. 2 passed
pandore_native_sdk unit tests        ok. 3 passed
pandore-native-tests tests/native.rs ok. 14 passed
pandore-native-tests swift_music.rs  ok. 0 passed; 1 ignored (run by build.sh test)
pandore_terminal unit tests          ok. 4 passed
pandore-terminal tests/terminal.rs   ok. 1 passed
pandore-testshell capabilities.rs    ok. 7 passed
pandore-testshell failures.rs        ok. 9 passed
pandore-testshell reference_addons   ok. 11 passed
pandore_wasm unit tests              ok. 1 passed
pandore-wasm tests/wasm.rs           ok. 9 passed

$ cargo test --offline --locked --release                         (exit 0)
same suites, same counts, 0 FAILED

$ cargo fmt --all --check                                         (exit 0)
$ cargo clippy --offline --locked --workspace --all-targets -- -D warnings   (exit 0)
In addons/: cargo fmt --all --check (exit 0), cargo clippy ... -D warnings (exit 0)

$ shells/macos/build.sh build                                     (exit 0)
== core bridge (static library) / addons / shell (SwiftPM) / bundle / native addons
native packages in shells/macos/build/native

$ shells/macos/build.sh test                                      (exit 0)
== core bridge tests: ok. 6 passed; 1 ignored
== shell tests: Executed 25 tests, with 0 failures
== localization: localization ok: 194 keys, en and fr, no literal visible text
== Swift native addon: ok. 1 passed
```

The localization check was run once with `import.warning.native` changed to
"Native addons run in a sandbox.": it failed with
`import.warning.native (en) mentions a sandbox`, then passed once the file
was restored.

Built native binaries: `codesign -dv` reports `flags=0x20002(adhoc,linker-signed)`
for both `pandore-terminal` and `pandore-music`. Nothing was re-signed.

## What was built

- `crates/pandore-native-sdk`: the wire protocol (4-byte little-endian length
  and JSON), the Rust API (`run`, `render`, `call`, `log`, `hello`) and the C
  ABI in `include/pandore_native.h`, built as `libpandore_native_sdk.a`. Every
  `extern "C"` function catches panics.
- `crates/pandore-native`: `NativeRuntime`, the `AddonRuntime` for
  `Tier::Native`. One child process per addon, its own process group, a
  cleared environment with an allow list, a handshake, a deadline per event,
  a stop deadline, then a kill of the group. Every host call goes to
  `AddonHost`.
- `crates/pandore-native-tests`: ten fixture binaries and `tests/native.rs`,
  plus `tests/swift_music.rs`.
- Core (NC1 to NC5): `Failure` variants `Exited`, `Signaled`, `Unresponsive`,
  `Protocol`, `OsRefused`; `binary.rs` (Mach-O check, thin and universal);
  `NATIVE_ENTRY`; provider `os` in the catalog for `process.pty` and `media.*`;
  `BinaryInspector`, `Signature`, `BinaryInspection`; confirmation fields
  `binaries`, `inspection`, `unsandboxed_warning`, `disclosed_only`; the pin
  (`InstalledAddon.binary`), the new-confirmation path and two lifecycle
  transitions.
- FFI (NC6): the native runtime is registered; callback `inspect_binary`.
- Shell (NS1 to NS3): `Inspector.swift` (Security, CryptoKit, Foundation),
  the native part of the confirmation window, 29 new strings in English and
  French, the sandbox wording rule in the localization check, `build.sh`
  steps `native` and `native-archive`.
- Testshell: the native runtime and a test inspector double.
- Reference addons: `addons-native/terminal` (Rust) and
  `addons-native/music` (Swift).

### Departures from the plan

1. **Executable bit**: checked when the process is spawned (a `Load` failure),
   not in the badge, so the core stays free of platform code.
2. **`event_json`** is taken from `pandore-wasm` (a crate dependency), so both
   tiers send identical JSON. Proposed: move it into `pandore-core::bus`.
3. **Memory limit off by default**: N5 proposed 512 MiB, but N-T5 shows macOS
   does not enforce it (below).
4. **`granted` for capabilities from the OS**: the provided set never holds
   them, so the native runtime answers with the user's grant. It is a
   consent the addon is told about, never enforced.
5. **Music uses `/usr/bin/osascript`** in a background queue instead of
   `NSAppleScript`: an Automation prompt then cannot hold an event past its
   deadline, and nothing runs off the main thread that should not.
6. **New confirmation keeps the failure history**, so a changed binary cannot
   be used to clear the crash guard.
7. **Cancelling a new confirmation** of an installed addon leaves it installed
   and disabled (new transitions `Starting + RequestConfirmation` and
   `AwaitingConfirmation + Disable`).
8. **Test inspector**: FNV-1a 64, not SHA-256. The shell uses SHA-256.
9. **Terminal shell in its own session** (`setsid`), so the process-group
   kill does not reach it; it ends on the hangup when the pty closes, or when
   the addon kills it on stop.

## The contract as it ended up

| Part | Content |
|---|---|
| Declaration | `tier = "native"`, `binaries[]` with `entry = "pandore-process-1"`, `path` an executable in the package |
| Binary check | Regular file (no link), Mach-O for macOS with the local architecture (thin or universal); otherwise "does not work" and never run |
| Process | Started with the package as working directory, environment `HOME PATH LANG LC_ALL LC_CTYPE TMPDIR USER LOGNAME SHELL` only, own process group |
| Handshake | host `hello` (protocol 1, API, id, locales); addon `hello` (protocol, SDK API in the manifest range) within 5 s |
| Messages | host: `event`, `reply`; addon: `hello`, `done`, `render`, `call`, `log` |
| Events | Same JSON as WASM, one at a time; `done` within 5 s, host call time not counted |
| UI | The widget tree, same vocabulary and limits as WASM |
| Host calls | Same names and codes as WASM, through `AddonHost`; -11 when the host is gone |
| Stop | `stop`, `done`, wait 2 s, kill the group, reap |
| C ABI | `pandore_native_run`, `_render`, `_call`, `_bytes_free`, `_log` |

## Threat table, final

| Threat | Outcome | Evidence | Not covered |
|---|---|---|---|
| Addon crashes | Only the child ends; failure counted; three give crash-guard quarantine; another addon and the core keep running | `a_crash_ends_only_the_addon_and_three_lead_to_quarantine` | A crash of Pandore itself while serving it: marker only |
| Addon hangs | `Unresponsive` after the deadline; process gone | `a_hang_is_detected_and_the_process_is_killed` (pgrep) | CPU use while it still answers |
| Exits on its own | Counted (`Exited(0)`) | `an_addon_that_exits_on_its_own_is_a_failure` | |
| Memory growth | **Not guarded on macOS**: the fixture grew to 2 GiB past a 256 MiB `setrlimit` | `memory_growth_is_not_limited_on_this_os` | All memory abuse |
| Wrong protocol or API | Refused at handshake, nothing rendered | `a_wrong_protocol_or_api_fails_the_handshake` | |
| Garbage on stdout | `Protocol` failure | `text_on_stdout_breaks_the_protocol` | |
| Undeclared or ungranted host call | -2, addon keeps running; unknown call -7 | `undeclared_and_ungranted_calls_are_refused...` | Calls straight to the OS |
| Wrong architecture | "No binary" or "does not work", never started | `a_binary_for_another_architecture_never_runs` | x86_64 Macs not tested |
| Binary swapped after confirmation | New confirmation with the native warning; not started before the answer | `a_changed_binary_asks_again...` | A swap between the hash check and the spawn |
| Signature broken or worse | Broken refused at import; worse asks again | `a_broken_signature_is_refused_at_import`, `a_worse_signature_asks_again` | Real Security framework results: manual |
| Reading the user's files, network, other apps | **Not protected** | Design (B1) | Everything |
| OS sandbox | **No evidence it works**: an ad hoc child signed with the App Sandbox entitlement is ended by SIGTRAP at start | `sandbox_entitlement_on_a_child_process` | Developer ID signed sandboxed children: unverified |
| Outliving Pandore | **Not protected** for a hostile addon (it can ignore end of input or leave the group) | Design | |
| TCC prompts naming Pandore | **Unverified** | Manual check 16 | |
| Gatekeeper and download quarantine | **Unverified**; Pandore never removes the attribute | Manual checks 1 to 4, 10, 12 | |
| Text claiming a sandbox | Refused by the localization check | Run with an injected string, above | |

## Verified, and on which machine

All the rows with a test name above, on the machine in "Environment". The
Swift addon handshake, render and stop through the C ABI
(`the_swift_addon_starts_renders_and_stops`). The terminal running a real
`zsh` on a pty, copy through the host, exit and restart
(`runs_a_command_and_shows_its_output`); no `zsh -f -i` or fixture process
left afterwards (`pgrep`).

Unverified: the shell's `Inspector` on real binaries (no test calls the
Security framework), everything on screen, Gatekeeper, the download
quarantine, Automation prompts, VoiceOver, French on screen, Intel Macs,
Linux and Windows.

## Spec gaps (proposed changes, not applied)

To [../specs/MANIFEST.md](../specs/MANIFEST.md).

1. Section 2: `binaries[].entry` means the contract name; `pandore-process-1`
   is the only one; an unknown one is "does not work" (`badge.reason.unknown-entry`).
2. Section 2: `binaries[].path` is a regular file, not a link, with code for
   that OS and architecture; checked before anything runs.
3. Section 3: catalog provider `os` for `process.pty`, `media.now-playing`,
   `media.control` (was "open" and "shell"): for native addons, present
   wherever a binary ships; for WASM, only if a shell provides it. The
   confirmation marks them "Pandore cannot limit it".
4. Section 4: a local binary that fails the check is "does not work" with
   `badge.reason.bad-binary` or `binary-wrong-arch`.
5. Section 6: the native confirmation also shows the binaries shipped, the
   signature state as reported, the Hardened Runtime and App Sandbox flags,
   the download quarantine and the SHA-256, and the line
   `import.warning.native-unsandboxed` unless the entitlement is present.
6. Section 6: a broken signature is refused; a changed hash or a worse
   signature asks again before the binary runs.
7. Section 7, native tier: the paragraph "If the native addon contract places
   addons in a separate process…" becomes the rule, with the failure kinds
   `exited`, `signaled`, `unresponsive`, `protocol`, `os-refused`.
8. Section 8, "Trust and signing": the answer for native addons is N10 (show,
   refuse broken), not signatures checked against user keys.
9. Section 5: native addons use the same vocabulary; no native views.

## Proposed DECISIONS.md edits, one by one

Status, 2026-11-29: edits 1 to 9 and 11 are recorded in DECISIONS.md ("Native
tier from Step 6"). Edit 10 is replaced by the removal rule ("Addon removal").
Edit 12 is done (Step 4 and 5 entries). Spec gaps 1, 3, 5, 7 and 9 are applied
to the spec; 2, 4, 6 and 8 are in DECISIONS.md only.

Each needs the owner's validation.

1. **Native addon contract** (replaces the open question): one child process
   per addon (model B1), wire protocol over stdin and stdout, C ABI
   `pandore_native.h` as the stable surface, `entry = "pandore-process-1"`,
   UI through the widget tree only. Evidence: `tests/native.rs`.
2. **Not a sandbox**: native addons run with the user's rights; Pandore never
   says otherwise in code, docs or UI. Evidence: N-T11, the localization rule.
3. **Swift native addons**: Swift executables linking the SDK static library,
   no shell module. Evidence: `swift_music.rs`, the grep in `build.sh`.
4. **Signing**: show the state; refuse a broken signature; pin SHA-256 and
   signature at confirmation; never remove the download quarantine, re-sign
   or add entitlements (N7, N10).
5. **Limits** (host settings): handshake 5 s, event 5 s, stop 2 s, frame
   512 KiB; no memory limit on macOS (N-T5).
6. **Environment allow list** (N9) and own process group (N16).
7. **Capability provider `os`** (N4).
8. **Build entry point**: `cargo build` and `cargo test` build the native
   crates, fixtures and the terminal; `shells/macos/build.sh build|test` also
   builds the Swift music addon and the packages; `native-archive` zips them.
9. **Dependency**: `libc` 0.2.191, `MIT OR Apache-2.0`, native tier only.
10. **Removal and update**: unchanged for Step 6 (N8 option a).
11. **Reference addon ids**: `org.pandore.terminal`, `org.pandore.music`
    (N14), with the domain caveat of S2.
12. **Step 4 and 5 edits** still pending: the 11 of WASM-FINDINGS and the 9
    of SHELL-FINDINGS.

## Owner manual checks, 2026-11-28

- **Download quarantine** (check 2): a zip downloaded with Safari and
  extracted with Archive Utility keeps `com.apple.quarantine` on the binary.
- **Gatekeeper** (check 4): macOS blocked the ad hoc signed, downloaded
  `pandore-terminal` with its dialog "Apple could not verify…". Pandore was
  not affected and counted one failure.
- **Inspector on a real binary** (seen by the agent): the pinned SHA-256 and
  `ad-hoc` match `shasum -a 256` and `codesign -dv`.

### Gatekeeper block reads as a hang

While macOS holds the blocked binary, it never answers the handshake. After
5 s the core ends it as `Unresponsive`, and the user reads "The addon stopped
answering and was ended.", which blames the addon for what the system did.
The core cannot tell a Gatekeeper block from a slow start with documented
APIs. Options, for the owner:

1. A separate failure for "no answer to the handshake", with a text that
   names both causes ("did not start in time; macOS may have blocked it, see
   its message").
2. Before starting a binary that carries the download quarantine, show that
   macOS may block it, in the confirmation.
3. Both.

Owner's choice, 2026-11-28: 3, applied. `Failure::NotStarted`
(`addon.failure.not-started`, "The addon did not start in time. If macOS
showed a message about it, macOS blocked it.") for a handshake timeout, test
`no_handshake_is_not_started_not_unresponsive`; and
`ConfirmationRequest.quarantine_notice` (`import.notice.may-be-blocked`) when
the binary carries the download quarantine, test
`a_downloaded_binary_gets_the_may_be_blocked_notice`. Manual check 4 is to
run again with this build.

## Uninstall (owner's request, 2026-11-28)

Manual checks showed no way to remove an imported addon. The owner chose:
for imported addons, forget it and delete its data, but never touch the
folder it was imported from; bundled addons can only be disabled.

- Core: `ShellInput::Uninstall { id }` stops the addon, clears its marker,
  deletes `addons/<id>/`, forgets its state, and sends
  `ShellMessage::Uninstalled { id }`. A bundled addon gets
  `addon.error.cannot-uninstall-bundled`. An addon with a confirmation open
  is left alone. Tests: `crates/pandore-testshell/tests/uninstall.rs`
  (data deleted, state forgotten, import folder kept, import asks again;
  bundled refused).
- Shell: an "Uninstall…" button on imported addons, an alert saying the
  import folder is kept, then the addon's keychain items are deleted
  (`SecItemDelete` on its service). Not run on screen; Swift test
  `testUninstallRoundTrip` checks the messages only.
- Applies to both tiers. Proposed DECISIONS.md edit: replace the open
  question "Addon removal and update" with this rule for removal; update
  stays open.

## Music: which players can be read (owner check, 2026-11-28)

The owner played music in Deezer and the Music addon showed nothing. That is
the addon's limit, not a failure: it reads only the Music app, through Apple
Events. Deezer offers no AppleScript dictionary known to the project.

- Reading what any app plays (the system "Now Playing") needs MediaRemote, a
  private framework. The rules forbid it, and no documented API was found:
  `MPNowPlayingInfoCenter` only publishes the calling app's own playback.
- So on macOS, with documented APIs only, `media.now-playing` and
  `media.control` work only for players that are scriptable through Apple
  Events. The Music addon covers the Music app; Spotify is scriptable too
  but is not added (owner's choice, 2026-11-28). Deezer, web players and other
  non-scriptable apps cannot be read.
- Proposed spec change, section 3: for macOS, the plausibility of
  `media.now-playing` and `media.control` reads "only for players scriptable
  through Apple Events; the system Now Playing needs a private framework".
- Using the system Now Playing would need an exception to "no private API",
  written in DECISIONS.md first. Not proposed: on 2026-11-29 a probe outside
  the repository (macOS 27.0.1, arm64) loaded MediaRemote and called
  `MRMediaRemoteGetNowPlayingInfo` while Deezer was playing and shown in
  Control Center. It answered with an empty dictionary: macOS does not give
  this data to an ordinary process. The known way around it has an
  Apple-signed tool load the framework for the app, borrowing that tool's
  access; that weakens a macOS restriction, so the option is stopped, as the
  Step 6 rules require.
- On the owner's request, the same day, that route was tested once, outside
  the repository, with code written for the test (nothing taken from another
  project): a small library that calls `MRMediaRemoteGetNowPlayingInfo` when
  it loads, loaded by `/usr/bin/perl`. With Deezer playing, the direct call
  answered with 0 keys, and the call made inside `/usr/bin/perl` answered with
  13 keys, including the title and artist. So the route works on macOS 27.0.1
  today.
- The owner then decided an exception, written in DECISIONS.md (2026-11-29),
  and it is applied: when the Music app has nothing to show, the addon runs
  `/usr/bin/perl` to load `lib/nowplaying.dylib` (from
  `addons-native/music/nowplaying.c`, built by `build.sh`), which prints the
  title, artist and playing state. Read only (superseded on 2026-11-29, see "Music: Spotify,
  controls, optional toggles" below): no controls are shown for that
  source. Evidence: `build.sh` then
  `PANDORE_MUSIC_EXPECT=Suzume cargo test -p pandore-native-tests --test swift_music -- --ignored --nocapture`
  with Deezer playing showed the tree "Music", "Suzume", "Kokwak" and no
  buttons, although `media.control` was granted.
- Risks of this exception: Apple can close the route in any macOS update
  (the addon then falls back to "not open"); and it reads what any app plays.
- Every file of a native package is now pinned, not only the binary (owner's
  request, 2026-11-29): `BinaryInspection.package_sha256`, SHA-256 over each
  regular file's relative path and bytes in path order, computed by the
  shell, stored with the grants and compared at each start. A changed
  `lib/nowplaying.dylib`, manifest or string file asks again. Test
  `a_changed_package_file_asks_again` (test inspector, FNV). The Swift hash
  itself is not run by any test: manual check 11 covers it. State written
  before this change has no package hash and is not compared until the next
  confirmation.

## Music: Spotify, controls, optional toggles (owner's requests, 2026-11-29)

- The Music addon also reads and controls Spotify through Apple Events
  (Spotify publishes an AppleScript dictionary). Order: a playing app among
  the Music app and Spotify, then a paused one, then the system Now Playing.
- The DECISIONS.md exception now also allows play or pause, next and
  previous through MediaRemote (`MRMediaRemoteSendCommand`, loaded in
  `/usr/bin/perl`) for other players, only when `media.control` is granted.
  Owner, 2026-11-29: with Spotify playing and `media.control` turned on with
  the new toggle, title, artist and the three buttons work. Then the other
  routes too (the Music app, and Deezer through the system Now Playing): they
  work, with a visible delay before the panel shows the new state. Likely
  cause, not measured: each refresh starts `osascript` for the Music app and
  Spotify and, when neither plays, `/usr/bin/perl`, one after the other, and
  a control waits 0.3 s before reading.
- The addon list now shows a toggle per optional capability of an installed
  addon (SHELL-FINDINGS item 6): `AddonSummary.optional`, and a grant change
  republishes the list. Test
  `the_addon_list_shows_optional_grants_and_their_changes`.

## Residual risks, in plain words

- A native addon can do anything a program you run can do: read and send
  your files, start programs, stay running. Pandore only sees what goes
  through its pipe.
- Memory use is not limited on macOS.
- macOS did not run a sandboxed ad hoc child at all, so the sandbox flag on
  the confirmation is information, not protection.
- A binary can be swapped between the check and the start.
- Whether Gatekeeper checks a downloaded addon binary when Pandore starts it
  is not known yet.
- The Music addon's Automation prompt may name Pandore, which could make a
  user think Pandore itself asks.

## Risks for Step 7 (Linux and Windows)

- The protocol and runtime use `std::process` and pipes, but the runtime uses
  `libc` (process group, `setrlimit`, signals) under `cfg(unix)`; Windows
  needs job objects for the group kill and has no signals.
- `binary.rs` checks Mach-O only: ELF and PE checks are a shortcut today.
- `inspect_binary` is a macOS shell service; each shell needs its own
  signature and hash reading, or binaries go unpinned there.
- The terminal uses POSIX ptys; Windows needs ConPTY. Music is macOS only by
  design.
- Whether `setrlimit` is enforced on Linux is untested; the test pins the
  macOS outcome only.
