# How vorssaint-utils handles the notch

Reference notes. Studied for understanding only. No upstream code is reused. Upstream: https://github.com/vorssaint/vorssaint-utils (GPL-3.0-or-later)

These notes describe, in our own words, what the upstream project does to show a
panel around the camera notch of a Mac. They come from an earlier reading of that
project. They contain no code, no file paths and no quotes, on purpose. They are
not a specification for Pandore and they decide nothing. Pandore implements from
Apple documentation, using these notes to know which problems to expect (see the
clean-room policy in [../../CLAUDE.md](../../CLAUDE.md)).

Nothing here was re-checked, built or run for Pandore. Anything that reads like a
fact about upstream is a summary of that earlier reading and may be out of date.

## 1. Overall shape

The notch is a single borderless panel that lives at the top edge of a screen.
One central object owns its state: whether it is closed, peeking or open, which
page is selected, whether it is pinned, and what notices are showing. A separate
object owns the window itself and talks to the system. One root view draws every
state, from the closed strip to the open page, and a switch on the selected page
decides what appears inside.

Upstream grew this in one very large central object. That is a warning more than
a model: a lot of unrelated logic ended up in it.

## 2. The window

- It is a non-activating panel, so clicking it does not make the app frontmost
  and does not steal focus from what the user is doing.
- It has no title bar, no border, a clear background, no shadow, and a dark
  appearance forced regardless of the system setting.
- It sits above status items but below native menus. In full-screen situations a
  different, lower level is used.
- It joins every Space, stays put when Spaces change, and is skipped by window
  cycling.
- By default it cannot become the key window. It is allowed to become key only
  while it is open and a page needs the keyboard, and it gives that up when it
  closes or when another app becomes active.
- Upstream also uses non-public system hooks. One makes the panel look active
  while it is not key. Another places the window in a private overlay Space so it
  can show above full-screen apps. Both depend on behaviour that Apple does not
  document and can change. Treat them as a cost to avoid or to isolate.
- The content is hosted by SwiftUI inside AppKit hosting views. Two layers are
  used, one for the backdrop and one for the content, so the shape can animate
  independently of the page layout. The hosting views accept the first click so
  that a click on a closed panel is not wasted on activation.

## 3. Position and size

- The panel is sized from the screen: its frame, the safe-area inset at the top,
  the width of the camera housing, the height of the menu bar, and a user choice
  of layout (compact, spacious or custom).
- The closed shape matches the physical notch. The open shape grows from it. On
  screens without a notch, the same logic produces a notch-like shape at the top
  centre.
- The window reserves the largest size it will need for a transition once, and
  the visible silhouette is animated with Core Animation. This avoids resizing the
  window on every frame and the layout flicker that goes with it.
- Constants shared between the window code and the view code keep the window
  budget and the layout in agreement.
- Pages state how much room they want. The host decides within the limits of the
  display, and wraps the page in a scroll view when the request exceeds what is
  granted.
- Pages can ask for a top row of controls through a preference mechanism, so the
  host places it in a consistent position.

## 4. Showing and hiding

The panel is brought on screen and removed with plain ordering calls. The reasons
it hides are numerous, and most of the code is about them:

- A full-screen app or a full-screen Space.
- Mission Control. Upstream detects it by polling, with a timer and a probe of
  window frames, because there is no clean notification.
- A closed lid or a missing display. The panel has to withdraw from a screen that
  went away.
- Sleep, screen lock and the screen saver.
- Moving to another display, including following the pointer between displays.

It can also show a closed copy on every display, and it has a separate scene for
the lock screen, which follows the teardown of the main panel.

## 5. Interaction

- **Hover.** Tracking areas on the panel report the pointer entering and leaving.
  Opening on hover is delayed by a short, configurable time, and it can either
  peek or open fully. Closing after the pointer leaves has its own delay.
- **Fast pointer moves.** Tracking areas miss quick movements. Upstream adds
  global and local mouse-move monitors while hovering or while the panel is
  hidden, to catch what the tracking areas miss.
- **Click elsewhere.** A global monitor sees clicks in other apps and closes the
  panel, unless something keeps it open. Things that keep it open include being
  pinned, a menu being tracked, a modal window or sheet, and several states that
  belong to particular pages (for example an active text field, a running
  capture, a dialog).
- **Windows opened by pages.** Popovers, open panels and similar windows that a
  page creates must count as part of the panel. Otherwise a click inside them
  looks like a click elsewhere and closes everything.
- **Keyboard.** A local monitor handles shortcuts for the panel itself: a page
  switcher, settings, a modifier plus a letter to jump to a page, paging with
  the tab key, and escape. Pages with text input take the keyboard through the
  key-window mechanism described above.
- **Screen-edge click.** On the closed panel, clicks at the screen edge are also
  watched through monitors so the closed shape can be clicked reliably.
- **Drag and drop.** The panel registers for dragged files only when the page
  that wants them exists. Upstream's window code therefore depends on a feature
  that lives elsewhere, which is a coupling to avoid.
- **Scrolling.** Scroll events are given to the panel's own handler before the
  normal path, so gestures on the panel are not lost.

## 6. Lifecycle and settings

A single entry point decides whether the notch should run, starts or stops the
services that pages need, updates the screen and rebuilds its subscriptions when
a set of settings changed. It stops everything when disabled. It is called again
whenever stored preferences change, with a small delay to coalesce changes. In
practice the preference store acts as the settings bus.

## 7. Pitfalls worth remembering

1. **Many reasons to hide.** Full screen, Mission Control, lid, sleep, lock, saver
   and display changes each needed their own handling. Plan for them as a list
   from the start.
2. **Focus is fragile.** A panel that must be both non-activating and able to take
   keyboard input needs a clear rule for when it may become key, and for giving
   it up when another app takes over.
3. **Pointer detection needs help.** Tracking areas alone are not enough.
4. **Click-away needs an allow list.** Without a way for pages to say "keep me
   open", closing on outside clicks breaks text input, drags and dialogs.
5. **Child windows.** Anything a page opens has to be recognised as belonging to
   the panel.
6. **Private APIs.** Appearing on top of full-screen apps and looking active
   without focus pushed upstream toward undocumented behaviour.
7. **Coupling.** The window host, the central object and the pages all know about
   each other. Each page's special cases ended up in the shared code (what keeps
   the panel open, which keys it handles, which drops it accepts). A host that
   asks pages for these through a declared interface avoids that.
8. **Size.** One object of several thousand lines, and an app delegate of the same
   order, made changes risky.
9. **Settings through the preference store.** Reacting to every change in the
   store is simple, but it re-evaluates a lot and hides which setting caused what.

## 8. Where to read next for our own implementation

Starting points in Apple documentation, to read before designing the macOS shell.
They are pointers, not decisions:

- Panels and window behaviour: non-activating panels, window levels, collection
  behaviour for Spaces and full screen.
- Screen geometry: the safe area, the areas to the left and right of the camera
  housing, and how to detect a display without a notch.
- Tracking areas and event monitors, and their limits for global events.
- Hosting SwiftUI in AppKit windows, and first-mouse handling.
- Notifications for sleep, wake, screen lock, display changes and Space changes.
- Core Animation for animating a shape separately from layout.

Whether the same behaviour is reachable with documented APIs only was studied
in the first spike and the macOS shell (Steps 2 and 5 of
[../ROADMAP.md](../ROADMAP.md)); what stays out of reach is listed in
[../PORTING.md](../PORTING.md) and the open questions of
[../DECISIONS.md](../DECISIONS.md).

## 9. Volume and brightness keys

Read on 2026-12-01 from the upstream source at its state of 2026-11-25, under
"Reading upstream source" in [../DECISIONS.md](../DECISIONS.md). What the
running app shows is in
[vorssaint-visual-notes.md](vorssaint-visual-notes.md).

- **Catching the keys.** The media keys reach applications as system-defined
  events. Upstream installs an active event tap at the head of the session
  stream that listens to that event type only. One tap serves the volume keys
  and mute, a separate one the brightness keys. An active tap needs the
  Accessibility permission, which matches what System Settings shows.
- **Who owns a press.** The choice is made once, at key-down. If the notch
  feedback is on and the press has no command or control key, the app takes
  it: it returns nothing from the tap for the key-down, its repeats and the
  matching key-up, so macOS never sees the press and never draws its popup.
  Otherwise the whole press goes to the system. A press is never split, half
  to the app and half to the system. Option with shift asks for fine steps, as
  macOS does, and shift flips the volume feedback sound.
- **The tap can be switched off by macOS** after a timeout or by user input.
  Upstream re-enables it when the session is active and the app is still
  trusted, and otherwise rebuilds it later.
- **Setting the volume.** Through Core Audio on the default output device:
  the virtual main volume and mute properties. These are public. The notch
  then shows the new value with the device's own icon.
- **Setting the brightness.** Through DisplayServices, a private framework,
  loaded at runtime, for reading and writing the built-in panel brightness.
  Core Display is used to read display information. The keyboard light goes
  through CoreBrightness, also private. Each feature turns itself off where a
  symbol is missing.
- **Fine steps left to the system.** When a press should stay with the system
  but at a finer step, upstream drops it and posts its own quarter steps back,
  marked so its tap lets them through.

For Pandore: the volume half is reachable with documented APIs (an event tap,
Core Audio). The brightness half is not: hiding the brightness popup means
setting the brightness, and the only route seen is DisplayServices, allowed for
a native addon by an exception in [../DECISIONS.md](../DECISIONS.md).
