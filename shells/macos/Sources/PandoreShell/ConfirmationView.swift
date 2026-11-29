import PandoreShellCore
import SwiftUI

/// The confirmation before an addon is installed (spec section 6,
/// SHELL-PLAN section 8). Everything shown comes from the core's request.
struct ConfirmationView: View {
    let request: ConfirmationRequest
    let answer: (_ confirm: Bool, _ optional: [String], _ nativeAck: Bool) -> Void
    @State private var granted: Set<String> = []
    @State private var nativeAck = false

    private var native: Bool { request.nativeWarning != nil }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(verbatim: L.text("shell.confirm.title", [("name", request.name)])).font(.title2.bold())
            if let warning = request.nativeWarning {
                Text(verbatim: L.text(warning)).foregroundStyle(Color(nsColor: .systemRed)).fontWeight(.semibold)
            }
            if let warning = request.unsandboxedWarning {
                Text(verbatim: L.text(warning)).foregroundStyle(Color(nsColor: .systemRed))
            }
            if let notice = request.quarantineNotice {
                Text(verbatim: L.text(notice)).foregroundStyle(Color(nsColor: .systemOrange))
            }
            ScrollView {
                VStack(alignment: .leading, spacing: 10) {
                    if let d = request.description {
                        Text(verbatim: d)
                        Text(verbatim: L.text("shell.confirm.declared")).font(.caption).foregroundStyle(.secondary)
                    }
                    Grid(alignment: .leading, horizontalSpacing: 12, verticalSpacing: 4) {
                        row("shell.confirm.id", request.id)
                        row("shell.confirm.version", request.version)
                        row("shell.confirm.tier", L.text(request.tier == .wasm ? "shell.tier.wasm" : "shell.tier.native"))
                        if !request.authors.isEmpty {
                            row("shell.confirm.authors", request.authors.joined(separator: ", ") + " (\(L.text("shell.confirm.unverified")))")
                        }
                        if let h = request.homepage {
                            row("shell.confirm.homepage", h + " (\(L.text("shell.confirm.unverified")))")
                        }
                        row("shell.confirm.source", request.source)
                    }
                    if native { NativeDetails(request: request) }
                    section("shell.confirm.badges")
                    BadgeRow(badges: request.badges.compactMap { k, v in Os(rawValue: k).map { ($0, v) } }.sorted { $0.0 < $1.0 })
                    section("shell.confirm.required")
                    if request.required.isEmpty { Text(verbatim: L.text("shell.confirm.none")) }
                    ForEach(request.required, id: \.capability) { PermissionView(line: $0) }
                    section("shell.confirm.optional")
                    if request.optional.isEmpty { Text(verbatim: L.text("shell.confirm.none")) }
                    ForEach(request.optional, id: \.capability) { line in
                        Toggle(isOn: Binding(get: { granted.contains(line.capability) },
                                             set: { on in if on { granted.insert(line.capability) } else { granted.remove(line.capability) } })) {
                            PermissionView(line: line)
                        }
                    }
                    Text(verbatim: L.text(request.unsignedNotice)).font(.callout).foregroundStyle(.secondary)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            if native {
                Toggle(isOn: $nativeAck) { Text(verbatim: L.text("shell.confirm.native-ack")) }
            }
            HStack {
                Spacer()
                Button(role: .cancel) { answer(false, [], false) } label: { Text(verbatim: L.text("shell.common.cancel")) }
                    .keyboardShortcut(.cancelAction)
                Button { answer(true, Array(granted), nativeAck) } label: { Text(verbatim: L.text("shell.confirm.install")) }
                    .keyboardShortcut(.defaultAction)
                    .disabled(native && !nativeAck)
            }
        }
        .padding(20)
        .frame(minWidth: 480, minHeight: 420)
    }

    private func row(_ key: String, _ value: String) -> some View {
        GridRow {
            Text(verbatim: L.text(key)).foregroundStyle(.secondary)
            Text(verbatim: value).textSelection(.enabled)
        }
    }

    private func section(_ key: String) -> some View {
        Text(verbatim: L.text(key)).font(.headline).padding(.top, 4)
    }
}

/// Native addons: the programs shipped and what was read from the local one.
private struct NativeDetails: View {
    let request: ConfirmationRequest

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(verbatim: L.text("shell.confirm.binaries")).font(.headline).padding(.top, 4)
            ForEach(Array(request.binaries.enumerated()), id: \.offset) { _, b in
                let line = L.text("shell.confirm.binary-line", [("os", L.text("shell.os.\(b.os)")), ("arch", b.arch)])
                Text(verbatim: b.local ? line + " (" + L.text("shell.confirm.this-mac") + ")" : line)
            }
            Text(verbatim: L.text("shell.confirm.signature")).font(.headline).padding(.top, 4)
            if let i = request.inspection {
                Grid(alignment: .leading, horizontalSpacing: 12, verticalSpacing: 4) {
                    row("shell.confirm.signature", L.text("shell.signature.\(i.signature.rawValue)"))
                    if let team = i.teamId { row("shell.confirm.team", team) }
                    row("shell.confirm.hardened", yes(i.hardenedRuntime))
                    row("shell.confirm.sandbox-entitlement",
                        i.appSandbox ? L.text("shell.confirm.sandbox-present") : L.text("shell.confirm.no"))
                    row("shell.confirm.quarantine", yes(i.downloadQuarantine))
                    row("shell.confirm.sha256", i.sha256)
                }
            } else {
                Text(verbatim: L.text("shell.confirm.not-inspected"))
            }
        }
    }

    private func yes(_ b: Bool) -> String { L.text(b ? "shell.confirm.yes" : "shell.confirm.no") }

    private func row(_ key: String, _ value: String) -> some View {
        GridRow {
            Text(verbatim: L.text(key)).foregroundStyle(.secondary)
            Text(verbatim: value).textSelection(.enabled)
        }
    }
}

private struct PermissionView: View {
    let line: PermissionLine

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(verbatim: L.text(line.titleKey)).fontWeight(.medium)
            Text(verbatim: L.text(line.descriptionKey)).font(.callout)
            if let scope = line.scope {
                Text(verbatim: L.text("shell.confirm.scope", [("scope", scope.joined(separator: ", "))])).font(.callout)
            }
            if line.disclosedOnly {
                Text(verbatim: L.text("permission.disclosed-only")).font(.callout)
                    .foregroundStyle(Color(nsColor: .systemOrange))
            }
            if let reason = line.addonReason {
                Text(verbatim: reason).font(.callout).foregroundStyle(.secondary)
            }
        }
        .accessibilityElement(children: .combine)
    }
}
