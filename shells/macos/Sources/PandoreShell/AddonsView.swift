import PandoreShellCore
import SwiftUI

/// The addon list with one compatibility badge per OS (SHELL-PLAN section 7).
struct AddonsView: View {
    let model: AppModel
    let send: (ShellInput) -> Void
    @State private var askQuarantine: AddonSummary?
    @State private var askUninstall: AddonSummary?

    var body: some View {
        List {
            if model.addons.isEmpty {
                Text(verbatim: L.text("shell.addons.empty")).foregroundStyle(.secondary)
            }
            ForEach(model.addons) { addon in
                AddonRow(addon: addon, notice: model.addonNotices[addon.id], send: send,
                         askQuarantine: { askQuarantine = addon }, askUninstall: { askUninstall = addon })
            }
            if !model.notices.isEmpty {
                Section {
                    ForEach(model.notices.indices, id: \.self) { i in
                        Text(verbatim: L.text(model.notices[i]))
                    }
                } header: {
                    Text(verbatim: L.text("shell.addons.notices"))
                }
            }
        }
        .frame(minWidth: 520, minHeight: 200)
        .alert(Text(verbatim: L.text("shell.quarantine.title")),
               isPresented: Binding(get: { askQuarantine != nil }, set: { if !$0 { askQuarantine = nil } }),
               presenting: askQuarantine) { addon in
            Button(role: .destructive) {
                send(.enable(id: addon.id, warningAcknowledged: true))
            } label: { Text(verbatim: L.text("shell.quarantine.confirm")) }
            Button(role: .cancel) {} label: { Text(verbatim: L.text("shell.common.cancel")) }
        } message: { _ in
            Text(verbatim: L.text("addon.warning.quarantined"))
        }
        .alert(Text(verbatim: L.text("shell.uninstall.title", [("name", askUninstall?.name ?? "")])),
               isPresented: Binding(get: { askUninstall != nil }, set: { if !$0 { askUninstall = nil } }),
               presenting: askUninstall) { addon in
            Button(role: .destructive) {
                send(.uninstall(id: addon.id))
            } label: { Text(verbatim: L.text("shell.uninstall.confirm")) }
            Button(role: .cancel) {} label: { Text(verbatim: L.text("shell.common.cancel")) }
        } message: { addon in
            Text(verbatim: L.text("shell.uninstall.message", [("path", addon.package)]))
        }
    }
}

private struct AddonRow: View {
    let addon: AddonSummary
    let notice: HostMessage?
    let send: (ShellInput) -> Void
    let askQuarantine: () -> Void
    let askUninstall: () -> Void

    private var tier: String { L.text(addon.tier == .wasm ? "shell.tier.wasm" : "shell.tier.native") }
    private var canDisable: Bool { [.running, .starting, .failed].contains(addon.state) }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .firstTextBaseline) {
                Text(verbatim: addon.name).font(.headline)
                Text(verbatim: L.text("shell.addons.version", [("version", addon.version)]))
                    .foregroundStyle(.secondary)
                Text(verbatim: tier).foregroundStyle(.secondary)
                if addon.bundled { Text(verbatim: L.text("shell.addons.bundled")).foregroundStyle(.secondary) }
                Spacer()
                Text(verbatim: L.text(addon.state.key))
                if canDisable {
                    Button { send(.disable(id: addon.id)) } label: { Text(verbatim: L.text("shell.addons.disable")) }
                } else {
                    Button {
                        addon.state == .quarantined ? askQuarantine() : send(.enable(id: addon.id, warningAcknowledged: false))
                    } label: { Text(verbatim: L.text("shell.addons.enable")) }
                }
                if !addon.bundled && addon.state != .awaitingConfirmation {
                    Button(role: .destructive) { askUninstall() } label: { Text(verbatim: L.text("shell.addons.uninstall")) }
                }
            }
            BadgeRow(badges: addon.orderedBadges)
            if !addon.optional.isEmpty {
                Text(verbatim: L.text("shell.confirm.optional")).font(.callout).foregroundStyle(.secondary)
                ForEach(addon.optional, id: \.capability) { grant in
                    Toggle(isOn: Binding(get: { grant.granted },
                                         set: { send(.setOptional(id: addon.id, capability: grant.capability, granted: $0)) })) {
                        Text(verbatim: L.text(grant.titleKey))
                    }
                    .toggleStyle(.switch)
                    .controlSize(.small)
                }
            }
            if let notice { Text(verbatim: L.text(notice)).font(.callout).foregroundStyle(.secondary) }
        }
        .padding(.vertical, 4)
        .accessibilityElement(children: .contain)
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
        case .works: "checkmark.circle"
        case .partial: "circle.lefthalf.filled"
        case .doesNotWork: "xmark.circle"
        case .noBinary: "minus.circle"
        case .unknown: "questionmark.circle"
        }
    }

    var body: some View {
        // Not disabled when there is no reason: a greyed badge reads as "off".
        Button { showReasons = !badge.reasons.isEmpty } label: {
            Label { Text(verbatim: label) } icon: { Image(systemName: symbol) }
        }
        .buttonStyle(.borderless)
        .popover(isPresented: $showReasons) {
            Text(verbatim: reasons).padding().frame(maxWidth: 320)
        }
        .accessibilityLabel(Text(verbatim: label))
        .accessibilityHint(Text(verbatim: reasons))
    }
}
