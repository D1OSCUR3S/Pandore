# Step 6: open questions

> Working file of Step 6, kept as history. Decisions:
> [DECISIONS.md](../DECISIONS.md). Step status: [ROADMAP.md](../ROADMAP.md).
> Status, 2026-11-29: the validated answers are now recorded in DECISIONS.md.

Questions that DECISIONS.md, the spec and the validated findings do not
settle, found while planning the native tier ([NATIVE-PLAN.md](NATIVE-PLAN.md)).
"Proposed" is the plan's default.

## Owner answers (2026-11-26)

The owner validated every "Proposed" answer below, N1 to N16. The code
follows them. They are not in DECISIONS.md yet: the edits are proposed in
NATIVE-FINDINGS.md.

## N1. OS sandbox for native addons

- Options: (a) not required, shown when present; (b) required for every
  native addon; (c) required unless the user ticks an extra box.
- Proposed: (a). (b) rules out the terminal (a sandboxed shell inherits the
  sandbox) and depends on N-T11, which is unverified.

## N2. Meaning of `binaries[].entry`

- Options: the contract name (`"pandore-process-1"`); a symbol name (for an
  in-process library); unused, always the same value.
- Proposed: the contract name, so a later contract needs no new
  `manifest_version`.

## N3. Isolation model (gates Phase C)

- Options: A in-process library; B helper process (B1 pipes, B2 Unix
  socket, B3 XPC); C hybrid; D B plus the App Sandbox entitlement.
- Proposed: B1, with D's state shown. A stops at library validation for
  third-party code under the Hardened Runtime (Apple documentation), and
  turning that off is a weakening this step does not allow. Plan section 1.

## N4. Capabilities a native addon takes from the OS

`process.pty`, `media.now-playing`, `media.control`: the host provides
nothing, but the badge needs them in P(os).

- Options: (a) a catalog provider `"os"`: provided for a native addon on any
  OS where it ships a binary, never for WASM, and shown in the confirmation
  as "Pandore cannot limit this"; (b) each shell reports them as provided when
  a native runtime exists; (c) native addons do not declare them.
- Proposed: (a). (c) hides a risk from the user, which goes against the
  confirmation's purpose.

## N5. Deadlines and limits for native addons

- Proposed host settings, guesses to measure: handshake 5 s, event `done`
  5 s, stop 2 s, frame 512 KiB, memory 512 MiB if `setrlimit` holds.

## N6. A styled character grid node

- Options: none in Step 6 (a line terminal); a `grid` node now (spec change);
  a shared surface for native addons.
- Proposed: none in Step 6. A grid is a spec section 5 change for the owner.

## N7. Integrity pin of the binary

- Options: SHA-256 by the shell (CryptoKit); the code directory hash of the
  signature (signed binaries only); a Rust hashing crate in the core; none.
- Proposed: SHA-256 by the shell. No new Rust dependency. Each later shell
  needs its own hashing.

## N8. Removal and update for native addons

Open in DECISIONS.md.

- Options: (a) keep "already installed" and no removal UI in Step 6; (b)
  removal: stop, forget grants and hash, leave the folder; (c) update: a new
  import of the same id replaces it after a full confirmation, the native
  warning shown again, the crash-guard quarantine cleared or not.
- Proposed: (a) for Step 6. (b) and (c) need the owner's answer for both
  tiers.
- Owner's answer, 2026-11-28, removal only, both tiers: "Uninstall" for
  imported addons stops it, forgets grants, hash and history, deletes its kv
  data, and the shell deletes its keychain items. The folder it was imported
  from is never touched. Bundled addons can only be disabled. Update stays (a).

## N9. Environment of the child process

- Options: inherit Pandore's environment; clear it and pass an allow list
  (`HOME`, `PATH`, `LANG`, `TMPDIR`, `USER`, `SHELL`); clear it entirely.
- Proposed: the allow list. It stops `DYLD_*` and other variables from
  passing through. The terminal sets `TERM` itself.

## N10. Signing policy

- Options: S-a show only; S-b valid signature required; S-c Developer ID and
  notarization.
- Proposed: S-a, and refuse a signature that is present but invalid.

## N11. Package format

Open in the spec, section 8.

- Options: a folder (as today); a zip archive that Pandore extracts; an
  installer package.
- Proposed: a folder for Step 6. The browser check downloads a zip and the
  user extracts it. Whether Archive Utility keeps the download quarantine on
  each extracted file is unverified (manual check).

## N12. Music through Apple Events

- Options: `NSAppleScript` or ScriptingBridge to Music.app and other
  scriptable players (documented, needs Automation consent); no music addon.
- Proposed: try it. Unverified: the prompt for a helper with no `Info.plist`,
  and which app it names.

## N13. `libc` or hand-written declarations

- Options: `libc` 0.2.191 pinned; `extern "C"` declarations written here.
- Proposed: `libc`, if the owner validates it (license read, plan section 12).

## N14. Identifiers (gates Phase C for the reference addons)

- Proposed: `org.pandore.terminal`, `org.pandore.music`, following the
  existing reference ids. SHELL-FINDINGS S2 already flagged that `org.pandore`
  assumes a domain. No signing identity is used: ad hoc only.

## N15. Bundled native addons

- Options: not bundled in Step 6; bundled and confirmed at first enable.
- Proposed: not bundled, so the import confirmation is what gets tested.
- Decided by the owner on 2026-11-30: music is bundled and confirmed at first
  enable (DECISIONS.md).

## N16. Children of the addon after a kill

A native addon may start processes (the terminal starts a shell).

- Options: kill only the addon; start the addon in its own process group and
  kill the group; leave it to the addon.
- Proposed: own process group, killed together. A hostile addon can still
  leave it, so this is not a guarantee.
