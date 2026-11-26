import AppKit
import CPandore
import Foundation
import Security

/// The platform services behind capabilities (docs/shell/SHELL-PLAN.md
/// section 6). Every callback runs on an addon or service thread and never
/// waits for the main thread.
///
/// `system.metrics` is not provided: CPU and memory statistics need a Mach
/// host port from `mach_host_self`, which has no Apple documentation page
/// (findings, "Behaviours unreachable with documented APIs").
final class Services: @unchecked Sendable {
    fileprivate let http = Http()

    func install(into cb: inout PandoreCallbacks) {
        cb.clipboard_write = { _, ptr, len in
            let text = string(ptr, len)
            // AppKit does not document NSPasteboard off the main thread, and
            // waiting for the main thread here could deadlock shutdown, so the
            // write is queued and reported as done.
            // shortcut: a failed write is not reported to the addon, upgrade if
            // the pasteboard gets a documented background API.
            DispatchQueue.main.async {
                let pb = NSPasteboard.general
                pb.clearContents()
                pb.setString(text, forType: .string)
            }
            return true
        }
        cb.secret_get = { _, a, al, k, kl, out in
            var query = Keychain.query(addon: string(a, al), key: string(k, kl))
            query[kSecReturnData as String] = true
            query[kSecMatchLimit as String] = kSecMatchLimitOne
            var result: CFTypeRef?
            switch SecItemCopyMatching(query as CFDictionary, &result) {
            case errSecSuccess:
                guard let data = result as? Data else { return -1 }
                data.withUnsafeBytes { raw in
                    pandore_buf_set(out, raw.bindMemory(to: UInt8.self).baseAddress, raw.count)
                }
                return 1
            case errSecItemNotFound: return 0
            case let status:
                Keychain.logFailure("get", status)
                return -1
            }
        }
        cb.secret_set = { _, a, al, k, kl, v, vl in
            let query = Keychain.query(addon: string(a, al), key: string(k, kl))
            let value = Data(string(v, vl).utf8)
            var status = SecItemUpdate(query as CFDictionary,
                                       [kSecValueData as String: value] as CFDictionary)
            if status == errSecItemNotFound {
                var add = query
                add[kSecValueData as String] = value
                status = SecItemAdd(add as CFDictionary, nil)
            }
            if status != errSecSuccess { Keychain.logFailure("set", status) }
            return status == errSecSuccess
        }
        cb.secret_delete = { _, a, al, k, kl in
            let status = SecItemDelete(Keychain.query(addon: string(a, al), key: string(k, kl)) as CFDictionary)
            switch status {
            case errSecSuccess: return 1
            case errSecItemNotFound: return 0
            default:
                Keychain.logFailure("delete", status)
                return -1
            }
        }
        cb.http_start = { ctx, ptr, len, sink in
            guard let ctx, let sink else { return }
            let services = Unmanaged<Bridge>.fromOpaque(ctx).takeUnretainedValue().services
            services.http.start(Data(bytes: ptr!, count: len), sink: sink)
        }
    }
}

/// `storage.secret` as generic password items in the login keychain, one per
/// addon key (S9). The data protection keychain needs a signed app with an
/// access group, which an ad hoc build does not have.
enum Keychain {
    static func query(addon: String, key: String) -> [String: Any] {
        let service = (Bundle.main.bundleIdentifier ?? "io.github.d1oscur3s.pandore") + ".addon." + addon
        return [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: key,
        ]
    }

    static func logFailure(_ what: String, _ status: OSStatus) {
        log.error("keychain \(what) failed: \(status)")
    }
}

/// `net.http` transport. The core has checked the URL against the granted
/// hosts; redirects are refused so the request cannot leave that scope (W14).
private final class Http: NSObject, URLSessionDataDelegate, @unchecked Sendable {
    private struct Request: Decodable {
        let method: String
        let url: String
        let headers: [[String]]
        let body: String
    }

    private let lock = NSLock()
    private var sinks: [Int: OpaquePointer] = [:]
    private lazy var session = URLSession(configuration: .ephemeral, delegate: self, delegateQueue: queue)
    private let queue: OperationQueue = {
        let q = OperationQueue()
        q.maxConcurrentOperationCount = 1
        return q
    }()

    func start(_ json: Data, sink: OpaquePointer) {
        guard let r = try? JSONDecoder().decode(Request.self, from: json), let url = URL(string: r.url) else {
            pandore_http_error(sink, 0)
            pandore_http_sink_free(sink)
            return
        }
        var request = URLRequest(url: url)
        request.httpMethod = r.method
        for h in r.headers where h.count == 2 { request.addValue(h[1], forHTTPHeaderField: h[0]) }
        if !r.body.isEmpty { request.httpBody = Data(r.body.utf8) }
        let task = session.dataTask(with: request)
        lock.withLock { sinks[task.taskIdentifier] = sink }
        task.resume()
    }

    private func sink(_ task: URLSessionTask) -> OpaquePointer? {
        lock.withLock { sinks[task.taskIdentifier] }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask,
                    willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest,
                    completionHandler: @escaping (URLRequest?) -> Void) {
        completionHandler(nil)
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse,
                    completionHandler: @escaping (URLSession.ResponseDisposition) -> Void) {
        guard let sink = sink(dataTask), let http = response as? HTTPURLResponse else {
            return completionHandler(.cancel)
        }
        let headers = http.allHeaderFields.map { [String(describing: $0.key), String(describing: $0.value)] }
        let json = (try? JSONSerialization.data(withJSONObject: headers)) ?? Data("[]".utf8)
        let open = json.withUnsafeBytes { raw in
            pandore_http_head(sink, UInt16(clamping: http.statusCode),
                              raw.bindMemory(to: UInt8.self).baseAddress, raw.count)
        }
        completionHandler(open ? .allow : .cancel)
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        guard let sink = sink(dataTask) else { return }
        let open = data.withUnsafeBytes { raw in
            pandore_http_chunk(sink, raw.bindMemory(to: UInt8.self).baseAddress, raw.count)
        }
        if !open { dataTask.cancel() }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        guard let sink = lock.withLock({ sinks.removeValue(forKey: task.taskIdentifier) }) else { return }
        switch error {
        // A refused redirect also ends here: the addon got the 3xx response.
        case nil: pandore_http_end(sink)
        case let e as URLError where e.code == .timedOut: pandore_http_error(sink, 1)
        default: pandore_http_error(sink, 0)
        }
        pandore_http_sink_free(sink)
    }
}
