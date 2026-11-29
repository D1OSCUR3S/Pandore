# Rust core: plan for Step 3

> Working file of Step 3, kept as history. Decisions:
> [DECISIONS.md](../DECISIONS.md). Step status: [ROADMAP.md](../ROADMAP.md).

Plan for Step 3 of [../ROADMAP.md](../ROADMAP.md): the core as a real component.
Everything here is a proposal for the owner to validate. Nothing is built.
Questions the inputs do not settle are in
[OPEN-QUESTIONS-STEP3.md](OPEN-QUESTIONS-STEP3.md), referenced below as Q1, Q2,
and so on.

Inputs: [../specs/MANIFEST.md](../specs/MANIFEST.md) (sections 2 to 7 decided),
[../spikes/first-spike-findings.md](../spikes/first-spike-findings.md),
[../DECISIONS.md](../DECISIONS.md), [../ARCHITECTURE.md](../ARCHITECTURE.md).

The core API is unstable (0.x) until a shell and a few addons have used it.
Nothing in this step freezes it.

---

## 0. Observation (Phase A)

### Environment

Recorded on 2026-11-25 with `sw_vers`, `uname -a`, `rustc --version`,
`cargo --version`, `rustup target list --installed`:

- macOS 27.0.1 (26A434), Darwin 27.0.0, arm64.
- rustc 1.97.1, cargo 1.97.1.
- Installed targets: `aarch64-apple-darwin`, `wasm32-unknown-unknown`.

Nothing was installed for this plan.

### Gate check

The spike answers this step relies on were validated by the owner on 2026-11-25
and written in DECISIONS.md, with their open questions removed or narrowed:

| Answer | Where it is now |
|---|---|
| C ABI rules, callbacks on a core thread, no panic crosses, free joins | DECISIONS.md, "Rust to Swift bridge" |
| wasmi 2.0.3, plain modules, fuel per call, `opt-level = 3`, fuel test in the shipping profile | DECISIONS.md, "WASM runtime for Step 3" |
| Whole tree per render, `id` on nodes that send events, ordered delivery on the addon's thread | DECISIONS.md, "Widget tree" |
| Accepted licenses, lock file check | DECISIONS.md, "Dependency licenses" |
| Cargo workspace at the root for the core | DECISIONS.md, "Build entry point for the core" |
| Spike code discarded, folder kept read-only until Step 3 is reviewed | DECISIONS.md, "First spike code" |
| Manifest spec sections 2 to 7 and TOML | DECISIONS.md, "Addon specification" |

### What the spec gives the core

- **Manifest fields and validation**: spec section 2, field and capability entry
  tables, "Validation rules". Unknown fields are an error, paths stay inside the
  package and exist, tier-specific fields are exclusive, `api` must have an upper
  bound below the next major, keys must exist in the default locale.
- **Capability model**: section 3. Names `<domain>.<name>`, versioned by the host
  API version, scopes for `net.http` (hosts) and `system.metrics` (kinds),
  storage implicitly scoped to the addon `id`, required versus optional,
  "silent" capabilities, base API without capabilities, provided by core or
  shell, runtime set for the local OS plus a static table for the others.
- **Badge computation**: section 4. Inputs R, O, B, P(os) with the host API
  version. Six ordered rows, five states, a reason list. Local architecture is
  checked for native addons. Badges ignore grants.
- **Import and confirmation**: section 6. Five steps, no code loaded before
  confirmation, the table of what the sheet shows, required grants all together,
  optional grants off by default, a native warning above the list with one extra
  explicit action.
- **Crash guard**: section 7. States enabled, disabled, quarantined. Markers
  around load, start and each native call. A marker found at launch counts a
  failure and skips the addon for that launch. WASM traps and fuel exhaustion
  count as failures. Quarantine after N failures in a window, cleared only by the
  user after a warning, bundled addons included.
- **Versioning**: section 2 "Versioning". `manifest_version` for the format,
  `version` ordered and displayed only, `api` against a semver host API that only
  grows within a major.

### What the spec leaves undefined and a module needs

Listed with options in [OPEN-QUESTIONS-STEP3.md](OPEN-QUESTIONS-STEP3.md):
the addon locale file format (Q1), the host API version number (Q2), the tree
and event encoding (Q3), string key versus runtime text in the tree (Q4),
storage format and limits (Q5), the `storage.kv` interface (Q6), quarantine
thresholds (Q7), the restart policy after a failure (Q8), memory limit and its
effect (Q9), event bus backpressure (Q10), what addons can publish (Q11), the
boundary between Step 3 and Step 4 (Q12), native addons in Step 3 (Q13), the
`net.http` scope format (Q14), SPDX, BCP 47 and URL checking depth (Q15), the
unsigned package notice (Q16), the license text missing from the wasmi crates
(Q17), and the smaller spike gaps 3, 8, 9, 10 (Q18).

---

## 1. Workspace layout and crate boundaries

### Options

| Option | For | Against |
|---|---|---|
| One crate, one module per concern | Least boilerplate. | wasmi becomes a dependency of everything. A native tier later lands in the same crate. The public surface is whatever is `pub`. |
| One crate per concern (8 or more) | Strong boundaries. | Many small public APIs between crates, which are exactly the surfaces that should stay narrow. Slower to change while unstable. |
| **A small number of crates (recommended)** | The runtime stays out of the core logic. A tier is a plug-in behind a trait. One narrow facade for the shell. | Two crates to keep in step. |

### Recommended layout

```text
Cargo.toml                 workspace, resolver 3, edition 2024, MIT, publish false
Cargo.lock
crates/
  pandore-core/            manifest, capabilities, permissions, compatibility,
                           storage, event bus, lifecycle, crash guard, shell
                           interface. No WASM runtime.
  pandore-wasm/            WASM tier host: implements the core's runtime trait
                           with wasmi.
```

- `pandore-core` is platform-neutral. Everything platform-specific reaches it
  through the `Platform` trait (section 2.9), and the provided capability set is
  data.
- `pandore-wasm` depends on `pandore-core`. The core never depends on a tier. The
  native tier (Step 6) would be a third crate implementing the same trait.
- No C ABI crate in this step. The decided ABI rules shape the shell interface,
  but the exported functions and header belong to Step 5, when a shell consumes
  them.
- Release profile: `opt-level = 3` (decided).

### Public versus internal surface

- `pandore-core` public: the `Core` facade, the `Platform` and `AddonRuntime`
  traits, and the plain data types they exchange (manifest view, badges,
  confirmation request and answer, addon state, shell messages, user message as
  key plus parameters). Module internals are `pub(crate)`. Validation, badge
  computation and storage are reachable through `Core`, plus a few pure functions
  (manifest parse and validate, badge compute) kept public for tests and tools.
- `pandore-wasm` public: one constructor for its `AddonRuntime` implementation and
  its settings (fuel, memory limit). Nothing else.
- Every public item is documented as unstable.

---

## 2. Modules

Error model, for every module: one error enum per module, plain English
`Display` for developers and logs, and a `user_message()` that returns a
`UserMessage { key, params }` when the error can reach a user. No sentence for
users is built in Rust. Panics are bugs: the facade catches none, the future ABI
layer will (decided rule).

### 2.1 l10n (in pandore-core)

- Purpose: the `UserMessage` type, and locale lookup for addon strings.
- Types: `UserMessage { key, params }`, `LocaleChain` (user locale, language
  without region, addon default locale), `AddonStrings` (resolved table per
  locale).
- Input: the addon's locale files (format Q1), the user's locales from `Platform`.
- Output: resolved addon text, or a missing key. Host strings are never resolved
  in the core: the shell owns their translations and gets keys only.
- Depends on: toml (if Q1 is TOML).

### 2.2 manifest

- Purpose: parse and validate a manifest, before anything is shown or loaded.
- Types: `RawManifest` (serde, `deny_unknown_fields`), `Manifest` (validated,
  read-only), `Tier`, `CapabilityEntry`, `NativeBinary`, `ManifestError`.
- Input: the package directory path. Output: `Manifest` or a list of errors, each
  with a field path and a `UserMessage` key.
- Rules: every rule in spec section 2, collected rather than stopping at the
  first, so the user sees all problems. Paths checked lexically (no `..`, no
  absolute, no prefix) and then for existence, with symlinks resolved and checked
  to stay inside the package. `manifest_version` higher than known gives
  "needs a newer Pandore". `api` parsed with `semver::VersionReq`, rejected if it
  matches the next major after the lowest major it names (spike reading, Q18).
  The match against the host API version is a separate check, so a valid but
  incompatible manifest still gets badges.
- Tier rules: `entry.module` for WASM, `binaries` for native, never both;
  `(os, arch)` unique.
- Depends on: serde, toml, semver, l10n, capabilities (to classify unknown names).

### 2.3 capabilities and permissions

- Purpose: the catalog, the provided sets, and the grant state.
- Types: `Catalog` (data: name, domain, provider core or shell, silent, scope
  kind, API version added), `ProvidedSet` (capability names plus host API
  version, per OS), `StaticTable` (shipped data for every OS), `Grants` (per
  addon `id`: granted entries with their scope), `GrantError`.
- The catalog and the static table are TOML data files compiled in with
  `include_str!`. The static table starts with no verified entries, so every OS
  other than the running one reads "unknown", which is the truth today.
- Required: all granted at confirmation or nothing is installed. Optional: any
  subset, changeable later. Required grants cannot be withdrawn except by
  disabling. Silent capabilities are granted with the addon.
- A call to a capability checks: declared, granted, provided. Each failure has its
  own error ("not declared" is a bug in the addon, "not granted" is normal).
- Depends on: serde, toml, manifest types.

### 2.4 compatibility

- Purpose: the badge per OS, exactly the six ordered rows of spec section 4.
- Types: `Os`, `Arch`, `BadgeState` (works, partial, does-not-work, no-binary,
  unknown), `Badge { state, reasons }`, `BadgeReason` (key plus capability names).
- Input: `Manifest`, `ProvidedSet` per OS (runtime set for the local OS, static
  table for the others), local `(os, arch)`. Output: one `Badge` per OS.
- Pure function, no I/O. Grants are not an input (spec).
- Depends on: manifest, capabilities.

### 2.5 storage

- Purpose: everything the core persists.
- Where: a root directory given by `Platform::data_dir()`. Layout proposed:
  `state.json` (core state: installed addons, their state, grants, failure
  history, quarantine), `markers/<id>` (crash markers, one empty file each),
  `addons/<id>/kv.json` (the addon's `storage.kv`). The addon `id` is already
  validated as safe for a file name (lowercase letters, digits, `-`, `.`).
- Format: JSON for everything the machine writes (Q5). TOML stays for files
  people write.
- Writes are atomic: write a temporary file in the same directory, flush, rename.
  Markers are created and removed directly; they must survive a process crash,
  not a power loss, so no fsync (Q5).
- Corruption: a file that does not parse is renamed to `<name>.corrupt`, the core
  starts from an empty value for that file, logs it, and emits a `UserMessage`
  notice (`storage.corrupt`, with the addon id when it is a kv file). Grants lost
  this way mean the addon goes back to awaiting confirmation, never to a granted
  state.
- Scope: an addon only ever gets a handle to its own `addons/<id>/` store. There is
  no API that takes another id.
- Types: `Store` (root), `CoreState`, `KvStore` (per addon), `StorageError`.
- Depends on: serde, serde_json, `Platform`.

### 2.6 event bus

- Purpose: move messages between the shell, the core and addon instances.
- Model: no publish and subscribe between addons in this step (Q11). Three typed
  directions:
  - shell to core: `ShellInput` (import request, confirmation answer, enable,
    disable, widget event by addon id and node id, locale or capability set
    changed);
  - core to addon: `AddonEvent` (start, stop, widget event, grants changed);
  - core to shell: `ShellMessage` (confirmation request, addon list and states,
    badges, a resolved tree for an addon, a notice as `UserMessage`).
- Threading: the core runs one core thread that owns all state. Shell inputs and
  runtime outputs reach it through an `mpsc` channel. `ShellMessage`s are handed
  to the shell on the core thread (decided: never the main thread). Each addon
  instance runs on its own thread owned by the runtime crate; events reach it one
  at a time, in order (decided).
- Delivery: in order per addon. Lifecycle events are never dropped. Widget events
  go through a bounded queue per addon (Q10 for the size and what happens when it
  is full).
- An addon can send: its tree, log lines, capability calls. Nothing else.
- Depends on: std only.

### 2.7 lifecycle

- Purpose: the state of each addon and the only place transitions happen.
- States: discovered, validated, rejected, awaiting confirmation, enabled
  (starting or running), disabled, failed, quarantined.
- State table (an event not listed for a state is refused with an error, and
  tested as such):

| From | Event | To | Side effects |
|---|---|---|---|
| (none) | package found (bundled dir or import) | discovered | source recorded as observed |
| discovered | manifest valid | validated | badges computed |
| discovered | manifest invalid | rejected | errors sent to the shell, nothing kept |
| validated | import, or first enable of a bundled addon | awaiting confirmation | `ConfirmationRequest` sent |
| validated | local badge is does-not-work or no-binary | validated | enable refused, reason sent |
| awaiting confirmation | answer: confirm, answer valid | enabled (starting) | package installed, grants stored |
| awaiting confirmation | answer: cancel | discovered dropped (import) or disabled (bundled) | nothing stored for an import |
| enabled (starting) | load and start returned | enabled (running) | marker cleared |
| enabled | user disables | disabled | instance stopped and joined |
| disabled | user enables, grants still valid | enabled (starting) | marker set |
| enabled | failure (trap, fuel, bad tree, marker at launch) | failed | instance stopped, failure recorded |
| failed | threshold reached | quarantined | notice `addon.quarantined` |
| failed | restart policy allows (Q8) | enabled (starting) | |
| quarantined | user enables after the warning | enabled (starting) | failure history cleared |
| any installed | remove or update | open (section 4) | |

- Types: `AddonState`, `Transition`, `LifecycleError`.
- Depends on: manifest, compatibility, capabilities, storage.

### 2.8 crash guard

- Purpose: markers, failure counting, quarantine.
- Detection: marker set before load and start for every tier, and around each
  native call (native tier later). Marker cleared when the phase ends. At launch,
  each marker left counts one failure and that addon is not loaded in this launch.
  WASM failures reported by the runtime (trap, fuel exhausted, memory limit, bad
  tree) count as failures without needing a marker.
- Policy: N failures within a window T quarantines (Q7 for the numbers). Restart
  after a failure below the threshold: Q8.
- Surfaced to the shell: the new state, and a `UserMessage` naming the addon
  (`addon.failed`, `addon.quarantined`), never a raw error text.
- Clock: through `Platform::now()`, so tests control time.
- Depends on: storage, lifecycle.

### 2.9 shell interface (unstable)

- `Platform` trait, implemented by the shell (and by a fake in tests):
  `data_dir`, `user_locales`, `local_target` (os, arch), `provided_capabilities`
  (data: the runtime set), `now`, `deliver(ShellMessage)`.
- `Core` facade: `Core::start(platform, runtimes, settings)`, `send(ShellInput)`,
  `shutdown()` which joins every thread (decided: free joins).
- Nothing here is `extern "C"`. Step 5 wraps it.

### 2.10 addon host (pandore-wasm)

- `AddonRuntime` trait (in pandore-core, so tiers plug in): `load(package,
  manifest, grants) -> handle`, `send(handle, AddonEvent)`, `stop(handle)`. A
  runtime reports trees, capability calls and failures back through a sender the
  core gives it.
- WASM implementation: one thread per instance, owning a wasmi `Store`. Module
  validated at load. Fuel set before each call (host setting, decided). Memory
  limited with wasmi `StoreLimits` (value and effect, Q9). wasmi features `std`,
  `validate`, `auto-dispatch`, default features off (spike).
- Host calls: base API (log, own strings, granted set query, submit tree) and
  `storage.kv` (Q6). Capability checks go through the core's permission check, not
  a separate path in the runtime. Other capabilities return "not provided" in this
  step (Q12).
- Boundary: the hand-written plain-module ABI from the spike, rewritten (alloc,
  event, render, log, plus the storage and query imports). Tree and events
  encoded as JSON (Q3), decoded into the core's tree type, string keys resolved by
  the core, sent to the shell as display text (Q4, Q18).
- A bad tree (does not decode, unknown node, missing `id` on a node that sends
  events, duplicate `id`) is a failure with a user notice, not a crash.

---

## 3. Import and confirmation as a core state machine

1. Shell sends `ImportRequested { path, observed_source }`. The source is what the
   shell observed (file location or download address), never the manifest.
2. Core: discovered, then reads and validates the manifest (no addon code is read
   beyond the manifest and locale files).
3. Invalid: `ShellMessage::ImportRejected { errors: Vec<UserMessage> }`.
4. Valid: badges for every OS, then `ShellMessage::ConfirmationRequest` with:
   - request token (to match the answer);
   - id, version, tier;
   - name and description, resolved addon text, flagged "declared by the author";
   - authors and homepage, flagged unverified;
   - observed source;
   - badges per OS with reasons;
   - required permissions: capability, scope, host title and description keys,
     addon reason text if any;
   - optional permissions, same fields, all off by default;
   - native warning key `import.warning.native` and a flag "extra acknowledgement
     needed", for native addons only;
   - unsigned notice (Q16).
5. Shell answers `ConfirmationAnswer { token, decision: confirm or cancel,
   optional_granted: list, native_acknowledged: bool }`.
6. Core checks the answer: token known and pending; optional list is a subset of
   the declared optional entries; `native_acknowledged` true for native addons. A
   bad answer is refused and the request stays pending.
7. Confirm: install through the same path as bundled addons, store grants, enter
   enabled (starting). Cancel: nothing stored.

The same machine handles the first enable of a bundled addon, with the bundled
location as source. A test checks that no runtime `load` happens before step 7.

---

## 4. Addon removal and update: options only

Open in DECISIONS.md ("Addon removal and update"). No option is picked.

| Option | Running addon | Storage | Grants | Quarantine |
|---|---|---|---|---|
| A. Applies at next launch | Keeps running until quit. | Kept on update; on removal kept, deleted, or asked. | Re-asked at next launch for new capabilities. | To decide: kept or cleared. |
| B. Live for every tier | Stopped, joined, replaced, started. | Same choices. | Addon stays stopped until new capabilities are confirmed. | Same. |
| C. Live for WASM, next launch for native | WASM as B. Native as A, since unloading native code in process is not safe in general. | Same choices. | Same. | Same. |

What each implies for this step: none needs extra code now. Disabling already
needs "stop and join an instance", which B and C reuse. Removal touches
`addons/<id>/` and the `state.json` entry; the choice of keeping or deleting data
decides whether a reinstall finds old data. A downgrade (lower `version`, same
`id`) is not covered by any option yet.

---

## 5. Test strategy

All tests run with `cargo test`, and the WASM fuel test also with
`cargo test --release` (shipping profile, decided).

- Unit tests per module, next to the code.
- Manifest validation: a table-driven set, one row per rule in spec section 2,
  each with a valid and an invalid case and the expected error key. Includes the
  spike's cases, rewritten, not copied.
- Badge computation: a table-driven set with every worked example of spec section
  4 (notes, AI chat, music, terminal, metrics, on three OSes) against the
  hypothetical P(os) table, plus one row per computation rule and the local
  architecture case.
- Lifecycle: every row of the state table, and every refused transition.
- Import flow: the answer checks of section 3, and "no load before confirm".
- Storage: round trip, atomic write (a leftover temporary file is ignored),
  corrupt file renamed and reported, grants lost go back to awaiting
  confirmation.
- Crash guard: marker left at launch, threshold reached in the window, failures
  outside the window not counted, user re-enable after quarantine. Time from a
  fake clock.
- Misbehaving WASM addons, each must leave the host and other addons working:
  a trap (`unreachable`), an infinite loop (fuel), memory growth past the limit,
  deep recursion (stack), a bad tree. Written in WAT inside the tests (needs the
  `wat` dev-dependency, section 6).
- Round trip: a minimal counter addon in WAT, loaded through `Core` with a fake
  `Platform`, press event in, new tree out, `storage.kv` value survives a
  restart.
- Reference addons: the five manifests from spec section 2 and 9 as fixtures,
  checked to validate (Phase D).
- Only on a Mac: nothing in this step. The core has no macOS API. The tests run
  on this Mac only; Linux and Windows builds stay unverified (no CI, open).

---

## 6. Dependencies

Licenses read on 2026-11-25 from the crate files in the local cargo registry
(`Cargo.toml` license field, and the license files shipped in each crate). All are
the versions the spike locked.

| Crate | Version | Used by | License (from files) | MIT-compatible | Purpose | Why not std |
|---|---|---|---|---|---|---|
| serde | 1.0.229 | core, wasm | MIT OR Apache-2.0, files present | yes | Derive deserialization for manifest, state, tree | std has no serialization framework |
| toml | 1.2.3 | core | MIT OR Apache-2.0, files present | yes | Manifest, locale files, catalog data | std has no TOML parser; TOML is decided |
| semver | 1.0.28 | core | MIT OR Apache-2.0, files present | yes | `version` parsing and `api` ranges | Semver 2.0.0 ordering and ranges are easy to get wrong by hand |
| serde_json | 1.0.154 | core, wasm | MIT OR Apache-2.0, files present | yes | Persisted state, kv store, tree encoding | std has no JSON |
| wasmi | 2.0.3, features `std`, `validate`, `auto-dispatch`, defaults off | wasm | field "MIT/Apache-2.0", no license file in the crate; LICENSE-MIT and LICENSE-APACHE read in the source repository at tag v2.0.3 (Q17) | yes | WASM interpreter (decided) | std has no WASM runtime |
| wat | 1.263.0 | wasm, dev only | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT, files present | yes | Write test addons in text form inside tests | Hand-writing binary modules is unreadable |

Transitive crates, built (from `cargo tree` on the spike, same versions):
serde_core, serde_derive, proc-macro2, quote, syn, itoa, bitflags (all MIT OR
Apache-2.0, files present), unicode-ident ((MIT OR Apache-2.0) AND Unicode-3.0,
files present), memchr (Unlicense OR MIT, files present), zmij, winnow (MIT,
files present), serde_spanned, toml_datetime, toml_parser, toml_writer (MIT OR
Apache-2.0, files present), spin (MIT, file present), libm (MIT, file present),
wasmi_core, wasmi_ir, wasmi_collections (field "MIT/Apache-2.0", no license file,
Q17), wasmparser 0.228.0 (field "Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR
MIT", no license file, Q17). For `wat`: wast, wasm-encoder (Apache-2.0 WITH
LLVM-exception OR Apache-2.0 OR MIT), leb128fmt, bumpalo, unicode-width (MIT OR
Apache-2.0), all with files present.

Per the decided check, the whole lock file is checked again in Phase D, not only
what is built.

---

## 7. Build entry point

Decided: a Cargo workspace at the repository root. Commands: `cargo build`,
`cargo test`, `cargo test --release`, `cargo fmt --check`, `cargo clippy
--all-targets -- -D warnings`. How the shell consumes the core stays open.

---

## 8. Order of implementation

Each step builds and passes its own tests before the next starts. One module per
commit.

1. Workspace and `pandore-core` skeleton, with `l10n` (`UserMessage`, locale
   chain). Needs Q1.
2. `manifest`, with the table-driven validation tests. Needs Q2, Q15.
3. `capabilities` and permissions: catalog data, provided sets, grants (in
   memory). Needs Q14.
4. `compatibility`, with the worked-example tests.
5. `storage`: state, markers, kv, corruption. Needs Q5, Q6.
6. `lifecycle` and the import flow, with transition tests. Needs Q16.
7. `crash guard`. Needs Q7, Q8.
8. `event bus` and the `Core` facade with `Platform`, tested with a fake shell.
   Needs Q10, Q11.
9. `pandore-wasm`: runtime, ABI, tree decoding, misbehaving addon tests, round
   trip. Needs Q3, Q4, Q9, Q12, Q17.

---

## 9. Out of this step

- The C ABI exports and header, and any Swift code (Step 5).
- Native addon loading, isolation, signing (Step 6).
- `net.http`, `clipboard.write`, `storage.secret`, `system.metrics` and the other
  catalog capabilities beyond `storage.kv` (Step 4, Q12).
- Package archive format, downloads, signing.
- Addon removal and update (open).
- CI, the license enforcement tool, Linux and Windows.
- Deleting `spikes/first-spike/` (after Step 3 is reviewed, decided).
