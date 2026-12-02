import AppKit
import PandoreShellCore
import SwiftUI

/// One choice of a `Dropdown`: its value, its text and an optional icon.
struct DropdownOption<Value: Hashable>: Identifiable {
    let value: Value
    let title: String
    var icon: Image? = nil
    /// Drawn after a divider, to split groups of choices.
    var startsGroup = false

    var id: Value { value }
}

/// A rounded button showing the current choice, with the icon of that choice
/// and a chevron, over the native menu. The menu keeps the system's keyboard
/// and VoiceOver handling and its checkmark on the current choice.
struct Dropdown<Value: Hashable>: View {
    let options: [DropdownOption<Value>]
    @Binding var selection: Value
    /// Shown when the selection matches no option.
    var placeholder = ""
    @State private var hovering = false
    @Environment(\.isEnabled) private var isEnabled

    private var current: DropdownOption<Value>? { options.first { $0.value == selection } }

    var body: some View {
        Menu {
            Picker(selection: $selection) {
                ForEach(options) { option in
                    if option.startsGroup { Divider() }
                    if let icon = option.icon {
                        Label { Text(verbatim: option.title) } icon: { icon }.tag(option.value)
                    } else {
                        Text(verbatim: option.title).tag(option.value)
                    }
                }
            } label: { EmptyView() }
                .pickerStyle(.inline)
                .labelsHidden()
        } label: {
            HStack(spacing: 7) {
                if let icon = current?.icon {
                    icon.foregroundStyle(Color.bone)
                }
                Text(verbatim: current?.title ?? placeholder)
                    .lineLimit(1)
                    .foregroundStyle(current == nil ? .secondary : .primary)
                Image(systemName: "chevron.up.chevron.down")
                    .font(.system(size: 9, weight: .semibold))
                    .foregroundStyle(.secondary)
            }
            .padding(.leading, 10)
            .padding(.trailing, 8)
            .padding(.vertical, 5)
            .background(hovering ? Color.cellHover : Color.cell,
                        in: RoundedRectangle(cornerRadius: 7, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 7, style: .continuous)
                .strokeBorder(Color.line, lineWidth: 0.5))
            .contentShape(RoundedRectangle(cornerRadius: 7, style: .continuous))
        }
        .menuStyle(.button)
        .buttonStyle(.plain)
        .menuIndicator(.hidden)
        .fixedSize()
        .opacity(isEnabled ? 1 : 0.45)
        .onHover { hovering = $0 && isEnabled }
        .animation(.easeOut(duration: 0.12), value: hovering)
        .accessibilityValue(Text(verbatim: current?.title ?? placeholder))
    }
}

/// An addon's icon as an `Image`, so a native menu item can draw it.
@MainActor func addonMenuImage(_ addon: AddonSummary) -> Image {
    // A copy: the cached image is shared and keeps its own size.
    guard let source = cachedIcon(path: addon.icon), let image = source.copy() as? NSImage else {
        return Image(systemName: "puzzlepiece.extension")
    }
    image.size = NSSize(width: 14, height: 14)
    image.isTemplate = true
    return Image(nsImage: image)
}
