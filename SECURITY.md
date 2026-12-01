# Security policy

## Supported versions

Pandore is not released yet. Only the latest commit of `main` is supported.

## Reporting a vulnerability

Do not open a public issue. Use
[GitHub private vulnerability reporting](https://github.com/D1OSCUR3S/Pandore/security/advisories/new).

Include the affected component (core, WASM tier, native tier, macOS shell),
steps to reproduce, and the impact.

## Scope

A native addon runs with the user's rights. It is not sandboxed
([docs/specs/ADDON-ABI.md](docs/specs/ADDON-ABI.md)). A native addon that
misuses those rights is not a Pandore vulnerability. A way to bypass the
install confirmation, the binary check, or the WASM capability checks is.
