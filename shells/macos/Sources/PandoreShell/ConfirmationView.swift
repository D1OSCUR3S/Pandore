import PandoreShellCore
import SwiftUI

/// The confirmation before an addon is installed (spec section 6,
/// docs/design/IDENTITY.md section 7). Everything shown comes from the core's request.
struct ConfirmationView: View {
    let request: ConfirmationRequest
    let answer: (_ confirm: Bool, _ nativeAck: Bool) -> Void
    @State private var nativeAck = false
    @State private var showDetails = false

    private var native: Bool { request.nativeWarning != nil }
    private var permissions: [PermissionLine] { request.required + request.optional }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            header
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    warnings
                    if !request.description.isEmpty {
                        Text(verbatim: request.description)
                            .foregroundStyle(.secondary)
                            .fixedSize(horizontal: false, vertical: true)
                            .padding(.horizontal, 4)
                    }
                    // Installing grants every permission the addon asks for.
                    SettingsGroup(title: L.text("shell.confirm.permissions")) {
                        if permissions.isEmpty {
                            PrefRow(symbol: "checkmark.shield", title: L.text("shell.confirm.none"), tint: .verdigris) { EmptyView() }
                        }
                        ForEach(Array(permissions.enumerated()), id: \.element.capability) { i, line in
                            if i > 0 { RowDivider() }
                            PermissionView(line: line)
                        }
                    }
                    SettingsGroup(title: L.text("shell.confirm.badges")) {
                        BadgeRow(badges: request.badges.compactMap { k, v in Os(rawValue: k).map { ($0, v) } }.sorted { $0.0 < $1.0 })
                            .padding(10)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    details
                    Text(verbatim: L.text(request.unsignedNotice))
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .padding(.horizontal, 4)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            footer
        }
        .padding(20)
        .frame(minWidth: 520, minHeight: 480)
    }

    /// Icon, name, version (or old to new for an update) and where it comes from.
    private var header: some View {
        HStack(spacing: 14) {
            Image(systemName: request.updateFrom == nil ? "shippingbox.fill" : "arrow.down.circle.fill")
                .font(.system(size: 24, weight: .medium))
                .foregroundStyle(Color.bone)
                .frame(width: 56, height: 56)
                .background(Color.black, in: RoundedRectangle(cornerRadius: 13, style: .continuous))
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 5) {
                Text(verbatim: L.text("shell.confirm.title", [("name", request.name)])).font(.title2.bold())
                HStack(spacing: 8) {
                    Text(verbatim: request.updateFrom.map { "\($0) → \(request.version)" } ?? request.version)
                        .font(.caption.weight(.medium).monospacedDigit())
                        .padding(.horizontal, 7)
                        .padding(.vertical, 2)
                        .background(Color.cellStrong, in: Capsule())
                        .help(Text(verbatim: request.updateFrom.map { L.text("shell.confirm.update-from") + " " + $0 } ?? L.text("shell.confirm.version")))
                    Text(verbatim: L.text(request.tier == .wasm ? "shell.tier.wasm" : "shell.tier.native"))
                        .font(.caption.weight(.medium))
                        .padding(.horizontal, 7)
                        .padding(.vertical, 2)
                        .background(native ? Color.burntOchre : Color.cellStrong, in: Capsule())
                    if let o = request.origin {
                        Label {
                            Text(verbatim: o.sourceName)
                        } icon: {
                            Image(systemName: o.official ? "checkmark.seal.fill" : "square.stack.3d.up")
                        }
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .help(Text(verbatim: L.text(o.official ? "shell.store.official" : "shell.confirm.third-party")))
                    }
                }
            }
            Spacer(minLength: 0)
        }
        .padding(16)
        .background(
            LinearGradient(colors: [Color.aegean.opacity(0.55), Color.well], startPoint: .topLeading, endPoint: .bottomTrailing),
            in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(Color.line, lineWidth: 1))
    }

    /// Never folded away: what the user must read before installing.
    @ViewBuilder private var warnings: some View {
        let any = request.nativeWarning != nil || request.unsandboxedWarning != nil || request.quarantineNotice != nil
        if any {
            VStack(alignment: .leading, spacing: 8) {
                if let warning = request.nativeWarning {
                    Flagged(text: L.text(warning)).fontWeight(.semibold)
                }
                if let warning = request.unsandboxedWarning {
                    Flagged(text: L.text(warning))
                }
                if let notice = request.quarantineNotice {
                    Flagged(text: L.text(notice), color: .burntOchre, symbol: "exclamationmark.triangle.fill")
                }
            }
            .fixedSize(horizontal: false, vertical: true)
            .padding(12)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Color.pompeianRed.opacity(0.12), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(Color.pompeianRed.opacity(0.5), lineWidth: 1))
        }
    }

    /// Identity, package and (native) binaries, folded by default.
    private var details: some View {
        VStack(alignment: .leading, spacing: 8) {
            Button { withAnimation(Motion.reduced ? nil : .easeOut(duration: 0.15)) { showDetails.toggle() } } label: {
                HStack(spacing: 6) {
                    Image(systemName: "chevron.right")
                        .font(.system(size: 9, weight: .bold))
                        .rotationEffect(.degrees(showDetails ? 90 : 0))
                    Text(verbatim: L.text("shell.store.details"))
                        .font(.system(size: 11, weight: .semibold))
                        .textCase(.uppercase)
                }
                .foregroundStyle(Color.warmGrey)
                .padding(.leading, 4)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityAddTraits(showDetails ? .isSelected : [])
            if showDetails {
                VStack(spacing: 0) {
                    row("tag", "shell.confirm.id", request.id)
                    if !request.authors.isEmpty {
                        RowDivider()
                        row("person.2", "shell.confirm.authors", request.authors.joined(separator: ", "), unverified: true)
                    }
                    if let h = request.homepage {
                        RowDivider()
                        row("link", "shell.confirm.homepage", h, unverified: true)
                    }
                    RowDivider()
                    row("folder", "shell.confirm.source", request.source)
                    if native {
                        RowDivider()
                        NativeDetails(request: request)
                    }
                }
                .card(padding: 4)
                .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(Color.line, lineWidth: 1))
                Text(verbatim: L.text("shell.confirm.declared")).font(.caption).foregroundStyle(.secondary).padding(.horizontal, 4)
            }
        }
    }

    private func row(_ symbol: String, _ key: String, _ value: String, unverified: Bool = false) -> some View {
        PrefRow(symbol: symbol, title: L.text(key), subtitle: unverified ? L.text("shell.confirm.unverified") : nil, tint: .cellStrong) {
            Text(verbatim: value)
                .foregroundStyle(.secondary)
                .lineLimit(2)
                .truncationMode(.middle)
                .multilineTextAlignment(.trailing)
                .textSelection(.enabled)
        }
    }

    private var footer: some View {
        VStack(alignment: .leading, spacing: 12) {
            if native {
                Toggle(isOn: $nativeAck) { Text(verbatim: L.text("shell.confirm.native-ack")) }
                    .padding(12)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(Color.cell, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .strokeBorder(nativeAck ? Color.lineFocus : Color.burntOchre, lineWidth: 1))
            }
            HStack {
                Spacer()
                Button(role: .cancel) { answer(false, false) } label: { Text(verbatim: L.text("shell.common.cancel")) }
                    .keyboardShortcut(.cancelAction)
                Button { answer(true, nativeAck) } label: {
                    Label { Text(verbatim: L.text("shell.confirm.install")) } icon: { Image(systemName: "arrow.down") }
                }
                .buttonStyle(BrandButton(prominent: true))
                .keyboardShortcut(.defaultAction)
                .disabled(native && !nativeAck)
            }
        }
    }
}

/// Native addons: the programs shipped and what was read from the local one.
private struct NativeDetails: View {
    let request: ConfirmationRequest

    var body: some View {
        PrefRow(symbol: "cpu", title: L.text("shell.confirm.binaries"), tint: .cellStrong) {
            VStack(alignment: .trailing, spacing: 2) {
                ForEach(Array(request.binaries.enumerated()), id: \.offset) { _, b in
                    let line = L.text("shell.confirm.binary-line", [("os", L.text("shell.os.\(b.os)")), ("arch", b.arch)])
                    Text(verbatim: b.local ? line + " (" + L.text("shell.confirm.this-mac") + ")" : line)
                }
            }
            .foregroundStyle(.secondary)
        }
        RowDivider()
        if let i = request.inspection {
            row("signature", "shell.confirm.signature", L.text("shell.signature.\(i.signature.rawValue)"))
            if let team = i.teamId {
                RowDivider()
                row("person.badge.key", "shell.confirm.team", team)
            }
            RowDivider()
            row("lock.shield", "shell.confirm.hardened", yes(i.hardenedRuntime))
            RowDivider()
            row("shippingbox", "shell.confirm.sandbox-entitlement",
                i.appSandbox ? L.text("shell.confirm.sandbox-present") : L.text("shell.confirm.no"))
            RowDivider()
            row("arrow.down.doc", "shell.confirm.quarantine", yes(i.downloadQuarantine))
            RowDivider()
            row("number", "shell.confirm.sha256", i.sha256)
        } else {
            row("signature", "shell.confirm.signature", L.text("shell.confirm.not-inspected"))
        }
    }

    private func yes(_ b: Bool) -> String { L.text(b ? "shell.confirm.yes" : "shell.confirm.no") }

    private func row(_ symbol: String, _ key: String, _ value: String) -> some View {
        PrefRow(symbol: symbol, title: L.text(key), tint: .cellStrong) {
            Text(verbatim: value)
                .foregroundStyle(.secondary)
                .lineLimit(1)
                .truncationMode(.middle)
                .textSelection(.enabled)
        }
    }
}

/// One permission: an icon for its family, its title, and what it allows.
private struct PermissionView: View {
    let line: PermissionLine

    var body: some View {
        HStack(alignment: .top, spacing: 12) {
            Image(systemName: symbol)
                .font(.system(size: 13, weight: .medium))
                .foregroundStyle(Color.bone)
                .frame(width: 28, height: 28)
                .background(line.disclosedOnly ? Color.burntOchre : Color.aegean, in: RoundedRectangle(cornerRadius: 7, style: .continuous))
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(verbatim: L.text(line.titleKey)).fontWeight(.medium)
                Text(verbatim: L.text(line.descriptionKey)).font(.caption).foregroundStyle(.secondary)
                if let scope = line.scope {
                    Text(verbatim: L.text("shell.confirm.scope", [("scope", scope.joined(separator: ", "))]))
                        .font(.caption).foregroundStyle(.secondary)
                }
                if line.disclosedOnly {
                    Flagged(text: L.text("permission.disclosed-only"), color: .burntOchre, symbol: "exclamationmark.triangle.fill")
                        .font(.caption)
                }
                if let reason = line.addonReason {
                    Text(verbatim: reason).font(.caption).italic().foregroundStyle(.secondary)
                }
            }
            .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 8)
        .accessibilityElement(children: .combine)
    }

    /// From the capability family (`net.http` gives `net`).
    private var symbol: String {
        switch line.capability.split(separator: ".").first.map(String.init) ?? "" {
        case "net": "network"
        case "clipboard": "doc.on.clipboard"
        case "storage": line.capability.hasSuffix("secret") ? "key" : "internaldrive"
        case "audio": "speaker.wave.2"
        case "display": "sun.max"
        case "input": "keyboard"
        case "media": "music.note"
        case "power": "battery.75percent"
        case "process": "terminal"
        case "system": "gauge.with.dots.needle.33percent"
        case "ui": "text.cursor"
        default: "lock.shield"
        }
    }
}
