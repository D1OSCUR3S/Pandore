import Foundation

/// A Pandore release newer than the running app, read from the GitHub
/// Releases of the app's repository (docs/DECISIONS.md, "App update").
public struct AppRelease: Equatable, Sendable {
    public let version: String
    /// The macOS disk image and its SHA-256 file, both release assets.
    public let dmg: URL
    public let sha256: URL
}

public enum AppUpdate {
    /// Every release of the app, newest first. Unauthenticated: 60 calls an hour.
    public static let feed = URL(string: "https://api.github.com/repos/D1OSCUR3S/Pandore/releases?per_page=20")!
    /// The asset `release.yml` publishes for this shell.
    static let dmgSuffix = "-macos-arm64.dmg"

    /// `1.2.3` or `v1.2.3` as numbers. A pre-release suffix (`-rc1`) or any
    /// other form is not a version the app updates to.
    public static func version(_ s: String) -> [Int]? {
        let parts = (s.hasPrefix("v") ? s.dropFirst() : Substring(s)).split(separator: ".", omittingEmptySubsequences: false)
        let numbers = parts.compactMap { Int($0) }
        return parts.count == 3 && numbers.count == 3 && numbers.allSatisfy { $0 >= 0 } ? numbers : nil
    }

    public static func isNewer(_ a: String, than b: String) -> Bool {
        guard let a = version(a), let b = version(b) else { return false }
        return b.lexicographicallyPrecedes(a)
    }

    /// The highest non-draft release above `current` that has the macOS disk
    /// image and its checksum, or nil when the app is up to date.
    public static func newest(releasesJSON data: Data, current: String) throws -> AppRelease? {
        struct Asset: Decodable { let name: String; let browser_download_url: URL }
        struct Release: Decodable { let tag_name: String; let draft: Bool; let assets: [Asset] }
        let releases = try JSONDecoder().decode([Release].self, from: data)
        let found: [AppRelease] = releases.compactMap { r in
            guard !r.draft, version(r.tag_name) != nil, isNewer(r.tag_name, than: current),
                  let dmg = r.assets.first(where: { $0.name.hasSuffix(dmgSuffix) }),
                  let sum = r.assets.first(where: { $0.name == dmg.name + ".sha256" })
            else { return nil }
            let v = r.tag_name.hasPrefix("v") ? String(r.tag_name.dropFirst()) : r.tag_name
            return AppRelease(version: v, dmg: dmg.browser_download_url, sha256: sum.browser_download_url)
        }
        return found.max { isNewer($1.version, than: $0.version) }
    }

    /// The hash in a `sha256sum` line (`<hex>  <file>`), lowercased.
    public static func checksum(_ text: String) -> String? {
        guard let hex = text.split(whereSeparator: \.isWhitespace).first?.lowercased(),
              hex.count == 64, hex.allSatisfy(\.isHexDigit) else { return nil }
        return hex
    }
}
