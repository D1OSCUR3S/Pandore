# Manifest and capabilities

Addon specification for Pandore: the manifest, the capabilities, the
compatibility badges, the widget vocabulary for WASM addons, the import flow and
the crash guard.

Status: sections 2 to 7 decided by the owner on 2026-11-25, together with TOML
as the manifest file format (see [../DECISIONS.md](../DECISIONS.md)). In those
sections, "proposed" now reads as decided. What is marked "to validate by spike"
or "unverified", and the questions in section 8 other than the file format, stay
open. Sections 2 to 7 are implemented in `crates/pandore-core` (findings of
Steps 3 to 6).

Note, 2026-11-29: this file was brought in line with
[../DECISIONS.md](../DECISIONS.md) for the points it marked open and that are
decided now: file format, bridge, WASM runtime, native contract, removal,
quarantine threshold, host API version, provider `os`. Limits, colors and the
event list are not copied here; they are in DECISIONS.md. Where this file and
DECISIONS.md differ, DECISIONS.md applies.

## How to read this document

- **Decided** marks what [../DECISIONS.md](../DECISIONS.md) already states. This
  document restates it and adds nothing to it.
- **Proposed** marks an answer this document suggests. It is not a decision until
  the owner validates it and it is written in DECISIONS.md.
- **To validate by spike** marks what only the first spike (Step 2 of
  [../ROADMAP.md](../ROADMAP.md)) can answer. No answer is proposed for those.
- **Unverified** marks a statement about a platform that nobody has checked for
  Pandore.

The spec is language-independent. It names fields and their meaning, not Rust or
Swift types. Each section is kept as small as the first spike needs.

---

## 1. Purpose and scope

### Purpose

Give the host, the shells and addon authors one shared description of what an
addon declares, what the host offers, and how the two are matched, for both tiers.

### Covered

- The fields of the manifest and their validation.
- The capability model: naming, versioning, scoping, required and optional use,
  and how permissions are granted.
- An initial capability catalog, derived from the reference addons only.
- The compatibility badge computation.
- The widget vocabulary for WASM addons, at the level the first spike needs.
- The import and confirmation flow.
- Crash guard rules per tier, as they relate to the manifest and the host.

### Not covered

- The package format (open, see section 8). The manifest file format is TOML
  (decided).
- The WASM runtime and the module format: wasmi with plain modules is decided;
  the component model stays open (DECISIONS.md).
- The native addon contract: decided in DECISIONS.md, "Native tier from Step 6".
- The Rust to Swift bridge: decided in DECISIONS.md.
- Addon update: decided for addons installed from a source (DECISIONS.md
  "Addon update", [SOURCES.md](SOURCES.md) section 6). Removal is decided
  (DECISIONS.md "Addon removal").
- Trust and signing of imported addons (open, see section 8).
- Distribution: addon sources and the store are specified in
  [SOURCES.md](SOURCES.md), updates included.

### Decided constraints this spec follows

From [../DECISIONS.md](../DECISIONS.md):

- Two tiers, WASM and native, using one manifest, one capability list and one
  permission model.
- Official addons have no back door: same manifest, capabilities and permissions
  as any other addon.
- An addon gets only what it declared.
- One loading path for bundled and external addons.
- A semver-versioned public API that only grows within a major version.
- An explicit confirmation, showing source and permissions, before an imported
  addon is installed, with a stronger warning for native addons.
- A compatibility badge per OS next to each addon.
- A crash guard based on per-addon markers. Section 7 says how it applies per
  tier.

### Localization rule

Every user-facing string described in this spec (permission prompts, capability
descriptions, badge labels, badge reasons, warnings, buttons) is a localized
string looked up by key. None is hard-coded. Two sources exist:

- **Host strings**, owned by Pandore: everything about permissions, badges,
  warnings and the import flow. Addons cannot override them, so an addon cannot
  describe a permission in misleading words.
- **Addon strings**, owned by the addon and shipped in its localization
  resources: its name, its description, and the optional reason it gives for
  each capability.

Keys used in this document, such as `badge.state.partial`, are illustrations. The
key naming scheme is proposed in section 2.

---

## 2. Manifest

### Package

An addon is distributed as a package: a manifest plus the files it references
(module or binaries, localization resources, assets). The manifest is
`manifest.toml` at the root of the package (decided). How a package is laid out
and archived is open.

### Fields

All fields apply to both tiers unless the "Tier" column says otherwise.
"Proposed" applies to the whole table: the field list itself is proposed.

| Field | Required | Tier | Meaning | Validation |
|---|---|---|---|---|
| `manifest_version` | yes | both | Version of the manifest format itself. A whole number. | Must be a version the host knows. A higher one is reported as "needs a newer Pandore". |
| `id` | yes | both | Stable identity of the addon, across versions. | Reverse-domain form, lowercase, at least two segments, each segment of letters, digits and `-`. At most 128 characters. Unique per installation. No prefix grants anything (no back door). |
| `version` | yes | both | Version of the addon. | Semantic Versioning 2.0.0. |
| `name` | yes | both | Display name, as a localized string key. | The key must exist in the default locale. |
| `description` | yes | both | Short description, as a localized string key. Shown on the addon's page and in the confirmation window. | The key must exist in the default locale. |
| `authors` | no | both | Author names as declared. | List of plain text. Shown as declared, marked unverified. |
| `license` | no | both | License of the addon. | An SPDX license expression. |
| `homepage` | no | both | Link given by the author. | An `https` URL. Shown, never trusted. |
| `icon` | yes | both | Icon shown in the addon's circle around the panel. A monochrome SVG: shells draw it as a template, in their own colour. | Relative path inside the package to an existing `.svg` file of at most 64 KiB. |
| `tier` | yes | both | `wasm` or `native`. | One of the two values. |
| `api` | yes | both | Range of host API versions the addon works with. | A semver range with an upper bound below the next major version. A range that allows every major is rejected. |
| `capabilities.required` | no | both | Capabilities the addon cannot run without. | List of capability entries. Default empty. |
| `capabilities.optional` | no | both | Capabilities the addon uses where the platform provides them, and works without. Granted with the required ones. | List of capability entries. Default empty. A name may not appear in both lists. |
| `entry.module` | WASM only, then yes | wasm | Path of the WASM module inside the package. | Relative path inside the package. Forbidden for native addons. |
| `binaries` | native only, then yes | native | The binaries shipped, one entry per OS and architecture. | At least one entry. Forbidden for WASM addons. |
| `binaries[].os` | yes | native | `macos`, `linux` or `windows`. | One of the values. |
| `binaries[].arch` | yes | native | `arm64` or `x86_64`. | One of the values. The pair `os`, `arch` is unique in the list. |
| `binaries[].path` | yes | native | Path of the binary inside the package. | Relative path inside the package. |
| `binaries[].entry` | yes | native | The name of the native contract the binary speaks. | `pandore-process-1` is the only one; any other value reads "does not work". |
| `localization.default_locale` | yes | both | Locale used when the user's locale is missing. | A BCP 47 language tag. |
| `localization.resources` | yes | both | Path of the directory holding the addon strings per locale. | Relative path inside the package. Must contain the default locale, with every key the manifest references. |
| `settings` | no | both | Values the user can change in the addon's settings page, each with a default. | Array of setting entries, at most 32. Default empty. |
| `wings` | no | both | What the addon can show beside the notch, separate from its page. | Array of wing entries, at most 8. Default empty. |

A capability entry has these fields:

| Field | Required | Meaning | Validation |
|---|---|---|---|
| `name` | yes | Capability name from the catalog (section 3). | See "Unknown capabilities" below. |
| `scope` | only when the capability defines one | Limits what the capability covers, for example a list of hosts. | Must match what the capability defines. |
| `reason` | no | Localized string key: why the addon needs it, in the author's words. | If present, the key must exist in the default locale. Shown below the host's own description, never instead of it. |

A setting entry (`[[settings]]`) has these fields:

| Field | Required | Meaning | Validation |
|---|---|---|---|
| `id` | yes | Name the addon reads the value by. | Lowercase letters, digits and `-`, 1 to 64 characters, unique in the list. |
| `title` | yes | Localized string key shown beside the control. | The key must exist in the default locale. |
| `kind` | yes | `toggle` (boolean), `choice` (one of `options`), `number` (between `min` and `max`, on `step` when given), `text` (at most 1024 characters) or `font` (an installed font family, at most 1024 characters, picked from a menu of the monospaced families on the machine; empty for the shell's own font). | One of the five values. Fields of another kind are unknown fields. |
| `default` | yes | Value used until the user changes it, and when a stored value no longer fits. | Must fit the kind: a boolean, an option `value`, a number in range, or a string. |
| `options` | `choice` only, then yes | `{ value, title }` entries. `title` is a string key. | At least one, values unique, every `title` key in the default locale. |
| `min`, `max` | `number` only, then yes | Bounds, inclusive. | Numbers, `min` below `max`. |
| `step` | `number` only, no | Spacing of allowed values from `min`. | A number above 0. |

The core stores the values the user chose per addon (`addons/<id>/settings.json`)
and checks every new value against the entry. The addon gets every value in a
`settings` event, `{"type":"settings","values":{...}}`, right after `start` and
again after each change. Settings need no capability: they hold only what the
user typed or chose for this addon.

A wing entry (`[[wings]]`) has these fields:

| Field | Required | Meaning | Validation |
|---|---|---|---|
| `id` | yes | Name the `wing` node uses. | Lowercase letters, digits and `-`, 1 to 64 characters, unique in the list. |
| `name` | yes | Localized string key shown in the Wings settings page. | The key must exist in the default locale. |
| `size` | yes | Slots the wing takes beside the notch. | 1, 2 or 3. |
| `conditional` | no | Shown only while the addon puts it in its tree, over the wings it covers. | A boolean. Default `false`. |
| `place` | no | Where the core puts it the first time it sees the addon installed: a side and a first slot. | `left-1` to `left-3` or `right-1` to `right-3`, and the wing must fit (first slot + size - 1 at most 3). |

The user moves wings in the app settings (docs/DECISIONS.md, "Wings").

### Validation rules (proposed)

- The host validates the whole manifest before showing anything to the user, and
  before loading any code. An invalid manifest is rejected with a localized
  reason. Nothing is installed.
- Unknown fields are an error for a `manifest_version` the host knows. This
  catches typos. New fields come with a new `manifest_version`.
- Every path is relative, stays inside the package (no parent segments, no
  absolute paths), and points to a file or directory that exists.
- Unknown capabilities: a required capability the host does not know makes the
  addon "does not work" on that host, with the reason "needs a newer Pandore". An
  optional one the host does not know is treated as unavailable, and the host
  logs a warning.
- `api` is checked against the host API version. No match means the addon is not
  loaded, with a localized reason.
- The tier-specific fields follow the table: `entry.module` for WASM, `binaries`
  for native, never both.

### How the tiers differ

The manifest is the same for both tiers (decided). Only these points differ:

| Point | WASM | Native |
|---|---|---|
| What is shipped | One module for every OS. | One binary per OS and architecture. |
| Entry point | `entry.module` | `binaries[].entry`, the contract name (`pandore-process-1`). |
| Capability enforcement | The host functions are the only way out of the module, so a capability not granted cannot be used. | Native code can call the OS directly. Declared capabilities are a disclosure the user consents to. The host checks every call that goes through it; it cannot check calls made straight to the OS. |
| Badge input | Capabilities only. | Capabilities and shipped binaries. |

This difference in enforcement is why the import confirmation shows a stronger
warning for native addons (section 6).

### Versioning (proposed)

- `manifest_version` versions the format of the manifest. It changes only when
  fields are added or their meaning changes.
- `version` versions the addon. The host does not interpret it beyond ordering
  and display. An update needs a strictly higher version ([SOURCES.md](SOURCES.md)
  section 6).
- `api` ties the addon to the host API. The host API follows semver and only
  grows within a major version (decided), so an addon written for `1.2` keeps
  working on any `1.x` host at or above `1.2`.

### Localized string keys (proposed)

- Host keys are namespaced by area: `permission.<capability>.title`,
  `permission.<capability>.description`, `badge.state.<state>`,
  `badge.reason.<reason>`, `import.warning.native`, and so on.
- Addon keys are free-form inside the addon's own resources. The host never
  mixes the two namespaces.
- Lookup order: the user's locale, then the language without region, then the
  addon's `default_locale` (or English for host strings). A missing key is a
  validation error for the default locale, and a fallback otherwise.

### Example

Neutral notation: field paths and values in a table. It is not a proposal for
the file format.

A WASM notes addon:

| Field | Value |
|---|---|
| `manifest_version` | `1` |
| `id` | `org.example.notes` |
| `version` | `0.1.0` |
| `name` | key `addon.name` |
| `description` | key `addon.description` |
| `license` | `MIT` |
| `tier` | `wasm` |
| `api` | `>=0.1.0, <0.2.0` |
| `capabilities.required` | `storage.kv`, `ui.text-input` |
| `capabilities.optional` | `clipboard.write`, reason key `reason.copy-note` |
| `entry.module` | `notes.wasm` |
| `localization.default_locale` | `en` |
| `localization.resources` | `locales/` |

A native terminal addon:

| Field | Value |
|---|---|
| `manifest_version` | `1` |
| `id` | `org.example.terminal` |
| `version` | `0.1.0` |
| `name` | key `addon.name` |
| `tier` | `native` |
| `api` | `>=0.1.0, <0.2.0` |
| `capabilities.required` | `process.pty`, `ui.text-input`, `storage.kv` |
| `capabilities.optional` | `clipboard.write` |
| `binaries` | one entry: `os` `macos`, `arch` `arm64`, `path` `bin/terminal-macos-arm64`, `entry` `pandore-process-1` |
| `localization.default_locale` | `en` |
| `localization.resources` | `locales/` |

---

## 3. Capabilities

### Naming (proposed)

- Lowercase, dot-separated: `<domain>.<name>`, for example `storage.kv` or
  `media.now-playing`. Segments use letters, digits and `-`.
- The domain groups related capabilities and is used to order the permission list
  shown to the user.
- Names are never reused with a different meaning.

### Versioning (proposed)

- Options considered:
  1. Capabilities are versioned by the host API version only. A capability added
     in API `1.3` is available to an addon whose `api` range starts at `1.3` or
     later.
  2. Each capability has its own semver version, and entries name the version
     they need.
- Proposed: option 1. It keeps one version number to compare, which matches "a
  semver API that only grows". Trade-off: it is coarse. An addon that needs one
  new capability must require the whole newer API.
- Under option 1, a capability can gain new operations within a major version,
  never lose any or change their meaning.

### Scoping (proposed)

- A capability may define a scope that narrows it. The scope is part of what the
  user grants.
- Defined scopes in the initial catalog: `net.http` takes a list of hosts, and
  `system.metrics` takes a list of metric kinds.
- Storage capabilities are always scoped to the addon's own `id`. An addon cannot
  read another addon's data. There is no scope field for this, it is implicit.

### Required and optional

- Both lists are granted together when the user confirms the addon (decided by
  the owner on 2026-11-30). There is no per-capability choice and nothing to
  grant or withdraw later.
- **Required**: if one is unavailable on the platform, the addon does not work
  there.
- **Optional**: the addon must work where the platform does not provide it. A
  call to one that is not provided returns a "not provided" error, never a
  crash. It changes the badge (partial), not the grants.
- See section 6 for what the user sees.

### Base API, without capabilities (proposed)

Some host functions carry no risk and are offered to every addon without a
permission: lifecycle events, timers, logging, reading the addon's own manifest
and strings, querying which capabilities are granted, and (WASM) submitting the
widget tree. Only what touches user data, the network, the system or other apps
is a capability.

### How a platform declares what it provides

This answers part of the badge question, now decided (DECISIONS.md "Addon
specification").

- Options considered:
  1. Each shell reports its provided set at runtime to the core.
  2. The project keeps a static table, per release and per OS.
  3. Both.
- Proposed: option 3. The running shell reports its set at runtime, and that set
  is the truth for the local machine. The static table is shipped with each
  release and is used for the badges of the other OSes, which cannot be queried
  from here. Trade-off: two sources can disagree. A test (once code exists)
  should check that each shell reports what the table says.
- Each capability says where it is provided: by the **core** (same code on every
  OS, for example storage or HTTP) or by the **shell** (needs OS-specific code).

### Permissions and grants (proposed)

- One permission model for both tiers (decided). A permission is the user's grant
  of one capability entry, with its scope, to one addon `id`.
- Every capability in the catalog is permission-gated, except those marked
  "silent" below, which are granted with the addon because they only touch the
  addon's own data.
- Grants are given in the import confirmation (section 6) and stored by the core
  per addon `id`: every declared capability, required and optional. They can
  only be withdrawn by disabling or uninstalling the addon. When a package
  declares a capability its stored grants lack (a changed package), the core
  asks for the confirmation again before it starts.
- Bundled addons go through the same grants, shown the first time they are
  enabled. No addon is granted anything because of who published it (decided: no
  back door).
- Some capabilities also need an OS-level permission (for example a system
  privacy prompt on macOS). The host grant comes first, then the shell asks the
  OS. Which capabilities need it on which OS is to validate by spike, macOS only.
- Grants after an update: kept when the update asks for nothing new (same tier,
  capabilities and scopes); otherwise the update goes through the confirmation,
  which grants what the new version declares (DECISIONS.md, "Addon update").

### Initial catalog

Derived from what the reference addons need. `net.http` and `storage.secret`
come from the removed AI chat addon and stay in the catalog. Plausibility means
that a documented OS interface is believed to exist. It is **unverified** for Pandore in
every cell, since nothing has run. "Unknown" means nobody has looked. The Linux
shell is not chosen, and the Windows shell has no code yet, so every
shell-provided capability there also depends on them.

#### Storage

| Capability | Purpose | Needed by | Provided by | Silent | macOS | Linux | Windows |
|---|---|---|---|---|---|---|---|
| `storage.kv` | Persistent key-value data owned by the addon. | notes, terminal, music | core | yes | plausible | plausible | plausible |
| `storage.secret` | Store a small secret (an API key) in the OS secret store. | no reference addon | shell | no | plausible (system keychain) | unknown (depends on a secret service running in the desktop session) | plausible (credential store) |

#### Network

| Capability | Purpose | Needed by | Provided by | Silent | macOS | Linux | Windows |
|---|---|---|---|---|---|---|---|
| `net.http` | HTTPS requests to the hosts listed in its scope, including streamed responses. | no reference addon | core | no | plausible | plausible | plausible |

Streamed responses are needed by a chat client. Whether the WASM interface can carry
them well is to validate by spike.

#### Input and UI

| Capability | Purpose | Needed by | Provided by | Silent | macOS | Linux | Windows |
|---|---|---|---|---|---|---|---|
| `ui.text-input` | Take keyboard focus for text entry in the notch panel. | notes, terminal | shell | yes | plausible, focus rules to validate by spike | unknown (overlay focus on Wayland unknown) | unknown |
| `clipboard.write` | Put text on the system clipboard. | notes (optional) | shell | no | plausible | unknown (Wayland clipboard rules) | plausible |
| `ui.transient` | Show a few nodes beside the closed notch, in place of every wing, for a few seconds, without a click (`transient_show`). | hud | shell | no | yes | unknown | unknown |
| `input.media-keys` | Catch the volume, mute and brightness keys before the system sees them. | hud | os (native addons) | no | plausible (event tap, Accessibility permission) | unknown | unknown |

`ui.text-input` is silent but still a capability, because a platform may not
provide it (focus in an overlay), and the badge must show that.

#### System

| Capability | Purpose | Needed by | Provided by | Silent | macOS | Linux | Windows |
|---|---|---|---|---|---|---|---|
| `system.metrics` | Read system load. Scope lists the kinds: `cpu`, `memory`, `network`, `disk`, `processes`. | metrics | core or shell, open | no | plausible | plausible | plausible |
| `power.battery` | Read battery level and charging state. | no reference addon | shell | no | plausible | plausible | plausible |
| `process.pty` | Start a process attached to a pseudo-terminal, read and write it. | terminal | os (native addons): taken from the OS, disclosed, not limited by the host; host-provided only if a WASM terminal is ever wanted | no | plausible | plausible | plausible (recent Windows versions only, unverified) |

An addon that reads `power.battery` should declare it optional, because desktops
have no battery. Missing hardware is a runtime condition, not a platform one, and does not change the
badge.

#### Media

| Capability | Purpose | Needed by | Provided by | Silent | macOS | Linux | Windows |
|---|---|---|---|---|---|---|---|
| `media.now-playing` | Read what another app is playing: title, artist, artwork, position. | music | os (native addons) | no | doubtful with public APIs only, unverified | plausible (common desktop media interface, depends on the player) | plausible (system media session interface) |
| `media.control` | Send play, pause, next, previous to the app that is playing. | music | os (native addons) | no | doubtful with public APIs only, unverified | plausible | plausible |
| `audio.volume` | Read and set the output volume and mute. | hud | os (native addons) | no | plausible (Core Audio) | plausible | plausible |
| `display.brightness` | Read and set the built-in display brightness. | hud | os (native addons) | no | private API only (DisplayServices exception in DECISIONS.md) | unknown | unknown |

Reading and controlling are split because their risk differs: one exposes what
the user listens to, the other acts on another app. If macOS turns out to need
undocumented APIs for these, that is a cost DECISIONS.md asks to avoid or isolate
(see the reference notes). To validate by spike or a dedicated check on macOS.

---

## 4. Compatibility badges

Answers part of the badge question, now decided (DECISIONS.md "Addon
specification"). All of this section is
**proposed**.

### States

| State | Meaning | Host string key |
|---|---|---|
| works | Every required and optional capability is provided on this OS. | `badge.state.works` |
| partial | Every required capability is provided, some optional ones are not. | `badge.state.partial` |
| does not work | A required capability is missing on this OS, or the host API does not satisfy `api`. | `badge.state.does-not-work` |
| no binary | Native addon with no binary for this OS. It says nothing about whether the addon could work there. | `badge.state.no-binary` |
| unknown | No provided set is known for this OS (no shell exists yet, or no table entry). | `badge.state.unknown` |

Each badge also carries a list of reasons (localized, for example
`badge.reason.missing-required` with the capability names), shown on demand.

### Inputs

- R: required capabilities of the addon.
- O: optional capabilities of the addon.
- B: for native addons, the set of OSes in `binaries`.
- P(os): capabilities provided on that OS, with the host API version (runtime
  set for the local OS, static table for the others).

### Computation, per OS, first matching row wins

| Order | Condition | State |
|---|---|---|
| 1 | Tier is native and `os` is not in B | no binary |
| 2 | P(os) is not known | unknown |
| 3 | The host API version for `os` does not satisfy `api` | does not work |
| 4 | Some capability of R is not in P(os) | does not work |
| 5 | Some capability of O is not in P(os) | partial |
| 6 | Otherwise | works |

Notes:

- "no binary" comes first, so a missing binary is never shown as "does not work".
- For the local OS, the local architecture is also checked: a native addon with a
  binary for the OS but not for this architecture shows "no binary" locally.
- The badge describes the platform, not the user's grants.
- Where the badge appears: in the addon list, and in the import confirmation
  before anything is installed (proposed answer to "where the badge is shown
  before installation").

### Worked examples

The provided sets below are **hypothetical**, built from the "plausible" cells of
the catalog for illustration only. Today no shell exists, so every real badge
would read "unknown" except where a shell is running.

Hypothetical P(os):

| Capability | macOS | Linux | Windows |
|---|---|---|---|
| `storage.kv` | yes | yes | yes |
| `storage.secret` | yes | no | yes |
| `net.http` | yes | yes | yes |
| `ui.text-input` | yes | yes | yes |
| `clipboard.write` | yes | no | yes |
| `system.metrics` | yes | yes | yes |
| `power.battery` | yes | yes | yes |
| `process.pty` | yes | yes | yes |
| `media.now-playing` | no | yes | yes |
| `media.control` | no | yes | yes |

**Notes (WASM).** R = `storage.kv`, `ui.text-input`. O = `clipboard.write`.

| OS | Row hit | State |
|---|---|---|
| macOS | 6 | works |
| Linux | 5 (`clipboard.write` missing) | partial |
| Windows | 6 | works |

**AI chat (WASM).** R = `net.http` (scope: one host), `ui.text-input`,
`storage.kv`, `storage.secret`. O = `clipboard.write`.

| OS | Row hit | State |
|---|---|---|
| macOS | 6 | works |
| Linux | 4 (`storage.secret` missing) | does not work |
| Windows | 6 | works |

This example shows a design choice for the author: making `storage.secret`
optional (falling back to asking for the key each session) would turn Linux into
"partial".

**Music (WASM).** R = `media.now-playing`, `storage.kv`. O = `media.control`.

| OS | Row hit | State |
|---|---|---|
| macOS | 4 (`media.now-playing` missing) | does not work |
| Linux | 6 | works |
| Windows | 6 | works |

**Terminal (native, macOS arm64 binary only).** R = `process.pty`,
`ui.text-input`, `storage.kv`. O = none. B = {macOS}.

| OS | Row hit | State |
|---|---|---|
| macOS | 6 | works |
| Linux | 1 | no binary |
| Windows | 1 | no binary |

**Metrics (WASM).** R = `system.metrics` (scope `cpu`, `memory`, `processes`),
`storage.kv`. O = none.

| OS | Row hit | State |
|---|---|---|
| macOS | 6 | works |
| Linux | 6 | works |
| Windows | 6 | works |

---

## 5. Widget vocabulary for WASM addons

Answers part of the open question "Widget vocabulary for WASM addons", only at
the level the first spike needs.

### Model (proposed)

- Options considered (from DECISIONS.md): a declarative widget tree that the shell
  renders; a list of draw commands for a surface the shell owns; a mix.
- Proposed: a declarative widget tree. The addon produces a tree of plain data,
  the shell maps each node to native controls, and events come back to the addon
  by node identifier. Trade-offs: the tree keeps rendering native and portable,
  and keeps the addon away from the screen. It cannot express custom drawing,
  which rules out some addons in WASM (see gaps). Draw commands would allow
  custom drawing but give up native controls, accessibility and text input.
- Size is negotiated: the addon gives a preferred size with its tree, and the
  shell grants what fits on the current screen, scrolling the rest.

### What the tree can express, for the first spike (proposed)

| Node | Purpose | Events back to the addon |
|---|---|---|
| `column`, `row` | Stack children vertically or horizontally, with spacing. | none |
| `scroll` | A scrollable region around one child. Optional `height` (1 to 400 points) fixes its visible height, so the page keeps its size and the child scrolls inside; absent, it grows with its child. | none |
| `pressable` | One `child` the user clicks as a whole, drawn as a card, with an `id`. `selected` draws it as the chosen one (an open gauge). `plain` draws the child alone, without the card (a list row). The child may hold buttons, which take their own clicks, but no `text-input`, `terminal` or other `pressable`. Not allowed in a wing. | `press` |
| `text` | A run of text. Style limited to: size step (small, normal, large), weight (normal, bold), monospace or not, color from a small named palette. `marquee`: one line that scrolls sideways when too long. In a `row` or a `wing`, text without `marquee` takes its full width first and a `marquee` sibling gets the rest. | none |
| `button` | A labelled control. Optional `icon` (`play`, `pause`, `previous`, `next`, `add`, `back`, `copy`, `delete`, `pin`, `unpin`, `restart`, `forward`, `volume`, `volume-low`, `volume-high`, `volume-mute`, `brightness`, `expand`, `collapse`): the shell draws that symbol instead of the label, which stays the accessible name. | `press` |
| `text-input` | Single or multi-line text entry. Attribute `secure` hides the text (for an API key). Requires `ui.text-input`. | `change`, `submit`, `focus`, `blur` |
| `terminal` | A full terminal the shell draws (colors, cursor, scrollback, selection). The addon streams its program's output with `terminal_write` and writes the keys to the program. `font` (optional) names an installed font family to draw it with; absent, empty or not installed, the shell's own monospaced font. Requires `ui.text-input`. | `input` (keys as text), `resize` (`<columns>x<rows>`), `shortcut` (`new`, `close`, `previous` or `next`, from Command-T, Command-W, Command-Shift-[ and Command-Shift-]) |
| `image` | An image: `path`, a file of the addon package, or `data`, encoded bytes in base64 provided by the addon (artwork), exactly one of the two. Optional `size` (1 to 400 points) makes it a square with rounded corners. | none |
| `visualizer` | A few bars the shell animates while `active` is true (music playing). Decoration, not an audio level. | none |
| `meter` | A value between 0 and 1 (progress, load). | none |
| `wave` | A line the shell shakes, wider and faster as `level` (0 to 1) rises, coloured green under 0.5, orange under 0.8, red above. Still with reduce motion. Decoration, hidden from accessibility: the addon shows the value as text. | none |
| `icon` | A named symbol from the button icon set (`name`). Decoration, hidden from accessibility: the addon shows the value as text. | none |
| `spacer` | Flexible empty space. | none |
| `keep-open` | Draws nothing. While the shown page has one, the open panel does not close when the pointer leaves, the user clicks elsewhere or the Space changes (a full-screen app included); Escape still closes it. Not allowed in a wing. | none |
| `wing` | One declared wing (`id`, from `[[wings]]`), drawn beside the notch where the user placed it; its `children` are laid out as a `row`. Only as a direct child of the root `column`, each `id` at most once; anywhere else, or with an undeclared `id`, the tree is refused. No `button`, `text-input` or `terminal` inside. | none: a click opens the addon's page |

A shell draws the root `column` without its `wing` nodes as the page, under
the notch, and the wings the core places beside the notch. A tree whose root
`column` has no children other than wings means the addon has no page: the
shell gives it no tab, circle or entry in the module list, and it only shows
wings and transients (`ui.transient`).

Every visible string in the tree is either an addon string key or text the addon
produced at runtime (user content). Labels that are part of the addon's UI are
keys, so they are localizable.

### What it cannot express (proposed)

Each answer below is tied to capabilities, as the open question asks.

| Item | WASM addon | How |
|---|---|---|
| Direct access to system APIs | no | Only through capabilities. |
| Owning windows, popovers or sheets | no | The shell owns all windows. |
| Custom rendering outside the vocabulary | no | No drawing surface in the first spike. |
| Network access | only with `net.http` and its hosts | Capability. |
| File access | no | No capability in the initial catalog. None of the five addons needs it. |
| Drag and drop | no, for the first spike | Possible later as a capability. |
| Rich text, charts, a styled character grid | no, for the first spike | See gaps in section 9. |

### What native addons can do that WASM addons cannot

Native addons can call OS APIs directly, render with native views and their own
drawing, and run code at native speed. Under the decided contract, their UI is
the same widget tree as WASM addons; no native view is embedded in the shell.

### To validate by spike

- Whether the addon sends the whole tree each time or a diff, and the update rate
  the round trip supports.
- How keyboard focus moves into the panel for `text-input`, given the focus rules
  of a non-activating panel on macOS.
- Animation: none is proposed beyond what the shell does on its own.
- How events are queued and delivered, and on which thread they reach the addon.
- Image size and memory limits.

---

## 6. Import and confirmation flow

All of this section is **proposed**, except where marked decided.

### Steps

1. The user picks a package folder, or installs an addon from a source
   ([SOURCES.md](SOURCES.md)): the host downloads it, checks its hash and
   unpacks it before this flow starts, and the confirmation also shows the
   source it came from.
2. The host reads and validates the manifest. If it is invalid, the user sees a
   localized error and nothing is installed. No addon code is loaded at any point
   before the user confirms.
3. The host computes the badge for every OS (section 4).
4. The host shows the confirmation (decided: explicit, showing source and
   permissions).
5. On confirm, the host installs the package through the same loading path as
   bundled addons (decided), and stores the grants.

### What the confirmation shows

| Item | Source | Notes |
|---|---|---|
| Name, description | addon strings | Marked as declared by the author. |
| `id`, `version`, `tier` | manifest | |
| Authors, homepage | manifest | Marked unverified. |
| Source | observed by the host | The file location or the download address, as the host saw it. Never taken from the manifest. |
| Badges | host | One per OS, with reasons on demand. |
| Permissions | host strings, plus the optional addon `reason` below each | One list, required and optional together, all granted by confirming. Cancelling cancels the import. |
| Native warning | host string `import.warning.native` | Native addons only, see below. |

### Stronger warning for native addons

Decided: native addons get a stronger warning. Proposed form:

- The warning states that native code runs with the same rights as Pandore, and
  that the permissions listed are what the author declares, not a limit the host
  can enforce.
- It is shown above the permission list, not below it.
- Confirming needs one extra explicit action, for example ticking a box that
  repeats the warning, before the install button is enabled.
- All its text comes from host strings and is localizable.
- The native confirmation also shows the binaries shipped, the signature state
  as reported, the Hardened Runtime and App Sandbox flags, the download
  quarantine, and a notice when macOS may block the binary (DECISIONS.md
  "Native tier from Step 6").

### When an optional capability is not provided

- The addon is installed and enabled.
- Calls to it return "not provided"; the addon adapts.
- The badge says "partial" with the missing capability as reason.

---

## 7. Crash guard

Decided: a crash guard based on per-addon markers. Open: how it applies to each
tier. This section is **proposed**, with limits to validate by spike.

### States

| State | Set by | Meaning | Host string key |
|---|---|---|---|
| enabled | user | Loaded and running. | `addon.state.enabled` |
| disabled | user | Installed, not loaded. | `addon.state.disabled` |
| quarantined | crash guard | Not loaded because it failed. Only the user can enable it again, after a warning. | `addon.state.quarantined` |

The code tracks more states between these (discovered, validated, rejected,
awaiting confirmation, starting, running, failed); see
`crates/pandore-core/src/lifecycle.rs`.

### Markers

- Before the host calls into an addon for a phase that can take the app down
  (load, start, and each call into native code), the core writes a marker for
  that addon `id` to storage. It clears the marker when the phase ends.
- At launch, a marker still present means that addon was running when the app
  died. The host counts a failure for it and does not load it in this launch.

### WASM tier

- A trap inside a WASM module is caught by the host and does not end the app. It
  counts as a failure for that addon, and the host stops that addon instance.
- A module that does not return (a runaway loop) needs a limit enforced by the
  runtime. The mechanism depends on the runtime: to validate by spike.
- Markers still matter for WASM, for failures in the host or shell code that
  serves the addon.

### Native tier

- A native addon runs in its own process (decided). A crash, a hang, a protocol
  error or a start the OS refuses ends only that process and counts as a
  failure, like a WASM trap. Failure kinds: exited, signaled, unresponsive,
  protocol, OS refused, not started.
- The marker still covers the phases that run inside Pandore, such as the start
  of the process and the handshake.

### Quarantine

- After a number of failures within a time window, the addon is quarantined:
  3 failures in 10 minutes by default, as host settings (decided).
- The user sees a localized notice naming the addon, and can enable it again from
  the addon list, after a warning.
- Bundled addons are quarantined the same way (decided: no back door).
- An update clears the quarantine and the failure history: the new version
  starts fresh (DECISIONS.md, "Addon update").

---

## 8. Open questions left

None of these is decided. Where an answer is proposed, it waits for the owner.
Only the owner's validation moves an answer into DECISIONS.md.

### Manifest file format and package format

- Options: TOML, JSON, YAML, another format.
- Proposed: TOML. It allows comments, is easy to write by hand, and is common in
  the Rust tooling the project already depends on. Trade-offs: JSON is parsed
  everywhere and is simpler to generate from tools, but has no comments. YAML has
  known ambiguities in how values are typed.
- Package format (a directory, a zip archive, another archive): no proposal yet.
  It depends on the import flow and on signing.

### Capability granularity

- Options: coarse capabilities (one per domain); fine capabilities (one per
  operation); coarse names with scopes.
- Proposed: coarse names with scopes, split where the risk differs (for example
  `media.now-playing` and `media.control`). Trade-off: fewer prompts than fine
  capabilities, but the scope rules must be defined per capability.

### Optional capability degradation

- Options: the host hides the parts of the UI that depend on a missing capability;
  the addon is told and adapts; both.
- Proposed: the addon is told and adapts, and calls return "not provided"
  (section 3 and 6). Trade-off: simple for the host, but each addon must handle
  it, and a careless addon may show controls that do nothing.

### WASM runtime and interface description

Decided for now: wasmi with plain modules and a hand-written interface
(DECISIONS.md). Still open: the component model. Options include the existing Rust
runtimes, plain modules or the component model, and an interface description
language or a hand-written interface. Candidates, none adopted, each **to check
for MIT compatibility**:

| Candidate | Published license, unverified |
|---|---|
| wasmtime | Apache-2.0 with LLVM exception |
| wasmer | MIT |
| wasmi | MIT or Apache-2.0 |

### Native addon contract

Decided: one separate process per addon (DECISIONS.md "Native tier from Step
6"). The options considered were a C ABI loaded as a dynamic library, a separate
process with IPC, and a Swift module loaded by the macOS shell.

### Trust and signing for imported addons

- Options: no signing, the user decides from what the confirmation shows;
  signatures checked against keys the user accepts; OS code signing for native
  binaries.
- Proposed for the first spike only: no signing. The confirmation says the package
  is not signed. Trade-off: nothing proves where a package came from, which
  matters most for native addons. A real answer is needed before native addons
  can be imported (Step 6).

### Already open in DECISIONS.md and touched here

- Compatibility badges (decided since, DECISIONS.md "Addon specification"):
  proposed answers in section 3 (runtime and static
  table), section 4 (states, computation, where shown) and section 3 (version
  comparison through the API version).
- "Widget vocabulary for WASM addons": proposed answers in section 5.
- "Addon update": decided for addons installed from a source (grants, quarantine,
  replacing a running addon). Removal is decided.

---

## 9. Check against the reference addons

How each reference addon is expressed with this manifest, and the gaps found.

| Addon | Tier | Expressible | Gaps |
|---|---|---|---|
| notes | WASM | yes | No rich text. Plain multi-line text only. |
| metrics | WASM | yes | No chart node, only `meter`. A history graph needs a chart node or a drawing surface. Whether `system.metrics` is provided by the core or the shell is open. |
| music | WASM | yes | On macOS, `media.now-playing` and `media.control` may not be reachable with public APIs (unverified), so the badge would be "does not work" there. That is a platform gap, not a manifest gap. |
| terminal | native | yes | The manifest expresses it with `binaries[].entry = "pandore-process-1"`, and the `terminal` node draws it. As a WASM addon it would need a host-provided `process.pty` and `terminal_write` in the WASM imports. |
