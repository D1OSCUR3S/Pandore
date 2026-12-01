import AppKit
import PandoreShellCore
import SwiftUI

/// The addon list of the settings: bundled addons, then imported ones. A row
/// opens the addon's own page (docs/design/IDENTITY.md section 7).
struct AddonsView: View {
    let model: AppModel
    let open: (String) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 20) {
            group("shell.addons.section.bundled", model.addons.filter(\.bundled), empty: "shell.addons.empty")
            group("shell.addons.section.imported", model.addons.filter { !$0.bundled }, empty: "shell.addons.imported.empty")
            if !model.notices.isEmpty {
                VStack(alignment: .leading, spacing: 6) {
                    Text(verbatim: L.text("shell.addons.notices")).font(.headline)
                    ForEach(model.notices.indices, id: \.self) { i in
                        Label { Text(verbatim: L.text(model.notices[i])) } icon: {
                            Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(Color.burntOchre)
                        }
                    }
                }
                .card()
            }
        }
    }

    private func group(_ key: String, _ addons: [AddonSummary], empty: String) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(verbatim: L.text(key)).font(.headline)
            VStack(spacing: 0) {
                if addons.isEmpty {
                    Text(verbatim: L.text(empty)).foregroundStyle(.secondary).padding(10)
                }
                ForEach(Array(addons.enumerated()), id: \.element.id) { i, addon in
                    if i > 0 { Divider().padding(.leading, 52) }
                    AddonRow(addon: addon, failed: model.addonNotices[addon.id] != nil) { open(addon.id) }
                }
            }
            .card(padding: 6)
        }
    }
}

private struct AddonRow: View {
    let addon: AddonSummary
    let failed: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 12) {
                AddonTile(addon: addon, size: 30)
                VStack(alignment: .leading, spacing: 2) {
                    Text(verbatim: addon.name)
                    Text(verbatim: addon.subtitle).font(.caption).foregroundStyle(.secondary)
                }
                Spacer()
                StatusPill(state: addon.state, failed: failed)
                Image(systemName: "chevron.right").foregroundStyle(.tertiary)
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 8)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityElement(children: .combine)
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
                section("shell.addon.description") {
                    Text(verbatim: addon.description).textSelection(.enabled)
                }
                if let notice {
                    Label { Text(verbatim: L.text(notice)) } icon: {
                        Image(systemName: "exclamationmark.octagon.fill").foregroundStyle(Color.pompeianRed)
                    }
                    .card()
                }
                if !addon.settings.isEmpty {
                    section("shell.addon.settings") {
                        ForEach(Array(addon.settings.enumerated()), id: \.element.id) { i, setting in
                            if i > 0 { Divider() }
                            SettingRow(setting: setting) { send(.setSetting(id: addon.id, setting: setting.id, value: $0)) }
                        }
                    }
                }
                // An addon without a page cannot be placed in a circle.
                if !model.pageless.contains(addon.id) {
                    section("shell.addon.circle") {
                        CirclePreview(model: model, setSlot: setSlot, focus: addon, scale: 0.8)
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 12)
                        Text(verbatim: L.text(active ? "shell.addon.circle.hint" : "shell.addon.circle.off"))
                            .font(.callout)
                            .foregroundStyle(.secondary)
                    }
                }
                section("shell.confirm.badges") { BadgeRow(badges: addon.orderedBadges) }
                section("shell.addon.package") { package }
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
            AddonTile(addon: addon, size: 52)
            VStack(alignment: .leading, spacing: 4) {
                Text(verbatim: addon.name).font(.title.bold())
                Text(verbatim: addon.subtitle).foregroundStyle(.secondary)
            }
            Spacer()
            StatusPill(state: addon.state, failed: notice != nil)
            if canDisable {
                Button { send(.disable(id: addon.id)) } label: { Text(verbatim: L.text("shell.addons.disable")) }
            } else {
                Button {
                    addon.state == .quarantined ? (askQuarantine = true) : send(.enable(id: addon.id, warningAcknowledged: false))
                } label: { Text(verbatim: L.text("shell.addons.enable")) }
                    .buttonStyle(.borderedProminent)
            }
        }
    }

    @ViewBuilder private var package: some View {
        LabeledContent { Text(verbatim: addon.id).textSelection(.enabled) } label: {
            Text(verbatim: L.text("shell.confirm.id"))
        }
        LabeledContent { Text(verbatim: addon.package).textSelection(.enabled).lineLimit(2).truncationMode(.middle) } label: {
            Text(verbatim: L.text("shell.confirm.source"))
        }
        HStack {
            Button {
                NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: addon.package)])
            } label: { Text(verbatim: L.text("shell.addon.reveal")) }
            Spacer()
            if !addon.bundled && addon.state != .awaitingConfirmation {
                Button(role: .destructive) { askUninstall = true } label: { Text(verbatim: L.text("shell.addons.uninstall")) }
            }
        }
    }

    private func section<C: View>(_ key: String, @ViewBuilder _ content: () -> C) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(verbatim: L.text(key)).font(.headline)
            VStack(alignment: .leading, spacing: 8) { content() }.card()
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
        HStack(spacing: 12) {
            Text(verbatim: setting.title)
            Spacer(minLength: 16)
            control
        }
        .onChange(of: setting.value) { draft = nil }
    }

    @ViewBuilder private var control: some View {
        switch (setting.kind, value) {
        case let ("toggle", .bool(on)):
            Toggle(isOn: Binding(get: { on }, set: { set(.bool($0)) })) { EmptyView() }
                .toggleStyle(.switch)
                .labelsHidden()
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
        case let ("text", .text(t)):
            TextField(text: Binding(get: { t }, set: { draft = .text($0) })) { EmptyView() }
                .textFieldStyle(.roundedBorder)
                .frame(width: 220)
                .onSubmit { set(value) }
        default:
            Text(verbatim: "-").foregroundStyle(.secondary)
        }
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
            .background(Color.bone.opacity(0.05), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
    }
}
