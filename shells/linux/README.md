# Linux shell

Not started (Step 7). Start with [../README.md](../README.md), then
[docs/PORTING.md](../../docs/PORTING.md).

## Open for Linux

- Toolkit: GTK, Qt or another native one (DECISIONS.md, "Linux and Windows
  shells").
- Overlay: layer-shell on wlroots and KDE, nothing equivalent on GNOME,
  override-redirect on X11. The spike decides, per compositor, what works and
  what the badge says where it does not.
- Packaging: AppImage, distribution packages or Flatpak. A Flatpak sandbox
  conflicts with native addons and the overlay window (PORTING.md section 5).
- Secrets: Secret Service is not always running; without it, leave
  `secret_get/set/delete` null.
- Clipboard on Wayland needs a focused surface.

## Core and addons on Linux

- The core checks already run on `ubuntu-latest` (CI job `rust`), except
  `pandore-native-tests` and one terminal test, which assume macOS.
- `crates/pandore-core/src/binary.rs` checks Mach-O only and accepts any other
  binary unread: add the ELF check before the native tier is enabled on Linux
  (PORTING.md section 4).
- Whether `setrlimit` is enforced on Linux is untested.
- The terminal addon uses a POSIX pseudo-terminal and should build as is.

## Files to add

- `build.sh` with `build`, `test` and `package` (contract in
  [../README.md](../README.md)). CI turns on when it exists.
- The shell sources, its tests and its translations of the host keys
  (English and French), with a localization check.
- `.gitignore` entries for `shells/linux/build` and the toolkit's build
  folders, in the root `.gitignore`.
