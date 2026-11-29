# First spike: manual checks

> Manual checklist of Step 2, filled by the owner. Decisions:
> [DECISIONS.md](../DECISIONS.md). Step status: [ROADMAP.md](../ROADMAP.md).

Checks for the owner to run on a real Mac. Every item is **unverified** until
its result is filled in. Findings: [first-spike-findings.md](first-spike-findings.md).

## Setup

1. In a terminal: `spikes/first-spike/run.sh`. It builds everything and starts
   the shell. Keep the terminal visible: the shell prints `[spike]` lines there.
2. Stop the shell with Ctrl-C when done.

Machine used for the checks (fill in): macOS version, chip, notch yes or no,
external displays.

| Field | Value |
|---|---|
| Machine | |
| macOS | |
| Notch | |
| External display | |

## Checks

| # | How to trigger | Expected | Result |
|---|---|---|---|
| 1 | Start the shell. Look at the notch. | A black shape exactly covering the notch, same width and height, no visible border or shadow. On a black menu bar it is invisible: that is expected. | |
| 2 | Start the shell while another app is frontmost. | The other app stays frontmost: its name stays in the menu bar. No Dock icon appears for the shell. | |
| 3 | Move the pointer onto the notch. | The panel grows downward to about 300 x 132 points, centred, and shows "Counter", "0" and an "Add one" button. | **Fails sometimes** (owner, 2026-11-25): sometimes it works, sometimes the panel opens and closes in a loop. |
| 4 | Move the pointer out of the expanded panel. | The panel shrinks back to the notch size. Note any flicker or jump during the resize. | **Fails sometimes** (owner, 2026-11-25): the panel can stay open. |
| 5 | Move the pointer quickly across the notch, several times. | Note whether the panel sometimes misses the hover or stays open. | Not reported separately. See 3 and 4. |
| 6 | Expand, then click "Add one" once. | The number goes from 0 to 1 on the first click. The frontmost app does not change. The terminal prints `[spike] event to new tree on screen model: ... ms`. | |
| 7 | Click "Add one" ten times quickly. | The number increases by exactly ten, with no lag you notice. | |
| 8 | Collapsed and expanded: click the menu bar items left and right of the panel. | They work normally. The panel only takes clicks on its own shape. | |
| 9 | Change the display resolution (System Settings, Displays). | The terminal prints `[spike] screen parameters changed` and a new frame. The panel sits on the notch again. | |
| 10 | Connect an external display, then disconnect it. | The panel stays on the built-in screen (the one with the notch) and keeps the right size. | Not tested (owner, 2026-11-25). |
| 11 | With an external display attached, close the lid (clamshell). | Note where the panel goes. Expected: on the external display, as a 180-point-wide fallback shape at the top centre. | Not tested (owner, 2026-11-25). |
| 12 | Make the external display the main display, lid open. | Note where the panel goes. Expected: still on the built-in screen, because it has the notch. | Not tested (owner, 2026-11-25). |
| 13 | Put an app in full screen (green button) on the screen with the notch. | Note whether the panel shows above the full-screen app, and whether it looks right or covers anything. | **Issue** (owner, 2026-11-25): when switching between full-screen apps and the desktop with the trackpad swipe, the black shape stays on the desktop. Not seen with Control + arrow. |
| 14 | Switch Spaces (Control + arrow). | The panel stays on the notch in every Space. | Pass with Control + arrow: no black shape left behind (owner, 2026-11-25). Trackpad swipe: see 13. |
| 15 | Open Mission Control. | Note what the panel does. Out of scope, observation only. | |
| 16 | Use Cmd-Tab and Cmd-` (window cycling). | The shell never appears in the app switcher or in window cycling. | Cmd-Tab: pass (owner, 2026-11-25). Cmd-`: not reported. |
| 17 | With VoiceOver on, move to the panel. | VoiceOver reads "Pandore spike notch panel". | |
| 18 | Press Ctrl-C in the terminal. | The shell quits, the panel disappears. | Pass (owner, 2026-11-25). |

Items 1, 2, 6 to 9, 15 and 17 have no reported result yet.

## Retest after the hover fix

The hover logic changed after the first run (see the findings). Run again with
`spikes/first-spike/run.sh`.

| # | How to trigger | Expected | Result |
|---|---|---|---|
| 3b | Move the pointer onto the notch, ten times, slowly and quickly. | Opens every time, never loops open and closed. | Pass: "hover works now" (owner, 2026-11-25). |
| 4b | Leave the expanded panel in every direction, including along the top edge. | Closes within about 0.2 s every time, never stays open. | Pass, same report (owner, 2026-11-25). |
| 5b | Rest the pointer at the very top of the screen, on the notch. | Stays open, no loop. | Pass, same report (owner, 2026-11-25). |
