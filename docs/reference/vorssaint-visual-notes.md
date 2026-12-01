# How the vorssaint-utils notch and settings look

Visual notes. Observed for understanding only. No upstream code is reused.
Upstream: https://github.com/vorssaint/vorssaint-utils (GPL-3.0-or-later)

These notes describe, in our own words, what the upstream notch looks like,
how it moves, and what its settings window looks like. They were written under
the exception of 2026-11-29, extended on 2026-11-30 and 2026-12-01, in
[../DECISIONS.md](../DECISIONS.md): observation of the visual result only. They
contain no code, no file paths, no quotes and no upstream strings. Every
measurement is approximate, taken by eye from screenshots, not from code. They
decide nothing for Pandore.

## How this was observed

- Machine: MacBook with a notch, built-in display only (2560 x 1664 Retina,
  1470 x 956 points), macOS 27.0, dark appearance, on 2026-11-29.
- The installed upstream app was launched and left running. A small helper
  written for this session moved the pointer and sent clicks. The screen was
  captured with the system `screencapture` tool, as still images and as short
  videos (60 frames per second, cut to 30 for review).
- The app bundle was not opened, and no source file, README or asset was read.
  Only what was on screen was used.
- Measurements are in points, read from 2x screenshots and divided by two. Treat
  them as plus or minus 2 to 4 points.
- The app was in full-screen mode for the frontmost window, so the menu bar
  strip was black most of the time. Black on black hid some edges; this is
  called out below where it matters.

## Collapsed

- The black shape covers the camera housing and extends sideways into the menu
  bar, like wings. With live content, it shows one small item in each wing: on
  the left a small colored glyph about 30 points left of the housing edge, on the
  right a short bold value (a percentage) about 20 points right of the housing
  edge. When music was the selected source, the left item was a small rounded
  album cover (about 22 points, corners about 5 points) and the right item a
  small animated white waveform.
- The wings are as tall as the menu bar (about 33 points on this machine), so
  the shape reads as the hardware notch made wider.
- Wing items use an accent color (orange for the agent source) or white. They
  are vertically centred in the menu bar height.
- The outer ends of the wings and the bottom corners could not be measured: the
  menu bar was black too.

## First hover, tab strip

The first time the pointer rested on the notch, the shape grew a small panel
under the menu bar line instead of the full page:

- About 310 points wide, centred on the notch, reaching about 88 points from the
  top of the screen (about 55 under the menu bar line).
- Bottom corners strongly rounded, about 20 points.
- Inside, two pill buttons side by side, each about 140 by 32 points, corners
  about 8 points, about 6 points apart, with about 10 points of black around
  them. The selected pill is white with black text, the other is dark gray with
  white text. Each has a small symbol before a short label.
- Clicking a pill changed which source fills the collapsed wings; it did not
  open a larger page.
- Later hovers opened the full page directly (next section). The reason for the
  difference was not established; it may depend on whether the selected source
  has something to show.

## Expanded

Opened by a click on the notch, and later by hover.

- One black shape, flush with the top of the screen, centred on the notch. About
  572 points wide. Its height follows the content: about 160 points for the
  agents page, about 186 points for the music page.
- The top of the shape merges with the menu bar line and the housing. No seam,
  no shadow, no border is visible. Whether the top corners flare outward could
  not be seen, because the menu bar was black.
- Bottom corners: a large radius, about 30 points, clearly larger than the
  collapsed one.
- Inner padding: about 14 to 16 points on the sides and bottom.
- Content sits on solid black, or on cards slightly lighter than the panel (very
  dark gray, around 8 percent white), with corners about 18 points and about 10
  points between cards.
- Circles around the shape: three on each side and a row under it.
  - Diameter about 43 points, solid black, thin light ring only on the selected
    one.
  - About 12 points between a circle and the shape, and about 11 points between
    two circles in a column. The top circles overlap the menu bar line.
  - The row under the shape is centred, about 12 points below its bottom edge.
  - Symbols inside are white, medium weight, about 18 points.
- Music page: square cover about 56 points with corners about 8 points at top
  left; bold title (about 15 points) and a gray subtitle beside it; a thin white
  capsule progress bar with small elapsed and remaining times at each end; a row
  of large white transport symbols (about 26 points) centred under it; an output
  device symbol on the right.
- Agents page: two cards side by side, each with a header line, a bold label
  with a value in the accent color on the right, and a thick capsule bar in the
  accent color. Secondary text is gray.
- Typography is the system font: bold or semibold for titles and values,
  regular gray for secondary text. Digits that change look monospaced.
- Separators: none. Grouping comes from cards and spacing only.

## Animation

Observed frame by frame at 30 frames per second.

- Open on hover: after the pointer arrives, about 0.1 second passes, then the
  shape grows out from under the notch. Width comes first: within one or two
  frames the shape is almost full width but thin, then it grows downward. It
  settles in about 0.3 second. The motion decelerates smoothly; no overshoot was
  visible at 30 frames per second, so if there is a spring it is well damped.
- Open on click to the full page: the small panel shrinks back into a black
  blob for one or two frames, then the large shape grows to full size. The
  content fades in with a short blur that clears as the shape settles. The
  circles appear last, fading in once the shape has almost reached its size.
  About 0.4 to 0.5 second in all.
- While opening, the wing items dim and the shape leaves them in place.
- Close: content disappears first (in one or two frames), then the shape
  shrinks toward the notch on both axes while the circles fade and drift
  slightly inward. About 0.2 to 0.3 second, faster than opening. The wing items
  then fade back in.
- Close on leave: when opened by hover, the panel waited about 0.2 second after
  the pointer left, then closed. When opened by a click, it stayed open after
  the pointer left and closed on a click outside.

## Settings window

Observed on 2026-11-30, opened from the gear circle of the open panel. Two
pages were looked at: the page about the notch and a general page.

- A large standard window, about 1290 by 820 points on this screen, with a
  unified title bar: traffic lights, a sidebar toggle and back and forward
  arrows grouped in one rounded capsule, then the window title in bold.
- Left: a sidebar about 185 points wide, a little darker than the content.
  At its top, a rounded search field. Below, items grouped under small gray
  section headers that can fold. Each item is a small symbol in the accent
  color followed by a label. The selected item is a filled rounded rectangle
  in the accent color, about 8 point corners, with white text and symbol.
- Accent color: a warm coral red, used for the selected item, switches that
  are on, the selected segment and selected choice cards. (Pandore must not
  reuse it as its own identity.)
- Content: a large bold page title, then content in rounded cards (about 12
  point corners) slightly lighter than the window background, about 20
  points apart, on a column about 720 points wide when the page is short, or
  the full width for the notch page.
- A row in a card: a small rounded square tile (about 24 points) holding a
  symbol in the accent color on a dark tint, then a title in regular weight
  with a smaller gray description under it, and the control at the right end
  (switch, pop-up, or a gray rounded button). Thin separators between rows,
  inset to start after the tile.
- Card headers: a bold label at the top left of the card.
- Choice cards: three side by side, each a picture or symbol above a label;
  the selected one has an accent outline and accent label on a dark tinted
  fill.
- The notch page: a title with a one line description and a master switch at
  the right; a segmented control under it, the selected segment filled with
  the accent color; then a large dark card holding a live miniature of the
  open panel with its circles around it. An empty slot is a dashed circle
  with a plus in the accent color. A short gray hint line under the card says
  the circles can be clicked, dragged and added. Further down, a card of size
  choices and sliders with tick marks.

## Volume and brightness HUD

Observed on 2026-12-01, same machine, macOS 27.0.1. A helper written for this
session sent the volume up and down keys and the brightness up and down keys
as system media key events, and the screen was captured 0.4 seconds after each
press. The same presses were then repeated with the upstream app quit, as a
control.

- With the app quit, macOS shows its own popup for both keys: a rounded dark
  card just under the menu bar, left of center, with the output device or
  display name and a slider.
- With the app running, that system popup does not appear, for volume or for
  brightness. The volume still changes (read back from the system, then put
  back). The brightness value shown by the app moves with the keys; the panel
  brightness itself was not measured.
- In its place, the closed notch widens sideways and stays at its closed
  height, about 16 points of content in the black strip. The left wing holds
  an icon and a percentage in white, semibold, about 13 points. The right wing
  holds a horizontal bar, about 60 by 5 points, fully rounded, white fill on
  a dark gray track. The whole shape spans about 300 points, centered on the
  notch.
- The icon follows the source: for volume it was the icon of the connected
  headphones, not a speaker; for brightness, a sun.
- Permissions: in System Settings, the app is listed and enabled under
  Accessibility (shown as device control on macOS 27). It is not listed under
  Input Monitoring.

What this suggests, not verified: the keys are caught before the system sees
them, which fits an event tap allowed by Accessibility, and the app then sets
volume and brightness itself. Hiding the brightness popup this way means the
app must set the panel brightness, for which no documented API is known on
Apple Silicon.

## Not observed

- A Mac without a notch, and an external display: none was connected.
- Light appearance: the system was left in dark mode. The panel is black in dark
  mode; whether it changes in light mode is unknown.
- Shadow or blur behind the panel on a light background: never seen on this
  machine; on dark backgrounds there was none.
- The exact outline at the top corners and at the wing ends, hidden by the black
  menu bar.
- Notices or alerts shown in the notch.
- How the volume and brightness HUD enters, leaves and how long it stays: only
  still images were taken. Mute, keyboard backlight and an external display
  were not tried.
