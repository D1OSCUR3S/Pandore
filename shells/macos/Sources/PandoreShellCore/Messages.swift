import Foundation

// Decoding of the core's messages (`ShellMessage` in pandore-core, JSON as
// serde writes it) and encoding of the shell's inputs (`ShellInput`).
// The core API is 0.x: these types follow it, they do not define it.

/// A host key plus named parameters (`UserMessage`). Parameters arrive as
/// `[name, value]` pairs.
public struct HostMessage: Decodable, Equatable, Sendable {
    public struct Param: Equatable, Sendable {
        public let name: String
        public let value: String
    }

    public let key: String
    public let params: [Param]

    public init(key: String, params: [Param] = []) {
        self.key = key
        self.params = params
    }

    enum CodingKeys: String, CodingKey { case key, params }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        key = try c.decode(String.self, forKey: .key)
        params = try c.decode([[String]].self, forKey: .params).compactMap { pair in
            pair.count == 2 ? Param(name: pair[0], value: pair[1]) : nil
        }
    }
}

public enum Tier: String, Decodable, Sendable { case wasm, native }

public enum Os: String, Decodable, Sendable, CaseIterable, Comparable {
    case macos, linux, windows
    public static func < (a: Os, b: Os) -> Bool {
        allCases.firstIndex(of: a)! < allCases.firstIndex(of: b)!
    }
}

public enum BadgeState: String, Decodable, Sendable {
    case works, partial, doesNotWork = "does-not-work", noBinary = "no-binary", unknown

    public var key: String { "badge.state.\(rawValue)" }
}

public struct Badge: Decodable, Equatable, Sendable {
    public let state: BadgeState
    public let reasons: [HostMessage]
}

public enum AddonState: String, Decodable, Sendable {
    case discovered, validated, rejected, awaitingConfirmation = "awaiting-confirmation"
    case starting, running, disabled, failed, quarantined

    /// Same keys as `AddonState::key` in the core.
    public var key: String {
        self == .running ? "addon.state.enabled" : "addon.state.\(rawValue)"
    }
}

public struct AddonSummary: Decodable, Equatable, Sendable, Identifiable {
    public let id: String
    public let version: String
    public let tier: Tier
    public let name: String
    /// Declared by the author, shown on the addon page.
    public let description: String
    public let state: AddonState
    public let bundled: Bool
    public let package: String
    /// Full path of the addon's monochrome SVG icon.
    public let icon: String
    public let badges: [String: Badge]
    /// Settings an installed addon declares, with their current values.
    public let settings: [SettingView]

    /// Badges in a fixed OS order.
    public var orderedBadges: [(Os, Badge)] {
        badges.compactMap { k, v in Os(rawValue: k).map { ($0, v) } }.sorted { $0.0 < $1.0 }
    }
}

/// A setting value: the JSON types a manifest can declare.
public enum SettingValue: Codable, Equatable, Sendable {
    case bool(Bool), number(Double), text(String)

    public init(from decoder: Decoder) throws {
        let c = try decoder.singleValueContainer()
        if let b = try? c.decode(Bool.self) { self = .bool(b) }
        else if let n = try? c.decode(Double.self) { self = .number(n) }
        else { self = .text(try c.decode(String.self)) }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.singleValueContainer()
        switch self {
        case let .bool(b): try c.encode(b)
        case let .number(n): try c.encode(n)
        case let .text(t): try c.encode(t)
        }
    }

    /// For `JSONSerialization`: whole numbers go as integers.
    var json: Any {
        switch self {
        case let .bool(b): b
        case let .number(n): n.rounded() == n && abs(n) < 1e15 ? Int64(n) as Any : n
        case let .text(t): t
        }
    }
}

public struct SettingOption: Decodable, Equatable, Sendable {
    public let value: String
    public let title: String
}

/// One declared setting as the core sends it: title resolved, `kind`
/// (`toggle`, `choice`, `number`, `text`) with its own fields.
public struct SettingView: Decodable, Equatable, Sendable, Identifiable {
    public let id: String
    public let title: String
    public let kind: String
    public let value: SettingValue
    public let options: [SettingOption]?
    public let min: Double?
    public let max: Double?
    public let step: Double?
}

public struct PermissionLine: Decodable, Equatable, Sendable {
    public let capability: String
    public let scope: [String]?
    public let titleKey: String
    public let descriptionKey: String
    public let addonReason: String?
    /// A native addon takes this from the OS: Pandore cannot limit it.
    public let disclosedOnly: Bool

    enum CodingKeys: String, CodingKey {
        case capability, scope
        case titleKey = "title_key", descriptionKey = "description_key", addonReason = "addon_reason"
        case disclosedOnly = "disclosed_only"
    }
}

/// One binary a native addon ships.
public struct BinaryLine: Decodable, Equatable, Sendable {
    public let os: String
    public let arch: String
    public let local: Bool

    public init(os: String, arch: String, local: Bool) {
        self.os = os
        self.arch = arch
        self.local = local
    }
}

/// What the shell read from a native binary. Reported, not proven.
public struct BinaryInspection: Codable, Equatable, Sendable {
    public enum Signature: String, Codable, Sendable { case none, adHoc = "ad-hoc", valid, invalid }
    public let signature: Signature
    public let teamId: String?
    public let identifier: String?
    public let hardenedRuntime: Bool
    public let appSandbox: Bool
    public let downloadQuarantine: Bool
    public let sha256: String
    public let packageSha256: String

    public init(signature: Signature, teamId: String?, identifier: String?, hardenedRuntime: Bool,
                appSandbox: Bool, downloadQuarantine: Bool, sha256: String, packageSha256: String) {
        self.signature = signature
        self.teamId = teamId
        self.identifier = identifier
        self.hardenedRuntime = hardenedRuntime
        self.appSandbox = appSandbox
        self.downloadQuarantine = downloadQuarantine
        self.sha256 = sha256
        self.packageSha256 = packageSha256
    }

    enum CodingKeys: String, CodingKey {
        case signature, identifier, sha256
        case teamId = "team_id", hardenedRuntime = "hardened_runtime", appSandbox = "app_sandbox"
        case downloadQuarantine = "download_quarantine", packageSha256 = "package_sha256"
    }
}

public struct ConfirmationRequest: Decodable, Equatable, Sendable {
    public let token: UInt64
    public let id: String
    public let version: String
    public let tier: Tier
    public let name: String
    public let description: String
    public let authors: [String]
    public let homepage: String?
    public let source: String
    public let badges: [String: Badge]
    public let required: [PermissionLine]
    public let optional: [PermissionLine]
    public let nativeWarning: HostMessage?
    public let unsignedNotice: HostMessage
    public let binaries: [BinaryLine]
    public let inspection: BinaryInspection?
    public let unsandboxedWarning: HostMessage?
    public let quarantineNotice: HostMessage?

    enum CodingKeys: String, CodingKey {
        case token, id, version, tier, name, description, authors, homepage, source, badges
        case required, optional, binaries, inspection
        case nativeWarning = "native_warning", unsignedNotice = "unsigned_notice"
        case unsandboxedWarning = "unsandboxed_warning", quarantineNotice = "quarantine_notice"
    }
}

public enum ShellMessage: Decodable, Equatable, Sendable {
    case addons([AddonSummary])
    case confirmationRequest(ConfirmationRequest)
    case importRejected([HostMessage])
    case tree(id: String, tree: Node)
    case notice(id: String?, message: HostMessage)
    /// The core forgot an imported addon and deleted its data.
    case uninstalled(id: String)
    /// Output for the `terminal` node `node` of addon `id`, in order.
    case terminal(id: String, node: String, data: String)
    /// The addon closed that terminal: its screen goes.
    case terminalClosed(id: String, node: String)
    /// Nodes of addon `id` for the closed notch wings, for `durationMs`.
    case transient(id: String, leading: [Node], trailing: [Node], durationMs: Int)

    enum Tag: String, CodingKey {
        case addons = "Addons", confirmationRequest = "ConfirmationRequest"
        case importRejected = "ImportRejected", tree = "Tree", notice = "Notice"
        case uninstalled = "Uninstalled", terminal = "Terminal", terminalClosed = "TerminalClosed"
        case transient = "Transient"
    }

    private struct Rejected: Decodable { let errors: [HostMessage] }
    private struct TreeBody: Decodable { let id: String; let tree: Node }
    private struct NoticeBody: Decodable { let id: String?; let message: HostMessage }
    private struct UninstalledBody: Decodable { let id: String }
    private struct TerminalBody: Decodable { let id: String; let node: String; let data: String }
    private struct TerminalClosedBody: Decodable { let id: String; let node: String }
    private struct TransientBody: Decodable {
        let id: String; let leading: [Node]; let trailing: [Node]; let duration_ms: Int
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: Tag.self)
        guard let tag = c.allKeys.first else {
            throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "empty message"))
        }
        switch tag {
        case .addons: self = .addons(try c.decode([AddonSummary].self, forKey: tag))
        case .confirmationRequest:
            self = .confirmationRequest(try c.decode(ConfirmationRequest.self, forKey: tag))
        case .importRejected: self = .importRejected(try c.decode(Rejected.self, forKey: tag).errors)
        case .tree:
            let b = try c.decode(TreeBody.self, forKey: tag)
            self = .tree(id: b.id, tree: b.tree)
        case .notice:
            let b = try c.decode(NoticeBody.self, forKey: tag)
            self = .notice(id: b.id, message: b.message)
        case .uninstalled:
            let b = try c.decode(UninstalledBody.self, forKey: tag)
            self = .uninstalled(id: b.id)
        case .terminal:
            let b = try c.decode(TerminalBody.self, forKey: tag)
            self = .terminal(id: b.id, node: b.node, data: b.data)
        case .terminalClosed:
            let b = try c.decode(TerminalClosedBody.self, forKey: tag)
            self = .terminalClosed(id: b.id, node: b.node)
        case .transient:
            let b = try c.decode(TransientBody.self, forKey: tag)
            self = .transient(id: b.id, leading: b.leading, trailing: b.trailing, durationMs: b.duration_ms)
        }
    }

    public static func decode(_ data: Data) throws -> ShellMessage {
        try JSONDecoder().decode(ShellMessage.self, from: data)
    }
}

// MARK: - Inputs

public enum WidgetEventKind: String, Encodable, Sendable { case press, change, submit, focus, blur, input, resize }

public struct WidgetEvent: Encodable, Equatable, Sendable {
    public let node: String
    public let kind: WidgetEventKind
    public let value: String?

    public init(node: String, kind: WidgetEventKind, value: String? = nil) {
        self.node = node
        self.kind = kind
        self.value = value
    }
}

/// `ShellInput`, encoded the way serde reads an externally tagged enum.
public enum ShellInput: Equatable, Sendable {
    case importPackage(path: String, source: String)
    case answer(token: UInt64, confirm: Bool, nativeAcknowledged: Bool)
    case enable(id: String, warningAcknowledged: Bool)
    case disable(id: String)
    case uninstall(id: String)
    case setSetting(id: String, setting: String, value: SettingValue)
    case widget(id: String, event: WidgetEvent)

    public func json() -> Data {
        let value: Any
        switch self {
        case let .importPackage(path, source):
            value = ["Import": ["package": path, "source": source]]
        case let .answer(token, confirm, native):
            value = ["Answer": [
                "token": token, "decision": confirm ? "Confirm" : "Cancel", "native_acknowledged": native,
            ] as [String: Any]]
        case let .enable(id, ack):
            value = ["Enable": ["id": id, "warning_acknowledged": ack] as [String: Any]]
        case let .disable(id):
            value = ["Disable": ["id": id]]
        case let .uninstall(id):
            value = ["Uninstall": ["id": id]]
        case let .setSetting(id, setting, v):
            value = ["SetSetting": ["id": id, "setting": setting, "value": v.json] as [String: Any]]
        case let .widget(id, event):
            var e: [String: Any] = ["node": event.node, "kind": event.kind.rawValue]
            if let v = event.value { e["value"] = v }
            value = ["Widget": ["id": id, "event": e] as [String: Any]]
        }
        // Only strings, numbers, booleans and arrays: serialization cannot fail.
        return try! JSONSerialization.data(withJSONObject: value, options: [.sortedKeys])
    }
}
