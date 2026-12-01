import Foundation

/// A resolved widget node (`ShellNode` in the core): every label is display
/// text already. Docs: docs/specs/MANIFEST.md section 5.
public indirect enum Node: Decodable, Equatable, Sendable {
    public enum TextSize: String, Decodable, Sendable { case small, normal, large }
    public enum Weight: String, Decodable, Sendable { case normal, bold }
    public enum TextColor: String, Decodable, Sendable { case `default`, secondary, error }

    public struct TextStyle: Equatable, Sendable {
        public let size: TextSize
        public let weight: Weight
        public let monospace: Bool
        public let color: TextColor
        /// One line that scrolls sideways when it does not fit.
        public let marquee: Bool
    }

    public struct TextInput: Equatable, Sendable {
        public let id: String
        public let value: String
        public let placeholder: String?
        public let multiline: Bool
        public let secure: Bool
    }

    case column([Node])
    case row([Node])
    case scroll(Node)
    case text(String, TextStyle)
    /// `icon`, if set, is a named symbol (`ButtonIcon` in the core); drawn instead of the label.
    case button(id: String, label: String, icon: String?)
    case textInput(TextInput)
    /// A terminal the shell draws; output comes as `ShellMessage.terminal`.
    case terminal(id: String)
    /// A package file (`path`) or base64 bytes (`data`); a square of `size` points if set.
    case image(path: String?, data: String?, size: Double?)
    case meter(Double)
    /// A named symbol (`ButtonIcon` in the core), decoration only.
    case icon(String)
    /// Animated bars while active, still otherwise.
    case visualizer(active: Bool)
    /// A line that shakes harder and faster as `level` (0 to 1) rises.
    case wave(level: Double)
    case spacer
    /// Either side of the camera housing, in the top band of the panel.
    /// `openOnly`: shown only in the open panel, so the closed notch has no wings.
    case header(leading: [Node], trailing: [Node], openOnly: Bool = false)

    enum CodingKeys: String, CodingKey {
        case type, children, child, text, size, weight, monospace, color
        case id, label, value, placeholder, multiline, secure, path, leading, trailing, data, active, icon, marquee, level, name, openOnly = "open_only"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        switch try c.decode(String.self, forKey: .type) {
        case "column": self = .column(try c.decode([Node].self, forKey: .children))
        case "row": self = .row(try c.decode([Node].self, forKey: .children))
        case "scroll": self = .scroll(try c.decode(Node.self, forKey: .child))
        case "terminal": self = .terminal(id: try c.decode(String.self, forKey: .id))
        case "text":
            self = .text(try c.decode(String.self, forKey: .text), TextStyle(
                size: try c.decode(TextSize.self, forKey: .size),
                weight: try c.decode(Weight.self, forKey: .weight),
                monospace: try c.decode(Bool.self, forKey: .monospace),
                color: try c.decode(TextColor.self, forKey: .color),
                marquee: try c.decodeIfPresent(Bool.self, forKey: .marquee) ?? false))
        case "button":
            self = .button(id: try c.decode(String.self, forKey: .id),
                           label: try c.decode(String.self, forKey: .label),
                           icon: try c.decodeIfPresent(String.self, forKey: .icon))
        case "text-input":
            self = .textInput(TextInput(
                id: try c.decode(String.self, forKey: .id),
                value: try c.decode(String.self, forKey: .value),
                placeholder: try c.decodeIfPresent(String.self, forKey: .placeholder),
                multiline: try c.decode(Bool.self, forKey: .multiline),
                secure: try c.decode(Bool.self, forKey: .secure)))
        case "image":
            self = .image(path: try c.decodeIfPresent(String.self, forKey: .path),
                          data: try c.decodeIfPresent(String.self, forKey: .data),
                          size: try c.decodeIfPresent(Double.self, forKey: .size))
        case "visualizer": self = .visualizer(active: try c.decode(Bool.self, forKey: .active))
        case "meter": self = .meter(try c.decode(Double.self, forKey: .value))
        case "icon": self = .icon(try c.decode(String.self, forKey: .name))
        case "wave": self = .wave(level: try c.decode(Double.self, forKey: .level))
        case "spacer": self = .spacer
        case "header":
            self = .header(leading: try c.decode([Node].self, forKey: .leading),
                           trailing: try c.decode([Node].self, forKey: .trailing),
                           openOnly: try c.decodeIfPresent(Bool.self, forKey: .openOnly) ?? false)
        case let other:
            throw DecodingError.dataCorruptedError(forKey: .type, in: c,
                                                   debugDescription: "unknown node \(other)")
        }
    }

    /// The tree of an addon without a page (MANIFEST.md section 5).
    public static let noPage = Node.column([])

    /// Whether the root column's header shows only in the open panel.
    public var headerOpenOnly: Bool {
        guard case let .column(children) = self else { return false }
        return children.contains { if case .header(_, _, true) = $0 { true } else { false } }
    }

    /// The header drawn beside the notch while it is closed: none for an
    /// open-only header.
    public var wingHeader: (leading: [Node], trailing: [Node])? {
        headerOpenOnly ? nil : splitHeader.header
    }

    /// The root column's header, if any, and the tree without it. The core
    /// allows a header only there.
    public var splitHeader: (header: (leading: [Node], trailing: [Node])?, body: Node) {
        guard case let .column(children) = self,
              let i = children.firstIndex(where: { if case .header = $0 { true } else { false } }),
              case let .header(leading, trailing, _) = children[i]
        else { return (nil, self) }
        var rest = children
        rest.remove(at: i)
        return ((leading, trailing), .column(rest))
    }

    /// Whether the tree has a text field, so the panel may take the keyboard.
    public var hasTextInput: Bool {
        switch self {
        case .textInput, .terminal: return true
        case let .column(c), let .row(c): return c.contains { $0.hasTextInput }
        case let .header(l, t, _): return (l + t).contains { $0.hasTextInput }
        case let .scroll(child): return child.hasTextInput
        default: return false
        }
    }
}
