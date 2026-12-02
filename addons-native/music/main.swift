// Music, a reference native addon for Pandore (Swift).
//
// It shows what the Music app or Spotify plays and controls it, through
// Apple Events sent by /usr/bin/osascript (documented; both apps publish an
// AppleScript dictionary). It links only the native SDK's C
// ABI (CPandoreNative), never a Pandore shell module, so the shell can change
// without breaking it. `media.now-playing` and `media.control` are taken from
// the OS: Pandore cannot limit them, and the addon only respects the
// `media.control` toggle because it chooses to.
//
// Fallback (exception in docs/DECISIONS.md): when neither app has something
// to show, it reads the system Now Playing (any player) and sends it play,
// pause, next and previous through nowplaying.dylib loaded into /usr/bin/perl.
//
// It reads again only when something changes, not on a timer: the notifications
// Music and Spotify post when their player changes, app launches and quits, and
// a long-lived perl that watches the system Now Playing through the same
// library. If that watcher cannot start or stops, it reads every 2 seconds.

import AppKit
import CPandoreNative
import Foundation
import ImageIO
import UniformTypeIdentifiers

/// What the player is doing. Only `notAllowed` and `error` are shown as text.
enum Status { case notRunning, stopped, paused, playing, notAllowed, error }

/// The last state read. Touched on the work queue only.
struct Now {
    var status = Status.notRunning
    var title: String?
    var artist: String?
    /// The scriptable app it was read from, or nil for the system Now Playing.
    var app: String?
}

nonisolated(unsafe) var now = Now()
/// The cover of the shown track, a base64 JPEG thumbnail, and the track it
/// belongs to. Touched on the work queue only.
nonisolated(unsafe) var artwork: (track: String, data: String?) = ("", nil)
/// Where the players write the cover before it is read back. Never the
/// package folder, which can be inside the signed app.
let artworkFile = NSTemporaryDirectory() + "pandore-music-artwork"
let work = DispatchQueue(label: "pandore.music")

func json(_ value: Any) -> Data {
    (try? JSONSerialization.data(withJSONObject: value)) ?? Data("{}".utf8)
}

@discardableResult
func call(_ name: String, _ args: [String: Any]) -> (Int32, Any?) {
    let data = json(args)
    var out = PandoreNativeBytes(ptr: nil, len: 0)
    let code = data.withUnsafeBytes { raw in
        pandore_native_call(name, raw.bindMemory(to: UInt8.self).baseAddress, raw.count, &out)
    }
    guard code == 0, let ptr = out.ptr else { return (code, nil) }
    let result = try? JSONSerialization.jsonObject(with: Data(bytes: ptr, count: out.len), options: .fragmentsAllowed)
    pandore_native_bytes_free(out)
    return (code, result)
}

func key(_ k: String) -> [String: Any] { ["key": k] }
func value(_ v: String) -> [String: Any] { ["value": v] }

func render() {
    var children: [[String: Any]] = []
    if let title = now.title {
        let playing = now.status == .playing
        // Beside the notch, where the user placed them: the cover and the bars.
        if let art = artwork.data {
            children.append(["type": "wing", "id": "cover", "children": [["type": "image", "data": art, "size": 24]]])
        }
        children.append(["type": "wing", "id": "bars", "children": [["type": "visualizer", "active": playing]]])
        var info: [[String: Any]] = [["type": "text", "text": value(title), "size": "large", "weight": "bold", "marquee": true]]
        if let artist = now.artist { info.append(["type": "text", "text": value(artist), "color": "secondary", "marquee": true]) }
        if !playing { info.append(["type": "text", "text": key("music.paused"), "size": "small", "color": "secondary"]) }
        let (_, granted) = call("granted", ["name": "media.control"])
        if granted as? Bool == true {
            info.append(["type": "row", "children": [
                ["type": "button", "id": "previous", "label": key("music.previous"), "icon": "previous"],
                ["type": "button", "id": "play-pause", "label": key("music.play-pause"), "icon": playing ? "pause" : "play"],
                ["type": "button", "id": "next", "label": key("music.next"), "icon": "next"],
            ]])
        }
        var row: [[String: Any]] = []
        if let art = artwork.data { row.append(["type": "image", "data": art, "size": 112]) }
        row.append(["type": "column", "children": info])
        children.append(["type": "row", "children": row])
    } else {
        // Same layout as a track, without wings, artist or buttons.
        var info: [[String: Any]] = [["type": "text", "text": key("music.none"), "size": "large", "weight": "bold"]]
        if let problem = [Status.notAllowed: "music.not-allowed", .error: "music.error"][now.status] {
            info.append(["type": "text", "text": key(problem), "size": "small", "color": "secondary", "marquee": true])
        }
        children.append(["type": "row", "children": [
            ["type": "image", "path": "placeholder.svg", "size": 112],
            ["type": "column", "children": info],
        ]])
    }
    let data = json(["type": "column", "children": children])
    _ = data.withUnsafeBytes { raw in
        pandore_native_render(raw.bindMemory(to: UInt8.self).baseAddress, raw.count)
    }
}

/// A small JPEG of the cover, base64: the tree carries it as text, so it must
/// stay well under the core's 64 KiB string limit.
func thumbnail(_ data: Data) -> String? {
    let options = [kCGImageSourceCreateThumbnailFromImageAlways: true,
                   kCGImageSourceThumbnailMaxPixelSize: 240] as CFDictionary
    guard let source = CGImageSourceCreateWithData(data as CFData, nil),
          let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options) else { return nil }
    let out = NSMutableData()
    guard let dest = CGImageDestinationCreateWithData(out, UTType.jpeg.identifier as CFString, 1, nil) else { return nil }
    CGImageDestinationAddImage(dest, image, [kCGImageDestinationLossyCompressionQuality: 0.75] as CFDictionary)
    guard CGImageDestinationFinalize(dest) else { return nil }
    return (out as Data).base64EncodedString()
}

/// Reads the cover again only when the track changed. The Music app writes
/// its artwork to a file; Spotify gives a URL on its own server, downloaded
/// here; the system Now Playing wrote the file during the read already.
func updateArtwork() {
    guard let title = now.title else { artwork = ("", nil); return }
    let track = [now.app ?? "system", title, now.artist ?? ""].joined(separator: "\n")
    // The system Now Playing often gets the cover after the title: read the
    // file again while it is missing (cheap, the read wrote it already).
    guard track != artwork.track || (now.app == nil && artwork.data == nil) else { return }
    var bytes: Data?
    switch now.app {
    case "Music":
        try? FileManager.default.removeItem(atPath: artworkFile)
        let script = """
        tell application "Music" to set d to raw data of artwork 1 of current track
        set f to open for access POSIX file "\(artworkFile)" with write permission
        write d to f
        close access f
        """
        if case .success = osascript(script) { bytes = FileManager.default.contents(atPath: artworkFile) }
    case "Spotify":
        if case let .success(link) = osascript("tell application \"Spotify\" to artwork url of current track"),
           let url = URL(string: link), url.scheme == "https" {
            bytes = download(url)
        }
    default:
        bytes = FileManager.default.contents(atPath: artworkFile)
    }
    artwork = (track, bytes.flatMap(thumbnail))
}

/// Downloads a cover, giving up after a few seconds: it runs on the work
/// queue, so a slow network would otherwise hold every refresh.
func download(_ url: URL) -> Data? {
    nonisolated(unsafe) var result: Data?
    let done = DispatchSemaphore(value: 0)
    let task = URLSession.shared.dataTask(with: URLRequest(url: url, timeoutInterval: 3)) { data, response, _ in
        if (response as? HTTPURLResponse)?.statusCode == 200 { result = data }
        done.signal()
    }
    task.resume()
    // The request timeout resets on each packet: cap the whole download too.
    guard done.wait(timeout: .now() + 5) == .success else {
        task.cancel()
        return nil
    }
    return result
}

/// Runs one AppleScript with osascript. Returns its output, or the AppleScript
/// error number found in its error text.
struct ScriptError: Error { let number: Int }

func osascript(_ source: String) -> Result<String, ScriptError> {
    let p = Process()
    p.executableURL = URL(fileURLWithPath: "/usr/bin/osascript")
    p.arguments = ["-e", source]
    let out = Pipe(), err = Pipe()
    p.standardOutput = out
    p.standardError = err
    do { try p.run() } catch { return .failure(ScriptError(number: 0)) }
    p.waitUntilExit()
    let text = String(decoding: out.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
    if p.terminationStatus == 0 { return .success(text.trimmingCharacters(in: .whitespacesAndNewlines)) }
    let message = String(decoding: err.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
    let number = message.range(of: #"\((-?\d+)\)"#, options: .regularExpression)
        .flatMap { Int(message[$0].dropFirst().dropLast()) } ?? 0
    return .failure(ScriptError(number: number))
}

/// Both apps answer the same words. `application "X" is running` does not
/// start the app.
func readScript(_ app: String) -> String {
    """
    if application "\(app)" is running then
      tell application "\(app)"
        if player state is stopped then return "stopped"
        return (player state as text) & linefeed & (name of current track) & linefeed & (artist of current track)
      end tell
    end if
    return "not-running"
    """
}

func read(_ app: String, bundle: String) -> Now {
    // Most ticks find no player open: answer without starting osascript.
    // The script still checks, in case the app quits in between.
    if NSRunningApplication.runningApplications(withBundleIdentifier: bundle).isEmpty {
        return Now(status: .notRunning)
    }
    switch osascript(readScript(app)) {
    case .success("not-running"): return Now(status: .notRunning)
    case .success("stopped"): return Now(status: .stopped)
    case let .success(text):
        let parts = text.components(separatedBy: "\n")
        return Now(status: parts.first == "paused" ? .paused : .playing,
                   title: parts.count > 1 ? parts[1] : nil, artist: parts.count > 2 ? parts[2] : nil, app: app)
    case let .failure(e) where e.number == -1743: return Now(status: .notAllowed)
    case .failure: return Now(status: .error)
    }
}

/// Set on the work queue once the host sent `start`: before it, nothing may be rendered.
nonisolated(unsafe) var started = false
/// A read is already waiting on the work queue.
nonisolated(unsafe) var pending = false

/// Reads and renders soon. Changes come in bursts (several notifications for
/// one new track): they share one read.
func refresh() {
    work.async {
        guard started, !pending else { return }
        pending = true
        work.asyncAfter(deadline: .now() + 0.2) { pending = false; readAll() }
    }
}

/// Reads the players and renders. On the work queue.
func readAll() {
    // A playing app wins, then a paused one, then the system Now Playing.
    let apps = [("Music", "com.apple.Music"), ("Spotify", "com.spotify.client")].map { read($0, bundle: $1) }
    let found = apps.first { $0.status == .playing } ?? apps.first { $0.title != nil }
    // Without a track, keep the Music app's status (not open, not allowed).
    now = found ?? systemNowPlaying() ?? apps[0]
    updateArtwork()
    render()
}

/// The fallback of the DECISIONS.md exception: the system Now Playing, read
/// by nowplaying.dylib inside /usr/bin/perl. Nil when nothing plays or the
/// route stopped working.
func systemNowPlaying(command: Int? = nil) -> Now? {
    let lib = FileManager.default.currentDirectoryPath + "/lib/nowplaying.dylib"
    let p = Process()
    var env = ["PANDORE_NOW_PLAYING_ARTWORK": artworkFile]
    if let command { env["PANDORE_NOW_PLAYING_COMMAND"] = String(command) }
    p.environment = env
    p.executableURL = URL(fileURLWithPath: "/usr/bin/perl")
    p.arguments = ["-e", """
        use DynaLoader; my $l = DynaLoader::dl_load_file($ARGV[0], 0) or exit 1;
        my $f = DynaLoader::dl_find_symbol($l, "pandore_now_playing") or exit 1;
        DynaLoader::dl_install_xsub("main::now_playing", $f); now_playing();
        """, lib]
    let out = Pipe()
    p.standardOutput = out
    p.standardError = FileHandle.nullDevice
    do { try p.run() } catch { return nil }
    let text = String(decoding: out.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
    p.waitUntilExit()
    var fields: [String: String] = [:]
    for line in text.split(separator: "\n") {
        let pair = line.split(separator: "=", maxSplits: 1)
        if pair.count == 2 { fields[String(pair[0])] = String(pair[1]) }
    }
    guard let title = fields["title"], !title.isEmpty else { return nil }
    return Now(status: fields["playing"] == "1" ? .playing : .paused,
               title: title, artist: fields["artist"])
}

/// `script` for a scriptable app; `system` is the MediaRemote command for the
/// system Now Playing (2 toggle, 4 next, 5 previous).
func control(_ script: String, system: Int) {
    let (_, granted) = call("granted", ["name": "media.control"])
    guard granted as? Bool == true else { return }
    work.async {
        if let app = now.app {
            _ = osascript("tell application \"\(app)\" to \(script)")
        } else {
            _ = systemNowPlaying(command: system)
        }
    }
    refresh()
}

/// The system Now Playing watcher; its input is held open, so it ends with the addon.
nonisolated(unsafe) var watcher: Process?
nonisolated(unsafe) var watcherInput: Pipe?

/// Starts `pandore_now_playing_watch` in /usr/bin/perl (DECISIONS.md exception).
/// Each `changed` line asks for a read. When it ends, or cannot start, the
/// addon falls back to reading every 2 seconds.
func watch() {
    let lib = FileManager.default.currentDirectoryPath + "/lib/nowplaying.dylib"
    let p = Process()
    p.environment = [:]
    p.executableURL = URL(fileURLWithPath: "/usr/bin/perl")
    p.arguments = ["-e", """
        use DynaLoader; my $l = DynaLoader::dl_load_file($ARGV[0], 0) or exit 1;
        my $f = DynaLoader::dl_find_symbol($l, "pandore_now_playing_watch") or exit 1;
        DynaLoader::dl_install_xsub("main::watch", $f); watch();
        """, lib]
    let input = Pipe(), out = Pipe()
    p.standardInput = input
    p.standardOutput = out
    p.standardError = FileHandle.nullDevice
    out.fileHandleForReading.readabilityHandler = { h in
        if h.availableData.isEmpty { h.readabilityHandler = nil } else { refresh() }
    }
    p.terminationHandler = { _ in
        call("timer_set", ["id": 1, "interval_ms": 2000, "repeat": true])
        refresh()
    }
    do { try p.run() } catch {
        call("timer_set", ["id": 1, "interval_ms": 2000, "repeat": true])
        return
    }
    watcher = p
    watcherInput = input
}

/// Music and Spotify post these when the track or the play state changes
/// (DistributedNotificationCenter, delivered on the main run loop).
for name in ["com.apple.Music.playerInfo", "com.spotify.client.PlaybackStateChanged"] {
    DistributedNotificationCenter.default().addObserver(forName: Notification.Name(name), object: nil, queue: nil) { _ in refresh() }
}
/// A player that opens or quits changes what is shown.
for name in [NSWorkspace.didLaunchApplicationNotification, NSWorkspace.didTerminateApplicationNotification] {
    NSWorkspace.shared.notificationCenter.addObserver(forName: name, object: nil, queue: nil) { n in
        let id = (n.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication)?.bundleIdentifier
        if id == "com.apple.Music" || id == "com.spotify.client" { refresh() }
    }
}

/// Built in a function: a closure written at the top level of main.swift is
/// isolated to the main thread, and events come on another thread.
func makeAddon() -> PandoreNativeAddon {
    PandoreNativeAddon(ctx: nil, on_event: { _, ptr, len in
        guard let ptr,
              let event = try? JSONSerialization.jsonObject(with: Data(bytes: ptr, count: len)) as? [String: Any]
        else { return }
        switch (event["type"] as? String, event["node"] as? String) {
        case ("start", _):
            // Events return at once; Apple Events run on the work queue, so a
            // consent prompt does not hold the event past its deadline.
            work.sync { render(); started = true }
            watch()
            refresh()
        case ("timer", _), ("grants-changed", _): refresh()
        case ("widget", "previous"): control("previous track", system: 5)
        case ("widget", "play-pause"): control("playpause", system: 2)
        case ("widget", "next"): control("next track", system: 4)
        default: break
        }
    })
}

// Events come on this thread; the main thread runs the run loop the
// notifications above need.
Thread {
    var addon = makeAddon()
    exit(pandore_native_run(&addon))
}.start()
RunLoop.main.run()
