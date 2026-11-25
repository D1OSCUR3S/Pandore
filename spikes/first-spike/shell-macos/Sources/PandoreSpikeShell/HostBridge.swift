import CPandoreHost
import Foundation

/// Widget tree as resolved by the host: display text only, no string keys.
indirect enum Node: Decodable, Equatable {
    case column([Node])
    case row([Node])
    case text(String)
    case button(id: String, text: String)

    private enum Keys: String, CodingKey { case type, children, text, id }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: Keys.self)
        switch try c.decode(String.self, forKey: .type) {
        case "column": self = .column(try c.decode([Node].self, forKey: .children))
        case "row": self = .row(try c.decode([Node].self, forKey: .children))
        case "text": self = .text(try c.decode(String.self, forKey: .text))
        case "button":
            self = .button(id: try c.decode(String.self, forKey: .id), text: try c.decode(String.self, forKey: .text))
        case let other:
            throw DecodingError.dataCorruptedError(forKey: .type, in: c, debugDescription: "unknown node \(other)")
        }
    }
}

/// Runs on the host worker thread (see pandore_host.h). Copies the bytes, then
/// hops to the main thread before touching anything the UI reads.
private func hostCallback(context: UnsafeMutableRawPointer?, kind: Int32, bytes: UnsafePointer<UInt8>?, len: Int) {
    guard let context else { return }
    let data = bytes.map { Data(bytes: $0, count: len) } ?? Data()
    let onMain = Thread.isMainThread
    let bridge = Unmanaged<HostBridge>.fromOpaque(context).takeUnretainedValue()
    DispatchQueue.main.async {
        MainActor.assumeIsolated { bridge.receive(kind: kind, data: data, callbackWasOnMain: onMain) }
    }
}

@MainActor
final class HostBridge: ObservableObject {
    @Published private(set) var tree: Node?
    /// Host string key of the last failure, localized by the view.
    @Published private(set) var errorKey: String?

    private var host: OpaquePointer?
    private var context: UnsafeMutableRawPointer?
    private var loggedThread = false
    private var sentAt: [Date] = []

    func start(packagePath: String, locale: String) {
        // Retained until stop(), because the worker may call back until then.
        let ctx = Unmanaged.passRetained(self).toOpaque()
        host = pandore_host_new(packagePath, locale, hostCallback, ctx)
        if host == nil {
            Unmanaged<HostBridge>.fromOpaque(ctx).release()
            errorKey = "host.error.start"
        } else {
            context = ctx
        }
    }

    func send(node: String, kind: String) {
        guard let host else { return }
        sentAt.append(Date())
        let code = pandore_host_send_event(host, node, kind)
        if code != PANDORE_OK {
            errorKey = "host.error.internal"
            print("[spike] send_event returned \(code)")
        }
    }

    /// Blocks until the worker stopped, so no callback runs afterwards.
    func stop() {
        guard let host else { return }
        pandore_host_free(host)
        self.host = nil
        if let context { Unmanaged<HostBridge>.fromOpaque(context).release() }
        context = nil
    }

    fileprivate func receive(kind: Int32, data: Data, callbackWasOnMain: Bool) {
        if !loggedThread {
            loggedThread = true
            print("[spike] host callback ran on main thread: \(callbackWasOnMain)")
        }
        if !sentAt.isEmpty {
            let ms = Date().timeIntervalSince(sentAt.removeFirst()) * 1000
            print(String(format: "[spike] event to new tree on screen model: %.2f ms", ms))
        }
        switch kind {
        case Int32(PANDORE_KIND_TREE):
            do {
                tree = try JSONDecoder().decode(Node.self, from: data)
                errorKey = nil
                print("[spike] tree: \(String(decoding: data, as: UTF8.self))")
            } catch {
                errorKey = "shell.error.bad-tree"
            }
        default:
            errorKey = String(decoding: data, as: UTF8.self)
            print("[spike] host error: \(errorKey ?? "")")
        }
    }
}
