import PandoreShellCore
import SwiftUI

/// The settings window, opened from the top left circle: a sidebar with two
/// pages. The notch page assigns modules to the circles on a small picture of
/// the open panel; the addons page holds the addon list with badges, import
/// and quit. Colours follow the system accent.
struct SettingsView: View {
    let model: AppModel
    let send: (ShellInput) -> Void
    let setSlot: (CircleSlot, String?) -> Void
    let importAddon: () -> Void
    let quit: () -> Void

    @State private var page: Page? = .notch

    enum Page: CaseIterable, Identifiable {
        case notch, addons
        var id: Self { self }
        var title: String { self == .notch ? "shell.settings.page.notch" : "shell.addons.title" }
        var symbol: String { self == .notch ? "rectangle.topthird.inset.filled" : "square.grid.2x2" }
    }

    var body: some View {
        NavigationSplitView {
            List(Page.allCases, selection: $page) { p in
                Label { Text(verbatim: L.text(p.title)) } icon: { Image(systemName: p.symbol) }
            }
            .navigationSplitViewColumnWidth(min: 170, ideal: 190, max: 240)
        } detail: {
            switch page ?? .notch {
            case .notch: notchPage
            case .addons: addonsPage
            }
        }
        .frame(minWidth: 820, idealWidth: 900, minHeight: 560, idealHeight: 640)
    }

    private func title(_ key: String) -> some View {
        Text(verbatim: L.text(key)).font(.title.bold())
    }

    private var notchPage: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                title("shell.settings.page.notch")
                VStack(alignment: .leading, spacing: 14) {
                    Text(verbatim: L.text("shell.settings.circles")).font(.headline)
                    CirclePreview(model: model, setSlot: setSlot)
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 24)
                        .background(Color.primary.opacity(0.04), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                    Text(verbatim: L.text("shell.settings.circles.hint"))
                        .font(.callout)
                        .foregroundStyle(.secondary)
                }
                .card()
            }
            .padding(28)
            .frame(maxWidth: 760, alignment: .leading)
            .frame(maxWidth: .infinity)
        }
    }

    private var addonsPage: some View {
        VStack(alignment: .leading, spacing: 20) {
            title("shell.addons.title")
            AddonsView(model: model, send: send)
                .scrollContentBackground(.hidden)
                .card(padding: 6)
            VStack(spacing: 0) {
                ActionRow(symbol: "square.and.arrow.down", key: "shell.menu.import", action: importAddon)
                Divider().padding(.leading, 48)
                ActionRow(symbol: "power", key: "shell.menu.quit", action: quit)
            }
            .card(padding: 6)
        }
        .padding(28)
        .frame(maxWidth: 760, alignment: .leading)
        .frame(maxWidth: .infinity)
    }
}

private extension View {
    /// A rounded group slightly lighter than the window background.
    func card(padding: CGFloat = 16) -> some View {
        self.padding(padding)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Color.primary.opacity(0.05), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
    }
}

/// A row that is a button: a tinted symbol tile and a label.
private struct ActionRow: View {
    let symbol: String
    let key: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 12) {
                Image(systemName: symbol)
                    .font(.system(size: 13, weight: .medium))
                    .foregroundStyle(Color.accentColor)
                    .frame(width: 26, height: 26)
                    .background(Color.accentColor.opacity(0.15), in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                Text(verbatim: L.text(key))
                Spacer()
                Image(systemName: "chevron.right").foregroundStyle(.tertiary)
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 8)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

/// A small picture of the open panel with its circles, laid out like
/// `NotchGeometry.open` at a smaller scale. The two upper left circles are
/// fixed; a click on any other circle chooses the module it opens.
private struct CirclePreview: View {
    let model: AppModel
    let setSlot: (CircleSlot, String?) -> Void

    private let d: CGFloat = 30
    private let gap: CGFloat = 9
    private let shape = CGSize(width: 340, height: 3 * 30 + 4 * 9)

    var body: some View {
        let side = d + gap
        VStack(spacing: gap) {
            HStack(alignment: .top, spacing: gap) {
                column(fixed: [("gearshape", "shell.circle.settings"), ("square.grid.2x2", "shell.addons.title")],
                       slots: CircleSlot.left)
                UnevenRoundedRectangle(bottomLeadingRadius: 18, bottomTrailingRadius: 18)
                    .fill(.black)
                    .frame(width: shape.width, height: shape.height)
                column(fixed: [], slots: CircleSlot.right)
            }
            HStack(spacing: gap) {
                ForEach(CircleSlot.bottom, id: \.self) { SlotCircle(slot: $0, model: model, setSlot: setSlot, d: d) }
            }
        }
        .frame(width: shape.width + 2 * side)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: L.text("shell.settings.circles")))
    }

    private func column(fixed: [(String, String)], slots: [CircleSlot]) -> some View {
        VStack(spacing: gap) {
            ForEach(fixed, id: \.0) { symbol, key in
                Image(systemName: symbol)
                    .font(.system(size: 13, weight: .medium))
                    .foregroundStyle(.white.opacity(0.6))
                    .frame(width: d, height: d)
                    .background(Circle().fill(.black))
                    .accessibilityLabel(Text(verbatim: L.text(key)))
            }
            ForEach(slots, id: \.self) { SlotCircle(slot: $0, model: model, setSlot: setSlot, d: d) }
        }
        .padding(.top, gap)
    }
}

/// One assignable circle: the module's initial, or a dashed outline with a
/// plus in the accent colour when empty. A click shows the choices.
private struct SlotCircle: View {
    let slot: CircleSlot
    let model: AppModel
    let setSlot: (CircleSlot, String?) -> Void
    let d: CGFloat
    @State private var choosing = false

    private var addon: AddonSummary? {
        model.slots[slot.rawValue].flatMap { id in model.addons.first { $0.id == id } }
    }

    var body: some View {
        Button { choosing = true } label: {
            ZStack {
                if let addon {
                    Circle().fill(.black)
                    Circle().strokeBorder(Color.accentColor, lineWidth: choosing ? 2 : 0)
                    AddonIcon(addon: addon, size: 14).foregroundStyle(.white)
                } else {
                    Circle().strokeBorder(Color.accentColor, style: StrokeStyle(lineWidth: 1.5, dash: [3, 3]))
                    Image(systemName: "plus").font(.system(size: 12, weight: .semibold)).foregroundStyle(Color.accentColor)
                }
            }
            .frame(width: d, height: d)
            .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .help(Text(verbatim: L.text(slot.key)))
        .accessibilityLabel(Text(verbatim: L.text(slot.key)))
        .accessibilityValue(Text(verbatim: addon?.name ?? L.text("shell.settings.none")))
        .popover(isPresented: $choosing, arrowEdge: .bottom) {
            VStack(alignment: .leading, spacing: 2) {
                Text(verbatim: L.text(slot.key)).font(.headline).padding(.bottom, 6)
                choice(nil, L.text("shell.settings.none"))
                ForEach(model.addons) { addon in
                    // A disabled module cannot be placed: its circle would not be drawn.
                    choice(addon.id, addon.name, addon: addon,
                           enabled: addon.state == .running || addon.state == .starting)
                }
            }
            .padding(12)
            .frame(minWidth: 200, alignment: .leading)
        }
    }

    private func choice(_ id: String?, _ name: String, addon: AddonSummary? = nil, enabled: Bool = true) -> some View {
        Button {
            setSlot(slot, id)
            choosing = false
        } label: {
            HStack {
                if let addon { AddonIcon(addon: addon, size: 14) }
                Text(verbatim: name)
                Spacer()
                if !enabled { Text(verbatim: L.text(addon?.state.key ?? "")).foregroundStyle(.secondary) }
                if model.slots[slot.rawValue] == id { Image(systemName: "checkmark").foregroundStyle(Color.accentColor) }
            }
            .padding(.vertical, 4)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!enabled)
        .accessibilityAddTraits(model.slots[slot.rawValue] == id ? .isSelected : [])
    }
}
