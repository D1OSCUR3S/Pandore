# Visual identity

How Pandore looks, on every OS. Every shell follows this file (DECISIONS.md,
"Visual identity"). The values come from the macOS shell as it is on
2026-11-30 (`shells/macos/Sources`); the macOS code is the reference
implementation. A shell that cannot reach a value writes why in its findings
and uses the closest value it can.

Change a value here and in the macOS shell in the same change. A new shell
copies values from this file, not from Swift code.

Units are points on macOS: logical pixels, before the screen's scale factor.
On Linux and Windows read them as logical pixels (device-independent pixels
on Windows, scaled pixels on Wayland and X11).

## 1. Principles

- **The notch is a black object.** The panel is pure black (`#000000`), flush
  with the top edge of the screen, with no border, no shadow and no blur
  behind it. It reads as the hardware notch made bigger. It is black in light
  and dark mode.
- **One shape grows and shrinks.** Open and closed are the same shape at two
  sizes, with the same centre. Nothing slides in from the side.
- **Content is white on black.** Grouping comes from spacing and faint white
  fills, not from separators.
- **The OS draws the rest.** The settings and confirmation windows use the
  native controls, fonts and accent color of each OS, with the structure
  in section 7. Only the notch surface is the same pixel for pixel.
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
- The brand colors are for the logo, the app icon and documents. The notch
  surface does not use them (section 4).
- Do not recolor, stretch or outline the mark. On a light background, use a
  file with the tile.

## 3. Notch geometry

### Closed

| Value | Size |
|---|---|
| Shape on a screen with a notch | Exactly the camera housing: the gap between the two top areas beside it, and the height of the top safe area |
| Shape on a screen without a notch | 180 wide, top bar height (menu bar on macOS), centred at the top |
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
| Symbol | White, 18, medium weight |
| Addon icon | White template, 20 |
| Selected | Ring 1.5 wide, white at 90 %. Only the selected circle has a ring. |

## 4. Color on the notch surface

All white values are `#FFFFFF` at the given opacity, over black.

| Role | Value |
|---|---|
| Surface | `#000000` |
| Primary text and symbols | white 100 % |
| Secondary text | white 50 % to 60 % (OS secondary label color is accepted) |
| Section title (module list) | white 50 %, 11, semibold, uppercase |
| Placeholder | white 35 % |
| Button and field fill | white 8 % |
| Button fill, hover | white 16 % |
| Field border | white 8 %, white 30 % when focused, 1 wide |
| Icon button fill, hover | white 14 % (prominent: 20 %, 28 % on hover) |
| Module tile icon box | white 10 %, selected 22 % |
| Module tile background | none, hover 7 %, selected 12 % with a white 25 % border |
| Error text, failure dot | OS system red |

`text` colors in the widget tree: `default` is primary text, `secondary` is
secondary text, `error` is system red.

The `terminal` node is black with white text in a 12 point system monospaced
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
| Running | green |
| Starting | yellow |
| Awaiting confirmation | orange |
| Failed, rejected, quarantined, or an addon notice | red |
| Disabled, discovered, validated | secondary gray |

The OS system colors are used for these (macOS `systemGreen` and so on).

The `wave` node is green under level 0.5, orange under 0.8, red above.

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
Linux, Segoe UI Variable on Windows). No bundled font.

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
| Open on hover | after the pointer rests 0.1 s on the closed shape |
| Close on leave | 0.3 s after the pointer leaves the open shape, unless the panel has the keyboard |
| Open, shape | spring, 0.34 s, bounce 0.1 (well damped, no visible overshoot) |
| Open, content and circles | after 0.12 s, ease out 0.2 s: content fades in and its blur (radius 6) clears; circles fade in from 85 % scale |
| Close, content | ease out 0.08 s, fades and blurs out first |
| Close, shape | after 0.06 s, ease in 0.2 s, no bounce |
| Resize while open | ease out 0.18 s |
| Wings appear or go | the open spring |
| Hover and press feedback | ease out 0.12 to 0.15 s; module tile scales to 103 % on hover |
| Visualizer bars | about 30 frames per second while active, rest at 4 tall |
| Wave | about 60 frames per second, faster and wilder as the level rises |

- The shape grows from the notch: width and height together, around a fixed
  centre. The window may jump to its final size at once; only the visible
  shape animates.
- The content is laid out at its open size even while closed, so opening is
  closing played backwards.
- A cover image in both a wing and the page of the shown addon moves
  between them with the shape.
- When the OS asks for reduced motion: no shape animation, no visualizer or
  wave motion, instant changes.
- Widget tree changes are not animated.

## 7. Windows

The settings and confirmation windows use native controls and the OS accent
color. They keep this structure:

- **Settings**: a sidebar with the Notch page, the Addons page, then one page
  per addon in two sections, bundled then imported, each with its icon and a
  state dot. About 900 x 640, at least 820 x 560. Page title large and bold,
  content in cards (primary color at 5 %, radius 12), page padding 28.
- **Notch page**: the circle assignments drawn on a small picture of the open
  panel, then the "what opens" setting.
- **Addon page**: icon on a black tile (radius 24 % of its side), name, state
  pill (dot plus text on the state color at 15 %), the description under a
  "Description" title, badges per OS, settings, grants, actions.
- **Confirmation**: title with the addon name; native warnings in red, notices
  in orange; what the author declared is marked as declared; one primary
  action and one cancel.

## 8. What a port must check

On each new shell, compare side by side with the macOS shell:

1. Closed shape on the top edge: black, no seam, radius 10, wing slots 36, transient 88.
2. Open shape: width 560, radius 28, grows from the same centre.
3. Circles: 44, gap 12, ring only on the selected one.
4. Fills and text opacities of section 4.
5. Open and close timing of section 6, and reduced motion.
6. Named icons of section 5 all present.
7. App icon built from `pandore-logo.png`.

The owner reports the result of these checks.
