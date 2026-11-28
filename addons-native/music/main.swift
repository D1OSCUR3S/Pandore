// Music, a reference native addon for Pandore (Swift).
//
// It shows what the Music app plays and controls it, through Apple Events
// sent by /usr/bin/osascript (documented). It links only the native SDK's C
// ABI (CPandoreNative), never a Pandore shell module, so the shell can change
// without breaking it. `media.now-playing` and `media.control` are taken from
// the OS: Pandore cannot limit them, and the addon only respects the
// `media.control` toggle because it chooses to.

import CPandoreNative
import Foundation

/// The last state read from the Music app. Touched on the work queue only.
struct Now {
    var status = "music.not-running"
    var title: String?
    var artist: String?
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

// `application "Music" is running` does not start Music.
let readScript = """
if application "Music" is running then
  tell application "Music"
    if player state is stopped then return "stopped"
    return (player state as text) & linefeed & (name of current track) & linefeed & (artist of current track)
  end tell
end if
return "not-running"
"""

func refresh() {
    work.async {
        switch osascript(readScript) {
        case .success("not-running"): now = Now(status: "music.not-running")
        case .success("stopped"): now = Now(status: "music.stopped")
        case let .success(text):
            let parts = text.components(separatedBy: "\n")
            now = Now(status: parts.first == "paused" ? "music.paused" : "music.playing",
                      title: parts.count > 1 ? parts[1] : nil, artist: parts.count > 2 ? parts[2] : nil)
        case let .failure(e) where e.number == -1743: now = Now(status: "music.not-allowed")
        case .failure: now = Now(status: "music.error")
        }
        render()
    }
}

func control(_ command: String) {
    let (_, granted) = call("granted", ["name": "media.control"])
    guard granted as? Bool == true else { return }
    work.async {
        _ = osascript("tell application \"Music\" to \(command)")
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
    case ("widget", "previous"): control("previous track")
    case ("widget", "play-pause"): control("playpause")
    case ("widget", "next"): control("next track")
    default: break
    }
})
exit(pandore_native_run(&addon))
