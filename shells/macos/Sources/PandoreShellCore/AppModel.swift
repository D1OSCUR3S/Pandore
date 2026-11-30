import Foundation
import Observation

/// What the shell shows, built only from the core's messages. Lives on the
/// main actor; the bridge hops there before calling `apply`.
@MainActor
@Observable
public final class AppModel {
    public private(set) var addons: [AddonSummary] = []
    public private(set) var trees: [String: Node] = [:]
    /// A notice about one addon replaces its UI until its next tree.
    public private(set) var addonNotices: [String: HostMessage] = [:]
    public private(set) var notices: [HostMessage] = []
    public var confirmation: ConfirmationRequest?
    public var importErrors: [HostMessage]?
    public var selected: String?
    /// The panel shows the list of modules instead of the selected one.
    public var showingList = false
    /// Addon ids assigned to the circles, in `CircleSlot` order. Stored by the
    /// shell; nil is an empty circle.
    public var slots: [String?] = Array(repeating: nil, count: CircleSlot.allCases.count)
    /// What the panel shows when it opens. Stored by the shell.
    public var openTab = OpenTab()
    /// When the panel last closed, in seconds of system uptime.
    private var closedAt: Double?

    public init() {}

    public func apply(_ message: ShellMessage) {
        switch message {
        case let .addons(list):
            addons = list
            let live = Set(running.map(\.id))
            trees = trees.filter { live.contains($0.key) }
            if selected.map({ !live.contains($0) }) ?? true { selected = running.first?.id }
        case let .confirmationRequest(r): confirmation = r
        case let .importRejected(errors): importErrors = errors
        case let .tree(id, tree):
            trees[id] = tree
            addonNotices[id] = nil
        case let .notice(id?, message):
            addonNotices[id] = message
            trees[id] = nil
        case let .notice(nil, message): notices.append(message)
        case let .uninstalled(id):
            trees[id] = nil
            addonNotices[id] = nil
            slots = slots.map { $0 == id ? nil : $0 }
        case .terminal, .terminalClosed:
            // Fed straight to the terminal view by the shell, not kept here.
            break
        }
    }

    /// Addons that can show something in the panel: running, or with a notice.
    public var running: [AddonSummary] {
        addons.filter { $0.state == .running || $0.state == .starting || addonNotices[$0.id] != nil }
    }

    public var selectedTree: Node? { selected.flatMap { trees[$0] } }

    /// The tree the panel shows: the selected module's, unless the list or a
    /// notice replaces it.
    public var shownTree: Node? {
        guard !showingList, let id = selected, addonNotices[id] == nil else { return nil }
        return trees[id]
    }

    /// Whether the panel may become key: the shown tree has a text field (S6).
    public var wantsKeyboard: Bool { !showingList && (selectedTree?.hasTextInput ?? false) }

    /// The addons shown in `slots`, skipping empty circles and addons that
    /// are not running: an empty circle is not drawn.
    public func circles(_ slots: [CircleSlot]) -> [(CircleSlot, AddonSummary)] {
        let live = running
        return slots.compactMap { slot in
            guard let id = self.slots[slot.rawValue], let addon = live.first(where: { $0.id == id }) else { return nil }
            return (slot, addon)
        }
    }

    /// The panel opened at `now`: show the chosen tab, unless it closed less
    /// than `keepLastFor` seconds ago, or the chosen module is not running.
    public func panelOpened(now: Double) {
        defer { closedAt = nil }
        if let t = closedAt, now - t < openTab.keepLastFor { return }
        switch openTab.start {
        case .last: break
        case .list: showingList = true
        case let .module(id): if running.contains(where: { $0.id == id }) { show(id) }
        }
    }

    public func panelClosed(now: Double) { closedAt = now }

    /// Shows one module in the panel.
    public func show(_ id: String) {
        selected = id
        showingList = false
    }
}

/// The circles a user can assign a module to. The two upper left circles are
/// fixed: settings (top) and the module list (middle).
public enum CircleSlot: Int, CaseIterable, Sendable {
    // Stored by position: new cases go last so saved assignments keep their slot.
    case rightTop, rightBottom, bottomLeft, bottomMiddle, bottomRight, leftBottom, rightMiddle

    public static let left: [CircleSlot] = [.leftBottom]
    public static let right: [CircleSlot] = [.rightTop, .rightMiddle, .rightBottom]
    public static let bottom: [CircleSlot] = [.bottomLeft, .bottomMiddle, .bottomRight]
    /// Order of the pickers in the settings: left, right, then below.
    public static let settingsOrder: [CircleSlot] = left + right + bottom

    /// Host string key of the slot name in the settings.
    public var key: String {
        switch self {
        case .leftBottom: "shell.slot.left-bottom"
        case .rightTop: "shell.slot.right-top"
        case .rightMiddle: "shell.slot.right-middle"
        case .rightBottom: "shell.slot.right-bottom"
        case .bottomLeft: "shell.slot.bottom-left"
        case .bottomMiddle: "shell.slot.bottom-middle"
        case .bottomRight: "shell.slot.bottom-right"
        }
    }
}

/// What the panel shows when it opens: the last thing shown, the module
/// list, or one module. `keepLastFor` seconds after a close, it reopens on
/// the last thing shown whatever `start` says; 0 turns that off.
public struct OpenTab: Equatable, Sendable {
    public enum Start: Hashable, Sendable {
        case last, list
        case module(String)
    }

    public var start: Start = .last
    public var keepLastFor: Double = 0

    public init(start: Start = .last, keepLastFor: Double = 0) {
        self.start = start
        self.keepLastFor = keepLastFor
    }

    /// Stored form: `last`, `list` or `module:<id>`.
    public var stored: String {
        switch start {
        case .last: "last"
        case .list: "list"
        case let .module(id): "module:\(id)"
        }
    }

    public static func start(stored: String?) -> Start {
        switch stored {
        case "list": .list
        case let s? where s.hasPrefix("module:"): .module(String(s.dropFirst("module:".count)))
        default: .last
        }
    }
}
