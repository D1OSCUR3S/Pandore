import CPandore
import CryptoKit
import Foundation
import PandoreShellCore
import Security

/// Reads a native addon's binary before it runs (docs/DECISIONS.md,
/// "Native tier from Step 6"), with documented Security and Foundation calls only. It never
/// runs the file, never changes it, and never removes its download
/// quarantine attribute.
///
/// What it reports is what the file says about itself: a Team ID names a
/// signing account, not a trustworthy author, and the App Sandbox entitlement
/// says nothing about whether macOS applies it to a child of Pandore (the
/// test N-T11 saw such a child ended at start).
enum Inspector {
    /// SHA-256 over every regular file of the package: each relative path,
    /// a NUL, its bytes, a NUL, in path order (pandore.h). Nil if one cannot
    /// be read.
    static func packageHash(_ package: URL) -> String? {
        let root = package.standardizedFileURL.path
        let e = FileManager.default.enumerator(at: package, includingPropertiesForKeys: [.isRegularFileKey])
        var files: [(String, URL)] = []
        while let url = e?.nextObject() as? URL {
            guard (try? url.resourceValues(forKeys: [.isRegularFileKey]))?.isRegularFile == true else { continue }
            let rel = String(url.standardizedFileURL.path.dropFirst(root.count + 1))
            files.append((rel, url))
        }
        var hash = SHA256()
        for (rel, url) in files.sorted(by: { $0.0 < $1.0 }) {
            guard let data = try? Data(contentsOf: url, options: .mappedIfSafe) else { return nil }
            hash.update(data: Data(rel.utf8) + [0])
            hash.update(data: data + [0])
        }
        return hash.finalize().map { String(format: "%02x", $0) }.joined()
    }

    static func inspect(path: String, package: String) -> BinaryInspection? {
        let url = URL(fileURLWithPath: path)
        guard let data = try? Data(contentsOf: url, options: .mappedIfSafe),
              let packageSha256 = packageHash(URL(fileURLWithPath: package)) else { return nil }
        let sha256 = SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
        let quarantined = (try? url.resourceValues(forKeys: [.quarantinePropertiesKey]))?
            .quarantineProperties != nil

        var signature = BinaryInspection.Signature.none
        var teamId: String?
        var identifier: String?
        var hardened = false
        var sandbox = false
        var code: SecStaticCode?
        if SecStaticCodeCreateWithPath(url as CFURL, [], &code) == errSecSuccess, let code {
            let validity = SecStaticCodeCheckValidity(code, [], nil)
            var info: CFDictionary?
            let flags = SecCSFlags(rawValue: kSecCSSigningInformation)
            if SecCodeCopySigningInformation(code, flags, &info) == errSecSuccess,
               let info = info as? [String: Any] {
                teamId = info[kSecCodeInfoTeamIdentifier as String] as? String
                identifier = info[kSecCodeInfoIdentifier as String] as? String
                let raw = (info[kSecCodeInfoFlags as String] as? NSNumber)?.uint32Value ?? 0
                let codeFlags = SecCodeSignatureFlags(rawValue: raw)
                hardened = codeFlags.contains(.runtime)
                let entitlements = info[kSecCodeInfoEntitlementsDict as String] as? [String: Any]
                sandbox = entitlements?["com.apple.security.app-sandbox"] as? Bool ?? false
                switch validity {
                case errSecSuccess: signature = codeFlags.contains(.adhoc) ? .adHoc : .valid
                case errSecCSUnsigned: signature = .none
                default: signature = .invalid
                }
            } else {
                signature = validity == errSecCSUnsigned ? .none : .invalid
            }
        }
        return BinaryInspection(signature: signature, teamId: teamId, identifier: identifier,
                                hardenedRuntime: hardened, appSandbox: sandbox,
                                downloadQuarantine: quarantined, sha256: sha256,
                                packageSha256: packageSha256)
    }

    static func install(into cb: inout PandoreCallbacks) {
        cb.inspect_binary = { _, ptr, len, out in
            guard let ptr else { return false }
            let request = Data(UnsafeBufferPointer(start: ptr, count: len))
            guard let paths = try? JSONSerialization.jsonObject(with: request) as? [String: String],
                  let binary = paths["binary"], let package = paths["package"],
                  let result = Inspector.inspect(path: binary, package: package),
                  let json = try? JSONEncoder().encode(result) else { return false }
            json.withUnsafeBytes { raw in
                pandore_buf_set(out, raw.bindMemory(to: UInt8.self).baseAddress, raw.count)
            }
            return true
        }
    }
}
