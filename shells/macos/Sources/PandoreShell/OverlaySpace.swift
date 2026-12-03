import AppKit

/// A private SkyLight Space shown above every Space, so a window in it stays
/// fixed on screen while the user swipes between Spaces. Private API, allowed
/// by the DECISIONS.md exception of 2026-12-03. Every symbol is looked up at
/// runtime: if one is missing, `shared` is nil and callers keep the documented
/// behaviour.
@MainActor
final class OverlaySpace {
    private typealias MainConnection = @convention(c) () -> Int32
    private typealias SpaceCreate = @convention(c) (Int32, Int32, CFDictionary?) -> UInt64
    private typealias SpaceSetLevel = @convention(c) (Int32, UInt64, Int32) -> Int32
    private typealias ShowSpaces = @convention(c) (Int32, CFArray) -> Int32
    private typealias AddWindows = @convention(c) (Int32, UInt64, CFArray, Int32) -> Int32

    static let shared = OverlaySpace()

    private let connection: Int32
    private let space: UInt64
    private let addWindows: AddWindows

    private init?() {
        guard let lib = dlopen("/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight", RTLD_LAZY) else { return nil }
        func sym<T>(_ name: String, _: T.Type) -> T? {
            dlsym(lib, name).map { unsafeBitCast($0, to: T.self) }
        }
        guard let main = sym("SLSMainConnectionID", MainConnection.self),
              let create = sym("SLSSpaceCreate", SpaceCreate.self),
              let setLevel = sym("SLSSpaceSetAbsoluteLevel", SpaceSetLevel.self),
              let show = sym("SLSShowSpaces", ShowSpaces.self),
              let add = sym("SLSSpaceAddWindowsAndRemoveFromSpaces", AddWindows.self)
        else { return nil }
        connection = main()
        space = create(connection, 1, nil)
        guard space != 0 else { return nil }
        // Above the Space a swipe animates, below nothing the user needs on top.
        _ = setLevel(connection, space, 100)
        _ = show(connection, [NSNumber(value: space)] as CFArray)
        addWindows = add
    }

    /// Moves the window into the overlay Space. Needs a window server number,
    /// so call it after the window is ordered in.
    func adopt(_ window: NSWindow) {
        guard window.windowNumber > 0 else { return }
        // 7: remove from every other Space the window is in.
        _ = addWindows(connection, space, [NSNumber(value: window.windowNumber)] as CFArray, 7)
    }
}
