# WASM tier: findings of Step 4

> Working file of Step 4, kept as history. Decisions:
> [DECISIONS.md](../DECISIONS.md). Step status: [ROADMAP.md](../ROADMAP.md).

What building the WASM tier showed. Everything here is a proposal. Nothing in
[../DECISIONS.md](../DECISIONS.md) or [../specs/MANIFEST.md](../specs/MANIFEST.md)
was changed by this step.

Plan: [WASM-PLAN.md](WASM-PLAN.md), validated by the owner on 2026-11-25 with
every W1 to W13 proposal. Questions: [OPEN-QUESTIONS-STEP4.md](OPEN-QUESTIONS-STEP4.md).

## Environment and evidence

Run on 2026-11-25, macOS 27.0.1 (26A434), Darwin 27.0.0, arm64, rustc and cargo
1.97.1, target `wasm32-unknown-unknown`. Offline, from the local cargo registry.
Nothing was installed.

From a clean state (`cargo clean` first). `cargo build` and `cargo test` also
build the four modules in `addons/` from source, through the build script of
`pandore-testshell`.

```text
$ cargo build --offline --locked                                  (exit 0)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.09s

$ cargo test --offline --locked                                   (exit 0)
pandore_core unit tests            ok. 62 passed; 0 failed
pandore-core tests/core.rs         ok. 13 passed; 0 failed
pandore-core reference_addons.rs   ok. 1 passed; 0 failed
pandore-testshell capabilities.rs  ok. 7 passed; 0 failed
pandore-testshell failures.rs      ok. 9 passed; 0 failed
pandore-testshell reference_addons ok. 11 passed; 0 failed
pandore_wasm unit tests            ok. 1 passed; 0 failed
pandore-wasm tests/wasm.rs         ok. 9 passed; 0 failed

$ cargo test --offline --locked --release                         (exit 0)
same suites, same counts, all ok

$ cargo fmt --all --check                                         (exit 0)
$ cargo clippy --offline --locked --workspace --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s)
$ RUSTDOCFLAGS="-D warnings" cargo doc --offline --no-deps --workspace   (exit 0)

In addons/:
$ cargo fmt --all --check                                         (exit 0)
$ cargo clippy --offline --locked --workspace --target wasm32-unknown-unknown -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s)
```

No lint is silenced. Clippy's two findings in the addons (collapsible `if`)
were applied.

Module sizes, release, `opt-level = "s"`, LTO: notes 171,494 bytes, metrics
164,264, AI chat 186,944, probe 177,324.

## What was built

- `pandore-core`:
  - `host` (new): `AddonHost`, every rule behind a host call, for every tier.
    It covers the capability check, the token bucket rate limit, argument
    limits, timers, open HTTP requests with their timeout, the clipboard
    press rule, scope checks, and `HostLimits` with defaults.
  - `services` (new): the traits `Clipboard`, `SecretStore`, `MetricsSource`
    and `HttpTransport`, the `Services` set and `HttpSink`. The sink applies
    the size and chunk limits and keeps UTF-8 characters whole across chunks.
  - `tree`: `TreeLimits`, `TextColor`, `ShellNode::has_id`.
  - `bus`: `Timer` and `Http` events, `send_reliable`, `recv_timeout`.
  - `shell`: `Platform::services`, defaults in `Settings`, no repeat of an
    identical tree, events for unknown ids dropped.
- `pandore-wasm`: the new imports, error codes -6 to -10, and a timer loop on
  the instance thread. All rules are delegated to `AddonHost`. `WasmSettings`
  gets defaults.
- `pandore-testshell` (new, `publish = false`): the platform with its service
  doubles, a text renderer, input helpers, and a build script for `addons/`.
- `addons/` (new workspace):
  - `pandore-addon`, the helper library;
  - notes, metrics and AI chat, the reference addons;
  - `probe`, a test fixture that is not a reference addon. It calls one host
    function per button, so the tests can check each capability rule without
    WAT.

### Departures from the plan

- **Timers.** They are never queued. The instance thread makes a timer event
  when its deadline passes, and late ticks merge into one. So timer events are
  neither dropped nor piled up. The plan said "dropped when the queue is full".
- **The probe fixture in `addons/`**, and `wat` as a normal dependency of the
  test-only `pandore-testshell` (it was a dev dependency only). Neither ships.
- **Two extra limits**: at most 32 request headers, and the `host` and
  `content-length` headers are refused.
- **`.gitignore`** gets `/addons/target`.
- **Step 3 test fixtures changed**, without weakening any assertion. The new
  rule "events for an id not in the tree are dropped" required it:
  - the fake runtime's tree in `tests/core.rs` gained `trap` and `bad`
    buttons;
  - the misbehaving WAT addons in `tests/wasm.rs` render a button `inc`
    instead of a spacer;
  - the fake runtime now matches the two new event variants.
- **Bug found and fixed while testing**: a timeout error made by the host was
  dropped as "request no longer open". A timed-out request now stays open
  until the addon has received its final event (`chat_request_times_out`).

## Widget vocabulary as it ended up

| Node | Properties | Events | Used by | Evidence |
|---|---|---|---|---|
| `column`, `row` | `children` | none | notes, metrics, AI chat | every reference test |
| `scroll` | `child` | none | notes, AI chat | `notes_edit_copy_and_survive_a_restart`, `chat_streams_a_reply_and_copies_it` |
| `text` | `text`, `size`, `weight`, `monospace`, `color` | none | all; `size`: metrics; `weight`: all; `color`: all | `tree::tests::color_decodes_and_ids_are_found`, metrics tree snapshot |
| `button` | `id`, `label` | `press` | all | every reference test |
| `text-input` | `id`, `value`, `placeholder`, `multiline`, `secure` | `change`, `submit` (`focus`, `blur` routed, unused) | notes (`multiline`), AI chat (`secure`, `submit`) | `notes_edit_copy...`, `chat_with_key` |
| `meter` | `value` 0..1 | none | metrics | `metrics_sample_on_a_timer_and_keep_pause` |
| `spacer` | none | none | notes, AI chat | notes tree snapshot |
| `image` | `path` | none | none (Step 3, unchanged) | Step 3 tests |

Tree rules, with one test per limit:

| Rule | Default | Evidence |
|---|---|---|
| Encoded size | 256 KiB | `each_tree_limit_is_enforced_by_the_host`, `the_default_encoded_size_limit_holds` |
| Nodes | 1,000 | `each_tree_limit_is_enforced_by_the_host`, `tree::tests::each_tree_limit_is_enforced` |
| Depth | 32 | same |
| One string | 64 KiB | same, plus `notes_cuts_a_paste_over_the_string_limit` |
| Identical tree not sent again | | `chat_streams_a_reply_and_copies_it` (copy waits on the clipboard, not a tree) |
| Event for an unknown id dropped | | Step 3 suites still pass with ids added |

## Capabilities and base API as they ended up

| Call | Capability | Platform part | Limits | Errors | Evidence |
|---|---|---|---|---|---|
| `timer_set`, `timer_clear` | base API | none | 4 timers, at least 250 ms | -7, -9, -1 | `timers_fire_and_are_bounded`, metrics timer |
| `kv_*` | `storage.kv` | none (core) | rate limit | -1, -2, -3, -5 | Step 3 tests, notes and metrics restart |
| `clipboard_write` | `clipboard.write` | `Clipboard` | 1 MiB; during a `press` only | -2, -3, -8, -10 | `clipboard_needs_a_press`, notes and chat copy |
| `secret_get`, `secret_set`, `secret_delete` | `storage.secret` | `SecretStore`, keyed by addon id | key 128 B, value 4 KiB | -1, -2, -3, -7, -10 | `chat_forgets_the_key`, probe |
| `metrics_read` | `system.metrics` | `MetricsSource` | kinds in scope only; extra fields stripped | -2, -3, -7, -10 | `granted_capabilities_work...` (disk refused, memory stripped) |
| `http_request`, `http_cancel` | `net.http` | `HttpTransport` | https, exact host, no port or user info, 2 open, 32 headers, 64 KiB request, 4 MiB response, 16 KiB chunks, 60 s | -2, -3, -7, -9; `http-error` events | `open_requests_are_bounded`, `chat_*`, `services::tests` |
| every call except `granted` | | | 200 per second per addon | -6 | `host_calls_are_rate_limited` |

Not granted gives -2, and not provided gives -3. An addon keeps running after
either: `optional_capabilities_not_granted_are_refused_and_can_be_granted_later`
and `granted_capabilities_without_a_service_are_not_provided`. Not built:
`power.battery`, `media.*` and `process.pty`. The probe shows
`granted("power.battery")` false even when the capability is granted.

## Reference addons

| Addon | Works | Badge macOS / Linux / Windows (test shell set, empty static table) |
|---|---|---|
| notes | yes, through the headless shell | works / unknown / unknown |
| metrics | yes | partial (`power.battery` not provided) / unknown / unknown |
| AI chat | yes, against a scripted transport and a placeholder host | works / unknown / unknown |

Also asserted:
- metrics without a metrics source, or AI chat without a secret store: "does
  not work", and the addon does not start (`addon.notice.cannot-run-here`);
- an `api` range of `>=0.2.0, <0.3.0` gives "does not work" on macOS (row 3)
  and "unknown" on the others (row 2 comes first).

Do not fit the WASM tier:
- **terminal**: needs a styled character grid, a high update rate and a host
  `process.pty`. It is a native tier candidate.
- **music**: not built. It would need image from bytes and two shell-only
  services. It fits the tier in principle.

## Phase D checks

| Check | Result |
|---|---|
| Clean build, tests debug and release, addons built from source | Passed, output above. |
| Formatting and lints, core and addons | Passed. |
| Lock files | `Cargo.lock` gains only the `pandore-testshell` entry. Every package in `addons/Cargo.lock` is in the core lock at the same version (checked by script). |
| Licenses | Every package of both locks listed with `cargo metadata --locked`, and its license files read again from the local registry. Same set and results as Step 3: MIT, Apache-2.0, Apache-2.0 WITH LLVM-exception, Zlib (foldhash), Unlicense OR MIT (memchr), Unicode-3.0 (unicode-ident). The wasmi crates and `wasmparser` 0.228.0 still ship no license file; they were verified in Step 3 (Q17). |
| Every capability call declared in the manifest | notes: kv, clipboard (declared). metrics: kv, metrics, timers (base API). AI chat: kv, secret, http, clipboard (declared). Ungranted calls fail: `optional_capabilities_not_granted_are_refused...`. |
| Badges | As in the table above. |
| Invalid trees and every limit | One test per limit, above. |
| No platform API in the core or WASM host | `grep` for `target_os`, `cfg(unix|windows|macos)`, `std::os::`, AppKit, objc, libc: only the two Step 3 `cfg(unix)` tests. |
| No hard-coded visible string | Host: only `UserMessage` keys. Addons: every label is a key that exists in `en.toml`, checked by script. `value` is used only for user content (a note's first line, chat messages). |
| "Vorssaint" and em dashes | None in `crates/`, `addons/`, `docs/wasm/`. |
| Paths modified | `Cargo.toml`, `Cargo.lock`, `.gitignore`, `crates/`, `addons/`, `docs/wasm/`, and the Phase F docs. |

## Spec gaps and contradictions (proposed changes, not applied)

To [../specs/MANIFEST.md](../specs/MANIFEST.md) unless noted.

1. **Tree limits.** DECISIONS.md says the limits are decided in section 5, but
   section 5 has none. Proposed: write the four limits and their defaults
   (W10) in section 5.
2. **Text color.** Section 5 says "a small named palette" without naming it.
   Proposed: `default`, `secondary`, `error`.
3. **Event list.** The decided list (start, stop, grants-changed, widget) gains
   `timer`, `http-head`, `http-chunk`, `http-end` and `http-error`. Proposed:
   write them in section 5 with their fields.
4. **"Provided by core" for `net.http`.** The core provides the policy, and a
   shell provides the transport (W1). Proposed: the catalog says "policy in
   core, service in shell" for `net.http`, and gives `system.metrics` (now
   "open") the same split.
5. **HTTP redirects.** The core checks the URL it is given. A transport that
   follows a redirect to another host would leave the scope, and the core
   cannot see it. Proposed: a transport must not follow redirects, or must
   apply the same scope check to each hop. Open question W14.
6. **HTTP response headers.** The spec says nothing about which response
   headers an addon sees. The code passes on whatever the transport gives.
   Open question W15.
7. **Long text.** The string and tree limits mean an addon must cut or page
   long content (notes cuts a note to 60 KiB, AI chat shows the newest
   messages within 160 KiB). Proposed: say so in section 5.
8. **Label parameters.** Without them, no number with a unit can be
   localized, so metrics shows meters only (W9). This is a vocabulary gap.
9. **`storage.secret` namespace.** It is implicit per addon id, like
   `storage.kv`. Proposed: write it in section 3.
10. **Calls to an undeclared capability** return the same -2 as "not granted".
    The spec only names "not granted". Proposed: write it.
11. **Optional but not built** (`power.battery`): a granted capability can read
    false in `granted`. The spec covers it as "unavailable". No change.

## Proposed DECISIONS.md edits, one by one

Status, 2026-11-29: edits 1 to 11 are recorded in DECISIONS.md ("WASM runtime",
"Widget tree", "WASM tier from Step 4", "Build entry point for the core",
"Dependency licenses"). The spec gaps above are not copied into the spec.

Each needs the owner's validation. The evidence is the test named.

1. **G1, runtime.** "wasmi 2.0.3, plain modules, hand-written ABI" holds for
   Step 4 too. Evidence: every suite above.
2. **G2, vocabulary for Step 4.** The node set of section 5, plus the text
   `color` palette and the four tree limits with their defaults. A diff, focus,
   animation and later additions stay open. Evidence: the tree tests.
3. **G3, two Step 3 gaps.** A `text-input` without `ui.text-input` is a bad
   tree (`invalid_trees_fail_the_addon`). Timers are part of the base API
   (`timers_fire_and_are_bounded`).
4. **W1, services.** Platform services sit behind traits the shell implements.
   A service-backed capability is provided only when its service is present.
   Evidence: `granted_capabilities_without_a_service_are_not_provided`,
   `services::tests`.
5. **W3, events.** Add `timer` and the four `http-*` types, with `type` first.
   Evidence: `chat_streams_a_reply_and_copies_it`.
6. **W4, host API.** It stays `0.1.0` until a first release.
7. **W5, clipboard.** `clipboard.write` works only while the addon handles a
   `press`. Evidence: `clipboard_needs_a_press`.
8. **W10, defaults.** The limit values in the tables above become the
   defaults: fuel 10,000,000 per call, memory 32 MiB, queue 64. They are
   still host settings.
9. **Widget tree.** An identical tree is not sent to the shell again. An event
   for an id that is not in the current tree is dropped.
10. **W13, build entry point.** `cargo build` and `cargo test` also build
    `addons/` through the build script. Two more commands, run in `addons/`:
    `cargo fmt --all --check` and
    `cargo clippy --workspace --target wasm32-unknown-unknown -- -D warnings`.
11. **Dependency licenses.** The lock file check covers `addons/Cargo.lock` as
    well.

## What only a real shell can verify (Step 5)

- Rendering:
  - each node on screen, and how `size`, `weight`, `monospace` and `color` map
    to system styles;
  - scrolling, spacing and the size the panel gives the tree.
- `text-input`:
  - how keyboard focus enters a non-activating panel;
  - that `secure` really hides the text;
  - typing and IME behavior, and the rate of `change` events.
- Timing:
  - the 1 s metrics timer and the streamed chat reply while the core thread
    serves the shell;
  - how fast whole-tree updates run on a real screen.
- The real services:
  - the clipboard (pasteboard);
  - the secret store (a keychain prompt may block the addon thread);
  - a metrics source;
  - an HTTPS transport that keeps the limits and the redirect rule.
- The press rule for the clipboard with real input: no shell sends `press`
  events today.

## Risks

Step 5 (macOS shell):
- `SecretStore` and `MetricsSource` are called on the addon thread. A system
  prompt or a slow call stalls that addon (only that one). The fuel limit does
  not cover time spent in host calls.
- The HTTP transport must keep the scope across redirects (item 5). The core
  cannot enforce it.
- Host string keys are spread through the code (failure, tree, badge,
  permission keys). The shell needs one list to translate them.
- No C ABI yet. `ShellNode` gains `color`, and `ShellMessage` is unchanged
  otherwise.

Step 6 (native tier):
- `AddonHost` is tier-neutral and can serve native addons, but a native addon
  can call the OS directly. The rules here limit only what goes through the
  host.
- The crash guard counts traps and fuel for WASM. Native failures depend on
  the open native contract.
