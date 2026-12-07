// Volume and brightness, a reference native addon for Pandore (Swift).
//
// It takes the volume, mute and brightness keys before macOS sees them, so
// the system popup does not show, sets the level itself and shows it beside
// the closed notch (`transient_show`, `ui.transient`).
//
// - Keys: an active event tap on system-defined events (documented CGEvent
//   API). macOS allows it only when Pandore has the Accessibility permission.
//   A press is owned whole, at key-down: its repeats and key-up go with it.
//   Presses with command, control or option stay with macOS.
// - Volume: Core Audio, the default output device's virtual main volume and
//   mute (documented).
// - Brightness: DisplayServices, a private framework loaded at run time
//   (exception in docs/DECISIONS.md, 2026-12-01). Where it or its symbols are
//   missing, the brightness keys stay with macOS.
//
// `input.media-keys`, `audio.volume` and `display.brightness` are taken from
// the OS: Pandore cannot limit them. The addon checks the grants because it
// chooses to. It links only the native SDK's C ABI, never a shell module.

import AppKit
import AudioToolbox
import CoreAudio
import CPandoreNative
import Foundation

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

func granted(_ capability: String) -> Bool {
    call("granted", ["name": capability]).1 as? Bool == true
}

func key(_ k: String) -> [String: Any] { ["key": k] }

// MARK: - Volume (Core Audio)

enum Volume {
    static func outputDevice() -> AudioObjectID? {
        var address = AudioObjectPropertyAddress(mSelector: kAudioHardwarePropertyDefaultOutputDevice,
                                                 mScope: kAudioObjectPropertyScopeGlobal,
                                                 mElement: kAudioObjectPropertyElementMain)
        var device = AudioObjectID(kAudioObjectUnknown)
        var size = UInt32(MemoryLayout<AudioObjectID>.size)
        let status = AudioObjectGetPropertyData(AudioObjectID(kAudioObjectSystemObject), &address, 0, nil, &size, &device)
        return status == noErr && device != kAudioObjectUnknown ? device : nil
    }

    static func address(_ selector: AudioObjectPropertySelector) -> AudioObjectPropertyAddress {
        AudioObjectPropertyAddress(mSelector: selector, mScope: kAudioDevicePropertyScopeOutput,
                                   mElement: kAudioObjectPropertyElementMain)
    }

    static func settable(_ device: AudioObjectID, _ selector: AudioObjectPropertySelector) -> Bool {
        var a = address(selector)
        var settable: DarwinBoolean = false
        return AudioObjectHasProperty(device, &a)
            && AudioObjectIsPropertySettable(device, &a, &settable) == noErr && settable.boolValue
    }

    static func level(_ device: AudioObjectID) -> Float? {
        var a = address(kAudioHardwareServiceDeviceProperty_VirtualMainVolume)
        var value: Float32 = 0
        var size = UInt32(MemoryLayout<Float32>.size)
        return AudioObjectGetPropertyData(device, &a, 0, nil, &size, &value) == noErr ? value : nil
    }

    static func setLevel(_ device: AudioObjectID, _ level: Float) {
        var a = address(kAudioHardwareServiceDeviceProperty_VirtualMainVolume)
        var value = Float32(min(max(level, 0), 1))
        AudioObjectSetPropertyData(device, &a, 0, nil, UInt32(MemoryLayout<Float32>.size), &value)
    }

    static func muted(_ device: AudioObjectID) -> Bool {
        var a = address(kAudioDevicePropertyMute)
        var value: UInt32 = 0
        var size = UInt32(MemoryLayout<UInt32>.size)
        return AudioObjectGetPropertyData(device, &a, 0, nil, &size, &value) == noErr && value != 0
    }

    static func setMuted(_ device: AudioObjectID, _ muted: Bool) {
        var a = address(kAudioDevicePropertyMute)
        var value: UInt32 = muted ? 1 : 0
        AudioObjectSetPropertyData(device, &a, 0, nil, UInt32(MemoryLayout<UInt32>.size), &value)
    }
}

// MARK: - Brightness (DisplayServices, private: DECISIONS.md exception)

enum Brightness {
    typealias Get = @convention(c) (UInt32, UnsafeMutablePointer<Float>) -> Int32
    typealias Set = @convention(c) (UInt32, Float) -> Int32

    nonisolated(unsafe) static let handle = dlopen(
        "/System/Library/PrivateFrameworks/DisplayServices.framework/DisplayServices", RTLD_LAZY)
    static let getter: Get? = symbol("DisplayServicesGetBrightness")
    static let setter: Set? = symbol("DisplayServicesSetBrightness")

    static func symbol<T>(_ name: String) -> T? {
        guard let handle, let pointer = dlsym(handle, name) else { return nil }
        return unsafeBitCast(pointer, to: T.self)
    }

    /// The built-in panel, if it is on.
    static func display() -> CGDirectDisplayID? {
        var ids = [CGDirectDisplayID](repeating: 0, count: 8)
        var count: UInt32 = 0
        guard CGGetOnlineDisplayList(8, &ids, &count) == .success else { return nil }
        return ids.prefix(Int(count)).first { CGDisplayIsBuiltin($0) != 0 && CGDisplayIsActive($0) != 0 }
    }

    static func level(_ display: CGDirectDisplayID) -> Float? {
        var value: Float = 0
        guard let getter, getter(display, &value) == 0 else { return nil }
        return value
    }

    static var available: Bool { getter != nil && setter != nil && display().flatMap(level) != nil }
}

// MARK: - Keys

/// The media keys, as `NX_KEYTYPE_*` in IOKit's ev_keymap.h.
enum MediaKey: Int {
    case volumeUp = 0, volumeDown = 1, brightnessUp = 2, brightnessDown = 3, mute = 7
}

/// One step, as macOS: sixteen per full range.
let step: Float = 1.0 / 16

/// Shows a level beside the closed notch for a moment.
func show(icon: String, level: Float) {
    let percent = Int((level * 100).rounded())
    call("transient_show", [
        "leading": [["type": "icon", "name": icon],
                    ["type": "text", "text": ["value": "\(percent)%"], "weight": "bold"]],
        "trailing": [["type": "meter", "value": Double(min(max(level, 0), 1))]],
        "duration_ms": 1500,
    ])
}

/// The speaker with one, two or three waves, by thirds; crossed out at zero.
func volumeIcon(_ level: Float) -> String {
    level <= 0 ? "volume-mute" : level < 1.0 / 3 ? "volume-low" : level < 2.0 / 3 ? "volume" : "volume-high"
}

/// What the tap decided. Touched on the tap thread only.
nonisolated(unsafe) var owned = Swift.Set<Int>()
nonisolated(unsafe) var brightnessAllowed = false
nonisolated(unsafe) var tap: CFMachPort?
let ui = DispatchQueue(label: "pandore.hud")

/// Handles one press it owns. Returns false to leave it to macOS.
func handle(_ key: MediaKey) -> Bool {
    switch key {
    case .volumeUp, .volumeDown, .mute:
        guard let device = Volume.outputDevice() else { return false }
        if key == .mute {
            guard Volume.settable(device, kAudioDevicePropertyMute) else { return false }
            let muted = !Volume.muted(device)
            Volume.setMuted(device, muted)
            let level = Volume.level(device) ?? 0
            ui.async { show(icon: volumeIcon(muted ? 0 : level), level: muted ? 0 : level) }
            return true
        }
        guard Volume.settable(device, kAudioHardwareServiceDeviceProperty_VirtualMainVolume),
              let current = Volume.level(device) else { return false }
        // Steps land on the sixteenths, like macOS.
        let steps = (current / step).rounded() + (key == .volumeUp ? 1 : -1)
        let level = min(max(steps * step, 0), 1)
        Volume.setLevel(device, level)
        // A volume key unmutes, as in macOS.
        if Volume.settable(device, kAudioDevicePropertyMute), Volume.muted(device) { Volume.setMuted(device, false) }
        ui.async { show(icon: volumeIcon(level), level: level) }
        return true
    case .brightnessUp, .brightnessDown:
        guard brightnessAllowed, let setter = Brightness.setter, let display = Brightness.display(),
              let current = Brightness.level(display) else { return false }
        let steps = (current / step).rounded() + (key == .brightnessUp ? 1 : -1)
        let level = min(max(steps * step, 0), 1)
        guard setter(display, level) == 0 else { return false }
        ui.async { show(icon: "brightness", level: level) }
        return true
    }
}

let systemDefined = CGEventType(rawValue: UInt32(NSEvent.EventType.systemDefined.rawValue))!

nonisolated(unsafe) let callback: CGEventTapCallBack = { _, type, event, _ in
    if type == .tapDisabledByTimeout || type == .tapDisabledByUserInput {
        if let tap { CGEvent.tapEnable(tap: tap, enable: true) }
        return Unmanaged.passUnretained(event)
    }
    // Subtype 8: the auxiliary control buttons (media keys).
    guard type == systemDefined, let ns = NSEvent(cgEvent: event), ns.subtype.rawValue == 8,
          let key = MediaKey(rawValue: (ns.data1 & 0xFFFF_0000) >> 16)
    else { return Unmanaged.passUnretained(event) }
    let state = (ns.data1 & 0xFF00) >> 8
    let isRepeat = ns.data1 & 0x1 != 0
    switch state {
    case 0x0A:
        let mine = owned.contains(key.rawValue)
        // Ownership is decided at key-down only: a repeat of a press left
        // to macOS stays with macOS.
        if isRepeat && !mine { return Unmanaged.passUnretained(event) }
        if !isRepeat {
            owned.remove(key.rawValue)
            if !event.flags.isDisjoint(with: [.maskCommand, .maskControl, .maskAlternate]) {
                return Unmanaged.passUnretained(event)
            }
        }
        if key == .mute && isRepeat { return nil }
        guard handle(key) else { return mine ? nil : Unmanaged.passUnretained(event) }
        owned.insert(key.rawValue)
        return nil
    case 0x0B:
        return owned.remove(key.rawValue) != nil ? nil : Unmanaged.passUnretained(event)
    default:
        return Unmanaged.passUnretained(event)
    }
}

/// Starts the tap on its own thread. False when macOS refused it (no
/// Accessibility permission for Pandore).
func startTap() -> Bool {
    let made = DispatchSemaphore(value: 0)
    nonisolated(unsafe) var ok = false
    Thread {
        guard let port = CGEvent.tapCreate(tap: .cgSessionEventTap, place: .headInsertEventTap,
                                           options: .defaultTap,
                                           eventsOfInterest: CGEventMask(1) << CGEventMask(systemDefined.rawValue),
                                           callback: callback, userInfo: nil) else {
            made.signal()
            return
        }
        tap = port
        ok = true
        CFRunLoopAddSource(CFRunLoopGetCurrent(), CFMachPortCreateRunLoopSource(nil, port, 0), .commonModes)
        CGEvent.tapEnable(tap: port, enable: true)
        made.signal()
        CFRunLoopRun()
    }.start()
    made.wait()
    return ok
}

// MARK: - Panel

nonisolated(unsafe) var running = false

/// While the keys work there is nothing to show: an empty root column means
/// no page, so the addon gets no tab and only shows its transients.
func render() {
    var children: [[String: Any]] = [["type": "text", "text": key("hud.title"), "size": "large", "weight": "bold"]]
    if running {
        children = []
    } else {
        children.append(["type": "text", "text": key("hud.needs-access"), "color": "secondary"])
        children.append(["type": "button", "id": "open-settings", "label": key("hud.open-settings")])
    }
    let data = json(["type": "column", "children": children])
    _ = data.withUnsafeBytes { raw in
        pandore_native_render(raw.bindMemory(to: UInt8.self).baseAddress, raw.count)
    }
}

/// Tries the tap until macOS allows it, then keeps it.
func refresh() {
    guard !running, granted("input.media-keys"), granted("audio.volume") else { return render() }
    brightnessAllowed = granted("display.brightness") && Brightness.available
    running = startTap()
    if running { call("timer_clear", ["id": 1]) } else { askOnce() }
    render()
}

nonisolated(unsafe) var asked = false

/// Shows the macOS Accessibility dialog once per launch. It also adds Pandore
/// to the list in System Settings, so the user only has to switch it on.
func askOnce() {
    guard !asked else { return }
    asked = true
    // "AXTrustedCheckOptionPrompt" is the value of kAXTrustedCheckOptionPrompt.
    _ = AXIsProcessTrustedWithOptions(["AXTrustedCheckOptionPrompt": true] as CFDictionary)
}

var addon = PandoreNativeAddon(ctx: nil, on_event: { _, ptr, len in
    guard let ptr,
          let event = try? JSONSerialization.jsonObject(with: Data(bytes: ptr, count: len)) as? [String: Any]
    else { return }
    switch (event["type"] as? String, event["node"] as? String) {
    case ("start", _):
        refresh()
        // macOS gives no notice when the permission is granted: try again.
        if !running { call("timer_set", ["id": 1, "interval_ms": 3000, "repeat": true]) }
    case ("timer", _), ("grants-changed", _): refresh()
    case ("widget", "open-settings"):
        if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility") {
            NSWorkspace.shared.open(url)
        }
    default: break
    }
})
exit(pandore_native_run(&addon))
