# Addon ABI

How an addon talks to the host, for both tiers. Unstable 0.x: the host API
is `0.1.0` until a first release (DECISIONS.md, "WASM tier from Step 4").
The manifest, capabilities and widget vocabulary are in
[MANIFEST.md](MANIFEST.md); the rules behind them are in
[../DECISIONS.md](../DECISIONS.md). If this file and the code differ, the
code is right and this file is fixed.

Both tiers share three things:

- **Events**: UTF-8 JSON objects with `type` first. `start`, `stop`,
  `grants-changed`, `settings` (with `values`), `timer` (with `timer`),
  `widget` (with `node`, `kind` among `press`, `change`, `submit`, `focus`,
  `blur`, `input`, `resize` and `shortcut`, and `value` for text), and for `net.http`: `http-head` (`request`,
  `status`, `headers`), `http-chunk` (`request`, `data`), `http-end`
  (`request`), `http-error` (`request`, `reason`). Events reach an addon one
  at a time, in order.
- **The widget tree**: the whole tree as JSON on each render, same vocabulary
  and limits for both tiers. The core checks it, resolves string keys and
  sends display text to the shell.
- **Host calls**: the same names, the same checks in
  `crates/pandore-core/src/host.rs` (declared, granted, provided, rate limit,
  argument limits, scopes) and the same codes.

## Result codes

| Code | Meaning |
|---|---|
| 0 or more | Success (for some calls, a length or an id) |
| -1 | Not found |
| -2 | Not declared or not granted |
| -3 | Not provided on this platform |
| -4 | Bad pointer, bad input or not UTF-8 |
| -5 | Storage error |
| -6 | Rate limited |
| -7 | Invalid argument (bad JSON, interval too short, kind or host outside the scope) |
| -8 | Needs a user action (`clipboard.write` outside a `press`) |
| -9 | Busy (too many timers or open requests) |
| -10 | Platform error (the shell's service failed) |
| -11 | The host is gone (native tier only) |

A refused call never fails the addon. Only traps, fuel, memory, stack, bad
trees and, for native addons, the process failures below do.

## WASM tier

An addon is a plain WASM module (no component model), run by wasmi
(`crates/pandore-wasm`).

Exports:

- `memory`
- `pandore_alloc(len: i32) -> i32`: the host asks for a buffer in addon
  memory, writes into it, and passes it on. The addon owns it.
- `pandore_event(ptr: i32, len: i32)`: one event as JSON.
- `pandore_render() -> i64`: `ptr << 32 | len` of the tree JSON, valid until
  the next call. Called after every event except `stop`. A tree identical to
  the previous one is not sent to the shell.

Imports, module `pandore`:

| Function | Capability |
|---|---|
| `log(ptr, len)` | base |
| `granted(ptr, len)` | base: is this capability granted now |
| `timer_set(id, interval_ms, repeat)`, `timer_clear(id)` | base: at most 4 timers, at least 250 ms |
| `kv_get`, `kv_set`, `kv_delete`, `kv_keys` | `storage.kv` |
| `clipboard_write(ptr, len)` | `clipboard.write` |
| `secret_get`, `secret_set`, `secret_delete` | `storage.secret` |
| `metrics_read(kinds_ptr, kinds_len, out_ptr, out_cap)` | `system.metrics` |
| `http_request(ptr, len) -> id`, `http_cancel(id)` | `net.http` |

Data rules: inputs are `(ptr, len)` pairs copied by the host during the call.
Outputs are `(out_ptr, out_cap)`: the host returns the full length and writes
only if it fits, so the addon grows its buffer and calls again. The host never
keeps a pointer into addon memory. An import the host does not know fails
instantiation (`addon.failure.load`): that is how an addon built for a newer
host is caught.

`addons/pandore-addon` is the Rust helper library the reference addons use.

## Native tier

An addon is an executable that the core starts as a child process
(`crates/pandore-native`). Not a sandbox: it runs with the user's rights, and
only what goes through the protocol is checked.

Declared with `tier = "native"` and one `[[binaries]]` entry per OS and
architecture, `entry = "pandore-process-1"`. Any other `entry` reads "does not
work".

### Wire protocol

- A frame is a 4-byte little-endian length, then that many bytes of UTF-8
  JSON, an object whose `type` names the message. The core writes the
  addon's stdin and reads its stdout. Stderr is the addon's log. A stray write
  to stdout breaks a frame and fails the addon.
- Protocol version `1` (`crates/pandore-native-sdk/src/protocol.rs`).
- Host call names are those of the WASM imports, with JSON arguments, plus
  `terminal_write` (`node`, `data`: text for a `terminal` node, at most
  64 KiB) and `terminal_close` (`node`), base API, native tier only today.
  A node is open from its first write until it is closed, at most 8 at once,
  and need not be in the current tree, so a terminal in another tab keeps
  its screen. Closing tells the shell to drop that screen; closing a node
  never written to is not an error. `transient_show` (`leading`, `trailing`:
  nodes checked as a wing's; `duration_ms`, 500 to 5000) needs
  `ui.transient`: the shell shows those nodes beside the closed notch, in
  place of every wing, for that time, and a new call replaces them. Native tier only today.
- Frame limit 512 KiB (host setting).

| Direction | `type` | Content |
|---|---|---|
| host to addon | `hello` | `protocol`, host `api`, addon `id`, user locales |
| addon to host | `hello` | `protocol`, the `api` the SDK was built for, inside the manifest range |
| host to addon | `event` | One event, the same JSON as for WASM |
| addon to host | `done` | The event was handled |
| addon to host | `render` | A whole tree |
| addon to host | `call` | `seq`, name, JSON arguments |
| host to addon | `reply` | `seq`, code, result |
| addon to host | `log` | A line of text |

### Lifecycle

1. The core checks the binary for the local OS and architecture (regular
   file, executable, right format: Mach-O on macOS today), then starts it with
   the package as working directory, a cleared environment plus `HOME`,
   `PATH`, `LANG`, `LC_ALL`, `LC_CTYPE`, `TMPDIR`, `USER`, `LOGNAME`, `SHELL`,
   in its own process group.
2. Handshake within 5 s. No answer reads "did not start in time".
3. `start`, then events; each needs `done` within 5 s, time waiting on a host
   reply not counted.
4. Stop: `stop` event, `done`, 2 s, then the whole process group is killed
   and the child reaped.

Failures counted by the crash guard: exited (also with code 0 without
`stop`), signaled, unresponsive, protocol, OS refused, not started.

### SDK

- C ABI: `crates/pandore-native-sdk/include/pandore_native.h`, built into
  `libpandore_native_sdk.a`. This is the stable surface for authors:
  `pandore_native_run`, `pandore_native_render`, `pandore_native_call`,
  `pandore_native_bytes_free`, `pandore_native_log`. The header states the
  threading and memory rules.
- Rust: the same crate as a library (`addons-native/terminal`).
- Swift: an executable that links the static library through a module map
  and no shell module (`addons-native/music`).
