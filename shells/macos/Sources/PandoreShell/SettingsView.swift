import PandoreShellCore
import SwiftUI

/// The settings window, opened from the top left circle: which module each
/// circle opens, the addon list with badges, import and quit.
struct SettingsView: View {
    let model: AppModel
    let send: (ShellInput) -> Void
    let setSlot: (CircleSlot, String?) -> Void
    let importAddon: () -> Void
    let quit: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(verbatim: L.text("shell.settings.circles")).font(.headline)
            Grid(alignment: .leading, horizontalSpacing: 12, verticalSpacing: 6) {
                ForEach(CircleSlot.allCases, id: \.self) { slot in
                    GridRow {
                        Text(verbatim: L.text(slot.key))
                        Picker(selection: binding(slot)) {
                            Text(verbatim: L.text("shell.settings.none")).tag("")
                            ForEach(model.addons) { Text(verbatim: $0.name).tag($0.id) }
                        } label: {
                            Text(verbatim: L.text(slot.key))
                        }
                        .labelsHidden()
                        .frame(maxWidth: 240)
                    }
                }
            }
            Divider()
            Text(verbatim: L.text("shell.addons.title")).font(.headline)
            AddonsView(model: model, send: send)
            HStack {
                Button(action: importAddon) { Text(verbatim: L.text("shell.menu.import")) }
                Spacer()
                Button(action: quit) { Text(verbatim: L.text("shell.menu.quit")) }
            }
        }
        .padding(20)
        .frame(minWidth: 560, minHeight: 640)
    }

    private func binding(_ slot: CircleSlot) -> Binding<String> {
        Binding(get: { model.slots[slot.rawValue] ?? "" },
                set: { setSlot(slot, $0.isEmpty ? nil : $0) })
    }
}
