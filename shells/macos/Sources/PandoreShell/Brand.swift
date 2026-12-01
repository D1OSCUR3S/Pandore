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
