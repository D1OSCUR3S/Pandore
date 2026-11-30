# Step 5: manual checks on a real Mac

> Manual checklist of Step 5, filled by the owner. Decisions:
> [DECISIONS.md](../DECISIONS.md). Step status: [ROADMAP.md](../ROADMAP.md).

Checks for the owner. Every item is **unverified** until its result is filled
in. Plan: [SHELL-PLAN.md](SHELL-PLAN.md). Findings: [SHELL-FINDINGS.md](SHELL-FINDINGS.md).

Items marked "seen by the agent" were observed once on 2026-11-26 on the
machine below, through screenshots and accessibility clicks, not with a person
at the screen. They still need the owner's result.

## Setup

1. From the repository root: `shells/macos/build.sh run`. It builds everything,
   assembles `shells/macos/build/Pandore.app` and runs it in the terminal. Lines
   starting with `[pandore]` are the shell's log; `pandore-core:` lines are the
   core's.
2. To start from a clean state, quit Pandore and delete
   `~/Library/Application Support/io.github.d1oscur3s.pandore`.
3. For the AI chat and quarantine checks, the packages are assembled by the
   test shell: run `cargo test -p pandore-testshell` once, then import a
   package folder (see item 37).
4. Quit with Ctrl-C in the terminal or "Quit Pandore" in the settings window
   (top left circle of the open panel).

| Field | Value |
|---|---|
| Machine | |
| macOS | |
| Notch | |
| External display | |
| System language | |

## Checks

| # | Setup | Steps | Expected | Result |
|---|---|---|---|---|
| 1 | Notch Mac, no external display | Start Pandore. Look at the notch. | A black shape exactly over the notch, no border, no shadow. Seen by the agent: window 179 x 32 at x 645, layer 25, on screen. | |
| 2 | Another app frontmost | Start Pandore. | The other app stays frontmost, its name stays in the menu bar. No Dock icon, no Pandore item in the menu bar. | |
| 3 | | Open the panel (hover the notch), then leave it. | Opening is the closing animation played backwards: the black shape grows evenly from the notch, not from one side, and uncovers the content without it moving. With little content, there is as much black under the third left circle as above the first one. Two circles on its left (settings, modules), from the top of the screen; no other circle while none is assigned. Seen by the agent, apart from the animation. | |
| 4 | First launch | Click the top left circle (gear). | "Pandore Settings" with a sidebar, Notch and Addons. Notch: a small picture of the open panel, the two fixed circles at the top left and seven empty circles (dashed, with a plus in the system accent colour); a click on one lists None and the addons. Addons: Metrics and Notes "Not installed" with three badges each (Notes macOS "Works", Metrics macOS "Partial", Linux and Windows "Unknown"), then Import Addon… and Quit Pandore. Seen by the agent, apart from the circle click and the first launch state. | |
| 5 | | Click the Metrics macOS badge. | A popover: "Optional features not available: power.battery". | |
| 6 | | In the settings, click Enable on Notes. | A window "Install Notes?" with the description marked "Declared by the author", id, version, kind, source, badges, required permissions (store its own data, keyboard input), optional permission (clipboard, off), the unsigned notice at the bottom. Seen by the agent, top part. | |
| 7 | | Turn the clipboard toggle on, click Install. | The window closes, Notes reads "Enabled" in the list. Seen by the agent (toggle left off). | |
| 8 | Notes enabled | Move the pointer onto the notch, slowly, then quickly, ten times. | The panel opens after a short delay (0.1 s) every time, never loops open and closed. | |
| 9 | Panel open | Leave the panel in every direction, including along the top edge. | It closes about 0.3 s after the pointer leaves, every time. | |
| 10 | | Rest the pointer at the very top of the screen on the notch. | The panel stays open, no loop. | |
| 11 | | Move the pointer quickly across the notch without stopping. | The panel does not open. | |
| 12 | Panel closed, another app frontmost | Click the notch shape once. | The panel opens. The other app stays frontmost. | |
| 12b | Notes, panel open | Look at the top band. | "Notes" left of the camera housing, "New" right of it, nothing hidden by the camera; the note list starts right under the band. Seen by the agent. | |
| 12c | AI chat or metrics running | Open them. | AI chat: its title on the left of the camera housing and "Forget key" on the right, cut with an ellipsis if too long. Metrics: the chip on the left and the memory stick on the right, filled green, orange or red with the load. | |
| 13 | Panel open | Click "New" once. | A note "Untitled" and a text area appear on the first click; the panel grows to fit them, no more. Seen by the agent (click through accessibility): height 112 then 216, before the minimum was raised to 152. | |
| 14 | | Click in the text area and type two lines. | Text appears as typed; the note's button shows the first line. The menu bar still shows the other app's name. Agent: text set through accessibility updated the note title; real typing not tried. | |
| 15 | Typing in the panel | Move the pointer out of the panel. | The panel stays open while it has the keyboard. | |
| 15b | Typing in a note | Click Delete. | The note goes away and the panel shrinks; Notes never disappears, not even for a moment. Agent: no flash with an accessibility click, but that click does not give the panel the keyboard. | |
| 15c | Notes with many lines of text | Type until the text is long. | The panel grows with the text up to its maximum, then the content scrolls. | |
| 15d | Panel open | Click the middle left circle, then a module in the list. | The list of running modules replaces the content; picking one shows it. Seen by the agent. | |
| 15e | Settings: Notes on "Right, top" and "Below, left" | Open the panel. | One "N" circle at the top right and one centred below; empty slots draw nothing; a click on a circle shows Notes. Seen by the agent, apart from the click. | |
| 15f | | Quit and start Pandore again. | The circle assignments are kept. | |
| 16 | | Press Escape. | The panel closes; typing goes back to the app that was frontmost. | |
| 17 | Panel open, another app frontmost | Click inside the other app. | The panel closes. | |
| 18 | Notes with a note, clipboard granted | Press "Copy". | The note's text is on the clipboard (paste it in TextEdit). | |
| 19 | | Quit and start Pandore again. | Notes starts by itself with its notes. Seen by the agent: "notes=running" after relaunch. | |
| 20 | Full Keyboard Access on | Try to open the panel without the pointer. | Known gap: there is no way since the menu bar item was removed (findings, S17). Note it. | |
| 21 | VoiceOver on, panel opened with the pointer | Move through the panel. | VoiceOver reads "Pandore notch panel", the circles by name (Settings, Addons, module names), then each control by its label. | |
| 22 | VoiceOver on | Open the Addons window, move through a row. | Each badge reads "<OS>: <state>", with the reasons as a hint when there are any. | |
| 23 | Reduce motion on (Accessibility, Display) | Open and close the panel. | No growing animation: the panel appears and disappears at once. | |
| 24 | External display connected | Look at both screens. | The panel stays on the notch screen with the same size. | |
| 25 | External display, made the main display in Displays settings | Look at both screens. | The panel stays on the notch screen. | |
| 26 | Lid closed with external display (clamshell) | Look at the external display. | A 180-point-wide shape at the top centre of the external display, menu bar height. | |
| 27 | | Unplug the external display, then plug it back. | The panel moves back to the notch screen without a restart. | |
| 28 | | Change the resolution of the notch display (Displays, scaled). | The panel sits on the notch again at the new size. | |
| 29 | | Switch Spaces with Control + arrow, then with a three or four finger swipe, several times. | The shape stays on the notch in every Space and is never left behind on the desktop during a swipe (the Step 2 issue). The panel closes on a Space change. | |
| 30 | | Put an app in full screen (green button) on the notch display. | The shape stays at the notch, over the black band, and covers no app content. | |
| 31 | Clamshell or external display only | Put an app in full screen on the external display. | The shape is hidden while the full-screen app is frontmost, back when leaving full screen. | |
| 32 | | Open Mission Control. | Observation only: note what the shape does. | |
| 33 | | Sleep the Mac (Apple menu, Sleep), then wake it. | The panel is closed after wake and back on the notch. | |
| 34 | | Lock the screen (Control + Command + Q), then unlock. | The shape is not shown over the lock screen. After unlock it is on the notch. No signal exists for this (findings). | |
| 35 | Two user accounts | Switch user with fast user switching, then come back. | The panel is gone while the other user is active, back on return. | |
| 36 | | Turn on "Automatically hide and show the menu bar". | Notch display: shape unchanged. External display (if any): shape still the menu bar height. | |
| 37 | | Settings, Import Addon…, pick the `ai-chat` package assembled by the test shell (under the system temporary folder, `pandore-testshell/<pid>-pkg-ai-chat-<n>/ai-chat`). | The confirmation lists the network permission with scope `api.example.org`, the keychain permission with its reason, and the clipboard toggle. | |
| 38 | AI chat installed | Enter any key in the secure field and submit. | The key is hidden as dots. A keychain item appears in Keychain Access under `io.github.d1oscur3s.pandore.addon.org.pandore.ai-chat`. Note any keychain prompt. | |
| 39 | | Send a message. | A network error appears in the chat (the host is a placeholder). Pandore keeps running. | |
| 40 | | Import a folder that is not an addon. | An alert "This addon cannot be imported." with the reasons. | |
| 41 | | Import Notes a second time. | An alert saying it is already installed. | |
| 42 | System language French | Start Pandore, open every window. | Every visible text is French; no key such as `shell.menu.quit` is shown. | |
| 43 | | Press Ctrl-C in the terminal. | `[pandore] core stopped`, then the app quits. Seen by the agent. | |
| 44 | Settings window open | Look at the sidebar and the Addons page. | The sidebar lists Notch, Addons, then "Bundled" and, when one exists, "Imported" with one row per addon and a coloured dot. The Addons page has the same two groups; each row shows a coloured state pill (green enabled, yellow starting, orange awaiting confirmation, red failed, rejected or quarantined, grey otherwise) and the state text. | |
| 45 | | Click an addon row. | Its page: icon, name, version, kind, state pill and Enable or Disable; Settings when the addon declares some (Metrics: a refresh slider and a switch for the rings beside the notch); a smaller picture of the notch where a click on a circle puts the addon in it (accent fill) or takes it out, usable only while enabled; compatibility badges in colour; identifier, source, Show in Finder, and Uninstall… for an imported addon only. | |
| 47 | Metrics running | On its page, turn off the rings, then set the refresh to 5. | The rings beside the notch disappear; the gauges update about every 5 seconds. After a restart of Pandore both values are kept. | |
| 48 | | Import an addon. | The confirmation shows one "Permissions, granted on install" list, with no toggles. | |
| 49 | Two modules running | Notch page: show Metrics on opening, keep the last one for 10 s. Open the panel, switch to Notes, close it, reopen at once, then close it and wait 15 s before reopening. | The first reopen shows Notes, the second shows Metrics. After a restart of Pandore both choices are kept. | |
| 46 | | Uninstall an imported addon from its page. | The page goes back to the Addons page; the addon leaves the sidebar. | |

Items 1, 3, 4, 6, 7, 13, 15d, 15e, 19 and 43 were seen by the agent (items 6
and 7 through the old menu); every other item has no result.
