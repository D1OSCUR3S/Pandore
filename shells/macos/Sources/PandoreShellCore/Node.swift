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
    /// `height`: visible height in points; absent, it grows with its child.
    case scroll(Node, height: Double?)
    /// One child the user clicks as a whole: a `press` event with `id`.
    /// `selected` draws it as the chosen one (an open gauge); `plain`
    /// draws the child alone, without the card (a list row).
    case pressable(id: String, child: Node, selected: Bool, plain: Bool)
    case text(String, TextStyle)
    /// `icon`, if set, is a named symbol (`ButtonIcon` in the core); drawn instead of the label.
    case button(id: String, label: String, icon: String?)
    case textInput(TextInput)
    /// A terminal the shell draws; output comes as `ShellMessage.terminal`.
    /// `font`: a font family name, the shell's monospaced font when nil or
    /// not installed.
    case terminal(id: String, font: String?)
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
    /// Draws nothing; keeps the open panel open while shown.
    case keepOpen

    enum CodingKeys: String, CodingKey {
        case type, children, child, text, size, height, weight, monospace, color
        case id, label, value, placeholder, multiline, secure, path, data, active, icon, marquee, level, name, selected, plain, font
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        switch try c.decode(String.self, forKey: .type) {
        case "column": self = .column(try c.decode([Node].self, forKey: .children))
        case "row": self = .row(try c.decode([Node].self, forKey: .children))
        case "scroll": self = .scroll(try c.decode(Node.self, forKey: .child),
                                      height: try c.decodeIfPresent(Double.self, forKey: .height))
        case "pressable":
            self = .pressable(id: try c.decode(String.self, forKey: .id),
                              child: try c.decode(Node.self, forKey: .child),
                              selected: try c.decodeIfPresent(Bool.self, forKey: .selected) ?? false,
                              plain: try c.decodeIfPresent(Bool.self, forKey: .plain) ?? false)
        case "terminal":
            self = .terminal(id: try c.decode(String.self, forKey: .id),
                             font: try c.decodeIfPresent(String.self, forKey: .font))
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
        case "keep-open": self = .keepOpen
        case let other:
            throw DecodingError.dataCorruptedError(forKey: .type, in: c,
                                                   debugDescription: "unknown node \(other)")
        }
    }

    /// The tree of an addon without a page (MANIFEST.md section 5). The
    /// core sends pages without their wings.
    public static let noPage = Node.column([])

    /// Whether the panel stays open while this tree is shown.
    public var keepsOpen: Bool {
        switch self {
        case .keepOpen: return true
        case let .column(c), let .row(c): return c.contains { $0.keepsOpen }
        case let .scroll(child, _), let .pressable(_, child, _, _): return child.keepsOpen
        default: return false
        }
    }

    /// Whether the tree has a text field, so the panel may take the keyboard.
    public var hasTextInput: Bool {
        switch self {
        case .textInput, .terminal: return true
        case let .column(c), let .row(c): return c.contains { $0.hasTextInput }
        case let .scroll(child, _), let .pressable(_, child, _, _): return child.hasTextInput
        default: return false
        }
    }
}
