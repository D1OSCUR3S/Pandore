# WASM tier: plan for Step 4

> Working file of Step 4, kept as history. Decisions:
> [DECISIONS.md](../DECISIONS.md). Step status: [ROADMAP.md](../ROADMAP.md).

Proposals only. Nothing here is decided until the owner validates it. Nothing in
[../DECISIONS.md](../DECISIONS.md) or [../specs/MANIFEST.md](../specs/MANIFEST.md)
is changed by this file. Questions with options: [OPEN-QUESTIONS-STEP4.md](OPEN-QUESTIONS-STEP4.md)
(referred to as W1, W2, ...).

## 0. Observation (Phase A)

### Environment

Recorded on 2026-11-25: macOS 27.0.1 (26A434), Darwin 27.0.0, arm64.
`rustc 1.97.1 (8bab26f4f 2026-07-14)`, `cargo 1.97.1 (c980f4866 2026-06-30)`,
toolchain `stable-aarch64-apple-darwin`. Installed targets:
`aarch64-apple-darwin`, `wasm32-unknown-unknown` (ships its own `rust-lld`).
Not installed: wasm-tools, wat2wasm, wasm-opt, wasm-bindgen, cargo-component,
TinyGo, Zig, Emscripten, wasi-sdk. Nothing was installed.

### Gate check

| Point | Where recorded | Answer used by this plan |
|---|---|---|
| WASM runtime | DECISIONS.md "WASM runtime for Step 3" | G1, validated by the owner in this session: wasmi 2.0.3, plain modules, hand-written ABI, fuel per call, `opt-level = 3`, also for Step 4. Component model stays open long term. |
| Widget vocabulary | Spec section 5, DECISIONS.md "Widget tree"; open items under "Widget vocabulary for WASM addons" | G2, validated in this session: Step 4 uses the spec section 5 node set. Diff, `text-input` focus, animation and later additions stay out (W-list). Tree limits, palette and the other undefined details are proposed here. |
| Step 3 findings relied on | DECISIONS.md "Core rules from Step 3"; CORE-FINDINGS gaps 9 and 15 | G3, validated in this session: `text-input` without `ui.text-input` is a bad tree (gap 9); timers belong to the Step 4 base API (gap 15). Step 3 is treated as reviewed. |

G1 to G3 are owner answers given in chat. They are proposed as DECISIONS.md
edits in WASM-FINDINGS.md (Phase E), not written there now.

### What exists for the WASM tier

- Built (Step 3): `AddonRuntime` and `pandore-wasm` (one thread per instance,
  fuel per call, memory cap, failures trap, fuel, stack, memory, bad tree, load,
  host panic); host calls `log`, `granted`, `kv_get`, `kv_set`, `kv_delete`,
  `kv_keys`; events as JSON with `type` first; `tree::resolve` (unique ids,
  `key` or `value`, `meter` in range, package image path); `check_call`;
  crash guard and quarantine; bounded event bus; a fake `Platform` in tests.
- Missing: tree size and depth limits, host call rate limit, defaults for fuel,
  memory and queue size, timers, every capability except `storage.kv`, text
  color, a headless renderer, any real addon. `platforms.toml` has no entry.
- Spike leftovers: `spikes/first-spike/` (read-only, not used).

## 1. Addon ABI

Extends the Step 3 ABI, same conventions. Nothing below removes or changes an
existing function.

### Ownership and data flow

- All addon data lives in addon memory. The host never keeps a pointer into it
  across calls.
- Host to addon: the host calls `pandore_alloc(len)`, writes `len` bytes there,
  then passes `(ptr, len)`. The addon owns and frees the buffer.
- Addon to host, inputs: `(ptr, len)` pairs, read and copied by the host during
  the call.
- Addon to host, outputs: `(out_ptr, out_cap)`. The host returns the full length
  and writes only if it fits. A result longer than `out_cap` returns the length
  and writes nothing, so the addon grows its buffer and calls again.
- Text is UTF-8. Structured data is JSON (decided for tree and events).

### Exports (unchanged)

`memory`, `pandore_alloc(len) -> ptr`, `pandore_event(ptr, len)`,
`pandore_render() -> i64` (`ptr << 32 | len`, buffer valid until the next call).

### Initialization and the event loop (unchanged)

Instantiate, then `start` event, then render. After every event except `stop`,
the host calls `pandore_render` and checks the tree. The core does not forward a
tree byte-identical to the previous one (replacement only, no diff).

### Imports, module `pandore`

Existing: `log`, `granted`, `kv_get`, `kv_set`, `kv_delete`, `kv_keys`.

New, base API (no capability, W2):

| Function | Returns | Meaning |
|---|---|---|
| `timer_set(id: i32, interval_ms: i32, repeat: i32)` | 0 or error | Starts or replaces timer `id`. Delivers `{"type":"timer","timer":id}`. |
| `timer_clear(id: i32)` | 0 or error | Stops timer `id`. |

New, capabilities:

| Function | Capability | Returns |
|---|---|---|
| `clipboard_write(ptr, len)` | `clipboard.write` | 0 or error |
| `secret_get(key_ptr, key_len, out_ptr, out_cap)` | `storage.secret` | length or error |
| `secret_set(key_ptr, key_len, val_ptr, val_len)` | `storage.secret` | 0 or error |
| `secret_delete(key_ptr, key_len)` | `storage.secret` | 0 or error |
| `metrics_read(kinds_ptr, kinds_len, out_ptr, out_cap)` | `system.metrics` | length of a JSON sample or error |
| `http_request(req_ptr, req_len)` | `net.http` | request id (> 0) or error |
| `http_cancel(id: i32)` | `net.http` | 0 or error |

`http_request` takes JSON `{"method","url","headers","body"}` and returns at
once. The response arrives as events (W3): `http-head` (`request`, `status`,
`headers`), then zero or more `http-chunk` (`request`, `data`, UTF-8 text), then
`http-end` or `http-error` (`request`, `reason`). Request and response bodies
are text only (W8).

### Errors

Existing: -1 not found, -2 not declared or not granted, -3 not provided, -4 bad
pointer or not UTF-8, -5 storage error. New: -6 rate limited, -7 invalid
argument (bad JSON, interval too short, kind outside scope, host outside scope),
-8 needs a user action (W5), -9 busy (too many open requests or timers), -10
platform error (the service failed). A refused call never fails the addon. Only
traps, fuel, memory, stack and bad trees do (decided crash guard rules).

### Versioning against `api`

- The host links every function it knows. An import the host does not know
  fails instantiation, reported as `addon.failure.load`. That is the check for an
  addon built against a newer host.
- `api` in the manifest is checked before load, as in Step 3. The host API
  version for Step 4 is W4.
- Capability functions link for every addon; the capability check happens per
  call, because optional grants change at runtime.

## 2. Widget vocabulary as implemented

Addons: N = notes, M = metrics, A = AI chat.

| Node | Properties | Events | Required by |
|---|---|---|---|
| `column`, `row` | `children` | none | N, M, A |
| `scroll` | `child` | none | N (note list), A (conversation) |
| `text` | `text` (label), `size`, `weight`, `monospace` (Step 3), `color` (new) | none | N, M, A. `size`: M. `weight`: A. `color`: A (error line), M (secondary labels). `monospace`: none, kept from Step 3. |
| `button` | `id`, `label` | `press` | N (new, delete, copy), A (send, copy, save key) |
| `text-input` | `id`, `value`, `placeholder`, `multiline`, `secure` | `change`, `submit`; `focus`, `blur` routed, used by none | N (multiline), A (prompt, `secure` for the key) |
| `meter` | `value` in 0..1 | none | M |
| `spacer` | none | none | N (header row) |
| `image` | `path` (Step 3) | none | none. Kept as built in Step 3, not extended. |

- `color`: one of `default`, `secondary`, `error`. Default `default`. The shell
  maps each name to a system color (W6).
- Layout: stacks in order; the shell chooses spacing and sizes. No spacing
  property, no preferred size (W7): no reference addon needs them headless.
- Replacement: whole tree each render (decided). The core drops identical
  repeats.
- Event binding: by node `id` (decided). An event for an id not in the current
  tree is dropped by the core with a log line.
- Text: `key` or `value`, exactly one (decided). All UI labels in the reference
  addons are keys. User content (note text, chat messages) is `value`. No label
  parameters (W9), so metrics shows meters and keyed labels, not numbers with
  units.
- Limits, checked by `tree::resolve`, each a host setting with a default (W10).
  Exceeding one is a bad tree, so it counts as a failure:

| Limit | Default | Reason key |
|---|---|---|
| Encoded tree size | 256 KiB | `tree.error.too-large` |
| Node count | 1,000 | `tree.error.too-many-nodes` |
| Depth | 32 | `tree.error.too-deep` |
| One string (label value, input value) | 64 KiB | `tree.error.string-too-long` |

### Out of reach for WASM addons

| Item | Why |
|---|---|
| Own drawing, charts, history graphs | No drawing surface (spec section 5). |
| Styled character grid, terminal | Not in the vocabulary; whole-tree updates not measured at that rate. |
| Rich text, formatted AI answers | Not in the vocabulary. Plain text only. |
| Image from bytes (artwork) | Undefined (CORE-FINDINGS gap 7), not needed by N, M, A. |
| Windows, popovers, sheets, focus control | The shell owns windows; focus is Step 5. |
| Files, processes, other addons | No capability; addon-to-addon events refused (decided). |
| Binary HTTP bodies | Text only in this step (W8). |
| Background work without events | Code runs only inside an event; timers are the only clock. |

## 3. Host capabilities

Platform parts sit behind traits in `pandore-core`, module `services`, with one
test double each. The `Platform` trait gains one method per service returning
`Option<Arc<dyn Service>>`, default `None`. A capability is provided when the
shell reports it and, for service-backed ones, the service is present (W1).

Every call: `AddonContext::check` (declared, granted, provided), then the rate
limiter (default 200 host calls per second per addon, token bucket on
`std::time::Instant`, W10), then argument limits.

| Capability | In the core | Trait (shell) | Extra checks and limits | Errors |
|---|---|---|---|---|
| `storage.kv` | All (Step 3) | none | Rate limit | Step 3 codes |
| `ui.text-input` | Tree gating (Step 3) | none, shell reports it | none | bad tree when used without it (G3) |
| `clipboard.write` | Check, limit, gesture rule | `Clipboard::write_text` | Text at most 1 MiB; only while handling a `press` event (W5) | -8 outside a press, -10 platform error |
| `storage.secret` | Check, per-addon key namespace | `SecretStore::{get,set,delete}(addon_id, key)` | Key at most 128 bytes, value at most 4 KiB | -1, -10 |
| `system.metrics` | Check, scope filter, sample JSON | `MetricsSource::sample(kinds)` | Only kinds in the granted scope (W11 for the sample shape) | -7 kind outside scope, -10 |
| `net.http` | Check, `https` only, exact host in scope, limits, event delivery | `HttpTransport::start(request, sink)`, `cancel` | 2 open requests, request body 64 KiB, response 4 MiB, chunk 16 KiB, timeout 60 s (W10) | -7, -9; failures during a request arrive as `http-error` |

- `net.http` events go into the addon's queue as non-droppable events, so the
  transport waits when the queue is full (backpressure, no loss).
- `power.battery`, `media.now-playing`, `media.control`, `process.pty`: not
  built (W12).
- Base API timers: at most 4 per addon, interval at least 250 ms. Timer events
  are dropped when the queue is full, like widget events. The instance thread
  waits on its queue with a timeout set to the next deadline (a
  `recv_timeout` on `AddonReceiver`), so no timer thread is added.
- Defaults for the existing settings (W10): fuel 10,000,000 per call, memory
  32 MiB, queue 64 events.

## 4. Reference addons

Picked: **notes**, **metrics**, **AI chat**.

| Addon | Exercises |
|---|---|
| notes | `storage.kv`, `ui.text-input` (multiline), `clipboard.write` (optional, gesture rule), `scroll`, `button`, `spacer`, widget events `press`, `change` |
| metrics | `system.metrics` with scope, timers, `meter`, `text` size and color, optional `power.battery` not provided (partial badge, -3 path) |
| AI chat | `net.http` streaming events, `storage.secret`, `secure` input, `submit`, `scroll`, error display with `color` |

Not picked:

- **terminal**: does not fit WASM. Needs a styled character grid, a high update
  rate and `process.pty` from the host. Native tier candidate (Step 6).
- **music**: fits the WASM tier in principle, but its only new parts are image
  from bytes (undefined) and two shell-only services whose macOS availability is
  doubtful (spec section 3). Left for later; it adds no core coverage the three
  others lack.

Language and toolchain: Rust on `wasm32-unknown-unknown` (installed). Other
options: WAT (kept for failure tests, too low level for real addons); C, Zig,
TinyGo, AssemblyScript (none installed; would need a new toolchain and its
license check).

Helper library: `pandore-addon`, needed because three addons would otherwise
each copy the unsafe ABI glue (alloc, event decoding, tree encoding, the
grow-and-retry output convention). Small: a tree builder, event types, safe
wrappers for each import, and one macro that generates the three exports. Uses
`serde` and `serde_json` at the versions already pinned. Not a stable API.

Layout: a separate Cargo workspace `addons/` (excluded from the core workspace),
because addons import host functions and cannot link for the host target.

```text
addons/
  Cargo.toml            workspace, release profile for wasm32
  Cargo.lock            subset of the core lock (checked in Phase D)
  pandore-addon/        helper library
  notes/    manifest.toml, locales/en.toml, locales/fr.toml, src/lib.rs
  metrics/  manifest.toml, locales/en.toml, src/lib.rs
  ai-chat/  manifest.toml, locales/en.toml, src/lib.rs
```

Each manifest uses `api = ">=0.1.0, <0.2.0"` (subject to W4). `fr.toml` in notes
exercises the locale chain.

## 5. Test shell

`crates/pandore-testshell`, a member of the core workspace, `publish = false`.

- A `Platform` with the service doubles: in-memory clipboard and secret store,
  a scripted metrics source, a scripted HTTP transport that replays chunks.
- A renderer that prints a `ShellNode` tree as indented text (one node per line,
  display text resolved), compared with expected strings in the tests. No
  snapshot dependency.
- Helpers to send `press`, `change`, `submit`, advance through timers, and wait
  for a tree or a notice.
- Its build script builds `addons/` for `wasm32-unknown-unknown` in release, in
  its own target directory under `OUT_DIR`, `--locked`, with the outer `RUSTFLAGS`
  and target variables cleared. So the decided `cargo test` and `cargo test
  --release` stay the only commands needed (W13 for the alternative).
- Out of the product: only test code depends on it. Phase D checks with
  `cargo tree -p pandore-core -e normal` and `-p pandore-wasm -e normal` that it
  does not appear.

## 6. Failure tests

WAT addons inline in the tests (as in Step 3), driven through the test shell.

| Case | Expected host behavior |
|---|---|
| Trap (`unreachable`) | `Failure::Trap`, notice `addon.failure.trap`, failure counted, other addons keep running |
| Infinite loop | `Failure::OutOfFuel`, `addon.failure.too-slow`, in `cargo test --release` too |
| Unbounded allocation | `Failure::MemoryLimit`, `addon.failure.memory` |
| Invalid tree (JSON, unknown node, duplicate id, key and value) | `Failure::BadTree` with its reason key |
| Each tree limit (size, nodes, depth, string) | `Failure::BadTree` with the limit's reason key, one test per limit |
| Capability not declared, or declared optional and not granted | call returns -2, addon keeps running, its tree shows the refusal |
| Capability not provided | -3, addon keeps running |
| Rate limit exceeded | -6, addon keeps running |
| Clipboard outside a press | -8 |
| HTTP host outside scope, plain `http` | -7; response over the limit gives `http-error` |
| Three failures in ten minutes | quarantined (Step 3 rule), not loaded until re-enabled after the warning |
| Unknown import | `addon.failure.load` |

## 7. Compatibility badges

Through `compatibility::badges` with the shipped static table (no entry today)
and the test shell's local set (macOS arm64; reports `ui.text-input`,
`clipboard.write`, `storage.secret`, `system.metrics`, `net.http`; core adds
`storage.kv`; host API 0.1.0).

| Addon | R | O | macOS (local, test set) | Linux | Windows |
|---|---|---|---|---|---|
| notes | `storage.kv`, `ui.text-input` | `clipboard.write` | works (row 6) | unknown (row 2) | unknown (row 2) |
| metrics | `system.metrics` (`cpu`, `memory`), `storage.kv` | `power.battery` | partial (row 5) | unknown | unknown |
| AI chat | `net.http` (one host), `ui.text-input`, `storage.kv`, `storage.secret` | `clipboard.write` | works (row 6) | unknown | unknown |

Extra asserted cases: AI chat with a local set lacking `storage.secret` gives
"does not work" (row 4); a local host API of 0.2.0 gives "does not work" for all
three (row 3).

## 8. Dependencies, build, order

### Dependencies

No new dependency. Reused, already pinned and validated: `serde` 1.0.229,
`serde_json` 1.0.154 (now also in `addons/`), `wasmi` 2.0.3, `wat` 1.263.0 (dev).
Toolchain: rustc 1.97.1 with `wasm32-unknown-unknown`, installed. Phase D checks
that `addons/Cargo.lock` holds only packages of the core lock.

### Build entry point

Unchanged: `cargo build`, `cargo test`, `cargo test --release`,
`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`.
Added for the addon workspace: `cargo fmt --all --check` and
`cargo clippy --workspace --target wasm32-unknown-unknown -- -D warnings` with
`--manifest-path addons/Cargo.toml` (W13).

### Order, each step tested on its own

1. Settings defaults and tree limits plus `color` in `tree.rs`; one test per limit.
2. `pandore-wasm`: rate limiter, new error codes, timers (`recv_timeout`); WAT tests.
3. `services` traits, `Platform` hooks, provided set; unit tests with doubles.
4. Capabilities one by one, each with granted, ungranted and not-provided WAT
   tests: `clipboard.write`, `storage.secret`, `system.metrics`, `net.http`.
5. `pandore-testshell`: platform, renderer, input helpers, addon build script.
6. `addons/pandore-addon`, then notes, metrics, AI chat, one at a time, each with
   tests through the test shell.
7. Failure and badge tests (sections 6 and 7).
8. Verify (Phase D), findings (Phase E), docs (Phase F).

## 9. Out of this step

Shell code (Step 5), the C ABI, real keyboard focus, rendering, timing on a real
screen; the native tier (Step 6); package format, archives, distribution,
signing; addon removal and update (open); `power.battery`, `media.*`,
`process.pty`; image from bytes; diffs; label parameters; the component model.
