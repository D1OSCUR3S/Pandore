import SwiftUI

/// A titled group of setting rows on one card, rows split by dividers the
/// caller places.
struct SettingsGroup<Content: View>: View {
    let title: String
    @ViewBuilder let content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(verbatim: title)
                .font(.system(size: 11, weight: .semibold))
                .textCase(.uppercase)
                .foregroundStyle(Color.warmGrey)
                .padding(.leading, 4)
                .accessibilityAddTraits(.isHeader)
            VStack(spacing: 0) { content }
                .card(padding: 4)
                .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(Color.line, lineWidth: 1))
        }
    }
}

/// One setting: a symbol tile, a title with an optional subtitle, and a
/// trailing control.
struct PrefRow<Trailing: View>: View {
    let symbol: String
    let title: String
    var subtitle: String? = nil
    var tint: Color = .aegean
    @ViewBuilder let trailing: Trailing

    var body: some View {
        HStack(spacing: 12) {
            Image(systemName: symbol)
                .font(.system(size: 13, weight: .medium))
                .foregroundStyle(Color.bone)
                .frame(width: 28, height: 28)
                .background(tint, in: RoundedRectangle(cornerRadius: 7, style: .continuous))
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 1) {
                Text(verbatim: title)
                if let subtitle {
                    Text(verbatim: subtitle).font(.caption).foregroundStyle(.secondary)
                }
            }
            Spacer(minLength: 12)
            trailing
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 8)
    }
}

/// A switch for a `PrefRow`, its label kept for accessibility.
struct RowSwitch: View {
    let label: String
    @Binding var isOn: Bool

    var body: some View {
        Toggle(isOn: $isOn) { Text(verbatim: label) }
            .toggleStyle(.switch)
            .labelsHidden()
            .controlSize(.small)
    }
}

/// The divider between two `PrefRow`s, aligned with their text.
struct RowDivider: View {
    var body: some View { Divider().padding(.leading, 50) }
}

/// A card that is one button: cell fill, line border, lighter on hover, and
/// a focus-colored border when `highlight`.
struct TileButton<Content: View>: View {
    var highlight = false
    let action: () -> Void
    @ViewBuilder let content: Content
    @State private var hovering = false

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 10, style: .continuous)
        Button(action: action) {
            content
                .padding(12)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(hovering ? Color.cellHover : Color.cell, in: shape)
                .overlay(shape.strokeBorder(highlight || hovering ? Color.lineFocus : Color.line, lineWidth: 1))
                .contentShape(shape)
                .scaleEffect(hovering ? 1.01 : 1)
        }
        .buttonStyle(.plain)
        .onHover { hovering = $0 }
        .animation(.easeOut(duration: 0.12), value: hovering)
    }
}
