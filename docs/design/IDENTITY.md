# Visual identity

How Pandore looks, on every OS. Every shell follows this file (DECISIONS.md,
"Visual identity"). The values come from the macOS shell as it is on
2026-11-30 (`shells/macos/Sources`); the macOS code is the reference
implementation. A shell that cannot reach a value writes why in its findings
and uses the closest value it can.

Change a value here and in the macOS shell in the same change. A new shell
copies values from this file, not from Swift code.

One exception: Microsoft Windows has no camera inside the screen to merge with,
so its closed state is the shadow of section 9, not the black shape of
section 3, and its notch takes the theme, accent color, font and
transparency of the OS instead of the palette of section 4. Everything else
in this file applies to it unchanged.

Units are points on macOS: logical pixels, before the screen's scale factor.
On Linux and Windows read them as logical pixels (device-independent pixels
on Windows, scaled pixels on Wayland and X11).

## 1. Principles

- **The notch is a black object.** The panel is pure black (`#000000`), flush
  with the top edge of the screen, with no border, no shadow and no blur
  behind it. It reads as the hardware notch made bigger. It is black in light
  and dark mode. Microsoft Windows differs: closed, it is a shadow, and open,
  a panel in the colors of the OS (section 9).
- **One shape grows and shrinks.** Open and closed are the same shape at two
  sizes, with the same centre. Nothing slides in from the side.
- **Content is bone on black.** Grouping comes from spacing and faint bone
  fills, not from separators.
- **The palette everywhere.** Every color comes from the D1OSCUR3S palette
  (section 4). No shell uses the OS accent color or the OS system colors.
  The settings and confirmation windows use the native controls and fonts of
  each OS, always in their dark variant, with the structure in section 7.
  Only the notch surface is the same pixel for pixel. The notch of Microsoft
  Windows is the exception: it takes the OS theme and accent color (section 9).
- **Own look only.** Nothing is taken from vorssaint-utils: no accent color,
  constant set, view structure, name, asset or string (DECISIONS.md, "Project
  and license"). Its warm coral red accent is never used.

## 2. Brand

Files in `docs/assets/brand/` (SVG source and 1024 px PNG). Do not move the
folder: `shells/macos/build.sh` reads it.

| File | Use |
|---|---|
| `pandore-logo.svg`, `.png` | App icon, on its dark tile. Every shell builds its app icon from this file. |
| `pandore-logo-transparent.*` | The mark without the tile, on a dark background |
| `pandore-logo-wordmark.*` | Mark and name, on the dark tile color (README, about window) |
| `pandore-logo-wordmark-transparent.*` | Mark and name on a dark background |
| `dmg-background.svg` | Install window of the macOS `.dmg`, 640 x 400: the notch open, with its circles, in system font (SF Pro). Rendered to `shells/macos/Resources/dmg-background.tiff` (1x and 2x); re-render after a change. The icon positions in `shells/macos/build.sh dmg` match it. |
| `social-preview.png` | GitHub social preview, 1280 x 640 at 2x, set in the repository settings |

Pandore follows the D1OSCUR3S group identity
([D1OSCUR3S/.github, `brand/IDENTITY.md`](https://github.com/D1OSCUR3S/.github/blob/main/brand/IDENTITY.md)):
palette, type and the repair motif come from there. This section covers only
what is specific to Pandore.

The mark is Pandora's jar in black figure on the marble disc of the group. The
jar is broken in two places, the right shoulder and the lower left side. Each
break is rebuilt as a black wireframe mesh, and the two incised bands run on
through the mesh. The tile canvas is 512 x 512, and the disc is 400 wide in it.

| Part | Color |
|---|---|
| Tile (rounded square, radius 112 of 512) | `#120D0A` |
| Disc, incised bands | `#E9E1D1` |
| Jar, mesh, band continuation | `#120D0A` |
| Wordmark text (IBM Plex Mono 500) | `#EFE6D6` |

The wordmark SVG sets its text in IBM Plex Mono and falls back to a system
monospace font where Plex Mono is not installed. Use the PNG wherever the
font is not guaranteed, for example in a README.

Rules:

- The name is "Pandore", capital P, nothing appended. Identifiers use
  lowercase `pandore` (bundle id `io.github.d1oscur3s.pandore`).
- Pandore's accent color is Aegean blue `#1E4A5F` (validated 2026-12-01).
- Do not recolor, stretch or outline the mark. On a light background, use a
  file with the tile.

## 3. Notch geometry

### Closed

| Value | Size |
|---|---|
| Shape on a screen with a notch | Exactly the camera housing: the gap between the two top areas beside it, and the height of the top safe area |
| Shape on a screen without a notch | 180 wide, top bar height (menu bar on macOS), centred at the top. Not on Microsoft Windows: see section 9. |
| Bottom corner radius | 10 |
| Top corners | Square, flush with the screen edge |
| Wing slot | 36 wide; 3 per side; a wing of `size` n is n × 36 |
| Wings, transient (`ui.transient`) with text | 88 on each side |

Each side of the closed shape widens by the width of the wings shown on it,
so the two sides can differ. The wings sit next to each other from the
housing outward. Their items are vertically centred in the top bar height,
one line, cut when too long. Side padding inside a wing: 6. A transient's
items hug the housing.

### Open

| Value | Size |
|---|---|
| Width | 560, less if the screen is too narrow (16 margin plus the circle columns) |
| Height | Fits the content: top bar height + content + 14 bottom padding. At least 3 circles + 4 gaps (180). At most 400 and at most top bar height + half the visible screen height; then the content scrolls. |
| Bottom corner radius | 28 |
| Content padding | 16 left and right, 6 under the top band, 14 at the bottom |
| Spacing between nodes | 8 in a `column` or `row` |
| Wings, open | Beside the camera housing in the top band, as when closed |

### Circles

Around the open shape only.

| Value | Size |
|---|---|
| Diameter | 44 |
| Gap to the shape and between circles | 12 |
| Left column | Settings, module list, one module slot |
| Right column | Three module slots |
| Bottom row | Optional module slots, centred, 12 under the shape |
| Columns | Start 12 under the top edge of the screen, over the top bar |
| Fill | `#000000` |
| Symbol | Bone, 18, medium weight |
| Addon icon | Bone template, 20 |
| Selected | Ring 1.5 wide, bone at 90 %. Only the selected circle has a ring. |

## 4. Color

### Palette

The D1OSCUR3S palette. No shell uses the OS accent color or OS system colors.

| Name | Hex | Use |
|---|---|---|
| Black | `#000000` | The notch surface, window backgrounds, addon tiles |
| Bone | `#EFE6D6` | Text and symbols |
| Warm grey | `#A8957F` | Secondary text, empty-slot outlines |
| Aegean blue | `#1E4A5F` | Pandore's accent: selection and prominent button fills, under bone text |
| Verdigris | `#4F7F6E` | Running, works |
| Yellow ochre | `#B8892B` | Starting |
| Burnt ochre | `#9C4A1E` | Awaiting confirmation, notices, partial |
| Pompeian red | `#8C2B22` | Failed, errors, does not work |

Aegean blue, burnt ochre and Pompeian red are too dark to read as text or
thin lines on black (about 2.5:1). They are fills, dots and icons only. An
error or notice is bone text after an icon in its color (`exclamationmark.octagon.fill`
in Pompeian red, `exclamationmark.triangle.fill` in burnt ochre).

### Cell surfaces

Cells (fields, buttons, tiles, cards, pills, wing slots) are opaque colors on
black, tinted toward Aegean blue. No shell draws a cell as bone at low
opacity: over black it turns into a washed-out brown. Use these hex values
as they are; a toolkit without exact colors picks the nearest, never a
translucent white or a system material.

| Name | Hex | Use |
|---|---|---|
| Well | `#0B1418` | Quietest cell: cards, slot backgrounds, a tile on hover |
| Cell | `#112027` | Fields, buttons and icon boxes at rest |
| Cell hover | `#182C35` | Hovered cell, selected tile, camera housing on the Wings page, drag previews, neutral pills |
| Cell strong | `#213B47` | Selected icon box |
| Aegean | `#1E4A5F` | Selection and prominent fills, under bone text |
| Aegean hover | `#275A72` | Prominent fill on hover |
| Pompeian hover | `#A0362C` | Destructive button fill on hover |
| Line | `#1A2C34` | Cell border at rest |
| Line focus | `#3D6578` | Focused field, selected tile border |

### Notch surface

Text opacities are bone `#EFE6D6` at the given opacity, over black.

| Role | Value |
|---|---|
| Surface | `#000000` |
| Primary text and symbols | bone 100 % |
| Secondary text | warm grey |
| Section title (module list) | warm grey, 11, semibold, uppercase |
| Placeholder | bone 35 % |
| Button and field fill | cell |
| Button fill, hover | cell hover |
| Field border | line, line focus when focused, 1 wide |
| Icon button fill, hover | cell hover (prominent: Aegean, Aegean hover on hover) |
| Module tile icon box | cell, selected cell strong |
| Module tile background | none, hover well, selected cell hover with a line focus border |
| Error text | bone, after a Pompeian red icon |
| Failure dot | Pompeian red |

### Wings

Wings are part of the closed shape: black, no fill of their own, bone items.
The shells look the same here with three allowed variants:

- Height and vertical centre follow the OS top bar (menu bar on macOS, the
  panel or compositor bar on Linux). Slot width 36 and the transient's 88 do
  not change. Microsoft Windows has no top bar: its wings sit inside the
  shadow (section 9).
- Where the OS has no notch, the shape between the wings is the 180 wide
  black block of section 3, not a drawn camera. This does not apply to
  Microsoft Windows.
- On the Wings page of settings, slots are cell, the housing is cell hover,
  the chosen slot has a bone border 2 wide, empty slots are the dashed warm
  grey outline. A conditional wing's icon is bone 55 %.

`text` colors in the widget tree: `default` is bone, `secondary` is warm
grey, `error` is bone after a Pompeian red icon.

The `meter` node is a capsule 4 high, as wide as its place allows: a cell
strong track, a bone fill never narrower than 4 above zero. A change eases
out in 0.15 s, not at all with reduced motion. A transient's digits are
monospaced.

The `terminal` node is black with bone text in a 12 point system monospaced
font; programs choose their own colors inside it. It is always 320 high for
the program, but the panel shows only its top rows in use, at least 6: the
panel opens at its usual size and grows only when there is more to show,
then the terminal scrolls inside. A full-screen program shows all 320. The terminal
module's tab row is at the top of its page: on the left `back`, the shown terminal's
number out of the count (`2/3`) and `forward`, the arrows only with more than
one terminal; on the right `add` and `delete` for the shown terminal. It has
no wing.

State colors (settings and module list), always with a text label beside the
dot, so color is never the only signal:

| State | Color |
|---|---|
| Running | verdigris |
| Starting | yellow ochre |
| Awaiting confirmation | burnt ochre |
| Failed, rejected, quarantined, or an addon notice | Pompeian red |
| Disabled, discovered, validated | warm grey |

The `wave` node is verdigris under level 0.5, burnt ochre under 0.8,
Pompeian red above.

## 5. Shapes, type and icons

### Shapes

All rounded rectangles use continuous corners (squircle) where the OS can draw
them, plain circular corners otherwise.

| Element | Size | Radius |
|---|---|---|
| Text button | padding 12 x 7 | 10 |
| Text field | padding 10 x 7 | 10 |
| Icon button | circle 30, prominent (play, pause) 38 | circle |
| Module tile | icon box 40, tile padding 8 x 4 | box 10, tile 12 |
| Image node | as given, square | 20 % of the side, at most 12 |
| Visualizer bar | 3 wide, 4 to 14 tall, capsule | capsule |
| Wave line | 2 wide, round caps, 24 tall | |

### Type

The OS UI font everywhere (San Francisco on macOS, the desktop's UI font on
Linux, the system message font on Windows). No bundled font.

| Widget tree style | macOS text style |
|---|---|
| `size = small` | caption |
| `size = normal` | body |
| `size = large` | title 3 |
| `weight = bold` | bold, otherwise regular |
| `monospace` | the OS monospaced font, same size |

Text buttons are 13, medium. Icon buttons use a semibold symbol of 12 (16 when
prominent). Shells on other OSes map these styles to their own type ramp,
keeping the order small < normal < large.

### Icons

- Addon icons are monochrome SVG files from the package, drawn as a template
  in the current foreground color. If the file cannot be read, the shell
  shows the first letter of the addon name, semibold.
- Named button icons are mapped to the OS symbol set. Each shell keeps this
  table with the same meanings:

| Name | Meaning | macOS SF Symbol |
|---|---|---|
| `play` | play (prominent) | `play.fill` |
| `pause` | pause (prominent) | `pause.fill` |
| `previous` | previous track | `backward.fill` |
| `next` | next track | `forward.fill` |
| `add` | add | `plus` |
| `back` | back | `chevron.left` |
| `copy` | copy | `doc.on.doc` |
| `delete` | delete | `trash` |
| `pin` | pin | `pin` |
| `unpin` | pinned, press to unpin | `pin.fill` |
| `restart` | start again | `arrow.clockwise` |
| `forward` | the way ahead, opposite of `back` | `chevron.right` |

- Shell symbols: settings is a gear, the module list a 2 x 2 grid.

## 6. Motion

| Moment | Motion |
|---|---|
| Open on hover | after the pointer rests 0.1 s on the closed shape (on Microsoft Windows: 0.35 s in the hot strip, section 9) |
| Close on leave | 0.3 s after the pointer leaves the open shape, unless the panel has the keyboard |
| Open, shape | spring, 0.34 s, bounce 0.1 (well damped, no visible overshoot) |
| Open, content and circles | after 0.12 s, ease out 0.2 s: content fades in and its blur (radius 6) clears; circles fade in from 85 % scale |
| Close, content | ease out 0.08 s, fades and blurs out first |
| Close, shape | after 0.06 s, ease in 0.2 s, no bounce |
| Resize while open | ease out 0.18 s |
| Wings appear or go | the open spring |
| Hover and press feedback | ease out 0.12 to 0.15 s; module tile scales to 103 % on hover |
| Visualizer bars | about 30 frames per second while active, a motion that loops every 20 s, rest at 4 tall |
| Settings opens | the notch closes, then after 0.2 s a drop of black ink beads under the camera housing, lets go, falls to the window position, splashes and spreads into the window (0.85 s); the window fades in over the ink (0.15 s) |
| Settings closes | the same, played backwards (0.7 s): the window turns to ink and goes back up into the notch |
| Wave | 30 frames per second, faster and wilder as the level rises |

- The shape grows from the notch: width and height together, around a fixed
  centre. The window may jump to its final size at once; only the visible
  shape animates.
- The content is laid out at its open size even while closed, so opening is
  closing played backwards.
- A cover image in both a wing and the page of the shown addon moves
  between them with the shape.
- The ink is drawn as black shapes, blurred and cut at half alpha, so they
  melt into each other like a liquid. Shapes thinner than the blur radius
  (8) vanish, so the smallest drops reach a radius of 11 or more.
- When the OS asks for reduced motion: no shape animation, no ink drop, no visualizer or
  wave motion, instant changes.
- Widget tree changes are not animated.

## 7. Windows

The settings and confirmation windows use native controls in their dark
variant, whatever the OS appearance, tinted Aegean blue. Background black
`#000000`, like the notch, text bone, secondary text warm grey. They keep this structure:

- **Settings** has no visible title bar: black from edge to edge, with only
  the native window buttons. It opens first on the notch's screen.
  The sidebar is black too, with a Quit button at its bottom on every page.
- **Settings**: a sidebar with the Notch page, the Addons page, then one page
  per addon in two sections, bundled then imported, each with its icon and a
  state dot. About 900 x 640, at least 820 x 560. Page title large and bold,
  content in cards (well, radius 12), page padding 28. Selected and
  hovered choices are filled Aegean blue under bone text; empty slots are a
  dashed warm grey outline with a warm grey plus.
- **Notch page**: the circle assignments drawn on a small picture of the open
  panel, then the "what opens" setting.
- **Addon page**: icon on a black tile (radius 24 % of its side), name, state
  pill (dot plus text on the state color at 15 %), the description under a
  "Description" title, badges per OS, settings, grants, actions.
- **Buttons**: no system bezel. Bone text, 13 medium (12 at small size),
  padding 14 x 6 (10 x 4 small), radius 8 (6 small), pressed scale 0.97,
  disabled at 45 %. Default: cell with a line border, cell hover on hover.
  Prominent (the one main action, the default key): Aegean, Aegean hover.
  Destructive: Pompeian red, Pompeian hover, bone text. System alerts keep
  their native buttons.
- **Confirmation**: title with the addon name; native warnings as bone text after a Pompeian red icon, notices after a
  burnt ochre icon; what the author declared is marked as declared; one primary
  action and one cancel.

## 8. What a port must check

On each new shell, compare side by side with the macOS shell:

1. Closed shape on the top edge: black, no seam, radius 10, wing slots 36, transient 88.
2. Open shape: width 560, radius 28, grows from the same centre.
3. Circles: 44, gap 12, ring only on the selected one.
4. Cell colors and text opacities of section 4: no cell may look brown or grey on black.
5. Open and close timing of section 6, and reduced motion.
6. Named icons of section 5 all present.
7. App icon built from `pandore-logo.png`.

On Microsoft Windows, checks 1 and 2 are replaced by the checks at the end of
section 9. The owner reports the result of these checks.

## 9. Microsoft Windows: shadow and system look

Decided by the owner on 2026-12-15, from a spike on Windows 11. Two decisions.

On macOS the black shape merges with the camera housing. On a PC the camera
sits in the bezel, outside the screen, so a black block at the top edge merges
with nothing: the closed state is a shadow.

The notch must pass for a part of Windows, not for an outside app. It takes
the app theme, the accent color, the UI font and the transparency setting
from the OS, and does not use the D1OSCUR3S palette. The content of the open
panel, its structure, the icons and the motion are unchanged. The values below
are Windows only: the macOS shell does not use them.

### Closed: the shadow

A soft halo that starts at the top edge, centred, with no edge, border or fill
of its own. It is meant to go unnoticed until an addon shows a wing.

| Value | Idle | Wings shown |
|---|---|---|
| Width | 200 | 340 |
| Height | 20 | 56 |
| Peak opacity | 10 % | 48 % |

- Color: the Windows accent color, whatever the background. It follows a
  change of accent at once.
- Shape: half an ellipse centred on the top edge, radius half the width
  across and the full height down. It is a radial gradient: the peak opacity
  at the centre, 55 % of it at 40 % of the radius, 15 % at 75 %, nothing at the
  edge. Between the two sizes, width, height and opacity move together.
- It takes no clicks and reserves no screen space. Only the wing icons take
  clicks (below). Every other point of it passes the click to the app below.
- It stays on every virtual desktop and over a full-screen app.

### The open panel follows Windows

| Part | Dark app theme | Light app theme |
|---|---|---|
| Tint | `#2D2E30` | `#ECECEE` |
| Primary text | `#FFFFFF` | `#1A1A1A` |
| Secondary text | `#C5C5C5` | `#5F5F5F` |
| Stroke, 1 physical px | white at 6 % | black at 9 % |

- The dark tint and stroke were measured on a screenshot of the Windows 11
  Quick Settings flyout (the flyout is about `#28292B` over a black desktop,
  with a stroke 8 levels brighter). The light values and all text colors are
  the Windows 11 ones as best known, not measured on the machine.
- Geometry is section 3: flush with the top edge, 560 wide, radius 28 at the
  bottom. No halo, soft rim or shadow around it. The stroke is its only edge.
- Font: the system message font (`SPI_GETNONCLIENTMETRICS`), face, size and
  weight as Windows reports them (Segoe UI, 12 px, 400 on the owner's
  machine). Not the Pandore palette's bone and warm grey.
- The app theme is the "app mode" setting. A change of theme, of accent or of
  transparency applies without restarting.

### Transparency effects

The panel follows the "Transparency effects" setting.

- On: the tint is at 88 % over a blurred copy of the desktop behind the
  panel, so a colored window under it shows through slightly, as in the
  Windows flyouts.
- Off: the tint is solid and nothing is copied from the screen.
- The copy is made once, as the panel starts to open: the zone of the open
  panel (560 by 180) from the screen, without Pandore's own window, shrunk to a
  quarter and blurred with a box filter (radius 3, three passes, about 24 px
  at full size). It is a still image: it does not follow what changes under
  the panel while it is open.
- This is not the system Acrylic, which needs an undocumented API. The noise
  and luminosity layers of Acrylic are not reproduced.

### Wings

- Where wings are shown, the shadow grows to its "wings shown" size and the
  wings sit inside it. A wing is its icon alone: no pill, no border, no fill.
- Position: a slot 36 wide and 24 high, 8 under the top edge. The left slot
  runs from 40 to 4 left of the centre, the right slot from 4 to 40 right of it.
- Icon color: white, or near black (`#000000`) when the accent's luminance
  (`0.2126 R + 0.7152 G + 0.0722 B`, values from 0 to 1) is above 0.6. 80 %
  opacity, 100 % under the pointer. The shadow behind it gives the contrast.
  A wing that runs shows the visualizer bars of section 5.
- A click on a wing opens the panel on the page of its addon, and the click
  does not reach the app below. The pointer keeps its shape over a wing.
- How more than one slot per side fits is open (DECISIONS.md, "Windows shell,
  left open").

### Opening and closing

Apps put tabs and title bars at the top edge, so the panel must not open on
every pass of the pointer.

| Moment | Rule |
|---|---|
| Open | the pointer rests in the hot strip for 0.35 s: it moves at most 6 physical pixels in that time. The strip is the top 6, 180 wide, centred on the screen. |
| A click in the hot strip | goes to the app below, and blocks opening for 1.5 s |
| Open, shadow to panel | the shadow fades out as the panel grows; the panel fades in over the first quarter of the growth |
| Close | as in section 6: 0.3 s after the pointer leaves the open panel unless it has the keyboard; a click elsewhere closes it |

Wings appear and go with the spring of section 6 (0.34 s, bounce 0.1) on the
width and the height; going back takes a spring of 0.26 s with no bounce. With
reduced motion there is no animation, the bars stand at 9 tall, and the color
changes at once.

### What to check on Windows

In place of checks 1 and 2 of section 8:

1. Idle shadow: in the accent color, faint enough to pass unnoticed on a dark
   and on a light background, with no visible edge.
2. Change the accent in Windows settings: the shadow and the wing icons follow
   without restarting. Change the app theme: the panel follows.
3. Clicking a tab or a title bar at the top centre works, and does not open
   the panel.
4. The panel opens after the pointer rests in the top 6 and not before.
5. Wings shown: icons readable on a light and on a dark accent, brighter under
   the pointer, and a click on one opens its addon's page.
6. The open panel is 560 wide, radius 28, flush with the top, in the grey of a
   Windows flyout with a 1 px stroke, and its text is in the system font. Put
   it beside the Quick Settings flyout: it must not stand out.
7. Turn Transparency effects off: the panel becomes solid. Turn it on over a
   colored window: the color shows through, blurred.
