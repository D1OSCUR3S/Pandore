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
        }
    }

    /// Addons that can show something in the panel: running, or with a notice.
    public var running: [AddonSummary] {
        addons.filter { $0.state == .running || $0.state == .starting || addonNotices[$0.id] != nil }
    }

    public var selectedTree: Node? { selected.flatMap { trees[$0] } }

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

    /// Shows one module in the panel.
    public func show(_ id: String) {
        selected = id
        showingList = false
    }
}

/// The circles a user can assign a module to. The two left circles are fixed:
/// settings (top) and the module list (bottom).
public enum CircleSlot: Int, CaseIterable, Sendable {
    case rightTop, rightBottom, bottomLeft, bottomMiddle, bottomRight

    public static let right: [CircleSlot] = [.rightTop, .rightBottom]
    public static let bottom: [CircleSlot] = [.bottomLeft, .bottomMiddle, .bottomRight]

    /// Host string key of the slot name in the settings.
    public var key: String {
        switch self {
        case .rightTop: "shell.slot.right-top"
        case .rightBottom: "shell.slot.right-bottom"
        case .bottomLeft: "shell.slot.bottom-left"
        case .bottomMiddle: "shell.slot.bottom-middle"
        case .bottomRight: "shell.slot.bottom-right"
        }
    }
}
