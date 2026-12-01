import CPandore
import Foundation
import PandoreShellCore

/// The core behind the C ABI (crates/pandore-ffi/include/pandore.h).
///
/// Threading (docs/DECISIONS.md, "Rust to Swift bridge"): `deliver` and the
/// service callbacks run on core and addon threads. `deliver` copies the
/// bytes and hops to the main actor; services never wait for the main
/// thread, so `pandore_free`, which joins those threads, cannot deadlock.
final class Bridge: @unchecked Sendable {
    // Written once on the main actor before the first callback, read after.
    private var handle: OpaquePointer?
    private let onMessage: @MainActor (ShellMessage) -> Void
    let services = Services()

    init(onMessage: @escaping @MainActor (ShellMessage) -> Void) {
        self.onMessage = onMessage
    }

    /// Starts the core. `self` must stay alive until `stop` has completed.
    @MainActor
    func start() -> Bool {
        let fm = FileManager.default
        let support = fm.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
            .appendingPathComponent(Bundle.main.bundleIdentifier ?? "io.github.d1oscur3s.pandore")
        let bundled = Bundle.main.resourceURL?.appendingPathComponent("addons")
        let config: [String: Any] = [
            "data_dir": support.path,
            "bundled_dir": bundled.map { $0.path } ?? NSNull(),
            "user_locales": Locale.preferredLanguages,
            "os": "macos",
            "arch": "arm64",
            // Service-backed capabilities are kept only if their callback is set.
            "provided": ["ui.text-input", "ui.transient", "clipboard.write", "storage.secret", "net.http", "system.metrics"],
        ]
        let json = try! JSONSerialization.data(withJSONObject: config)
        var cb = PandoreCallbacks()
        cb.ctx = Unmanaged.passUnretained(self).toOpaque()
        cb.deliver = { ctx, ptr, len in
            guard let ctx, let ptr else { return }
            let data = Data(bytes: ptr, count: len)
            let bridge = Unmanaged<Bridge>.fromOpaque(ctx).takeUnretainedValue()
            DispatchQueue.main.async {
                MainActor.assumeIsolated { bridge.receive(data) }
            }
        }
        services.install(into: &cb)
        Inspector.install(into: &cb)
        handle = json.withUnsafeBytes { raw in
            withUnsafePointer(to: &cb) { cbp in
                pandore_start(raw.bindMemory(to: UInt8.self).baseAddress, raw.count, cbp)
            }
        }
        if handle == nil { log.error("core did not start") }
        return handle != nil
    }

    @MainActor
    private func receive(_ data: Data) {
        do {
            onMessage(try ShellMessage.decode(data))
        } catch {
            log.error("cannot decode a core message: \(error)")
        }
    }

    @MainActor
    func send(_ input: ShellInput) {
        guard let handle else { return }
        let data = input.json()
        let status = data.withUnsafeBytes { raw in
            pandore_send(handle, raw.bindMemory(to: UInt8.self).baseAddress, raw.count)
        }
        if status != 0 { log.error("core refused an input: \(status)") }
    }

    /// Stops every addon and joins the core, off the main thread, then calls
    /// `done` on the main actor.
    @MainActor
    func stop(_ done: @escaping @MainActor () -> Void) {
        guard let h = handle else { return done() }
        handle = nil
        let handle = UncheckedHandle(h)
        DispatchQueue.global(qos: .userInitiated).async {
            pandore_free(handle.pointer)
            // The terminate reply loop runs in the modal panel mode.
            RunLoop.main.perform(inModes: [.common, .modalPanel]) { MainActor.assumeIsolated { done() } }
            CFRunLoopWakeUp(CFRunLoopGetMain())
        }
    }
}

/// The handle moves to the queue that frees it; nothing else uses it then.
private struct UncheckedHandle: @unchecked Sendable {
    let pointer: OpaquePointer
    init(_ p: OpaquePointer) { pointer = p }
}

/// Borrowed bytes from the core as a Swift string.
func string(_ ptr: UnsafePointer<UInt8>?, _ len: Int) -> String {
    guard let ptr else { return "" }
    return String(decoding: UnsafeBufferPointer(start: ptr, count: len), as: UTF8.self)
}
