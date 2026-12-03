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
    /// Wings an installed addon declares, with where the user put them.
    public let wings: [WingView]

    /// Badges in a fixed OS order.
    public var orderedBadges: [(Os, Badge)] {
        badges.compactMap { k, v in Os(rawValue: k).map { ($0, v) } }.sorted { $0.0 < $1.0 }
    }
}

/// One declared wing on the Wings settings page. `place` is `left-1` to
/// `right-3`, the first slot it takes, or nil when it is not placed.
public struct WingView: Decodable, Equatable, Sendable, Identifiable {
    public let id: String
    public let name: String
    public let size: Int
    public let conditional: Bool
    public let place: String?
    /// Placed wings only: rank among all placed wings, 0 first.
    public let priority: Int?
}

/// Wing `wing` of addon `id`.
public struct WingRef: Hashable, Sendable {
    public let id: String
    public let wing: String

    public init(id: String, wing: String) {
        self.id = id
        self.wing = wing
    }
}

/// A wing to draw beside the notch: the nodes of wing `wing` of addon `id`.
public struct ShownWing: Decodable, Equatable, Sendable {
    public let id: String
    public let wing: String
    public let size: Int
    public let children: [Node]

    public init(id: String, wing: String, size: Int, children: [Node]) {
        self.id = id
        self.wing = wing
        self.size = size
        self.children = children
    }
}

/// The wings on each side of the notch, from the notch outward.
public struct ShownWings: Decodable, Equatable, Sendable {
    public var left: [ShownWing] = []
    public var right: [ShownWing] = []

    public init(left: [ShownWing] = [], right: [ShownWing] = []) {
        self.left = left
        self.right = right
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
    /// Installed from an addon source: which one. Nil for a folder import.
    public let origin: OriginView?
    /// An update of an installed addon: the version installed now.
    public let updateFrom: String?

    enum CodingKeys: String, CodingKey {
        case token, id, version, tier, name, description, authors, homepage, source, badges
        case required, optional, binaries, inspection, origin
        case updateFrom = "update_from"
        case nativeWarning = "native_warning", unsignedNotice = "unsigned_notice"
        case unsandboxedWarning = "unsandboxed_warning", quarantineNotice = "quarantine_notice"
    }
}

/// The source an addon comes from. `official` is a label only.
public struct OriginView: Decodable, Equatable, Sendable {
    public let sourceId: String
    /// `owner/repo`, or the URL for an index outside GitHub.
    public let sourceName: String
    public let sourceUrl: String
    public let official: Bool

    enum CodingKeys: String, CodingKey {
        case official, sourceId = "source_id", sourceName = "source_name", sourceUrl = "source_url"
    }
}

/// The addon store (`StoreView` in the core): sources and what they list.
public struct StoreState: Decodable, Equatable, Sendable {
    public struct Source: Decodable, Equatable, Sendable, Identifiable {
        public let id: String
        /// What the user sees: `owner/repo`, or the URL outside GitHub.
        public let name: String
        public let url: String
        public let official: Bool
        public let enabled: Bool
        public let fetching: Bool
        public let fetchedAt: UInt64?
        public let error: HostMessage?

        enum CodingKeys: String, CodingKey {
            case id, name, url, official, enabled, fetching, error, fetchedAt = "fetched_at"
        }
    }

    /// One addon of one source. The same id from two sources is two entries.
    public struct Entry: Decodable, Equatable, Sendable, Identifiable {
        public let source: String
        public let sourceName: String
        public let official: Bool
        public let id: String
        /// Display name in the user's language, the id when the index has none.
        public let name: String
        /// Empty when the index has none.
        public let description: String
        /// SVG source of the addon's icon.
        public let icon: String?
        public let version: String
        public let tier: Tier
        public let origin: String
        public let badges: [String: Badge]
        public let installableHere: Bool
        public let installed: Bool
        public let installedFrom: String?
        public let installedVersion: String?
        /// A newer version of the addon installed from this source.
        public let update: Bool
        /// That update asks for more: it goes through the confirmation.
        public let updateAsks: Bool

        public var key: String { source + "/" + id }

        public var orderedBadges: [(Os, Badge)] {
            badges.compactMap { k, v in Os(rawValue: k).map { ($0, v) } }.sorted { $0.0 < $1.0 }
        }

        enum CodingKeys: String, CodingKey {
            case source, official, id, name, description, icon, version, tier, origin, badges, installed
            case installableHere = "installable_here", installedFrom = "installed_from"
            case sourceName = "source_name", installedVersion = "installed_version"
            case update, updateAsks = "update_asks"
        }
    }

    public let officialPresent: Bool
    public let sources: [Source]
    public let entries: [Entry]
    /// Downloads in progress, as `[source, id]`.
    public let installing: [[String]]
    /// Look for updates at launch and every few hours.
    public let checkUpdates: Bool
    /// Install updates that ask for nothing new without asking.
    public let autoUpdate: Bool

    public func isInstalling(_ e: Entry) -> Bool { installing.contains([e.source, e.id]) }

    enum CodingKeys: String, CodingKey {
        case sources, entries, installing
        case officialPresent = "official_present"
        case checkUpdates = "check_updates", autoUpdate = "auto_update"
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
    /// The wings to draw, placed by the core.
    case wings(ShownWings)
    /// Nodes of addon `id` beside the closed notch, in place of every wing, for `durationMs`.
    case transient(id: String, leading: [Node], trailing: [Node], durationMs: Int)
    case store(StoreState)
    /// Adding this source needs the user's yes, with `warning` shown. `name`
    /// is what the user sees, `url` what is fetched.
    case sourceConfirmation(token: UInt64, name: String, url: String, warning: HostMessage)
    case storeError(HostMessage)

    enum Tag: String, CodingKey {
        case addons = "Addons", confirmationRequest = "ConfirmationRequest"
        case importRejected = "ImportRejected", tree = "Tree", notice = "Notice"
        case uninstalled = "Uninstalled", terminal = "Terminal", terminalClosed = "TerminalClosed"
        case transient = "Transient", store = "Store", sourceConfirmation = "SourceConfirmation"
        case storeError = "StoreError", wings = "Wings"
    }

    private struct Rejected: Decodable { let errors: [HostMessage] }
    private struct TreeBody: Decodable { let id: String; let tree: Node }
    private struct NoticeBody: Decodable { let id: String?; let message: HostMessage }
    private struct UninstalledBody: Decodable { let id: String }
    private struct TerminalBody: Decodable { let id: String; let node: String; let data: String }
    private struct TerminalClosedBody: Decodable { let id: String; let node: String }
    private struct SourceConfirmationBody: Decodable {
        let token: UInt64; let name: String; let url: String; let warning: HostMessage
    }
    private struct StoreErrorBody: Decodable { let message: HostMessage }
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
        case .wings: self = .wings(try c.decode(ShownWings.self, forKey: tag))
        case .store: self = .store(try c.decode(StoreState.self, forKey: tag))
        case .sourceConfirmation:
            let b = try c.decode(SourceConfirmationBody.self, forKey: tag)
            self = .sourceConfirmation(token: b.token, name: b.name, url: b.url, warning: b.warning)
        case .storeError: self = .storeError(try c.decode(StoreErrorBody.self, forKey: tag).message)
        }
    }

    public static func decode(_ data: Data) throws -> ShellMessage {
        // Terminal output is the most frequent and largest message, and its
        // text is full of escapes: JSONSerialization reads it about 4 times
        // faster than JSONDecoder (measured on 48 KiB of `seq` output).
        if data.starts(with: terminalPrefix),
           let o = try? JSONSerialization.jsonObject(with: data) as? [String: [String: String]],
           let b = o["Terminal"], let id = b["id"], let node = b["node"], let text = b["data"] {
            return .terminal(id: id, node: node, data: text)
        }
        return try JSONDecoder().decode(ShellMessage.self, from: data)
    }

    private static let terminalPrefix = Data(#"{"Terminal":"#.utf8)
}

// MARK: - Inputs

public enum WidgetEventKind: String, Encodable, Sendable { case press, change, submit, focus, blur, input, resize, shortcut }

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
    case storeOpen
    case storeRefresh
    case sourceAdd(url: String)
    case sourceAnswer(token: UInt64, confirm: Bool)
    case sourceRemove(source: String)
    case sourceSetEnabled(source: String, enabled: Bool)
    case sourceRestoreOfficial
    case storeInstall(source: String, id: String)
    case storeUpdate(id: String)
    case storeSetUpdates(check: Bool, autoUpdate: Bool)
    /// `place`: `left-1` to `right-3`, or nil to take the wing away.
    case setWingPlace(id: String, wing: String, place: String?)
    /// The placed wings, first highest priority, as addon and wing ids.
    case setWingOrder([WingRef])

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
        // A unit variant is a bare string in serde's externally tagged form.
        case .storeOpen: value = "StoreOpen"
        case .storeRefresh: value = "StoreRefresh"
        case .sourceRestoreOfficial: value = "SourceRestoreOfficial"
        case let .sourceAdd(url):
            value = ["SourceAdd": ["url": url]]
        case let .sourceAnswer(token, confirm):
            value = ["SourceAnswer": ["token": token, "decision": confirm ? "Confirm" : "Cancel"] as [String: Any]]
        case let .sourceRemove(source):
            value = ["SourceRemove": ["source": source]]
        case let .sourceSetEnabled(source, enabled):
            value = ["SourceSetEnabled": ["source": source, "enabled": enabled] as [String: Any]]
        case let .storeInstall(source, id):
            value = ["StoreInstall": ["source": source, "id": id]]
        case let .storeUpdate(id):
            value = ["StoreUpdate": ["id": id]]
        case let .storeSetUpdates(check, autoUpdate):
            value = ["StoreSetUpdates": ["check": check, "auto_update": autoUpdate]]
        case let .setWingPlace(id, wing, place):
            value = ["SetWingPlace": ["id": id, "wing": wing, "place": place ?? NSNull()] as [String: Any]]
        case let .setWingOrder(order):
            value = ["SetWingOrder": ["order": order.map { ["id": $0.id, "wing": $0.wing] }]]
        }
        // Only strings, numbers, booleans, null and arrays: serialization cannot fail.
        return try! JSONSerialization.data(withJSONObject: value, options: [.sortedKeys, .fragmentsAllowed])
    }
}
