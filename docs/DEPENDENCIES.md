# Dependencies

Every third-party package Pandore uses, with its license. The rules are in
[DECISIONS.md](DECISIONS.md), "Dependency licenses": accepted licenses only,
every version pinned exactly, every package in both lock files checked, not
only the ones that are built.

Generated on 2026-11-30 from `cargo metadata --format-version 1 --offline`,
run from the repository root and from `addons/`. Run it again after any change
to a `Cargo.lock` and update this file in the same change.

## Direct dependencies

Pinned in the root `Cargo.toml` (`[workspace.dependencies]`) and, for
`serde` and `serde_json`, in `addons/Cargo.toml` with the same versions.

| Crate | Version | License | Used by | Why not std |
|---|---|---|---|---|
| serde | 1.0.229 | MIT OR Apache-2.0 | core, wasm, ffi, addons | No serialization framework in std |
| serde_json | 1.0.154 | MIT OR Apache-2.0 | core, wasm, ffi, native, addons | No JSON in std |
| toml | 1.2.3 | MIT OR Apache-2.0 | core | Manifests, locale files and catalog data are TOML (decided) |
| semver | 1.0.28 | MIT OR Apache-2.0 | core, native | Version ordering and `api` ranges |
| wasmi | 2.0.3, features `std`, `validate`, `auto-dispatch`, defaults off | MIT/Apache-2.0 | wasm | WASM interpreter (decided) |
| wat | 1.263.0 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | wasm and testshell, tests only | Test addons written as WASM text |
| libc | 0.2.191 | MIT OR Apache-2.0 | native tier only, `cfg(unix)` | Process groups, signals, `setrlimit`, pseudo-terminals |

The `wasmi`, `wasmi_core`, `wasmi_ir` and `wasmi_collections` crates ship no
license file. Their license field says `MIT/Apache-2.0`, and the
`LICENSE-MIT` and `LICENSE-APACHE` files were read in the wasmi source
repository at tag `v2.0.3` on 2026-11-25.

## Transitive packages, root `Cargo.lock`

| Package | Version | License |
|---|---|---|
| bitflags | 2.13.2 | MIT OR Apache-2.0 |
| bumpalo | 3.20.4 | MIT OR Apache-2.0 |
| equivalent | 1.0.3 | Apache-2.0 OR MIT |
| foldhash | 0.1.5 | Zlib |
| hashbrown | 0.15.5, 0.17.2 | MIT OR Apache-2.0 |
| indexmap | 2.14.2 | Apache-2.0 OR MIT |
| itoa | 1.0.19 | MIT OR Apache-2.0 |
| leb128fmt | 0.1.0 | MIT OR Apache-2.0 |
| libm | 0.2.16 | MIT |
| memchr | 2.8.3 | Unlicense OR MIT |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 |
| quote | 1.0.47 | MIT OR Apache-2.0 |
| serde_core, serde_derive | 1.0.229 | MIT OR Apache-2.0 |
| serde_spanned | 1.1.3 | MIT OR Apache-2.0 |
| spin | 0.9.9 | MIT |
| string-interner | 0.19.0 | MIT/Apache-2.0 |
| syn | 3.0.10 | MIT OR Apache-2.0 |
| toml_datetime | 1.1.3 | MIT OR Apache-2.0 |
| toml_parser | 1.1.7 | MIT OR Apache-2.0 |
| toml_writer | 1.2.0 | MIT OR Apache-2.0 |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| unicode-width | 0.2.3 | MIT OR Apache-2.0 |
| wasm-encoder | 0.263.0 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| wasmi_collections, wasmi_core, wasmi_ir | 2.0.3 | MIT/Apache-2.0 |
| wasmparser | 0.228.0, 0.263.0 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| wast | 263.0.0 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| winnow | 1.0.5 | MIT |
| zmij | 1.0.23 | MIT |

## Transitive packages, `addons/Cargo.lock`

itoa, memchr, proc-macro2, quote, serde_core, serde_derive, syn,
unicode-ident and zmij, at the same versions and licenses as above.

## Not Rust

- The macOS shell uses Apple frameworks and one Swift package, validated by
  the owner on 2026-11-30, pinned in `shells/macos/Package.resolved`:

| Package | Version | License | Linked on macOS | Why |
|---|---|---|---|---|
| SwiftTerm | 1.99.3 | MIT | yes | Draws the `terminal` node |
| swift-png | 4.5.2 | Apache-2.0 | no (SwiftTerm, other platforms only) | Resolved with SwiftTerm |
| h | 1.0.1 | Apache-2.0 | no (swift-png) | Resolved with SwiftTerm |
| swift-argument-parser | 1.8.2 | Apache-2.0 | no (a SwiftTerm tool) | Resolved with SwiftTerm |

- How Swift dependencies, and the dependencies of the Linux and Windows
  shells, are checked is open (DECISIONS.md, "Dependency licenses:
  enforcement").
