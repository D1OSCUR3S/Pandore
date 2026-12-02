import AppKit
import CryptoKit
import PandoreShellCore

/// Updates Pandore itself from its GitHub Releases (docs/DECISIONS.md,
/// "App update"): a check at launch and every 6 hours, a badge when a newer
/// version exists, and an install that swaps the app bundle and relaunches.
@MainActor
@Observable
final class Updater {
    static let shared = Updater()
    /// "Install updates automatically", off by default.
    static let autoKey = "autoUpdateApp"

    enum Phase: Equatable {
        case idle, checking, upToDate, installing
        /// A host key for what went wrong.
        case failed(String)
    }

    private(set) var phase = Phase.idle
    /// A newer release, shown as a badge until it is installed.
    private(set) var available: AppRelease?
    private var timer: Task<Void, Never>?

    static var current: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0.0.0"
    }

    static var automatic: Bool { UserDefaults.standard.bool(forKey: autoKey) }

    func start() {
        guard timer == nil else { return }
        timer = Task { [weak self] in
            while !Task.isCancelled {
                await self?.check()
                try? await Task.sleep(for: .seconds(6 * 3600))
            }
        }
    }

    func check() async {
        guard phase != .checking, phase != .installing else { return }
        phase = .checking
        do {
            var request = URLRequest(url: AppUpdate.feed)
            request.setValue("application/vnd.github+json", forHTTPHeaderField: "Accept")
            request.setValue("Pandore", forHTTPHeaderField: "User-Agent")
            let (data, response) = try await URLSession.shared.data(for: request)
            guard (response as? HTTPURLResponse)?.statusCode == 200 else { throw UpdateError("shell.update.error.network") }
            available = try AppUpdate.newest(releasesJSON: data, current: Self.current)
            phase = available == nil ? .upToDate : .idle
            log.notice("update check: \(available.map { "\($0.version) available" } ?? "up to date")")
        } catch {
            log.error("update check: \(error)")
            phase = .failed((error as? UpdateError)?.key ?? "shell.update.error.network")
            return
        }
        if available != nil, Self.automatic { await install() }
    }

    /// Downloads, checks and swaps the app, then relaunches. On failure the
    /// running version stays in place.
    func install() async {
        guard let release = available, phase != .installing else { return }
        phase = .installing
        let app = Bundle.main.bundleURL
        do {
            try await Task.detached { try await Self.replace(app: app, with: release) }.value
            log.notice("updated to \(release.version), relaunching")
            relaunch(app)
        } catch {
            log.error("update install: \(error)")
            phase = .failed((error as? UpdateError)?.key ?? "shell.update.error.network")
        }
    }

    /// Waits for this process to exit, then opens the new bundle.
    private func relaunch(_ app: URL) {
        let p = Process()
        p.executableURL = URL(fileURLWithPath: "/bin/sh")
        p.arguments = ["-c", "while kill -0 \"$1\" 2>/dev/null; do sleep 0.2; done; /usr/bin/open \"$2\"",
                       "sh", String(ProcessInfo.processInfo.processIdentifier), app.path]
        do { try p.run() } catch { log.error("relaunch: \(error)") }
        NSApp.terminate(nil)
    }

    private nonisolated static func replace(app: URL, with release: AppRelease) async throws {
        let parent = app.deletingLastPathComponent()
        // A read-only place (App Translocation, a mounted image): nothing to swap.
        guard FileManager.default.isWritableFile(atPath: parent.path) else { throw UpdateError("shell.update.error.location") }
        let work = FileManager.default.temporaryDirectory.appendingPathComponent("pandore-update-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: work, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: work) }

        let dmg = work.appendingPathComponent("Pandore.dmg")
        let sumText: String
        do {
            let (sumData, _) = try await URLSession.shared.data(from: release.sha256)
            sumText = String(decoding: sumData, as: UTF8.self)
            let (file, response) = try await URLSession.shared.download(from: release.dmg)
            guard (response as? HTTPURLResponse)?.statusCode == 200 else { throw UpdateError("shell.update.error.network") }
            try FileManager.default.moveItem(at: file, to: dmg)
        } catch let e as UpdateError { throw e } catch { throw UpdateError("shell.update.error.network") }

        let digest = SHA256.hash(data: try Data(contentsOf: dmg, options: .mappedIfSafe))
        guard let expected = AppUpdate.checksum(sumText),
              digest.map({ String(format: "%02x", $0) }).joined() == expected
        else { throw UpdateError("shell.update.error.checksum") }

        let mount = work.appendingPathComponent("mount")
        try run("/usr/bin/hdiutil", ["attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint", mount.path, dmg.path])
        defer { try? run("/usr/bin/hdiutil", ["detach", "-force", mount.path]) }

        // The new app must be Pandore, at the version the release names.
        let source = mount.appendingPathComponent("Pandore.app")
        guard let info = Bundle(url: source)?.infoDictionary,
              info["CFBundleIdentifier"] as? String == Bundle.main.bundleIdentifier,
              info["CFBundleShortVersionString"] as? String == release.version
        else { throw UpdateError("shell.update.error.package") }

        // Staged next to the app so the swap stays on one volume.
        let staged = parent.appendingPathComponent(".\(app.lastPathComponent).update")
        try? FileManager.default.removeItem(at: staged)
        do {
            try run("/usr/bin/ditto", [source.path, staged.path])
            _ = try FileManager.default.replaceItemAt(app, withItemAt: staged)
        } catch {
            try? FileManager.default.removeItem(at: staged)
            throw UpdateError("shell.update.error.location")
        }
    }

    private nonisolated static func run(_ tool: String, _ args: [String]) throws {
        let p = Process()
        p.executableURL = URL(fileURLWithPath: tool)
        p.arguments = args
        p.standardOutput = FileHandle.nullDevice
        p.standardError = FileHandle.nullDevice
        try p.run()
        p.waitUntilExit()
        guard p.terminationStatus == 0 else { throw UpdateError("shell.update.error.package") }
    }
}

struct UpdateError: Error, CustomStringConvertible {
    let key: String
    init(_ key: String) { self.key = key }
    var description: String { key }
}
