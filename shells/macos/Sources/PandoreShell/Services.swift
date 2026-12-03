import AppKit
import CPandore
import Foundation
import Security
import UniformTypeIdentifiers

/// The platform services behind capabilities (docs/PORTING.md
/// section 3.3). Every callback runs on an addon or service thread and never
/// waits for the main thread.
///
/// `system.metrics` provides `cpu` and `memory` from Mach host statistics
/// and `processes` from libproc (docs/DECISIONS.md, "`system.metrics` on
/// macOS"); `network` and `disk` are not read, so a request for them fails.
final class Services: @unchecked Sendable {
    fileprivate let http = Http()
    fileprivate let fetch = Fetch()
    fileprivate let metrics = Metrics()
    fileprivate let processes = Processes()

    func install(into cb: inout PandoreCallbacks) {
        cb.metrics_sample = { ctx, kinds, out in
            guard let ctx, let out else { return false }
            let services = Unmanaged<Bridge>.fromOpaque(ctx).takeUnretainedValue().services
            return services.metrics.sample(kinds, into: out)
        }
        cb.metrics_processes = { ctx, out in
            guard let ctx else { return false }
            let services = Unmanaged<Bridge>.fromOpaque(ctx).takeUnretainedValue().services
            guard let json = try? JSONEncoder().encode(services.processes.sample()) else { return false }
            json.withUnsafeBytes { raw in
                pandore_buf_set(out, raw.bindMemory(to: UInt8.self).baseAddress, raw.count)
            }
            return true
        }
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
        cb.fetch_start = { ctx, ptr, len, sink in
            guard let ctx, let sink else { return }
            let services = Unmanaged<Bridge>.fromOpaque(ctx).takeUnretainedValue().services
            services.fetch.start(string(ptr, len), sink: sink)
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

/// Addon store downloads (an index or a package) as bytes. The core asks only
/// after a user action in the store, and checks the package hash itself.
/// Unlike `net.http`, redirects are followed, to `https` only: release assets
/// redirect to another host.
private final class Fetch: NSObject, URLSessionDataDelegate, @unchecked Sendable {
    private let lock = NSLock()
    private var sinks: [Int: OpaquePointer] = [:]
    private lazy var session = URLSession(configuration: .ephemeral, delegate: self, delegateQueue: queue)
    private let queue: OperationQueue = {
        let q = OperationQueue()
        q.maxConcurrentOperationCount = 1
        return q
    }()

    func start(_ url: String, sink: OpaquePointer) {
        guard let url = URL(string: url), url.scheme == "https" else {
            pandore_fetch_error(sink)
            pandore_fetch_sink_free(sink)
            return
        }
        let task = session.dataTask(with: URLRequest(url: url))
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
        completionHandler(request.url?.scheme == "https" ? request : nil)
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        guard let sink = sink(dataTask) else { return }
        let open = data.withUnsafeBytes { raw in
            pandore_fetch_chunk(sink, raw.bindMemory(to: UInt8.self).baseAddress, raw.count)
        }
        if !open { dataTask.cancel() }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        guard let sink = lock.withLock({ sinks.removeValue(forKey: task.taskIdentifier) }) else { return }
        // A refused redirect ends here without error: its 3xx status fails the fetch.
        if error == nil, let http = task.response as? HTTPURLResponse {
            pandore_fetch_end(sink, UInt16(clamping: http.statusCode))
        } else {
            pandore_fetch_error(sink)
        }
        pandore_fetch_sink_free(sink)
    }
}

/// `system.metrics` from Mach host statistics. CPU load is the share of
/// non-idle ticks since the previous sample (since boot for the first one);
/// memory used is app memory (anonymous pages, inactive ones included, minus
/// purgeable), wired and compressed pages.
private final class Metrics: @unchecked Sendable {
    // One send right for the process, not one per call.
    private let host = mach_host_self()
    private let lock = NSLock()
    private var previous: (busy: UInt64, total: UInt64) = (0, 0)

    func sample(_ kinds: UInt32, into out: UnsafeMutablePointer<PandoreMetrics>) -> Bool {
        if kinds & UInt32(PANDORE_METRIC_CPU) != 0 {
            guard let load = cpuLoad() else { return false }
            out.pointee.has_cpu = true
            out.pointee.cpu_load = load
        }
        if kinds & UInt32(PANDORE_METRIC_MEMORY) != 0 {
            guard let used = memoryUsed() else { return false }
            out.pointee.has_memory = true
            out.pointee.memory_used = used
            out.pointee.memory_total = ProcessInfo.processInfo.physicalMemory
        }
        return true
    }

    private func cpuLoad() -> Double? {
        var info = host_cpu_load_info()
        var count = mach_msg_type_number_t(MemoryLayout<host_cpu_load_info>.size / MemoryLayout<integer_t>.size)
        let kr = withUnsafeMutablePointer(to: &info) {
            $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
                host_statistics(host, HOST_CPU_LOAD_INFO, $0, &count)
            }
        }
        guard kr == KERN_SUCCESS else { return nil }
        let t = info.cpu_ticks
        let (user, system, idle, nice) = (UInt64(t.0), UInt64(t.1), UInt64(t.2), UInt64(t.3))
        let busy = user + system + nice
        let total = busy + idle
        return lock.withLock {
            // Ticks are 32-bit counters and can wrap: a negative delta resets.
            let db = busy &- previous.busy, dt = total &- previous.total
            let wrapped = busy < previous.busy || total < previous.total
            previous = (busy, total)
            if wrapped || dt == 0 { return 0 }
            return Double(db) / Double(dt)
        }
    }

    private func memoryUsed() -> UInt64? {
        var page: vm_size_t = 0
        guard host_page_size(host, &page) == KERN_SUCCESS else { return nil }
        var vm = vm_statistics64()
        var count = mach_msg_type_number_t(MemoryLayout<vm_statistics64>.size / MemoryLayout<integer_t>.size)
        let kr = withUnsafeMutablePointer(to: &vm) {
            $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
                host_statistics64(host, HOST_VM_INFO64, $0, &count)
            }
        }
        guard kr == KERN_SUCCESS else { return nil }
        // Inactive app pages still hold data: counting only active ones hid most of an allocation.
        let app = UInt64(vm.internal_page_count) - min(UInt64(vm.purgeable_count), UInt64(vm.internal_page_count))
        let pages = app + UInt64(vm.wire_count) + UInt64(vm.compressor_page_count)
        return pages * UInt64(page)
    }
}

/// `system.metrics` kind `processes` from libproc: every process of the user
/// that `proc_pid_rusage` can read (other users' processes are refused
/// without privileges and left out). `cpu` is the process's processor time
/// since the previous sample (since its launch for a new one) over the
/// elapsed time of every core; `memory` is its physical footprint, the value
/// Activity Monitor shows.
private final class Processes: @unchecked Sendable {
    struct Entry: Encodable {
        let name: String
        let cpu: Double
        let memory: UInt64
        var icon: String?
    }

    /// Mirrors the core's cut (5 by processor, then 5 by memory), so that
    /// icons are drawn for the kept processes only.
    private static let top = 5

    private let lock = NSLock()
    /// Processor time and sample time per pid, in Mach absolute units.
    private var previous: [pid_t: (cpu: UInt64, at: UInt64)] = [:]
    private let cores = Double(max(ProcessInfo.processInfo.activeProcessorCount, 1))
    /// Base64 PNG per app bundle path, or `""` for the generic executable.
    /// shortcut: never trimmed, one entry per app seen; trim if it grows.
    private var icons: [String: String] = [:]

    func sample() -> [Entry] {
        var count = proc_listallpids(nil, 0)
        guard count > 0 else { return [] }
        // Room for processes started between the two calls.
        var pids = [pid_t](repeating: 0, count: Int(count) + 32)
        count = pids.withUnsafeMutableBytes { proc_listallpids($0.baseAddress, Int32($0.count)) }
        guard count > 0 else { return [] }
        let now = mach_absolute_time()
        return lock.withLock {
            var next: [pid_t: (cpu: UInt64, at: UInt64)] = [:]
            var list: [(pid: pid_t, entry: Entry)] = []
            for pid in pids.prefix(Int(count)) where pid > 0 {
                var info = rusage_info_v2()
                let ok = withUnsafeMutablePointer(to: &info) {
                    $0.withMemoryRebound(to: rusage_info_t?.self, capacity: 1) {
                        proc_pid_rusage(pid, RUSAGE_INFO_V2, $0)
                    }
                }
                guard ok == 0 else { continue }
                // ri_user_time and ri_system_time are in Mach absolute units.
                let cpu = info.ri_user_time &+ info.ri_system_time
                next[pid] = (cpu, now)
                let (was, since) = previous[pid] ?? (0, info.ri_proc_start_abstime)
                let busy = cpu >= was ? cpu - was : 0
                let elapsed = now > since ? now - since : 0
                let share = elapsed == 0 ? 0 : min(Double(busy) / (Double(elapsed) * cores), 1)
                list.append((pid, Entry(name: name(pid), cpu: share, memory: info.ri_phys_footprint)))
            }
            previous = next
            list.sort { $0.entry.cpu > $1.entry.cpu }
            var kept = Array(list.prefix(Self.top))
            kept += list.dropFirst(Self.top).sorted { $0.entry.memory > $1.entry.memory }.prefix(Self.top)
            return kept.map { pid, entry in
                var e = entry
                e.icon = icon(pid)
                return e
            }
        }
    }

    /// The icon of the outermost app bundle holding the executable (a
    /// helper shows its app's icon), or the generic executable icon.
    private func icon(_ pid: pid_t) -> String? {
        var buf = [CChar](repeating: 0, count: 4 * Int(MAXPATHLEN))
        let n = proc_pidpath(pid, &buf, UInt32(buf.count))
        let path = n > 0 ? String(cString: buf) : ""
        let app = path.range(of: ".app/").map { String(path[..<$0.lowerBound]) + ".app" } ?? ""
        if let hit = icons[app] { return hit }
        let image = app.isEmpty ? NSWorkspace.shared.icon(for: .unixExecutable) : NSWorkspace.shared.icon(forFile: app)
        guard let png = Self.png(image, side: 32) else { return nil }
        let encoded = png.base64EncodedString()
        icons[app] = encoded
        return encoded
    }

    private static func png(_ image: NSImage, side: Int) -> Data? {
        guard let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: side, pixelsHigh: side,
                                         bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
                                         colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0),
              let cx = NSGraphicsContext(bitmapImageRep: rep) else { return nil }
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = cx
        image.draw(in: NSRect(x: 0, y: 0, width: side, height: side))
        NSGraphicsContext.restoreGraphicsState()
        return rep.representation(using: .png, properties: [:])
    }

    private func name(_ pid: pid_t) -> String {
        var buf = [CChar](repeating: 0, count: 256)
        let n = proc_name(pid, &buf, UInt32(buf.count))
        return n > 0 ? String(cString: buf) : "\(pid)"
    }
}
