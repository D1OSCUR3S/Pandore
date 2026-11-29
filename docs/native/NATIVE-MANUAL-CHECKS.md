# Step 6: manual checks on a real Mac

> Manual checklist of Step 6, filled by the owner. Decisions:
> [DECISIONS.md](../DECISIONS.md). Step status: [ROADMAP.md](../ROADMAP.md).

Checks for the owner. Every item is **unverified** until its result is filled
in. Plan: [NATIVE-PLAN.md](NATIVE-PLAN.md). Findings:
[NATIVE-FINDINGS.md](NATIVE-FINDINGS.md).

Nothing here was seen by the agent: Gatekeeper, the download quarantine,
system prompts and the confirmation window on screen need a person.

The download quarantine is verified **only** through a real browser download.
Never set or remove the `com.apple.quarantine` attribute by hand for these
checks: that would test something other than what users get.

## Setup

1. From the repository root: `shells/macos/build.sh native-archive`. It builds
   everything and writes `shells/macos/build/native/pandore-terminal.zip` and
   `pandore-music.zip`.
2. Serve the archives on this Mac only:
   `cd shells/macos/build/native && python3 -m http.server 8765 --bind 127.0.0.1`.
3. Start Pandore in another terminal: `shells/macos/build.sh run`. Lines that
   start with `[pandore]` and `pandore-core:` are the logs.
4. Clean state: quit Pandore, delete
   `~/Library/Application Support/io.github.d1oscur3s.pandore`.

| Field | Value |
|---|---|
| Machine | |
| macOS | |
| Browser and version | |
| System language | |

## Checks

| # | Setup | Steps | Expected | Result |
|---|---|---|---|---|
| 1 | Server running | In Safari, open `http://127.0.0.1:8765/pandore-terminal.zip`. Open the Downloads folder and double-click the zip (Archive Utility). | A folder `terminal` appears. | |
| 2 | After 1 | In Terminal: `xattr -l ~/Downloads/terminal/bin/pandore-terminal` (read only). | Note whether `com.apple.quarantine` is listed on the extracted binary. | Owner, 2026-11-28: listed, `0083;…;Safari;…`, plus `com.apple.provenance`. Archive Utility kept the attribute on the extracted binary. |
| 3 | After 1 | Pandore settings, Import Addon…, pick `~/Downloads/terminal`. | The confirmation shows, in red at the top, the native warning and "This program is not confined by macOS…". Then "Programs shipped: macOS, arm64 (this Mac)", Signature "Signed without an identity (ad hoc)", Hardened Runtime "no", App Sandbox entitlement "no", "Marked as downloaded" matching item 2, a SHA-256. "Run programs in a terminal" carries the orange line "Taken directly from the system: Pandore cannot limit it." Install is greyed until the checkbox is ticked. | |
| 4 | After 3 | Tick the checkbox, click Install. | Either the terminal starts (Terminal in the panel, a `$` prompt), or a notice in its place. Note which notice and any macOS dialog (Gatekeeper). Nothing is allowed or removed by hand. | Owner, 2026-11-28 (partial): Gatekeeper blocked the start with the dialog "“pandore-terminal” Not Opened. Apple could not verify…". Pandore's notice: "The addon stopped answering and was ended." (`addon.failure.unresponsive`; log `pandore-core: org.pandore.terminal failed: Unresponsive`). Pandore kept running, one failure counted. Seen by the agent: the pinned SHA-256 and `ad-hoc` match `shasum -a 256` and `codesign -dv`. **Problem**: the notice blamed the addon while macOS blocked it; fixed (findings, "Gatekeeper block reads as a hang"), to run again: expected the orange "This program was downloaded…" line in the confirmation, then "The addon did not start in time…". |
| 5 | Terminal running | Type `echo hi` in the field, Return. | `hi` appears under the command. | Owner, 2026-11-28 (local package): works; `ls` showed the package folder, the addon now starts the shell in the home folder. Layout looks odd (addon UI, not the core). |
| 6 | | Type `sleep 100`, Return, then press Interrupt. | The prompt comes back. | |
| 7 | Clipboard toggle on at install | Press Copy, paste in TextEdit. | The output text. | |
| 8 | | Type `exit`, Return. | "The shell ended." and a Restart button; Restart gives a new prompt. | |
| 9 | Terminal running | In Terminal: `pgrep -fl pandore-terminal`. Then disable the addon in the settings and run it again. | One process while enabled; none after disable. | |
| 10 | Same as 1 to 4 | Without the browser: import `shells/macos/build/native/terminal` directly. | "Marked as downloaded: no". Compare with 3 and 4. | |
| 11 | Terminal installed from a copy of the package, then disabled | Append one byte to the copy's binary: `printf x >> <copy>/bin/pandore-terminal`, then enable the addon. | Notice "The program of this addon changed since you confirmed it…", then a new confirmation with the native warning. Cancel keeps it disabled; it does not run (check with `pgrep`). | |
| 11b | Music installed from a copy of its package, then disabled | Append one byte to the copy's `lib/nowplaying.dylib`, then enable. | Same as 11: "The program of this addon changed…", a new confirmation, nothing runs before the answer. | |
| 12 | Signature states | Copy the terminal package three times. Leave one as built (ad hoc). Strip one: `codesign --remove-signature <copy>/bin/pandore-terminal`. Break one: sign it, then append a byte. Import each. | Ad hoc: "Signed without an identity". Stripped: "Not signed". Broken: refused with "The program's signature is broken…", nothing installed. Note whether macOS lets the unsigned one start. | |
| 13 | Valid identity (only if the owner has one; do not create one for this) | Sign a copy with that identity and import it. | "Signed" and the Team ID shown as reported. | |
| 14 | Music | Download `pandore-music.zip` with Safari, extract, import. | Confirmation as in 3; both media permissions carry the orange line. | |
| 15 | Music installed, Music app closed | Open the panel. | "The Music app is not open." No Automation prompt. | |
| 16 | | Open the Music app (not another player: Deezer and other non-scriptable apps are not read, see findings) and play a song. Wait 2 s. | Note the Automation prompt: which app it names (Pandore, osascript, or another). After allowing: title and artist. After refusing: "macOS did not allow access…". | |
| 16b | Music app closed, Deezer (or another player) playing | Open the panel, wait 2 s. | The title and artist from the system Now Playing, no control buttons (DECISIONS.md exception). | |
| 17 | media.control granted | Press Next, Play or pause. | Music changes track or pauses. With the toggle off, no buttons. | Owner, 2026-11-29: works with Spotify, the Music app and Deezer (system route), toggle turned on in the addon list; the panel updates with a visible delay. |
| 18 | Revoke | In System Settings, Privacy and Security, Automation, turn off the entry from item 16. | The addon shows the "did not allow" text within a few seconds. | |
| 19 | Crash recovery | Import the crash fixture package written by `cargo test -p pandore-native-tests` (under the system temporary folder, `pandore-testshell/<pid>-native-*/org.example.crash`), confirm. Enable it again twice from the settings. | "The addon was ended by the system (signal 6)." each time; Pandore stays up; the third failure shows it quarantined; enabling again asks for the warning first. | |
| 20 | Hang | Same with the hang fixture (`org.example.hang`). | After about 5 s: "The addon stopped answering and was ended." `pgrep` finds no fixture process. | |
| 21 | Wrong architecture | Import the `org.example.lie` package from the same test run. | Badge macOS "Does not work", reason "no code for this processor"; enabling refused; never started. | |
| 22 | System language French | Repeat 3 and 15. | Every visible text French; no key shown. | |
| 23 | VoiceOver on | Move through the confirmation window of 3. | Each warning, binary line and signature row is read. | |
| 24 | An imported addon (terminal or AI chat) with stored data | Settings, Uninstall… on it, read the alert, confirm. | The alert says the import folder is kept. The addon leaves the list, its import folder is still there, `ls ~/Library/Application\ Support/io.github.d1oscur3s.pandore/addons/` no longer lists its id, and for AI chat Keychain Access no longer shows its item. Importing the folder again asks for confirmation again. Bundled Notes has no Uninstall button. | |

## Not covered here

- Notarization and Developer ID distribution (out of scope).
- An Intel Mac (`x86_64`): the shell reports `arm64` only.
- Linux and Windows.
