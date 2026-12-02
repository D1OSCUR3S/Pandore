import PandoreShellCore
import ServiceManagement
import SwiftUI

/// The settings window, opened from the top left circle: a sidebar with the
/// notch page, the wings page, the addons page and one page per addon,
/// bundled addons first.
/// The notch page assigns modules to the circles on a small picture of the
/// open panel; the addons page lists the addons with import. Quit sits at
/// the bottom of the sidebar.
/// Colours come from the D1OSCUR3S palette (Brand.swift).
struct SettingsView: View {
    let model: AppModel
    let send: (ShellInput) -> Void
    let setSlot: (CircleSlot, String?) -> Void
    let setOpenTab: (OpenTab) -> Void
    let importAddon: () -> Void
    let quit: () -> Void

    @State private var page: Page? = .general

    enum Page: Hashable {
        case general, notch, wings, addons, store
        case addon(String)
    }

    var body: some View {
        NavigationSplitView {
            // Drawn rows, not a List: a sidebar List draws its selection and
            // icons in the system accent, which `.tint` does not override.
            ScrollView {
                VStack(alignment: .leading, spacing: 2) {
                    SidebarRow(page: .general, current: $page) {
                        HStack {
                            Label { Text(verbatim: L.text("shell.settings.page.general")) } icon: { Image(systemName: "gearshape") }
                            Spacer()
                            if Updater.shared.available != nil { UpdateBadge() }
                        }
                    }
                    SidebarRow(page: .notch, current: $page) {
                        Label { Text(verbatim: L.text("shell.settings.page.notch")) } icon: { Image(systemName: "rectangle.topthird.inset.filled") }
                    }
                    SidebarRow(page: .wings, current: $page) {
                        Label { Text(verbatim: L.text("shell.settings.page.wings")) } icon: { Image(systemName: "rectangle.split.3x1") }
                    }
                    SidebarRow(page: .addons, current: $page) {
                        Label { Text(verbatim: L.text("shell.addons.title")) } icon: { Image(systemName: "square.grid.2x2") }
                    }
                    SidebarRow(page: .store, current: $page) {
                        Label { Text(verbatim: L.text("shell.store.title")) } icon: { Image(systemName: "shippingbox") }
                    }
                    sidebarAddons("shell.addons.section.bundled", model.addons.filter(\.bundled))
                    sidebarAddons("shell.addons.section.imported", model.addons.filter { !$0.bundled })
                }
                .padding(.horizontal, 10)
                .padding(.bottom, 10)
                // Just under the window buttons, not under the whole toolbar band.
                .padding(.top, 40)
            }
            .ignoresSafeArea(edges: .top)
            // Pure black, not the grey sidebar material.
            .background(Color.black)
            .safeAreaInset(edge: .bottom) { QuitButton(action: quit).padding(10) }
            .navigationSplitViewColumnWidth(min: 170, ideal: 200, max: 260)
        } detail: {
            Group {
            switch page ?? .general {
            case .general: generalPage
            case .notch: notchPage
            case .wings: WingsPage(model: model, send: send)
            case .addons: addonsPage
            case .store: StorePage(model: model, send: send)
            case let .addon(id):
                if let addon = model.addons.first(where: { $0.id == id }) {
                    AddonDetail(addon: addon, model: model, send: send, setSlot: setSlot).id(id)
                } else {
                    // Uninstalled while its page was open.
                    addonsPage
                }
            }
            }
            // The toolbar band is empty over the detail: start at the window's
            // top edge, the page padding gives the gap.
            .ignoresSafeArea(edges: .top)
        }
        .frame(minWidth: 820, idealWidth: 900, minHeight: 560, idealHeight: 640)
    }

    @ViewBuilder
    private func sidebarAddons(_ key: String, _ addons: [AddonSummary]) -> some View {
        if !addons.isEmpty {
            Text(verbatim: L.text(key))
                .font(.caption.weight(.semibold))
                .foregroundStyle(.secondary)
                .padding(.horizontal, 10)
                .padding(.top, 14)
                .padding(.bottom, 2)
                .accessibilityAddTraits(.isHeader)
            ForEach(addons) { addon in
                SidebarRow(page: .addon(addon.id), current: $page) {
                    HStack {
                        Label { Text(verbatim: addon.name) } icon: { AddonIcon(addon: addon, size: 14) }
                        Spacer()
                        Circle().fill(statusColor(addon.state, failed: model.addonNotices[addon.id] != nil))
                            .frame(width: 7, height: 7)
                            .accessibilityLabel(Text(verbatim: L.text(addon.state.key)))
                    }
                }
            }
        }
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
                        .background(Color.well, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                    Text(verbatim: L.text("shell.settings.circles.hint"))
                        .font(.callout)
                        .foregroundStyle(.secondary)
                }
                .card()
                OpenTabCard(model: model, set: setOpenTab).card()
            }
            .padding(28)
            .frame(maxWidth: 760, alignment: .leading)
            .frame(maxWidth: .infinity)
        }
    }

    private var generalPage: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                title("shell.settings.page.general")
                UpdateCard(updater: Updater.shared).card()
                LaunchAtLoginCard().card()
                AnimationsCard().card()
            }
            .padding(28)
            .frame(maxWidth: 760, alignment: .leading)
            .frame(maxWidth: .infinity)
        }
    }

    private var addonsPage: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                title("shell.addons.title")
                AddonsView(model: model) { page = .addon($0) }
                ActionRow(symbol: "square.and.arrow.down", key: "shell.menu.import", action: importAddon)
                    .card(padding: 6)
            }
            .padding(28)
            .frame(maxWidth: 760, alignment: .leading)
            .frame(maxWidth: .infinity)
        }
    }
}

/// What the panel shows when it opens, and how long after a close it
/// reopens on the last thing shown anyway.
private struct OpenTabCard: View {
    let model: AppModel
    let set: (OpenTab) -> Void

    private static let delays: [Double] = [0, 5, 10, 30, 60, 300]

    var body: some View {
        let tab = model.openTab
        VStack(alignment: .leading, spacing: 12) {
            Text(verbatim: L.text("shell.settings.open")).font(.headline)
            LabeledContent {
                Dropdown(options: startOptions,
                         selection: Binding(get: { tab.start }, set: { set(OpenTab(start: $0, keepLastFor: tab.keepLastFor)) }))
            } label: { Text(verbatim: L.text("shell.settings.open.start")) }
            LabeledContent {
                Dropdown(options: Self.delays.map { DropdownOption(value: $0, title: Self.label($0)) },
                         selection: Binding(get: { tab.keepLastFor }, set: { set(OpenTab(start: tab.start, keepLastFor: $0)) }))
            } label: { Text(verbatim: L.text("shell.settings.open.keep")) }
                .disabled(tab.start == .last)
        }
    }

    private var startOptions: [DropdownOption<OpenTab.Start>] {
        [DropdownOption(value: .last, title: L.text("shell.settings.open.last"), icon: Image(systemName: "clock.arrow.circlepath")),
         DropdownOption(value: .list, title: L.text("shell.settings.open.list"), icon: Image(systemName: "square.grid.2x2"))]
            + model.placeable.enumerated().map { i, addon in
                DropdownOption(value: .module(addon.id), title: addon.name, icon: addonMenuImage(addon), startsGroup: i == 0)
            }
    }

    private static func label(_ s: Double) -> String {
        switch s {
        case 0: L.text("shell.settings.open.keep.off")
        case ..<60: L.text("shell.settings.open.seconds", [("count", String(Int(s)))])
        default: L.text("shell.settings.open.minutes", [("count", String(Int(s / 60)))])
        }
    }
}

/// Pandore's own updates: where it stands, one button, and the automatic switch.
private struct UpdateCard: View {
    let updater: Updater
    @AppStorage(Updater.autoKey) private var automatic = false

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 8) {
                Text(verbatim: L.text("shell.update.title")).font(.headline)
                if updater.available != nil { UpdateBadge() }
            }
            HStack {
                Text(verbatim: status).foregroundStyle(.secondary)
                Spacer()
                if updater.available != nil {
                    Button { Task { await updater.install() } } label: { Text(verbatim: L.text("shell.update.install")) }
                        .disabled(updater.phase == .installing)
                } else {
                    Button { Task { await updater.check() } } label: { Text(verbatim: L.text("shell.update.check")) }
                        .disabled(updater.phase == .checking)
                }
            }
            Toggle(isOn: $automatic) { Text(verbatim: L.text("shell.update.automatic")) }
                .toggleStyle(.switch)
        }
    }

    private var status: String {
        switch updater.phase {
        case .checking: return L.text("shell.update.checking")
        case .installing: return L.text("shell.update.installing", [("version", updater.available?.version ?? "")])
        case let .failed(key): return L.text(key)
        case .idle, .upToDate:
            if let r = updater.available { return L.text("shell.update.available", [("version", r.version), ("current", Updater.current)]) }
            return L.text("shell.update.current", [("version", Updater.current)])
        }
    }
}

/// A small ochre dot: a newer Pandore is available.
struct UpdateBadge: View {
    var body: some View {
        Circle().fill(Color.yellowOchre)
            .frame(width: 8, height: 8)
            .accessibilityLabel(Text(verbatim: L.text("shell.update.badge")))
            .help(Text(verbatim: L.text("shell.update.badge")))
    }
}

/// Opens Pandore when the user logs in. The state lives in macOS (System
/// Settings > General > Login Items), so it is read back from there.
private struct LaunchAtLoginCard: View {
    @State private var on = SMAppService.mainApp.status == .enabled

    var body: some View {
        Toggle(isOn: Binding(get: { on }, set: { want in
            do {
                if want { try SMAppService.mainApp.register() } else { try SMAppService.mainApp.unregister() }
            } catch {
                NSLog("Pandore: login item: \(error)")
            }
            on = SMAppService.mainApp.status == .enabled
        })) { Text(verbatim: L.text("shell.settings.login")).font(.headline) }
            .toggleStyle(.switch)
    }
}

/// The settings ink drop and the app-wide reduced motion. The ink toggle is
/// off while motion is reduced, here or in the system.
private struct AnimationsCard: View {
    @AppStorage(Motion.inkDropKey) private var inkDrop = true
    @AppStorage(Motion.reduceKey) private var reduce = false
    @Environment(\.accessibilityReduceMotion) private var systemReduce

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(verbatim: L.text("shell.settings.animations")).font(.headline)
            Toggle(isOn: $inkDrop) { Text(verbatim: L.text("shell.settings.animations.ink")) }
                .disabled(reduce || systemReduce)
            Toggle(isOn: $reduce) { Text(verbatim: L.text("shell.settings.animations.reduce")) }
                .disabled(systemReduce)
        }
        .toggleStyle(.switch)
    }
}

/// One sidebar entry: bone text, an Aegean fill when selected, a faint bone
/// fill on hover.
private struct SidebarRow<Content: View>: View {
    let page: SettingsView.Page
    @Binding var current: SettingsView.Page?
    @ViewBuilder let content: Content
    @State private var hovering = false

    private var selected: Bool { (current ?? .notch) == page }

    var body: some View {
        Button { current = page } label: {
            content
                .foregroundStyle(Color.bone)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 10)
                .padding(.vertical, 6)
                .background(selected ? Color.aegean : (hovering ? Color.cell : .clear),
                            in: RoundedRectangle(cornerRadius: 7, style: .continuous))
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { hovering = $0 }
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

/// Quit, at the bottom of the sidebar on every page.
private struct QuitButton: View {
    let action: () -> Void
    @State private var hovering = false

    var body: some View {
        Button(action: action) {
            Label { Text(verbatim: L.text("shell.menu.quit")) } icon: { Image(systemName: "power") }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 10)
                .padding(.vertical, 7)
                .background(hovering ? Color.cellHover : Color.cell, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { hovering = $0 }
    }
}

/// A row that is a button: a tinted symbol tile and a label.
struct ActionRow: View {
    let symbol: String
    let key: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 12) {
                Image(systemName: symbol)
                    .font(.system(size: 13, weight: .medium))
                    .foregroundStyle(Color.bone)
                    .frame(width: 26, height: 26)
                    .background(Color.aegean, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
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
/// fixed. A click on any other circle chooses the module it opens, or, with
/// `focus`, puts that addon in the circle or takes it out.
struct CirclePreview: View {
    let model: AppModel
    let setSlot: (CircleSlot, String?) -> Void
    var focus: AddonSummary? = nil
    var scale: CGFloat = 1

    private var d: CGFloat { 30 * scale }
    private var gap: CGFloat { 9 * scale }
    private var shape: CGSize { CGSize(width: 340 * scale, height: 3 * d + 4 * gap) }

    var body: some View {
        let side = d + gap
        VStack(spacing: gap) {
            HStack(alignment: .top, spacing: gap) {
                column(fixed: [("gearshape", "shell.circle.settings"), ("square.grid.2x2", "shell.addons.title")],
                       slots: CircleSlot.left)
                UnevenRoundedRectangle(bottomLeadingRadius: 18 * scale, bottomTrailingRadius: 18 * scale)
                    .fill(.black)
                    .frame(width: shape.width, height: shape.height)
                column(fixed: [], slots: CircleSlot.right)
            }
            HStack(spacing: gap) {
                ForEach(CircleSlot.bottom, id: \.self) { SlotCircle(slot: $0, model: model, setSlot: setSlot, focus: focus, d: d) }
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
                    .font(.system(size: 13 * scale, weight: .medium))
                    .foregroundStyle(Color.bone.opacity(0.6))
                    .frame(width: d, height: d)
                    .background(Circle().fill(.black))
                    .accessibilityLabel(Text(verbatim: L.text(key)))
            }
            ForEach(slots, id: \.self) { SlotCircle(slot: $0, model: model, setSlot: setSlot, focus: focus, d: d) }
        }
        .padding(.top, gap)
    }
}

/// One assignable circle: the module's icon, or a dashed outline with a
/// plus in warm grey when empty. A click shows the choices; with a
/// `focus` addon it toggles that addon in this circle instead.
private struct SlotCircle: View {
    let slot: CircleSlot
    let model: AppModel
    let setSlot: (CircleSlot, String?) -> Void
    var focus: AddonSummary? = nil
    let d: CGFloat
    @State private var choosing = false

    private var addon: AddonSummary? {
        model.slots[slot.rawValue].flatMap { id in model.addons.first { $0.id == id } }
    }

    /// The focus addon sits here.
    private var holdsFocus: Bool { focus != nil && addon?.id == focus?.id }
    private var focusActive: Bool { focus.map { $0.state == .running || $0.state == .starting } ?? false }

    var body: some View {
        if let focus { toggleCircle(focus) } else { chooserCircle }
    }

    private func toggleCircle(_ focus: AddonSummary) -> some View {
        Button { setSlot(slot, holdsFocus ? nil : focus.id) } label: {
            ZStack {
                if holdsFocus {
                    Circle().fill(Color.aegean)
                    AddonIcon(addon: focus, size: d * 0.46).foregroundStyle(Color.bone)
                } else if let addon {
                    // Another module: a click replaces it.
                    Circle().fill(.black)
                    AddonIcon(addon: addon, size: d * 0.46).foregroundStyle(Color.bone.opacity(0.35))
                } else {
                    Circle().strokeBorder(Color.warmGrey, style: StrokeStyle(lineWidth: 1.5, dash: [3, 3]))
                    Image(systemName: "plus").font(.system(size: d * 0.38, weight: .semibold)).foregroundStyle(Color.warmGrey)
                }
            }
            .frame(width: d, height: d)
            .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .disabled(!focusActive && !holdsFocus)
        .help(Text(verbatim: [L.text(slot.key), addon?.name].compactMap { $0 }.joined(separator: " · ")))
        .accessibilityLabel(Text(verbatim: L.text(slot.key)))
        .accessibilityValue(Text(verbatim: addon?.name ?? L.text("shell.settings.none")))
        .accessibilityAddTraits(holdsFocus ? .isSelected : [])
    }

    private var chooserCircle: some View {
        Button { choosing = true } label: {
            ZStack {
                if let addon {
                    Circle().fill(.black)
                    Circle().strokeBorder(Color.bone, lineWidth: choosing ? 2 : 0)
                    AddonIcon(addon: addon, size: 14).foregroundStyle(Color.bone)
                } else {
                    Circle().strokeBorder(Color.warmGrey, style: StrokeStyle(lineWidth: 1.5, dash: [3, 3]))
                    Image(systemName: "plus").font(.system(size: 12, weight: .semibold)).foregroundStyle(Color.warmGrey)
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
            VStack(alignment: .leading, spacing: 1) {
                Text(verbatim: L.text(slot.key))
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(.secondary)
                    .padding(.horizontal, 8)
                    .padding(.bottom, 4)
                ChoiceRow(name: L.text("shell.settings.none"), addon: nil, note: nil,
                          selected: model.slots[slot.rawValue] == nil) { pick(nil) }
                Divider().padding(.vertical, 3)
                ForEach(model.placeable) { addon in
                    // A disabled module cannot be placed: its circle would not be drawn.
                    let on = addon.state == .running || addon.state == .starting
                    ChoiceRow(name: addon.name, addon: addon, note: on ? nil : L.text(addon.state.key),
                              selected: model.slots[slot.rawValue] == addon.id) { pick(addon.id) }
                        .disabled(!on)
                }
            }
            .padding(6)
            .frame(minWidth: 220, alignment: .leading)
        }
    }

    private func pick(_ id: String?) {
        setSlot(slot, id)
        choosing = false
    }
}

/// One row of the circle chooser: icon, name, a note when it cannot be
/// chosen, a checkmark on the current one, and a fill on hover.
private struct ChoiceRow: View {
    let name: String
    let addon: AddonSummary?
    let note: String?
    let selected: Bool
    let action: () -> Void
    @State private var hovering = false
    @Environment(\.isEnabled) private var isEnabled

    var body: some View {
        Button(action: action) {
            HStack(spacing: 8) {
                Group {
                    if let addon { AddonIcon(addon: addon, size: 13) } else { Image(systemName: "circle.dashed") }
                }
                .frame(width: 16)
                .foregroundStyle(hovering ? Color.bone : Color.warmGrey)
                Text(verbatim: name)
                Spacer(minLength: 12)
                if let note { Text(verbatim: note).font(.caption).foregroundStyle(.secondary) }
                if selected {
                    Image(systemName: "checkmark")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(Color.bone)
                }
            }
            .foregroundStyle(Color.bone)
            .padding(.horizontal, 8)
            .padding(.vertical, 5)
            .background(hovering ? Color.aegean : .clear, in: RoundedRectangle(cornerRadius: 5, style: .continuous))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .opacity(isEnabled ? 1 : 0.45)
        .onHover { hovering = $0 && isEnabled }
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}
