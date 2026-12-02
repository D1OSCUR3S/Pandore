# Addon sources

How Pandore lists, installs and updates addons that are not bundled:
sources, the index format, the install pipeline, updates and what a shell
provides. Decided by the owner on 2026-12-01 ([../DECISIONS.md](../DECISIONS.md),
"Addon sources" and "Addon update").
Implemented in `crates/pandore-core/src/sources.rs` (format, checks,
unpacking) and `crates/pandore-core/src/shell/store.rs` (the engine side).

## 1. Sources

- A source is usually a GitHub repository that holds `index.json` at its
  root, with the packages hosted as GitHub Releases assets. The user types
  and sees it as `owner/repo`; the core fetches
  `https://raw.githubusercontent.com/<owner>/<repo>/HEAD/index.json` (`HEAD`
  is the default branch). `https://github.com/<owner>/<repo>` is accepted
  too. An index elsewhere is added by its `https` URL and shown as that URL
  without the scheme (`source_url` and `source_name` in `sources.rs`).
- Pandore ships one built-in source, the official source of the Pandore team
  (`OFFICIAL_SOURCE_URL` in `sources.rs`). Its addons are optional: listed in
  the store, never bundled, never installed by default.
- The user can add, remove, enable and disable sources, the official one
  included, and restore the official one after removing it. Adding a source
  asks for a confirmation that shows its name and says that the Pandore team
  does not review its addons. Third-party sources are the user's
  responsibility.
- "Official" is a label in the UI. The official source goes through the same
  checks as any other: hash, archive checks, manifest validation, the import
  confirmation and, for native addons, the stronger warning.
- The list is stored in `sources.json` in the data directory.

## 2. Network access

- The core fetches indexes when the user opens the store (`StoreOpen`),
  refreshes it (`StoreRefresh`), adds or enables a source, or restores the
  official one, and fetches a package on `StoreInstall` or `StoreUpdate`.
- Update checks (section 6), while the user keeps them on (the default):
  at launch and every 6 hours (`Settings::update_check`), the core fetches
  the enabled sources that installed addons came from. With no addon
  installed from a source, nothing is fetched at startup.
- There is no separate switch for network access: using the store means
  going online (owner, 2026-12-01). Disabling or removing every source stops
  all store traffic.
- The last index that validated is cached per source in
  `cache/sources/<source id>.json`. When a fetch fails, the cached index stays
  listed with the error.
- The download goes through the shell's `fetch_start` callback. It follows
  redirects to `https` addresses only (release assets redirect to another
  host). `net.http` for addons is unchanged and still refuses redirects.
- Caps: index 1 MiB, package 64 MiB downloaded, 256 MiB and 4096 entries
  unpacked.

## 3. Index format

JSON, UTF-8. Unknown fields are an error at every level, as in a manifest.

| Field | Required | Meaning |
|---|---|---|
| `index_version` | yes | Format version, a whole number. This host reads `1`. Any other value is reported as "format this Pandore cannot read", before the rest is read. |
| `addons` | yes | List of entries. Two entries with the same `id` reject the whole index. |

One entry:

| Field | Required | Meaning |
|---|---|---|
| `id` | yes | Addon id, same rules as the manifest `id`. |
| `version` | yes | Semantic version of the package. |
| `tier` | yes | `wasm` or `native`. |
| `api` | yes | Semver range of the host API, as in the manifest. |
| `capabilities.required`, `capabilities.optional` | no | Entries `{name, scope}`, as declared in the manifest, without `reason`. |
| `artifacts` | yes | At least one `{platform, url, sha256}`. `platform` is `any` for a WASM addon (and only then), or `<os>-<arch>` for a native one (`macos-arm64`, `linux-x86_64`, ...), each at most once. `url` is `https`. `sha256` is 64 lowercase hex digits. |
| `origin` | yes | The author's homepage or repository, `https`. Shown, never trusted. |
| `name` | no | Display name by locale, `{"en": "Apple Notes", "fr": "Notes Apple"}`: each text non-blank, at most 64 characters. The store shows the user's locale, then `en`, then any; the id when absent. |
| `description` | no | Description by locale, same form, at most 1000 characters each. |
| `icon` | no | The addon's SVG icon, inline, at most 64 KiB (the manifest icon limit). Shown as a template image, like an installed addon's. |
| `signature` | no | Reserved for a signature over the entry. Read and ignored today; nothing is verified (open question). |

One bad entry rejects the whole index: a source is fixed by its maintainer,
not read in part. Parsing never panics on bad input.

Example:

```json
{
  "index_version": 1,
  "addons": [
    {
      "id": "org.pandore.weather",
      "version": "0.1.0",
      "tier": "wasm",
      "api": ">=0.1.0, <0.2.0",
      "capabilities": {
        "required": [
          { "name": "net.http", "scope": ["api.open-meteo.com"] },
          { "name": "storage.kv" }
        ],
        "optional": []
      },
      "artifacts": [
        {
          "platform": "any",
          "url": "https://github.com/D1OSCUR3S/Pandore-Marketplace/releases/download/weather-0.1.0/weather-0.1.0.tar.gz",
          "sha256": "9f2c4b1e0a7d3c5e8b6f1a2d4c7e9b0a3f5d8c1e6b4a7d2f0c9e8b5a1d3f6c7e"
        }
      ],
      "origin": "https://github.com/D1OSCUR3S/Pandore-Marketplace",
      "signature": null
    }
  ]
}
```

The hash above is an example value, not the hash of a real file.

## 4. Package archive

- A package is a `.tar.gz` whose root holds `manifest.toml` and the files it
  names, the same layout as a package folder.
- Only regular files and directories are unpacked. A link, a device, an
  absolute path, a `..` segment or a file listed twice rejects the archive.
- An executable bit is kept (mode 755), every other mode becomes 644.

## 5. Install pipeline

1. `StoreInstall { source, id }`. Refused if the id is installed, from any
   source, a folder or the bundle: an install never replaces an addon (an
   update does, section 6). Refused if no artifact fits this OS and
   architecture.
2. The package is downloaded into memory.
3. Its SHA-256 is compared with the index. On a mismatch the install stops
   and nothing has been written.
4. The archive is unpacked into `staging/<id>-<n>`. On any error the folder
   is deleted.
5. The manifest is validated as for any import, then compared with the index
   entry: same `id`, `version`, `tier` and capability names. A difference
   stops the install and deletes the folder.
6. The package goes through the one import path, as a folder import does:
   the confirmation shows the download address as the source and the source
   it came from (`origin`), with the stronger warning for native addons.
   Nothing runs before the user confirms.
7. On confirm, the folder moves to `packages/<id>` and the install records
   its origin (`source_id`, `source_url`, `artifact_url`) in `state.json`. On
   cancel, the folder is deleted. Staging is emptied at every launch.
8. Uninstalling an addon installed from a source deletes `packages/<id>`
   too, in addition to what "Addon removal" deletes.

## 6. Updates

- Only an addon installed from a source is updated, and only from that same
  source while it is enabled. A bundled addon, a folder import or another
  source never updates it. Only a strictly higher version is an update.
- The store entry of that source shows the installed version and an
  "Update" action (`StoreEntry.update`). `update_asks` marks an update that
  asks for more.
- An update "asks for nothing new" when the new version keeps the tier and
  every capability with its scope, required and optional apart
  (`sources::permissions`).
- Two choices, in `sources.json`, sent with `StoreSetUpdates`:
  `check_updates` (on by default) for the checks of section 2, and
  `auto_update` (off by default). With `auto_update`, an update that asks for
  nothing new downloads and installs without asking. Any other update, and
  every update when `auto_update` is off, is announced once per version and
  run (`addon.notice.update-available`) and waits for `StoreUpdate`.
- `StoreUpdate { id }` downloads the package and checks it as an install
  does (steps 2 to 5 of section 5), then compares the downloaded manifest
  with the installed one:
  - nothing new asked: applied at once;
  - something new asked: the usual confirmation, with `update_from` set to
    the installed version. Confirming grants what the new version declares;
    cancelling deletes the download and keeps the installed version.
- Applying: the staged folder takes the place of `packages/<id>` (on a
  failure the installed version stays), the running instance stops,
  `state.json` records the new `artifact_url` and binary pin, grants stay
  (or become those just confirmed), the crash-guard quarantine and failure
  history are cleared, and the addon starts again if it was enabled.
  `storage.kv` data, settings and keychain items stay. The user is told
  (`addon.notice.updated`).
- Never a downgrade, and never across sources.

## 7. Same id in two sources

The store shows one line per source and id, each with its source. The user
chooses which to install. Once an id is installed, every line for it shows
where it came from and none can install over it.

## 8. Compatibility

Each line gets a badge per OS from the same computation as installed
addons, with the index's tier, `api`, capabilities and artifact platforms as
input. A line with no artifact for this machine is marked and cannot be
installed.

## 9. What a shell provides

- `fetch_start` in `PandoreCallbacks` (`pandore.h`): GET a URL as bytes,
  follow `https` redirects only, report with `pandore_fetch_chunk`, then
  `pandore_fetch_end(status)` or `pandore_fetch_error`, then
  `pandore_fetch_sink_free`. Null: the store works from its cache only.
- A store page that draws `ShellMessage::Store`, sends `StoreOpen` when it
  opens, and asks the user on `SourceConfirmation`. Sources are shown by
  `name` (`owner/repo`), never by `url`; the add field takes what the user
  types and the core reads it.
- On the store page, the "Update" action of an entry with `update`, and the
  two switches of `StoreView.check_updates` and `auto_update`.
- The confirmation shows `origin.source_name` when `origin` is set, and the
  installed version when `update_from` is set.

## 10. Open

- Signature verification, key management and where the official source's
  public key is pinned.
- macOS: Pandore writes downloaded files itself, so they carry no download
  quarantine attribute. What Gatekeeper, signing and notarization do with a
  native binary installed this way is unverified.
- A shell signal (badge, menu) for updates while the store page is closed.
