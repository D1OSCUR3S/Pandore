# Step 4: open questions

> Working file of Step 4, kept as history. Decisions:
> [DECISIONS.md](../DECISIONS.md). Step status: [ROADMAP.md](../ROADMAP.md).
> Status, 2026-11-29: the validated answers are now recorded in DECISIONS.md.

Questions that DECISIONS.md, the spec and the validated findings do not settle,
found while planning the WASM tier ([WASM-PLAN.md](WASM-PLAN.md)). "Proposed" is
the plan's default, not a decision. "Blocks" names the plan item that needs it.

## Owner answers for Step 4 (2026-11-25)

The owner validated the plan with every "Proposed" answer of W1 to W13. The
code follows them. They are not in DECISIONS.md yet: the edits are proposed in
[WASM-FINDINGS.md](WASM-FINDINGS.md). W14 to W16 were found while building and
have no answer.

## W1. Where `net.http` and the other services live

The catalog says `net.http` is provided by the core. A real HTTPS client in the
core needs a TLS stack, a large new dependency tree with licenses to check.
Blocks: plan section 3.

- Options: (a) the core owns policy (scope, limits, events) and a transport
  trait that the shell implements with the OS client; (b) an HTTPS client crate
  in the core.
- Proposed: (a), no new dependency. Trade-off: each shell writes a transport,
  and the catalog's "provided by core" becomes "policy in core, transport in
  shell". Same pattern for `storage.secret`, `clipboard.write`, `system.metrics`.

## W2. Timers in the base API

Gap 15 put timers in Step 4 (G3). Their form is not defined. Blocks: plan
sections 1 and 3.

- Options: timers with an id, interval and repeat flag; a single tick rate per
  addon.
- Proposed: `timer_set` and `timer_clear`, at most 4 per addon, interval at
  least 250 ms, timer events dropped when the queue is full.

## W3. New event types

DECISIONS.md lists `start`, `stop`, `grants-changed`, `widget`. Timers and
streamed HTTP need more. Blocks: plan section 1.

- Options: new top-level types (`timer`, `http-head`, `http-chunk`, `http-end`,
  `http-error`); one `host` type with a sub-kind.
- Proposed: new top-level types, `type` first, as an addition to the decided
  list.

## W4. Host API version for Step 4

Step 4 adds host functions. Blocks: manifests of the reference addons.

- Options: keep `0.1.0` (no addon was ever published); bump to `0.2.0`, which
  makes every `>=0.1.0, <0.2.0` addon "does not work".
- Proposed: keep `0.1.0` until a first release.

## W5. `clipboard.write` and user action

An addon granted `clipboard.write` could replace the clipboard at any time.
Blocks: plan section 3.

- Options: allowed at any time; allowed only while the addon handles a `press`
  event.
- Proposed: only during a `press` (error -8 otherwise).

## W6. Text color palette

The spec says "a small named palette" without naming it (CORE-FINDINGS gap 7).

- Options: no color in Step 4; `default`, `secondary`, `error`; a larger set.
- Proposed: `default`, `secondary`, `error`.

## W7. Spacing and preferred size

Spec section 5 mentions spacing for stacks and a preferred size sent with the
tree. Neither is defined, and only a shell can check them.

- Options: define them now; leave them to Step 5.
- Proposed: leave them out of Step 4; the shell picks spacing.

## W8. HTTP body types

- Options: text only (UTF-8); bytes as base64 in JSON; a separate binary call.
- Proposed: text only. AI chat needs no binary body.

## W9. Label parameters

A label is a key or a value. Units and numbers ("42 %") cannot be localized
without parameters.

- Options: add `params` to keyed labels, resolved by the core; leave numbers to
  `value` text built by the addon; no numbers in Step 4.
- Proposed: none in Step 4 (metrics shows meters and keyed labels). Needs an
  owner call before a numeric display.

## W10. Default limits

DECISIONS.md says fuel, memory and queue size have no decided default. The task
asks for documented defaults. Blocks: plan sections 2 and 3.

- Proposed values, all host settings: fuel 10,000,000 per call; memory 32 MiB;
  queue 64; 200 host calls per second per addon; tree 256 KiB, 1,000 nodes,
  depth 32, 64 KiB per string; HTTP 2 open requests, 64 KiB request body, 4 MiB
  response, 16 KiB chunks, 60 s timeout. Guesses, to be measured in Phase C.

## W11. `system.metrics` sample shape

- Proposed: JSON with one entry per granted kind: `cpu` (`load` 0..1),
  `memory` (`used`, `total` bytes), `network` (`rx`, `tx` bytes per second),
  `disk` (`used`, `total` bytes). Whether a shell can provide each is unknown.

## W12. Capabilities not built

`power.battery`, `media.now-playing`, `media.control`, `process.pty` have no
reference addon in this step. Proposed: not built; metrics lists
`power.battery` as optional, so it shows "partial" and receives -3.

## W13. Building the addons

Addons cannot be workspace members of the core (they import host functions and
do not link for the host target).

- Options: (a) a build script in `pandore-testshell` runs cargo on `addons/`, so
  `cargo test` alone builds them; (b) a separate command before `cargo test`,
  with tests failing when the modules are missing.
- Proposed: (a). Trade-off: a build script that runs cargo, slower first build.
  The addon workspace still needs its own `fmt` and `clippy` commands, which
  extends the decided build entry point.

## W14. HTTP redirects

The core checks the URL an addon asks for. A transport that follows a redirect
to another host leaves the scope without the core seeing it.

- Options: transports never follow redirects (the addon sees the 3xx); they
  follow only redirects to a host in the scope; the trait reports each hop to
  the core, which checks it.
- Proposed: none. Needed before a real transport exists (Step 5).

## W15. Response headers seen by addons

`http-head` carries the headers the transport gives.

- Options: all headers; a fixed allow list (content type, length); none.
- Proposed: none.

## W16. Blocking services

`SecretStore` and `MetricsSource` run on the addon's thread. A system prompt
(keychain access, for example) or a slow call stalls that addon, and the fuel
limit does not count time spent in the host.

- Options: accept, documented for shell authors; a per-call time limit with the
  service on another thread; make these calls asynchronous like `net.http`.
- Proposed: none.
