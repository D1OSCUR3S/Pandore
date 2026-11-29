# Step 3: open questions

> Working file of Step 3, kept as history. Decisions:
> [DECISIONS.md](../DECISIONS.md). Step status: [ROADMAP.md](../ROADMAP.md).

Questions the specification, DECISIONS.md and the spike findings do not settle,
found while planning the core ([CORE-PLAN.md](CORE-PLAN.md)).

## Owner answers for Step 3 (2026-11-25)

The owner validated the plan with every "Proposed" answer below, and answered the
questions that had none. Moved to DECISIONS.md, "Core rules from Step 3"
and "Widget tree", on 2026-11-25.

- Q2: the host API for addons starts at `0.1.0`. For a 0.x lowest version, the
  `api` upper bound must be below the next minor (`>=0.1.0, <0.2.0`).
- Q7: quarantine thresholds are host settings, default 3 failures in 10 minutes.
- Q8: no automatic restart. A failed addon stays failed until the next launch or
  until the user enables it again.
- Q17: license files read on 2026-11-25 from the source repositories at the
  released tags: wasmi-labs/wasmi at `v2.0.3` (LICENSE-MIT and LICENSE-APACHE at
  the root; the workspace declares `MIT/Apache-2.0` and the crates `wasmi`,
  `wasmi_core`, `wasmi_ir`, `wasmi_collections` inherit it), and
  bytecodealliance/wasm-tools at `v1.228.0` (LICENSE-MIT, LICENSE-APACHE,
  LICENSE-Apache-2.0_WITH_LLVM-exception; `wasmparser` 0.228.0 inherits
  `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT`). Verified, MIT-compatible.
  The texts must still ship with any distributed binary.
- Q9 and Q10: no value was given for the memory limit or the queue size. The code
  takes both as required settings, with no default, so no number is decided by
  the code.

The sections below keep the options for the record. "Blocks" names the module
that needed the answer.

## Q1. Addon locale file format

`localization.resources` is a directory; the file format inside is not defined.
Blocks: l10n, manifest (key existence check).

- Options: one flat TOML file per locale, `<locale>.toml` (spike); nested TOML;
  JSON; a gettext-style format.
- Proposed: flat TOML per locale, keys as written in the manifest.

## Q2. Host API version

The `api` range is checked against a host API version, which is not defined. The
core's Rust API is 0.x, which is a different thing.
Blocks: manifest (`api` match), compatibility (row 3).

- Options: start the addon API at `1.0.0`, as the spec examples assume; start at
  `0.1.0` and adapt the upper-bound rule for 0.x (below the next minor).
- Proposed: none. `1.0.0` commits to the growth-only rule toward addon authors
  right away; `0.1.0` keeps room but makes the spec examples wrong.

## Q3. Tree and event encoding across the WASM boundary

The spec leaves the encoding to the runtime interface.
Blocks: pandore-wasm.

- Options: JSON (spike); a compact binary format; the component model later.
- Proposed: JSON with serde_json, since it was measured at a few microseconds per
  round trip for small trees.

## Q4. String key versus runtime text in a node

Spike gap 2. Blocks: tree decoding.

- Options: two attributes, `key` and `value`, exactly one present (spike); one
  attribute with a prefix; a typed object.
- Proposed: `key` and `value`.

## Q5. Storage format, location and limits

Blocks: storage.

- Format options: JSON files (one per concern); TOML; an embedded database
  (a new dependency).
- Proposed: JSON, atomic writes by rename, no fsync for markers (the threat is a
  process crash, not power loss).
- Limits: no size limit per addon is defined. Options: none for now; a fixed cap;
  a host setting.

## Q6. `storage.kv` interface

The spec names the capability, not its operations.
Blocks: storage, pandore-wasm host calls.

- Options: string keys and string values; string keys and byte values; typed
  values.
- Operations proposed: get, set, delete, list keys. Values as UTF-8 strings, the
  addon serializes its own data.

## Q7. Quarantine thresholds

Spec section 7 leaves N failures in a window T to the spike, which did not answer
it. Blocks: crash guard (numbers only; the code can take them as settings).

- Options: fixed numbers in the core; host settings with a default.
- Proposed: host settings. A default is still needed, for example 3 failures in
  10 minutes, which is a guess.

## Q8. Restart policy after a failure below the threshold

Not defined. Blocks: lifecycle (failed state), crash guard.

- Options: no automatic restart, the addon stays failed until the next launch or a
  user action; one automatic restart after a delay; restart with a growing delay.
- Proposed: none.

## Q9. Memory limit per WASM addon

Not defined. Blocks: pandore-wasm.

- Value: a host setting; no default proposed.
- Effect options: `memory.grow` returns -1 and the addon handles it; exceeding the
  limit traps and counts as a failure.
- Proposed: trap and count as a failure, so a leaking addon is visible.

## Q10. Event bus backpressure

Not defined. Blocks: event bus.

- Options: unbounded queues; a bounded queue per addon that drops new widget
  events when full (lifecycle events are never dropped); a bounded queue that
  blocks the core thread (rejected, it would let one addon stall all others).
- Proposed: bounded per addon, drop new widget events when full, with a log line.
  Size open.

## Q11. What an addon can publish

The bus delivers "between the host, the shell and addons". Nothing says whether
addons can send events to each other.
Blocks: event bus (scope only).

- Options: no addon-to-addon events; a capability for it, later.
- Proposed: none in Step 3. No capability in the catalog covers it.

## Q12. Boundary between Step 3 and Step 4

Step 3 lists "addon host"; Step 4 lists "loading WASM addons, the host
capabilities they can call". Blocks: pandore-wasm scope.

- Options: Step 3 builds the generic host (instances, limits, base API,
  `storage.kv`, failures) with one test addon, and Step 4 adds the other
  capabilities and the reference addons; or Step 3 stops at the runtime trait and
  Step 4 builds all of pandore-wasm.
- Proposed: the first option.

## Q13. Native addons in Step 3

Blocks: lifecycle (enable of a native addon).

- Options: native manifests validate and get badges, and enabling one returns a
  "native addons not supported yet" notice; native manifests are rejected for now.
- Proposed: the first option, so the confirmation flow and badges are tested with
  native manifests.

## Q14. Scope format for `net.http`

"A list of hosts" is not defined further. Blocks: capabilities (scope
validation).

- Points: exact host names only or wildcards, ports, IP addresses, IDN.
- Proposed: exact lowercase host names, no wildcard, no port, no IP, for now.

## Q15. Depth of SPDX, BCP 47 and URL checks

Blocks: manifest.

- SPDX options: syntax check of the expression only; check identifiers against
  the SPDX list (a data file or a dependency).
- BCP 47 options: well-formedness per the tag grammar; check against the
  registry.
- URL options: `https://` and a non-empty host, by hand; a URL parser
  dependency.
- Proposed: syntax and well-formedness only, by hand, no new dependency.

## Q16. Unsigned package notice

Trust and signing are open (spec section 8). The spec proposed, for the first
spike only, that the confirmation says the package is not signed.
Blocks: import flow (one field).

- Options: include an "unsigned" notice key in every confirmation request; leave
  it out until signing is designed.
- Proposed: include it, since no package is signed today.

## Q17. License text missing from the wasmi crates

The crates `wasmi`, `wasmi_core`, `wasmi_ir`, `wasmi_collections` and
`wasmparser` declare their license in `Cargo.toml` but ship no license file in
the published crate. The rule for this step asks for the license read from the
actual files. Blocks: pandore-wasm.

- Options: accept the declared field, as the spike did; fetch the license files
  from the wasmi and wasm-tools source repositories and
  check them; another runtime.
- Proposed: none, owner's call. Note that both MIT and Apache-2.0 ask for the
  license text to ship with a distributed binary, so the text is needed anyway
  before a release.

## Q18. Smaller spike gaps

From the spike findings, not yet decided:

- Gap 3: the core resolves addon strings and sends display text to the shell.
  Proposed as is.
- Gap 8: `api` upper bound means "the range does not match the next major after
  the lowest major it names". Proposed as is.
- Gap 9: a distinct host key for an unknown manifest field. Proposed as is.
- Gap 10: an addon failure is shown as a host string in place of the addon UI.
  Proposed as is.
