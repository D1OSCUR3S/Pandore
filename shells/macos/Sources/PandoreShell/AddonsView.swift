import AppKit
import PandoreShellCore
import SwiftUI

/// The addon list of the settings: bundled addons, then imported ones, as
/// cards. A card opens the addon's own page (docs/design/IDENTITY.md section 7).
struct AddonsView: View {
    let model: AppModel
    let open: (String) -> Void
    let importAddon: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 20) {
            if !model.notices.isEmpty {
                SettingsGroup(title: L.text("shell.addons.notices")) {
                    ForEach(model.notices.indices, id: \.self) { i in
                        if i > 0 { RowDivider() }
                        PrefRow(symbol: "exclamationmark.triangle.fill", title: L.text(model.notices[i]), tint: .burntOchre) {
                            EmptyView()
                        }
                    }
                }
            }
            let bundled = model.addons.filter(\.bundled)
            if !bundled.isEmpty { group("shell.addons.section.bundled", bundled, importTile: false) }
            group("shell.addons.section.imported", model.addons.filter { !$0.bundled }, importTile: true)
        }
    }

    private func group(_ key: String, _ addons: [AddonSummary], importTile: Bool) -> some View {
        SettingsGroup(title: L.text(key)) {
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 220), spacing: 8)], spacing: 8) {
                ForEach(addons) { addon in
                    AddonCard(addon: addon, failed: model.addonNotices[addon.id] != nil) { open(addon.id) }
                }
                if importTile {
                    TileButton(action: importAddon) {
                        HStack(spacing: 12) {
                            Image(systemName: "plus")
                                .font(.system(size: 18, weight: .medium))
                                .foregroundStyle(Color.warmGrey)
                                .frame(width: 40, height: 40)
                                .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous)
                                    .strokeBorder(Color.warmGrey, style: StrokeStyle(lineWidth: 1.5, dash: [4, 3])))
                            Text(verbatim: L.text("shell.menu.import"))
                            Spacer(minLength: 0)
                        }
                    }
                }
            }
            .padding(4)
        }
    }
}

/// One installed addon: tile, name, a state dot and its version and kind.
private struct AddonCard: View {
    let addon: AddonSummary
    let failed: Bool
    let action: () -> Void

    var body: some View {
        TileButton(action: action) {
            HStack(spacing: 12) {
                AddonTile(addon: addon, size: 40)
                VStack(alignment: .leading, spacing: 3) {
                    HStack(spacing: 6) {
                        Text(verbatim: addon.name).font(.body.weight(.semibold)).lineLimit(1)
                        Circle().fill(statusColor(addon.state, failed: failed)).frame(width: 7, height: 7)
                            .help(Text(verbatim: L.text(addon.state.key)))
                    }
                    Text(verbatim: addon.subtitle).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                }
                Spacer(minLength: 0)
                Image(systemName: "chevron.right").font(.caption).foregroundStyle(.tertiary)
            }
        }
        .accessibilityElement(children: .combine)
        .accessibilityValue(Text(verbatim: L.text(addon.state.key)))
    }
}

/// One addon's page: state, circles, the settings it declares, compatibility
/// and package. Everything a user can change about an addon is here.
struct AddonDetail: View {
    let addon: AddonSummary
    let model: AppModel
    let send: (ShellInput) -> Void
    let setSlot: (CircleSlot, String?) -> Void
    @State private var askQuarantine = false
    @State private var askUninstall = false

    private var notice: HostMessage? { model.addonNotices[addon.id] }
    private var active: Bool { addon.state == .running || addon.state == .starting }
    private var canDisable: Bool { [.running, .starting, .failed].contains(addon.state) }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                header
                if let notice {
                    Flagged(text: L.text(notice)).padding(12).card(padding: 0)
                }
                SettingsGroup(title: L.text("shell.addon.description")) {
                    Text(verbatim: addon.description)
                        .fixedSize(horizontal: false, vertical: true)
                        .textSelection(.enabled)
                        .padding(10)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                if !addon.settings.isEmpty {
                    SettingsGroup(title: L.text("shell.addon.settings")) {
                        ForEach(Array(addon.settings.enumerated()), id: \.element.id) { i, setting in
                            if i > 0 { RowDivider() }
                            SettingRow(setting: setting) { send(.setSetting(id: addon.id, setting: setting.id, value: $0)) }
                        }
                    }
                }
                // An addon without a page cannot be placed in a circle.
                if !model.pageless.contains(addon.id) {
                    SettingsGroup(title: L.text("shell.addon.circle")) {
                        CirclePreview(model: model, setSlot: setSlot, focus: addon, scale: 0.8)
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 16)
                        if !active {
                            Text(verbatim: L.text("shell.addon.circle.off"))
                                .font(.callout)
                                .foregroundStyle(.secondary)
                                .padding([.horizontal, .bottom], 10)
                        }
                    }
                }
                SettingsGroup(title: L.text("shell.confirm.badges")) {
                    BadgeRow(badges: addon.orderedBadges).padding(10).frame(maxWidth: .infinity, alignment: .leading)
                }
                SettingsGroup(title: L.text("shell.addon.package")) { package }
            }
            .padding(28)
            .frame(maxWidth: 760, alignment: .leading)
            .frame(maxWidth: .infinity)
        }
        .alert(Text(verbatim: L.text("shell.quarantine.title")), isPresented: $askQuarantine) {
            Button(role: .destructive) {
                send(.enable(id: addon.id, warningAcknowledged: true))
            } label: { Text(verbatim: L.text("shell.quarantine.confirm")) }
            Button(role: .cancel) {} label: { Text(verbatim: L.text("shell.common.cancel")) }
        } message: {
            Text(verbatim: L.text("addon.warning.quarantined"))
        }
        .alert(Text(verbatim: L.text("shell.uninstall.title", [("name", addon.name)])), isPresented: $askUninstall) {
            Button(role: .destructive) {
                send(.uninstall(id: addon.id))
            } label: { Text(verbatim: L.text("shell.uninstall.confirm")) }
            Button(role: .cancel) {} label: { Text(verbatim: L.text("shell.common.cancel")) }
        } message: {
            Text(verbatim: L.text("shell.uninstall.message", [("path", addon.package)]))
        }
    }

    private var header: some View {
        HStack(spacing: 14) {
            AddonTile(addon: addon, size: 56)
            VStack(alignment: .leading, spacing: 5) {
                HStack(spacing: 8) {
                    Text(verbatim: addon.name).font(.title2.bold())
                    Text(verbatim: addon.version)
                        .font(.caption.weight(.medium).monospacedDigit())
                        .padding(.horizontal, 7)
                        .padding(.vertical, 2)
                        .background(Color.cellStrong, in: Capsule())
                }
                StatusPill(state: addon.state, failed: notice != nil)
            }
            Spacer(minLength: 12)
            if canDisable {
                Button { send(.disable(id: addon.id)) } label: { Text(verbatim: L.text("shell.addons.disable")) }
            } else {
                Button {
                    addon.state == .quarantined ? (askQuarantine = true) : send(.enable(id: addon.id, warningAcknowledged: false))
                } label: { Text(verbatim: L.text("shell.addons.enable")) }
                    .buttonStyle(BrandButton(prominent: true))
            }
        }
        .padding(16)
        .background(
            LinearGradient(colors: [Color.aegean.opacity(0.55), Color.well], startPoint: .topLeading, endPoint: .bottomTrailing),
            in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(Color.line, lineWidth: 1))
    }

    @ViewBuilder private var package: some View {
        PrefRow(symbol: "cpu", title: L.text("shell.confirm.tier")) {
            Text(verbatim: L.text(addon.tier == .wasm ? "shell.tier.wasm" : "shell.tier.native")).foregroundStyle(.secondary)
        }
        RowDivider()
        PrefRow(symbol: "tag", title: L.text("shell.confirm.id")) {
            Text(verbatim: addon.id).foregroundStyle(.secondary).textSelection(.enabled)
        }
        RowDivider()
        PrefRow(symbol: "folder", title: L.text("shell.confirm.source")) {
            Button {
                NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: addon.package)])
            } label: { Text(verbatim: L.text("shell.addon.reveal")) }
            .controlSize(.small)
            .help(Text(verbatim: addon.package))
        }
        if !addon.bundled && addon.state != .awaitingConfirmation {
            RowDivider()
            PrefRow(symbol: "trash", title: L.text("shell.addons.uninstall"), tint: .pompeianRed) {
                Button(role: .destructive) { askUninstall = true } label: { Text(verbatim: L.text("shell.addons.uninstall")) }
                    .controlSize(.small)
            }
        }
    }
}

/// One declared setting with the control its kind calls for. Sliders and
/// text fields send their value when the edit ends, not on every step.
private struct SettingRow: View {
    let setting: SettingView
    let set: (SettingValue) -> Void
    @State private var draft: SettingValue?

    private var value: SettingValue { draft ?? setting.value }

    var body: some View {
        PrefRow(symbol: symbol, title: setting.title) { control }
            .onChange(of: setting.value) { draft = nil }
    }

    private var symbol: String {
        switch setting.kind {
        case "toggle": "switch.2"
        case "choice": "list.bullet"
        case "number": "slider.horizontal.3"
        case "text": "character.cursor.ibeam"
        case "font": "textformat"
        default: "gearshape"
        }
    }

    @ViewBuilder private var control: some View {
        switch (setting.kind, value) {
        case let ("toggle", .bool(on)):
            RowSwitch(label: setting.title, isOn: Binding(get: { on }, set: { set(.bool($0)) }))
        case let ("choice", .text(current)):
            Dropdown(options: (setting.options ?? []).map { DropdownOption(value: $0.value, title: $0.title) },
                     selection: Binding(get: { current }, set: { set(.text($0)) }))
        case let ("number", .number(n)):
            let lo = setting.min ?? 0, hi = setting.max ?? 1
            let binding = Binding(get: { n }, set: { draft = .number($0) })
            Group {
                if let step = setting.step {
                    Slider(value: binding, in: lo...hi, step: step) { editing in if !editing { set(value) } }
                } else {
                    Slider(value: binding, in: lo...hi) { editing in if !editing { set(value) } }
                }
            }
            .frame(width: 180)
            Text(verbatim: n.formatted(.number.precision(.fractionLength(0...2))))
                .monospacedDigit()
                .frame(minWidth: 32, alignment: .trailing)
        case let ("font", .text(current)):
            Dropdown(options: fontOptions(current), selection: Binding(get: { current }, set: { set(.text($0)) }))
        case let ("text", .text(t)):
            TextField(text: Binding(get: { t }, set: { draft = .text($0) })) { EmptyView() }
                .textFieldStyle(.roundedBorder)
                .frame(width: 220)
                .onSubmit { set(value) }
        default:
            Text(verbatim: "-").foregroundStyle(.secondary)
        }
    }

    /// The shell's own font, then the monospaced families installed, and the
    /// current one when it is no longer installed.
    private func fontOptions(_ current: String) -> [DropdownOption<String>] {
        var families = Set((NSFontManager.shared.availableFontNames(with: .fixedPitchFontMask) ?? [])
            .compactMap { NSFont(name: $0, size: 12)?.familyName })
        if !current.isEmpty { families.insert(current) }
        return [DropdownOption(value: "", title: L.text("shell.addons.setting.system-font"))]
            + families.sorted { $0.localizedStandardCompare($1) == .orderedAscending }
            .enumerated().map { DropdownOption(value: $1, title: $1, startsGroup: $0 == 0) }
    }
}

extension AddonSummary {
    /// "Version 1.0 · WASM · Bundled", for rows and headers.
    var subtitle: String {
        var parts = [L.text("shell.addons.version", [("version", version)]),
                     L.text(tier == .wasm ? "shell.tier.wasm" : "shell.tier.native")]
        if bundled { parts.append(L.text("shell.addons.bundled")) }
        return parts.joined(separator: " · ")
    }
}

/// The addon icon on a rounded tile.
struct AddonTile: View {
    let addon: AddonSummary
    let size: CGFloat

    var body: some View {
        AddonIcon(addon: addon, size: size * 0.5)
            .foregroundStyle(Color.bone)
            .frame(width: size, height: size)
            .background(Color.black, in: RoundedRectangle(cornerRadius: size * 0.24, style: .continuous))
    }
}

/// Colour of a state: verdigris runs, yellow ochre is on its way, burnt ochre waits for the
/// user, Pompeian red is broken, warm grey is off.
func statusColor(_ state: AddonState, failed: Bool = false) -> Color {
    if failed { return .pompeianRed }
    switch state {
    case .running: return .verdigris
    case .starting: return .yellowOchre
    case .awaitingConfirmation: return .burntOchre
    case .failed, .rejected, .quarantined: return .pompeianRed
    case .disabled, .discovered, .validated: return .warmGrey
    }
}

/// A coloured dot and the state text, so colour is never the only signal.
struct StatusPill: View {
    let state: AddonState
    var failed = false

    var body: some View {
        let color = statusColor(state, failed: failed)
        HStack(spacing: 6) {
            Circle().fill(color).frame(width: 8, height: 8)
            Text(verbatim: L.text(state.key)).font(.callout)
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 3)
        .background(color.opacity(0.15), in: Capsule())
    }
}

/// One badge per OS: a symbol and the state text, so colour is never the
/// only signal; reasons on demand.
struct BadgeRow: View {
    let badges: [(Os, Badge)]

    var body: some View {
        HStack(spacing: 12) {
            ForEach(badges, id: \.0) { os, badge in BadgeView(os: os, badge: badge) }
        }
    }
}

private struct BadgeView: View {
    let os: Os
    let badge: Badge
    @State private var showReasons = false

    private var label: String {
        L.text("shell.badge.label", [("os", L.text("shell.os.\(os.rawValue)")), ("state", L.text(badge.state.key))])
    }

    private var reasons: String { badge.reasons.map { L.text($0) }.joined(separator: "\n") }

    private var symbol: String {
        switch badge.state {
        case .works: "checkmark.circle.fill"
        case .partial: "circle.lefthalf.filled"
        case .doesNotWork: "xmark.circle.fill"
        case .noBinary: "minus.circle"
        case .unknown: "questionmark.circle"
        }
    }

    private var color: Color {
        switch badge.state {
        case .works: .verdigris
        case .partial: .burntOchre
        case .doesNotWork: .pompeianRed
        case .noBinary, .unknown: .warmGrey
        }
    }

    var body: some View {
        // Not disabled when there is no reason: a greyed badge reads as "off".
        Button { showReasons = !badge.reasons.isEmpty } label: {
            Label { Text(verbatim: label) } icon: { Image(systemName: symbol).foregroundStyle(color) }
        }
        .buttonStyle(.borderless)
        .popover(isPresented: $showReasons) {
            Text(verbatim: reasons).padding().frame(maxWidth: 320)
        }
        .accessibilityLabel(Text(verbatim: label))
        .accessibilityHint(Text(verbatim: reasons))
    }
}

extension View {
    /// A rounded group slightly lighter than the window background.
    func card(padding: CGFloat = 16) -> some View {
        self.padding(padding)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Color.well, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
    }
}
