import SwiftUI

/// The D1OSCUR3S palette (docs/design/IDENTITY.md section 4). Backgrounds are
/// pure black, like the notch; no view uses the system accent or system colors.
extension Color {
    /// Text and symbols.
    static let bone = Color(hex: 0xEFE6D6)
    /// Secondary text.
    static let warmGrey = Color(hex: 0xA8957F)
    /// Pandore's accent. A fill under bone text, never text or a thin line on
    /// black: it is too dark to read there.
    static let aegean = Color(hex: 0x1E4A5F)
    /// State colors: running, starting, waiting for the user, broken.
    static let verdigris = Color(hex: 0x4F7F6E)
    static let yellowOchre = Color(hex: 0xB8892B)
    static let burntOchre = Color(hex: 0x9C4A1E)
    static let pompeianRed = Color(hex: 0x8C2B22)

    /// Cell surfaces on black: opaque, Aegean-tinted, from quietest to
    /// strongest. Never bone at low opacity, which turns brown on black.
    static let well = Color(hex: 0x0B1418)
    static let cell = Color(hex: 0x112027)
    static let cellHover = Color(hex: 0x182C35)
    static let cellStrong = Color(hex: 0x213B47)
    /// Aegean on hover, for prominent buttons and selected rows.
    static let aegeanHover = Color(hex: 0x275A72)
    /// Pompeian red on hover, for destructive buttons.
    static let pompeianHover = Color(hex: 0xA0362C)
    /// Cell borders: at rest, and focused or selected.
    static let line = Color(hex: 0x1A2C34)
    static let lineFocus = Color(hex: 0x3D6578)

    init(hex: UInt32) {
        self.init(.sRGB, red: Double(hex >> 16 & 0xFF) / 255, green: Double(hex >> 8 & 0xFF) / 255,
                  blue: Double(hex & 0xFF) / 255)
    }
}

extension View {
    /// Text levels (primary, secondary, tertiary) and tint on the brand colors.
    func brandText() -> some View {
        foregroundStyle(Color.bone, Color.warmGrey, Color.warmGrey.opacity(0.6)).tint(.aegean)
    }
}

/// Bone text after a colored mark. Pompeian red and burnt ochre are too dark
/// to read as text on black, so the mark carries the color and the text stays
/// readable.
struct Flagged: View {
    let text: String
    var color: Color = .pompeianRed
    var symbol = "exclamationmark.octagon.fill"

    var body: some View {
        Label {
            Text(verbatim: text).foregroundStyle(Color.bone)
        } icon: {
            Image(systemName: symbol).foregroundStyle(color)
        }
    }
}

/// The button of the settings and confirmation windows, in place of the
/// system's grey bezels. Cell fill with a line border; `prominent` is
/// Aegean; a destructive role is Pompeian red. Bone text on all three.
struct BrandButton: ButtonStyle {
    var prominent = false

    func makeBody(configuration: Configuration) -> some View {
        Face(configuration: configuration, prominent: prominent)
    }

    private struct Face: View {
        let configuration: Configuration
        let prominent: Bool
        @Environment(\.controlSize) private var size
        @Environment(\.isEnabled) private var isEnabled
        @State private var hovering = false

        var body: some View {
            let small = size == .small || size == .mini
            let shape = RoundedRectangle(cornerRadius: small ? 6 : 8, style: .continuous)
            configuration.label
                .font(.system(size: small ? 12 : 13, weight: .medium))
                .foregroundStyle(Color.bone)
                .padding(.horizontal, small ? 10 : 14)
                .padding(.vertical, small ? 4 : 6)
                .background(shape.fill(fill))
                .overlay(shape.strokeBorder(prominent || destructive ? .clear : Color.line, lineWidth: 1))
                .contentShape(shape)
                .scaleEffect(configuration.isPressed ? 0.97 : 1)
                .opacity(isEnabled ? 1 : 0.45)
                .onHover { hovering = $0 }
                .animation(.easeOut(duration: 0.12), value: hovering)
                .animation(.easeOut(duration: 0.1), value: configuration.isPressed)
        }

        private var destructive: Bool { configuration.role == .destructive }

        private var fill: Color {
            let on = hovering && isEnabled
            if destructive { return on ? .pompeianHover : .pompeianRed }
            if prominent { return on ? .aegeanHover : .aegean }
            return on ? .cellHover : .cell
        }
    }
}
