# Step 5: open questions

> Working file of Step 5, kept as history. Decisions:
> [DECISIONS.md](../DECISIONS.md). Step status: [ROADMAP.md](../ROADMAP.md).
> Status, 2026-11-29: the validated answers are now recorded in DECISIONS.md.

Questions found while planning the macOS shell ([SHELL-PLAN.md](SHELL-PLAN.md)).
On 2026-11-26 the owner asked for the best option to be chosen, then
validated the plan with every "Proposed" answer below. They are used by the
Step 5 code. They are not in [../DECISIONS.md](../DECISIONS.md) yet: the
proposed edits are in [SHELL-FINDINGS.md](SHELL-FINDINGS.md). S10 was paused
during the work (findings, "Unreachable with documented APIs"), then accepted
by the owner on 2026-11-30.

## S1. Build entry point for the macOS shell

Open in DECISIONS.md "Build entry point for the shells".

- Options: (a) SwiftPM package plus a script that builds the core with cargo
  and assembles the `.app`; (b) an Xcode project with a build phase that runs
  cargo; (c) a Makefile over cargo and `xcodebuild`.
- Proposed: (a), `shells/macos/build.sh build|run|test`. Trade-off: the `.app`
  assembly is hand-written, but every file is reviewable text and the spike
  already used SwiftPM. (b) gives Xcode's bundle and signing for free, with a
  project file that is hard to review.

## S2. Bundle identifier

- Options: `io.github.d1oscur3s.pandore`; `org.pandore.Pandore` (matches the
  reference addon ids, assumes the domain); another domain the owner holds.
- Proposed: `io.github.d1oscur3s.pandore`. Also flag: the addon ids
  `org.pandore.*` assume the same domain.

## S3. Signing for local development

- Options: ad hoc; an Apple Development identity of the owner.
- Proposed: ad hoc. Trade-off: no account needed; the keychain may ask again
  after each rebuild.

## S4. Entitlements and sandbox

- Options: no sandbox, no entitlements; App Sandbox with network client and
  keychain entitlements.
- Proposed: none in Step 5. The sandbox needs its own check of keychain,
  file and network behaviour, and is a distribution question.

## S5. Deployment target

- Options: macOS 12 (first notch APIs); 13; 14 (Observation in SwiftUI).
- Proposed: 14. Trade-off: drops older Macs, keeps the model code short.

## S6. Keyboard focus for `text-input` in a non-activating panel

Open in DECISIONS.md "Widget vocabulary for WASM addons".

- Options: (a) the panel can become key only while expanded and the shown tree
  has a `text-input`; it becomes key on a click in a field or from the status
  item, and gives it up on collapse; (b) activate the app when a field is
  clicked; (c) a separate key window for text entry.
- Proposed: (a). The app is never activated for typing, so the previous app
  keeps the menu bar; when the panel closes, the key window goes back to that
  app. Escape blurs and closes. While the panel is key, leaving it with the
  pointer does not close it; a click elsewhere or Escape does. To verify by
  hand: the `.nonactivatingPanel` documentation page was not readable on
  2026-11-26 and is read again before coding.

## S7. What opens and closes the panel

- Options: hover only; click only; hover and click; plus the status item.
- Proposed: hover (0.1 s) and click on the notch, and the status item menu,
  which is also the way in for VoiceOver and keyboard users without a global
  shortcut. Close when the pointer is out for 0.3 s (not while key), on a click
  elsewhere, on Escape, on sleep, Space change, display change and session
  switch. Pointer position polled while open is the truth; the tracking area
  only triggers (Step 2 finding).

Changed by the owner on 2026-11-26 (findings, "Owner feedback"): the status
item is removed; the panel opens on hover or click only; circles around the
open panel replace the selector row of S14 and the menu.

## S17. Keyboard and VoiceOver access without a menu bar item

- Options: a global keyboard shortcut (needs the accessibility permission for
  a key monitor); an optional menu bar item in the settings; accept the gap.
- No proposal yet: the owner decides.

## S8. Whole tree or diff

Open in DECISIONS.md.

- Proposed for Step 5: whole tree, as decided for small trees, with SwiftUI
  identity by node `id`. A diff waits for an addon that needs it (terminal,
  logs), which is native tier work.

## S9. Keychain item layout for `storage.secret`

- Options: one generic password item per addon key, service
  `<bundle id>.addon.<addon id>`, account the key; one item per addon holding a
  JSON map.
- Proposed: one item per key. Trade-off: more items, but no read-modify-write
  race between two calls.

## S10. Metrics source

- Options: Mach host statistics (CPU ticks, VM statistics); `sysctl`; leave
  `system.metrics` unprovided.
- Proposed: Mach host statistics for `cpu` and `memory`, which the reference
  addon uses. `network` and `disk` return a service error in Step 5. Gap: the
  core provides `system.metrics` as a whole, with no way to say which kinds
  are available. To check first: that the Mach pages are Apple documentation
  (they returned 404 on 2026-11-26).

## S11. Full-screen rule

- Options: always hide in full screen; never hide; hide only on a display
  without a notch.
- Proposed: hide only on a display without a notch, using
  `currentSystemPresentationOptions` containing `.fullScreen`. On a notch
  display the band around the notch is outside the full-screen content.
  Whether the option is set for other apps' full screen is unverified.

## S12. Screen lock, screen saver, Mission Control

- No documented notification exists for any of them (NSWorkspace page,
  2026-11-26). Upstream used undocumented names and polling, which this
  project avoids.
- Proposed: no handling. The lock screen and the saver cover the panel; Mission
  Control is observed only. Recorded as unreachable with documented APIs.

## S13. Which addons are bundled

- Options: notes, metrics and AI chat; notes and metrics; none.
- Proposed: notes and metrics. AI chat talks to a placeholder host and needs a
  key; it is imported by hand for the manual checks. The probe stays a test
  fixture, imported only for the quarantine check.

## S14. Several running addons in one panel

- Options: one addon shown at a time with a selector row; all stacked; one
  addon per display.
- Proposed: one at a time with a selector row of buttons.

Replaced by the owner on 2026-11-26: circles around the open panel (see S7).

## S15. Host string parameters

- `UserMessage` has named parameters, some of which are host keys themselves.
- Proposed: translations contain `{name}`; the shell replaces it, and
  translates a parameter value that is a known host key.

## S16. Where the macOS provided set lives as data

- Options: reported at runtime only; also written in `data/platforms.toml`.
- Proposed: runtime only in Step 5. The `platforms.toml` macOS entry is
  proposed in the findings once the manual checks pass.
