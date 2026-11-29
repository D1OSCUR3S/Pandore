# Native tier: plan for Step 6

> Working file of Step 6, kept as history. Decisions:
> [DECISIONS.md](../DECISIONS.md). Step status: [ROADMAP.md](../ROADMAP.md).
> Status, 2026-11-29: the validated answers are now recorded in DECISIONS.md.

Validated by the owner on 2026-11-26 with every proposal, N1 to N16, the
`libc` dependency and the changes NC1 to NC6 and NS1 to NS3 ("Oui, tout
validé"). The answers are not in DECISIONS.md yet: the edits are proposed in
NATIVE-FINDINGS.md. Nothing in [../DECISIONS.md](../DECISIONS.md) or
[../specs/MANIFEST.md](../specs/MANIFEST.md) is changed by this plan. Open
points are in [OPEN-QUESTIONS-STEP6.md](OPEN-QUESTIONS-STEP6.md) (N1 to N16).

Two words are easy to mix up here:

- **crash-guard quarantine**: the Pandore addon state after repeated failures
  (spec section 7);
- **download quarantine**: the `com.apple.quarantine` attribute that macOS puts
  on downloaded files, which Gatekeeper reads.

## 0. Gate and inputs

| Input this step relies on | State | Where |
|---|---|---|
| Spec sections 2 to 7 | Decided 2026-11-25 | DECISIONS.md "Addon specification" |
| Step 2 findings | Reviewed 2026-11-25 | ROADMAP.md Step 2 |
| Step 3 findings | Rules validated, in DECISIONS.md | DECISIONS.md "Core rules from Step 3" |
| Step 4 findings | Validated by the owner in chat on 2026-11-26 ("Je valide, continue"). The 11 DECISIONS.md edits they propose are **not applied**: this step may not edit DECISIONS.md | WASM-FINDINGS.md |
| Step 5 findings | Validated the same way. Its 9 proposed edits are not applied. **Every row of SHELL-MANUAL-CHECKS.md still has an empty result**, so each on-screen behaviour of Step 5 stays unverified by a person | SHELL-FINDINGS.md, SHELL-MANUAL-CHECKS.md |
| Native addon contract, isolation model | **Open** | DECISIONS.md "Native addon contract" |
| Build entry point for the shells | **Open**, Step 5 proposal S1 used | DECISIONS.md "Build entry point for the shells" |
| Addon removal and update | **Open** | DECISIONS.md "Addon removal and update" |

Gate rule for Phase C: the contract (section 2), the isolation model
(section 1) and the build entry point (section 12) must be chosen by the
owner first. Without those choices, no code is written.

Environment, recorded on 2026-11-26: macOS 27.0.1 (26A434), arm64, Swift
6.4.2, Xcode at `/Applications/Xcode.app/Contents/Developer`, rustc and cargo
1.97.1. `codesign` and `spctl` are present. `security find-identity -v -p
codesigning` reports 0 valid identities. Installed Rust targets:
`aarch64-apple-darwin`, `wasm32-unknown-unknown`. No `x86_64` target.

Apple documentation read for this plan (2026-11-26, from the documentation
JSON of developer.apple.com):

- *Disable Library Validation entitlement*: under the Hardened Runtime,
  library validation "prevents a program from loading frameworks, plug-ins, or
  libraries unless they're either signed by Apple or signed with the same Team
  ID as the main executable", and Gatekeeper runs extra checks on programs that
  turn it off.
- *Hardened Runtime*: shared libraries and in-process plug-ins inherit the
  entitlements of their host executable.
- *Protecting user data with App Sandbox*: a command-line tool embedded in a
  sandboxed app must inherit the app's sandbox.

Nothing else about signing, Gatekeeper or download quarantine is verified
here. Each such statement below is marked **unverified**.

## What already exists for native addons

- Manifest (`crates/pandore-core/src/manifest.rs`): `tier = "native"` needs
  `binaries` (`os`, `arch`, `path`, `entry`, unique `os` and `arch` pair),
  refuses `entry.module`, and checks paths. `entry` has no meaning yet.
- Badges: "no binary" per OS, and for the local architecture.
- Confirmation: `native_warning` (`import.warning.native`), the extra
  acknowledgement (`native_acknowledged`, refused without it with
  `import.error.native-not-acknowledged`), and the unsigned notice on every
  request. The shell shows the warning in red above the list and turns
  Install on only after the checkbox is ticked. The English and French texts
  say "same rights as Pandore" and never mention a sandbox.
- Lifecycle: a native addon is installed disabled with
  `addon.notice.native-not-supported`, because no `AddonRuntime` has
  `Tier::Native`.
- Crash guard: a marker is written before `AddonRuntime::load` and cleared on
  `Report::Started`. `Failure` knows load, trap, fuel, memory, stack, bad tree
  and host panic. Policy: 3 failures in 10 minutes, no automatic restart.
- Seam: `AddonRuntime` and `AddonInstance` in `runtime.rs`. Every rule behind
  a host call is in `host::AddonHost`, which is tier-neutral. The WASM crate
  only moves bytes, and a native runtime can do the same.

## What the native reference addons need that WASM cannot offer

| Addon | Need | Why WASM cannot |
|---|---|---|
| terminal | Start a shell on a pseudo-terminal, read and write it all the time | No host `process.pty`; a WASM module cannot create processes or file descriptors |
| terminal | Fast, continuous output | Whole-tree renders with a fuel budget per call; a full-screen character grid is not in the vocabulary |
| music | Read and control what another app plays | `media.*` is not provided by the shell; the spec rates it "doubtful with public APIs only" on macOS. A native addon can try documented routes (Apple Events to scriptable players), at its own risk |
| any | Call an OS API with no capability yet | Only host functions are reachable from WASM |

## What the spec leaves undefined for this tier

1. The meaning of `binaries[].entry` (section 2).
2. Whether declared capabilities can be enforced for native code (section 2,
   "How the tiers differ").
3. How a native addon provides UI: its own views, or a surface (section 5).
4. How a native crash is counted when it is not in the app process (section 7).
5. Trust and signing for imported addons (section 8): "a real answer is
   needed before native addons can be imported".
6. Package format and archive (section 8).
7. A capability that a native addon gets straight from the OS (`process.pty`,
   `media.*`): the catalog says "direct OS access disclosed", but the badge
   rule needs it in P(os), and no shell provides it (N4).
8. What a grant means for such a capability, which the host cannot limit.
9. Validation of the binary itself (format, architecture), beyond the path.
10. Removal and update, grants after an update, and whether an update clears
    the crash-guard quarantine (open in DECISIONS.md).
11. Limits for native addons (time, memory, output size) and their defaults.
12. The signature state on the confirmation, and its host strings.

---

## 1. Isolation model

### Options

**A. In-process library.** Pandore loads a dynamic library (`dlopen`, or a
`Bundle`) into the app process and calls a C entry point.

**B. One helper process per addon.** The addon ships an executable. The core
starts it as a child process and talks to it over a pipe. Three IPC options:

- B1. Stdin and stdout of the child, with length-prefixed JSON frames. Only
  `std::process`. Same code on Linux and Windows.
- B2. A Unix domain socket. `std` has it on Unix only, so Windows needs other
  code.
- B3. XPC (`NSXPCConnection`). macOS only. It is meant for helpers inside the
  app bundle, and an imported addon is outside it, so this needs launchd
  wiring that is not studied (unverified).

**C. Hybrid per addon class.** Process by default, in-process for a class of
addons that needs native views. If that class were "signed with Pandore's Team
ID", it would be a back door for official addons, which is refused
(DECISIONS.md "no back door"). The only fair form is "any addon can choose
in-process", which carries A's library validation problem for every
third-party addon.

**D. B, with the OS sandbox.** The addon's executable carries the App Sandbox
entitlement (`com.apple.security.app-sandbox`) in its own signature, so macOS
confines it. Pandore cannot add it, because the entitlement is part of the
author's signature. Pandore can only read it and show it.

### Threat table

| Threat | A in-process | B helper process | D process with App Sandbox | Evidence |
|---|---|---|---|---|
| Addon crashes | Pandore dies. The marker names the addon at the next launch | The child dies. Pandore sees the exit or the signal and counts a failure. Pandore keeps running | Same as B | B and D: to test (N-T3). A: spec section 7 |
| Addon hangs | The thread is stuck. It cannot be killed alone, and the app may stop answering | The core gives an event a deadline and kills the child after it | Same as B | To test (N-T4) |
| Memory growth | Pandore's memory. Nothing can limit one addon | A per-process limit set before `exec` (`setrlimit`). Whether macOS enforces it is **unverified** | Same as B | To test (N-T5). If the test fails: "not guarded" |
| Reads Pandore's memory, other addons' data, Pandore's keychain items | Yes, same address space and same code identity | Not Pandore's memory. Files and keychain items of the user: yes, as the user. Pandore's own keychain items: may prompt, **unverified** | Files and network only where the entitlements allow. Apple behaviour, **unverified for Pandore** | Manual check |
| Calls the OS without declaring it | Yes | Yes | Only within its entitlements | Spec section 2: "a disclosure the user consents to" |
| Calls a host capability it did not declare or was not granted | Refused by `AddonHost`, but it can call the services directly in memory | Refused: the only way to the host is the pipe, checked by `AddonHost` | Same as B | To test (N-T7) |
| Keeps running after Pandore quits | Not possible | Possible: a hostile child can ignore end of input and detach | Possible, inside the sandbox | Residual risk, documented |
| Uses Pandore's privacy grants (TCC) | Yes, it is Pandore | **Unverified**: macOS may attribute a child to the "responsible" parent app, so a prompt could name Pandore. No documented API turns this off | Same | Manual check, residual risk |
| Code injection into Pandore | Library validation refuses a third-party library once Pandore has the Hardened Runtime, unless library validation is turned off (Apple doc above). Turning it off weakens a macOS protection: **this option stops there** for third-party code | No load into Pandore. The child has its own signature and its own Hardened Runtime, or none | Same as B | Apple doc |
| A UI that imitates Pandore or the system | Native views anywhere in the app | Only the widget tree, drawn by the shell. The child can still open its own windows as an app | Same as B | Design |

### Other effects

| | A | B (B1) | D |
|---|---|---|---|
| Performance | Direct calls | One JSON frame per event, render and host call. Fine for the reference addons; a full-screen terminal at 60 updates per second is unmeasured | Same as B |
| UI embedding | An `NSView` can be added straight away | No documented API found to show another process's view in Pandore's window (unverified that none exists). The UI is the widget tree, shared with WASM. A shared `IOSurface` is possible but means a large new design | Same as B |
| Signing | Same Team ID as Pandore under the Hardened Runtime, or library validation off | The author signs the executable or not; Pandore inspects and shows the state | The sandbox entitlement needs a signature that carries it |
| Linux, Windows | `dlopen` and `LoadLibrary`, each OS with its own loader rules | `std::process` and pipes run on all three | Each OS has its own sandbox, or none: not portable |

### Is any of them a sandbox?

No for A, B and C: the addon runs with the user's rights. Only D uses an OS
sandbox, and only when the author signs the executable with the App Sandbox
entitlement. The terminal cannot be sandboxed in a useful way, because a
sandboxed shell would inherit the sandbox. Whether macOS sandboxes a child
that has the entitlement when its parent is not sandboxed is **unverified**
(N-T11).

### Recommendation

**B1 for every native addon, plus showing D's state.** One helper process per
addon, framed JSON over stdin and stdout, and the UI as the widget tree. If
the executable is validly signed with the App Sandbox entitlement, the
confirmation says so. It is not required (N1).

Why: it is the only option where a crash, a hang and an undeclared host call
are handled by Pandore without turning off a macOS protection. It runs on all
three OSes with `std` only. It keeps one UI path for both tiers.

Cost: native addons cannot show their own views. The terminal must fit the
widget tree (section 9 and N6).

The confirmation, the crash guard and the hang deadline are mitigations,
never a sandbox. No code, document or UI string calls them one.

---

## 2. The native addon contract

Everything in this section is **proposed**. What is validated is marked so.

### Declaring itself

- Manifest as decided, `tier = "native"`, with `binaries` (validated).
- `binaries[].path`: an executable file in the package (proposed meaning).
- `binaries[].entry`: the name of the contract the binary speaks,
  `"pandore-process-1"`. Any other value: "does not work", with the reason
  `badge.reason.unknown-entry`. A later in-process contract would get a new
  name, without a new `manifest_version` (N2).
- The same `path` may appear in two entries (a universal binary for `arm64`
  and `x86_64`).

### Stable surface: a C ABI over a wire protocol

| Layer | What | Versioned by |
|---|---|---|
| Wire protocol | Frames on the child's stdin and stdout: a 4-byte little-endian length, then UTF-8 JSON. Stderr is the addon's log | `protocol` in the handshake (1) |
| C ABI | `crates/pandore-native-sdk/include/pandore_native.h`, built into `libpandore_native_sdk.a` from this repo. It speaks the protocol for the addon | Host API version (`0.1.0`, W4) |
| Rust API | The same crate, used as a Rust library | Same |

So the C header is the stable surface for addon authors. The wire protocol
can change under it within the same major version.

Header sketch (proposed, names may change in Phase C):

```c
typedef struct {
    void *ctx;
    /* One event as JSON, the same shape as for WASM addons. */
    void (*on_event)(void *ctx, const uint8_t *json, size_t len);
} PandoreNativeAddon;

/* Runs the protocol on stdin and stdout until a stop event or end of input.
 * Returns 0 on a normal stop. */
int32_t pandore_native_run(const PandoreNativeAddon *addon);
/* Sends a whole widget tree (JSON, the WASM vocabulary). */
int32_t pandore_native_render(const uint8_t *json, size_t len);
/* One host call: name ("kv_get", "clipboard_write", ...) and JSON args.
 * Returns the same codes as WASM (-1 to -10), the result in `out`. */
int32_t pandore_native_call(const char *name, const uint8_t *args, size_t len,
                            PandoreNativeBuf *out);
int32_t pandore_native_log(const uint8_t *text, size_t len);
```

### Messages

| Direction | Type | Content |
|---|---|---|
| host to addon | `hello` | `protocol`, host `api`, addon `id`, user locales |
| addon to host | `hello` | `protocol`, the `api` the SDK was built for |
| host to addon | `event` | Exactly the WASM event JSON: `start`, `stop`, `grants-changed`, `widget`, `timer`, `http-*` |
| addon to host | `done` | The event was handled (an acknowledgement, so a hang can be seen) |
| addon to host | `render` | A whole tree, checked by the core like a WASM tree |
| addon to host | `call` | `seq`, name, args |
| host to addon | `reply` | `seq`, code, result |
| addon to host | `log` | A line of text |

### Versioning

- The core checks the manifest `api` against the host API, as for WASM
  (validated).
- In the handshake, a `protocol` the host does not speak, or an SDK `api`
  outside the manifest range, ends the addon with
  `addon.failure.protocol` (proposed). Test N-T6.

### Capability calls

- Every `call` goes to `AddonHost`, the same object and the same checks as
  WASM: declared, granted, provided, rate limit, argument limits, the
  clipboard press rule, scopes. An undeclared or ungranted call gets -2, an
  unprovided one -3 (as WASM). Test N-T7.
- What this does not cover: a native addon can call the OS without going
  through the host. Declared capabilities are a disclosure (spec section 2).
- Capabilities a native addon takes straight from the OS (`process.pty`,
  `media.*`): the host provides nothing for them. Options in N4.

### UI

The widget tree, the same vocabulary and the same limits as WASM. The core
resolves keys and sends the shell the same `ShellNode` tree. Nothing in the
shell's renderer depends on the tier.

### Data and memory across the boundary

- Nothing is shared: two processes, bytes copied through the pipe.
- In the C ABI, bytes given to `on_event` are borrowed for the call only;
  `PandoreNativeBuf` is owned by the SDK. The same rule as `pandore.h`.
- Frame size limit: the tree limit (256 KiB) plus margin, as a host setting.
  A larger frame is a protocol failure.
- Stdout belongs to the protocol. A stray write by the addon breaks a frame
  and fails it (test N-T8). The SDK documents it.

### Errors

- The C ABI returns codes and never unwinds across it: the SDK catches panics
  at every `extern "C"` function (the same rule as `pandore.h`).
- Host-side failures: `Exited(code)`, `Signaled`, `Unresponsive`, `Protocol`,
  plus the existing `Load` and `BadTree` (core change NC1).

### Lifecycle and shutdown

1. Spawn with a cleared environment plus an allow list (N9), the package
   directory as the working directory, the stdin and stdout pipes, and stderr
   to the core log.
2. Handshake within a deadline (host setting, proposed 5 s).
3. `start` event, then the first `render`: `Report::Started`, and the marker
   is cleared (as today).
4. `stop` event, wait for `done` and a clean exit within a deadline (proposed
   2 s), then kill. `join` returns only once the child is reaped.
5. End of input on stdin: the SDK exits. A hostile addon may not (residual
   risk).

---

## 3. How Swift native addons fit

- A Swift native addon is a Swift **executable**, built with `swiftc` or
  SwiftPM from this repo, that links `libpandore_native_sdk.a` through a
  module map, the same way the shell links `CPandore` today.
- It may use any documented Apple framework for its own work (Foundation,
  ScriptingBridge or `NSAppleScript` for music). Its UI is the widget tree, so
  no SwiftUI view leaves the addon.
- It must not import `PandoreShellCore` or `PandoreShell`, and must not rely
  on the shell's JSON messages or internal types. A test greps the addon
  sources for those module names (N-T12).
- So the shell can change freely: the only link is the C header, which is
  versioned by the host API.
- Rust native addons use `pandore-native-sdk` as a Rust library, with the same
  messages.

---

## 4. Loading

- **Discovery**: unchanged. The bundled directory and imports go through one
  path (decided).
- **Binary validation** (new, in the core, platform-neutral byte parsing):
  - the entry for the local OS and architecture exists;
  - the file is a regular file inside the package, with the executable bit;
  - its header matches the OS and architecture: Mach-O magic and CPU type for
    macOS (thin, or a universal binary containing that architecture).
    ELF and PE come in Step 7.
  - Failing any of these: "does not work" with a reason, never executed.
    Test N-T9 uses a crafted header, so no foreign binary is ever run.
- **Integrity pin**: at confirmation, the shell computes the SHA-256 of the
  binary (CryptoKit, a system framework). The core stores it with the grants.
  Before each start, it is computed again: a mismatch sends the addon back to
  "awaiting confirmation" with the native warning (N7). A file swapped between
  the check and the spawn is not caught (residual risk).
- **Order**: as today (sorted). Native addons start like WASM addons.
- **Failure**: spawn error or failed handshake gives `Failure::Load` and goes
  through the crash guard.
- **Unloading**: `stop`, deadline, kill, reap. A process can always be
  unloaded, unlike an in-process library.
- **Removal and update**: open in DECISIONS.md. Options in N8. This step
  proposes no removal UI and keeps "already installed" for a second import.
  Only the pinned hash detects a changed binary.

---

## 5. Signing and trust

| Option | What Pandore requires | Trade-off |
|---|---|---|
| S-a | Nothing. It shows the state | Works for unsigned community builds. Proves nothing |
| S-b | A valid signature (ad hoc accepted) | Detects a modified file. Proves no identity |
| S-c | Developer ID and notarization | A real identity. Needs distribution (out of scope) and excludes hobby authors |

Proposed: **S-a, with an exception for a broken signature.** A binary that is
signed but fails the check is refused with `import.error.signature-invalid`.
Unsigned and ad hoc binaries are allowed, and the confirmation says so (N10).

What the shell inspects, before confirmation and at each start, through a new
service (core change NC4), with documented Security framework calls
(`SecStaticCodeCreateWithPath`, `SecStaticCodeCheckValidity`,
`SecCodeCopySigningInformation`) and the Foundation quarantine resource key
(`NSURLQuarantinePropertiesKey`):

- signature: none, ad hoc, valid with a Team ID, or invalid;
- Team ID and signing identifier, as reported (not a proof of who the author
  is);
- the Hardened Runtime flag and the App Sandbox entitlement, as reported;
- the download quarantine attribute, present or absent.

What Pandore never does: it never removes the download quarantine attribute,
never asks the user to turn Gatekeeper off, never adds an entitlement and
never re-signs an addon. If macOS refuses to run the binary, the user sees a
load failure with `addon.failure.os-refused`.

Unverifiable by the host: who wrote the code, what it does, whether a Team ID
belongs to someone trustworthy, and whether Gatekeeper will allow the spawn.
That last one is **unverified**, manual check only.

Pandore's own Hardened Runtime and library validation are not affected by
option B: no addon code loads into Pandore (Apple doc above).

---

## 6. Import and confirmation flow

1. The user downloads an archive in a browser and extracts it (Archive
   Utility). The package format is still open; a folder is imported, as today
   (N11).
2. Settings, Import Addon…, pick the folder. The source shown is the path the
   host saw (decided).
3. The core validates the manifest, then the binary (section 4). The shell
   inspects the binary (section 5). No addon code runs.
4. Confirmation (native):
   - warning on top, in red: the existing `import.warning.native`, plus a new
     line when the binary is not sandboxed by the OS (`import.warning.native-unsandboxed`);
   - name, description marked "declared by the author", id, version, tier,
     source, authors and homepage marked unverified;
   - **binaries shipped**: one line per `os` and `arch`, with the local one
     marked;
   - **signature state**, download quarantine state, Hardened Runtime, App
     Sandbox, Team ID shown as reported;
   - badges per OS;
   - required permissions, then optional toggles. For a capability the
     native addon takes from the OS, the line says that Pandore cannot limit
     it (`permission.disclosed-only`);
   - the extra checkbox, and Install turned on only after it.
5. Confirm: grants and hash stored, addon started.

Intent of the stronger warning, in one sentence: the user must understand that
this is a program that runs with their rights, and that the list below is what
its author says, not what Pandore can stop. Proposed English text for the new
line: "This program is not confined by macOS. It can read your files and use
the network like any app you run." French: "Ce programme n'est pas confiné par
macOS. Il peut lire vos fichiers et utiliser le réseau comme toute application
que vous lancez."

The warning is shown again:
- at the first enable of a bundled native addon (bundled addons follow the
  same rule, decided);
- when the pinned hash no longer matches (N7);
- when the signature state changes for the worse (valid to none or invalid);
- when an update adds capabilities (once updates exist, N8).

The user can revoke afterwards: optional grants (as WASM; no list UI exists
yet, SHELL-FINDINGS item 6), disable (the process is stopped), and enable
again only through the warning after a crash-guard quarantine.

---

## 7. Crash guard for native

| Event | Detection (B) | Counted | Notes |
|---|---|---|---|
| Crash, abort, signal | Child exit status | Yes | Pandore keeps running |
| Non-zero exit without `stop` | Exit status | Yes | |
| Clean exit without `stop` | Exit status 0 | Yes, `Exited(0)` | An addon must not stop on its own |
| Hang on an event | No `done` before the deadline (host setting, proposed 5 s) | Yes, `Unresponsive`, and kill | Time spent waiting on a host reply does not count |
| Protocol garbage, frame too large | Frame decoder | Yes, `Protocol`, and kill | |
| Bad tree | The core's tree check | Yes, as WASM | |
| Memory over the limit | The OS kills the child, if `setrlimit` works (N-T5) | Yes | Unverified on macOS |
| Pandore itself crashes while serving the addon | Marker at the next launch | Yes, as today | The marker covers spawn and handshake |

Policy: unchanged and decided. 3 failures in 10 minutes, no automatic
restart, re-enable only after the warning. The user sees the existing
`addon.failure.*` notice in place of the UI, plus the new keys.

Cannot be guarded: anything the addon does to the system outside the host
(files, network, other processes, persistence), work it leaves running after
it is killed (grandchildren, unless it runs them in its own process group),
CPU use while it is otherwise responsive, and abuse of TCC attribution.

---

## 8. Compatibility badge for native addons

No new rule. The existing computation holds (spec section 4): "no binary" for
an OS without an entry, and locally also for the architecture. Two additions
are proposed:

- a binary that fails validation (format or architecture) shows "does not
  work" with `badge.reason.bad-binary`;
- capabilities taken from the OS follow N4. With the recommended option, the
  terminal shows "works" on macOS and "no binary" on Linux and Windows.

The shell shows the binaries line in the confirmation (section 6) next to the
badges, so "no binary" is explained by what is shipped.

---

## 9. Reference addons

From the five (terminal, notes, metrics, music, AI chat), notes, metrics and
AI chat stay WASM.

| Addon | Language | What it proves | Built by |
|---|---|---|---|
| `org.pandore.terminal` (id proposed) | Rust | A pseudo-terminal (`process.pty` disclosed), continuous output, input, the SDK as a Rust library | `cargo build`, workspace member `addons-native/terminal` |
| `org.pandore.music` (id proposed) | Swift | The C ABI from Swift, a Swift executable with no shell types, Apple Events to Music.app (documented `NSAppleScript`, `media.now-playing` and `media.control` disclosed) | `shells/macos/build.sh build`, `swiftc` against the SDK static library |

The terminal within the current vocabulary: a scrolling `text` node per line
(monospace), a `text-input` that sends a line on `submit`, escape sequences
stripped. It is a line terminal, not a full-screen one (no `vim`). A real
grid needs a new node, which is a spec change (N6).

Music risk: Apple Events from a helper needs the user's Automation consent.
Which app the prompt names, and whether a helper without its own `Info.plist`
gets a prompt at all, is **unverified** (N12). If it fails, the addon stays
in the repo as the Swift conformance proof and shows its error state.

Metrics stays WASM: a native metrics addon would hit the same
`mach_host_self` question as the shell (SHELL-FINDINGS "Unreachable").

---

## 10. Tests

Automated, all run by `cargo test` (and `--release`). The fixtures are small
Rust binaries in a test-only package `crates/pandore-native-tests`, built from
source, so `CARGO_BIN_EXE_*` gives their paths.

| Id | Test | Expected |
|---|---|---|
| N-T1 | Native manifest and binary validation: missing, not executable, outside the package, wrong magic, unknown `entry` | Rejected or "does not work" with the reason, never spawned |
| N-T2 | Conformance: the fixture `conform` runs handshake, start, render, an event round trip, a kv call, stop | Same tree and kv state as the WASM probe |
| N-T3 | `crash` aborts on the first event | Failure counted, the core thread is alive, another addon keeps running, third crash leads to crash-guard quarantine |
| N-T4 | `hang` never sends `done` | `Unresponsive` after the deadline, child killed and reaped |
| N-T5 | `leak` allocates without end, under a limit | Killed by the OS if `setrlimit` holds, otherwise the test records "not enforced" and the plan's line says "not guarded" |
| N-T6 | `bad-api`: wrong `protocol`, SDK `api` out of range | `Protocol` failure, nothing rendered |
| N-T7 | `undeclared`: calls kv without declaring it, and clipboard declared but not granted | -2 for both, addon keeps running |
| N-T8 | `stdout-noise` prints to stdout | `Protocol` failure |
| N-T9 | Wrong architecture: a package whose binary header is `x86_64` only (crafted bytes, never executed) | Local badge "no binary", enable refused |
| N-T10 | `exit-early` exits 0 without a stop | Counted as a failure |
| N-T11 | `sandboxed`: ad hoc signed with the App Sandbox entitlement, tries to read a file in the home folder | Records what macOS does. Only a pass here allows the confirmation to say "confined by macOS" |
| N-T12 | Swift addon sources import no shell module | grep in the build script |
| N-T13 | Pinned hash: change one byte of the binary after confirmation | Back to awaiting confirmation, never spawned |

Swift tests (in `shells/macos`): the confirmation decodes the new fields; the
localization check covers every new key in English and French; a string
check refuses "sandbox" in any host string except the one that reports the
OS state, so no text claims a sandbox the tests do not support.

Manual checklist for the owner (written in Phase D, `NATIVE-MANUAL-CHECKS.md`):
download a built archive with a real browser from a local server
(`python3 -m http.server` then Safari), extract, check the attribute with
`xattr`, import, first launch; then the same with an unsigned, an ad hoc and a
broken signature; the confirmation contents and the checkbox; revoke an
optional grant, disable; the crash fixture three times and recovery; the hang
fixture; the wrong-architecture package; the music Automation prompt. Quarantine
behaviour is verified only through a real browser download, never by setting
the attribute by hand.

---

## 11. Minimal core and shell changes

Each is approved one by one by the owner.

| Id | Where | Change | Reason | Impact |
|---|---|---|---|---|
| NC1 | `pandore-core` `runtime.rs` | `Failure` variants `Exited`, `Signaled`, `Unresponsive`, `Protocol`, `OsRefused`, with host keys | Native failures | New keys in the String Catalog |
| NC2 | `pandore-core` `shell.rs` | The "native not supported" notice only when no native runtime is registered (already keyed on the runtime list; check and test) | Native addons can run | Existing test adjusted, not weakened |
| NC3 | `pandore-core` manifest | Binary validation (section 4), `entry` meaning, `badge.reason.bad-binary`, `unknown-entry` | Section 4 | New tests |
| NC4 | `pandore-core` `services.rs` | Service `BinaryInspector` (signature, quarantine, hash), optional like the others; `ConfirmationRequest` gains `binaries` and `inspection`; the hash is stored with the grants | Sections 5, 6 | `state.json` gains a field (default empty, old files still load) |
| NC5 | `pandore-core` catalog | Capabilities taken from the OS (N4) | Badges for terminal and music | Catalog data and one badge rule |
| NC6 | `pandore-ffi` | Register the native runtime; callback `inspect_binary` | Shell services | Header grows; old callbacks unchanged |
| NS1 | `shells/macos` | `BinaryInspector` in Swift (Security, CryptoKit, Foundation) | Section 5 | No new package |
| NS2 | `shells/macos` | Confirmation: binaries, signature lines, new warning line | Section 6 | Strings en and fr |
| NS3 | `shells/macos/build.sh` | Build the Swift music addon and the native packages, a `native-archive` command for the browser check | Section 9 | New commands |

New crates (not changes): `crates/pandore-native` (host side, the
`AddonRuntime` for `Tier::Native`), `crates/pandore-native-sdk` (addon side),
`crates/pandore-native-tests` (fixtures and tests, `publish = false`). New
folder `addons-native/` (terminal in Rust, music in Swift).

---

## 12. Dependencies, build entry point, order, out of scope

### Dependencies

| Crate | Version | License (read from files) | MIT-compatible | Purpose | Why not std or the SDK |
|---|---|---|---|---|---|
| `libc` | 0.2.191, exact pin | `MIT OR Apache-2.0` in `Cargo.toml`; `LICENSE-MIT` and `LICENSE-APACHE` present and read (local registry, 2026-11-26). Only optional dependencies | yes | `setrlimit` before `exec` (host); `posix_openpt`, `grantpt`, `unlockpt`, `ptsname`, `setsid`, `ioctl` with window size (terminal) | `std` has no pseudo-terminal, no `setrlimit` and no `ioctl`. Hand-written `extern` declarations would avoid it, but struct layouts per OS then become our job |

Option without any new dependency: hand-written declarations for the few
calls (N13). Already in the lock and reused: `serde`, `serde_json`, `semver`.
No Swift package. Status: **proposed, not validated**, so not used until the
owner says so.

### Build entry point (proposed extension of the decided one)

- `cargo build`, `cargo test`, `cargo test --release`, `cargo fmt --all
  --check`, `cargo clippy --workspace --all-targets -- -D warnings` also build
  and check the new crates, the fixtures and `addons-native/terminal`
  (workspace members).
- `shells/macos/build.sh build` also builds the Swift music addon and
  assembles the native packages under `shells/macos/build/native/`.
- `shells/macos/build.sh native-archive` zips one package for the browser
  download check.
- Native packages are not bundled in `Pandore.app` in this step: they are
  imported, so the confirmation is exercised.

### Order of implementation, each step checkable alone

1. `pandore-native-sdk`: protocol frames, the C header, the Rust API. Unit
   tests on frames.
2. NC3 binary validation, with N-T1 and N-T9.
3. `pandore-native` runtime, NC1, NC2, and the fixtures: N-T2 to N-T8, N-T10.
4. NC4 and NC6 inspection and hash, N-T13; NS1, NS2; Swift tests and the
   localization check.
5. NC5 and the terminal addon.
6. The music addon in Swift, N-T12.
7. N-T11 sandbox experiment, its result written in the findings.
8. Phase D checks, manual checklist, findings, docs.

### Out of scope

Linux and Windows native addons (the contract uses only `std::process` and
pipes so they stay possible), distribution, notarization, Developer ID, an
update feed, any addon store or catalog, removal and update UI, a styled
character grid node, and native views embedded in the shell.
