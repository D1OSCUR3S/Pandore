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

import CPandoreNative
import Foundation

/// The last state read. Touched on the work queue only.
struct Now {
    var status = "music.not-running"
    var title: String?
    var artist: String?
    /// The scriptable app it was read from, or nil for the system Now Playing.
    var app: String?
}

nonisolated(unsafe) var now = Now()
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
    var children: [[String: Any]] = [
        ["type": "header", "leading": [["type": "text", "text": key("addon.name"), "weight": "bold"]]],
    ]
    if let title = now.title {
        children.append(["type": "text", "text": value(title), "size": "large"])
        if let artist = now.artist { children.append(["type": "text", "text": value(artist), "color": "secondary"]) }
        if now.status == "music.paused" { children.append(["type": "text", "text": key("music.paused")]) }
    } else {
        children.append(["type": "text", "text": key(now.status), "color": "secondary"])
    }
    let (_, granted) = call("granted", ["name": "media.control"])
    if granted as? Bool == true, now.title != nil {
        children.append(["type": "row", "children": [
            ["type": "button", "id": "previous", "label": key("music.previous")],
            ["type": "button", "id": "play-pause", "label": key("music.play-pause")],
            ["type": "button", "id": "next", "label": key("music.next")],
        ]])
    }
    let data = json(["type": "column", "children": children])
    _ = data.withUnsafeBytes { raw in
        pandore_native_render(raw.bindMemory(to: UInt8.self).baseAddress, raw.count)
    }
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

func read(_ app: String) -> Now {
    switch osascript(readScript(app)) {
    case .success("not-running"): return Now(status: "music.not-running")
    case .success("stopped"): return Now(status: "music.stopped")
    case let .success(text):
        let parts = text.components(separatedBy: "\n")
        return Now(status: parts.first == "paused" ? "music.paused" : "music.playing",
                   title: parts.count > 1 ? parts[1] : nil, artist: parts.count > 2 ? parts[2] : nil, app: app)
    case let .failure(e) where e.number == -1743: return Now(status: "music.not-allowed")
    case .failure: return Now(status: "music.error")
    }
}

func refresh() {
    work.async {
        // A playing app wins, then a paused one, then the system Now Playing.
        let apps = ["Music", "Spotify"].map(read)
        let found = apps.first { $0.status == "music.playing" } ?? apps.first { $0.title != nil }
        // Without a track, keep the Music app's status (not open, not allowed).
        now = found ?? systemNowPlaying() ?? apps[0]
        render()
    }
}

/// The fallback of the DECISIONS.md exception: the system Now Playing, read
/// by nowplaying.dylib inside /usr/bin/perl. Nil when nothing plays or the
/// route stopped working.
func systemNowPlaying(command: Int? = nil) -> Now? {
    let lib = FileManager.default.currentDirectoryPath + "/lib/nowplaying.dylib"
    let p = Process()
    if let command { p.environment = ["PANDORE_NOW_PLAYING_COMMAND": String(command)] }
    p.executableURL = URL(fileURLWithPath: "/usr/bin/perl")
    p.arguments = ["-e", "use DynaLoader; DynaLoader::dl_load_file($ARGV[0], 0) or exit 1;", lib]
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
    return Now(status: fields["playing"] == "1" ? "music.playing" : "music.paused",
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

var addon = PandoreNativeAddon(ctx: nil, on_event: { _, ptr, len in
    guard let ptr,
          let event = try? JSONSerialization.jsonObject(with: Data(bytes: ptr, count: len)) as? [String: Any]
    else { return }
    switch (event["type"] as? String, event["node"] as? String) {
    case ("start", _):
        // Events return at once; Apple Events run on the work queue, so a
        // consent prompt does not hold the event past its deadline.
        work.sync { render() }
        call("timer_set", ["id": 1, "interval_ms": 2000, "repeat": true])
        refresh()
    case ("timer", _), ("grants-changed", _): refresh()
    case ("widget", "previous"): control("previous track", system: 5)
    case ("widget", "play-pause"): control("playpause", system: 2)
    case ("widget", "next"): control("next track", system: 4)
    default: break
    }
})
exit(pandore_native_run(&addon))
