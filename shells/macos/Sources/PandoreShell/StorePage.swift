import PandoreShellCore
import SwiftUI

/// The Store page of the settings window (docs/specs/SOURCES.md), laid out
/// like the Addons page (docs/design/IDENTITY.md section 7): what enabled
/// sources list, then the sources. A source is shown by its
/// name (`owner/repo`), never by the URL the core fetches. The core does the
/// work; this page sends inputs and draws `StoreState`. Showing it is what
/// lets the core fetch (`storeOpen`).
struct StorePage: View {
    let model: AppModel
    let send: (ShellInput) -> Void

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                header
                if let store = model.store {
                    group("shell.store.addons") { entries(store) }
                    group("shell.store.updates", footer: "shell.store.updates.hint") { updates(store) }
                    group("shell.store.sources", footer: "shell.store.source.hint") { sources(store) }
                } else {
                    ProgressView().frame(maxWidth: .infinity)
                }
            }
            .padding(28)
            .frame(maxWidth: 760, alignment: .leading)
            .frame(maxWidth: .infinity)
        }
        .onAppear { send(.storeOpen) }
    }

    private var header: some View {
        HStack {
            Text(verbatim: L.text("shell.store.title")).font(.title.bold())
            Spacer()
            Button { send(.storeRefresh) } label: {
                Label { Text(verbatim: L.text("shell.store.refresh")) } icon: { Image(systemName: "arrow.clockwise") }
            }
            .disabled(model.store?.sources.contains(where: \.fetching) ?? true)
        }
    }

    private func group<C: View>(_ key: String, footer: String? = nil, @ViewBuilder _ content: () -> C) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(verbatim: L.text(key)).font(.headline)
            VStack(spacing: 0) { content() }.card(padding: 6)
            if let footer {
                Text(verbatim: L.text(footer)).font(.callout).foregroundStyle(.secondary)
            }
        }
    }

    @ViewBuilder
    private func entries(_ store: StoreState) -> some View {
        if store.entries.isEmpty {
            Text(verbatim: L.text(store.sources.contains(where: \.fetching) ? "shell.store.fetching" : "shell.store.empty"))
                .foregroundStyle(.secondary)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(10)
        }
        ForEach(Array(store.entries.enumerated()), id: \.element.key) { i, entry in
            if i > 0 { Divider().padding(.leading, 62) }
            EntryRow(entry: entry, installing: store.isInstalling(entry),
                     install: { send(.storeInstall(source: entry.source, id: entry.id)) },
                     update: { send(.storeUpdate(id: entry.id)) })
        }
    }

    /// The two update choices, sent together as the core keeps them.
    @ViewBuilder
    private func updates(_ store: StoreState) -> some View {
        toggle("shell.store.updates.check", store.checkUpdates) {
            send(.storeSetUpdates(check: $0, autoUpdate: store.autoUpdate))
        }
        Divider().padding(.leading, 10)
        toggle("shell.store.updates.auto", store.autoUpdate) {
            send(.storeSetUpdates(check: store.checkUpdates, autoUpdate: $0))
        }
    }

    private func toggle(_ key: String, _ on: Bool, _ set: @escaping (Bool) -> Void) -> some View {
        Toggle(isOn: Binding(get: { on }, set: set)) { Text(verbatim: L.text(key)) }
            .toggleStyle(.switch)
            .controlSize(.small)
            .padding(.horizontal, 10)
            .padding(.vertical, 8)
    }

    @ViewBuilder
    private func sources(_ store: StoreState) -> some View {
        ForEach(store.sources) { source in
            SourceRow(source: source, send: send)
            Divider().padding(.leading, 52)
        }
        if !store.officialPresent {
            ActionRow(symbol: "arrow.uturn.backward", key: "shell.store.source.restore") { send(.sourceRestoreOfficial) }
            Divider().padding(.leading, 52)
        }
        AddSourceRow(send: send)
    }
}

/// A symbol on the black tile addons use.
private struct SymbolTile: View {
    let symbol: String
    var size: CGFloat = 30

    var body: some View {
        Image(systemName: symbol)
            .font(.system(size: size * 0.42, weight: .medium))
            .foregroundStyle(Color.bone)
            .frame(width: size, height: size)
            .background(Color.black, in: RoundedRectangle(cornerRadius: size * 0.24, style: .continuous))
            .accessibilityHidden(true)
    }
}

/// An index icon (SVG) on the black tile, as in the addons list; the shippingbox
/// symbol when the index has none or it does not draw.
private struct EntryIcon: View {
    let svg: String?
    var size: CGFloat = 30

    var body: some View {
        if let svg, let image = NSImage(data: Data(svg.utf8)) {
            Image(nsImage: image).renderingMode(.template).resizable().scaledToFit()
                .foregroundStyle(Color.bone)
                .frame(width: size * 0.56, height: size * 0.56)
                .frame(width: size, height: size)
                .background(Color.black, in: RoundedRectangle(cornerRadius: size * 0.24, style: .continuous))
                .accessibilityHidden(true)
        } else {
            SymbolTile(symbol: "shippingbox", size: size)
        }
    }
}

/// A label, nothing more: an official source gets the same checks as any other.
private struct OfficialTag: View {
    var body: some View {
        Text(verbatim: L.text("shell.store.official"))
            .font(.caption)
            .padding(.horizontal, 6)
            .padding(.vertical, 1)
            .background(Color.aegean, in: Capsule())
    }
}

/// One addon of one source. The source is in the subtitle, so the same id
/// from two sources reads as two choices.
private struct EntryRow: View {
    let entry: StoreState.Entry
    let installing: Bool
    let install: () -> Void
    let update: () -> Void
    @State private var showDetails = false

    var body: some View {
        HStack(alignment: .top, spacing: 12) {
            EntryIcon(svg: entry.icon, size: 40)
            VStack(alignment: .leading, spacing: 2) {
                Text(verbatim: entry.name).font(.body.weight(.semibold))
                if !entry.description.isEmpty {
                    Text(verbatim: entry.description)
                        .font(.callout).foregroundStyle(.secondary)
                        .lineLimit(2)
                        .help(entry.description)
                }
                HStack(spacing: 6) {
                    Text(verbatim: L.text("shell.store.entry.line", [
                        ("version", entry.version),
                        ("tier", L.text(entry.tier == .wasm ? "shell.tier.wasm" : "shell.tier.native")),
                        ("source", entry.sourceName),
                    ]))
                    .font(.caption).foregroundStyle(.secondary)
                    if entry.official { OfficialTag() }
                }
                if entry.update, let installed = entry.installedVersion {
                    Text(verbatim: L.text(entry.updateAsks ? "shell.store.update.asks" : "shell.store.update.from",
                                          [("version", installed)]))
                        .font(.caption).foregroundStyle(.secondary)
                }
            }
            Spacer()
            HStack(spacing: 12) {
            Button { showDetails = true } label: { Image(systemName: "info.circle") }
                .buttonStyle(.borderless)
                .accessibilityLabel(Text(verbatim: L.text("shell.store.details")))
                .popover(isPresented: $showDetails, arrowEdge: .bottom) { details }
            action
            }
            .frame(minHeight: 40)
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 8)
    }

    @ViewBuilder
    private var action: some View {
        if entry.update && installing {
            ProgressView().controlSize(.small)
        } else if entry.update {
            Button(action: update) { Text(verbatim: L.text("shell.store.update", [("version", entry.version)])) }
                .buttonStyle(BrandButton(prominent: true))
                .controlSize(.small)
        } else if entry.installed {
            Text(verbatim: L.text(entry.installedFrom == entry.source ? "shell.store.installed" : "shell.store.installed-elsewhere"))
                .font(.callout)
                .padding(.horizontal, 8)
                .padding(.vertical, 3)
                .background(Color.cellHover, in: Capsule())
        } else if installing {
            ProgressView().controlSize(.small)
        } else if !entry.installableHere {
            Text(verbatim: L.text("shell.store.not-here")).font(.callout).foregroundStyle(.secondary)
        } else {
            Button(action: install) { Text(verbatim: L.text("shell.store.install")) }
                .buttonStyle(BrandButton(prominent: true))
                .controlSize(.small)
        }
    }

    private var details: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 10) {
                EntryIcon(svg: entry.icon, size: 36)
                VStack(alignment: .leading, spacing: 1) {
                    Text(verbatim: entry.name).font(.headline)
                    Text(verbatim: entry.id).font(.caption).foregroundStyle(.secondary).textSelection(.enabled)
                }
            }
            if !entry.description.isEmpty {
                Text(verbatim: entry.description).fixedSize(horizontal: false, vertical: true)
            }
            LabeledContent { Text(verbatim: entry.sourceName).textSelection(.enabled) } label: {
                Text(verbatim: L.text("shell.confirm.from-source"))
            }
            LabeledContent {
                // Declared by the source, shown as given (docs/specs/SOURCES.md).
                if let url = URL(string: entry.origin) {
                    Link(destination: url) { Text(verbatim: entry.origin).lineLimit(1).truncationMode(.middle) }
                } else {
                    Text(verbatim: entry.origin)
                }
            } label: {
                Text(verbatim: L.text("shell.store.project"))
            }
            Text(verbatim: L.text("shell.confirm.badges")).font(.headline)
            BadgeRow(badges: entry.orderedBadges)
        }
        .padding(16)
        .frame(width: 420, alignment: .leading)
    }
}

/// One source: its name, its state, on or off, and a menu to remove it.
private struct SourceRow: View {
    let source: StoreState.Source
    let send: (ShellInput) -> Void

    var body: some View {
        HStack(spacing: 12) {
            SymbolTile(symbol: source.official ? "checkmark.seal" : "square.stack.3d.up")
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 6) {
                    Text(verbatim: source.name)
                    if source.official { OfficialTag() }
                }
                status
            }
            Spacer()
            Toggle(isOn: Binding(get: { source.enabled }, set: { send(.sourceSetEnabled(source: source.id, enabled: $0)) })) {
                Text(verbatim: L.text("shell.store.source.enabled", [("name", source.name)]))
            }
            .toggleStyle(.switch)
            .labelsHidden()
            .controlSize(.small)
            Menu {
                Button(role: .destructive) { send(.sourceRemove(source: source.id)) } label: {
                    Text(verbatim: L.text("shell.store.source.remove"))
                }
            } label: {
                Image(systemName: "ellipsis.circle")
            }
            .menuStyle(.borderlessButton)
            .menuIndicator(.hidden)
            .fixedSize()
            .accessibilityLabel(Text(verbatim: L.text("shell.store.source.menu", [("name", source.name)])))
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 8)
    }

    @ViewBuilder
    private var status: some View {
        if source.fetching {
            Text(verbatim: L.text("shell.store.fetching")).font(.caption).foregroundStyle(.secondary)
        } else if let error = source.error {
            Flagged(text: L.text(error), color: .burntOchre, symbol: "exclamationmark.triangle.fill").font(.caption)
        } else if !source.enabled {
            Text(verbatim: L.text("shell.store.disabled")).font(.caption).foregroundStyle(.secondary)
        } else if let at = source.fetchedAt {
            let when = RelativeDateTimeFormatter().localizedString(for: Date(timeIntervalSince1970: Double(at)), relativeTo: Date())
            Text(verbatim: L.text("shell.store.updated", [("when", when)])).font(.caption).foregroundStyle(.secondary)
        }
    }
}

/// The last row of the sources: a field for `owner/repo` and an add button.
/// The core asks for a confirmation before the source is added.
private struct AddSourceRow: View {
    let send: (ShellInput) -> Void
    @State private var text = ""

    private var empty: Bool { text.trimmingCharacters(in: .whitespaces).isEmpty }

    var body: some View {
        HStack(spacing: 12) {
            SymbolTile(symbol: "plus")
            TextField(text: $text) { Text(verbatim: L.text("shell.store.source.placeholder")) }
                .textFieldStyle(.plain)
                .onSubmit(add)
            Button(action: add) { Text(verbatim: L.text("shell.store.source.add")) }
                .disabled(empty)
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 8)
    }

    private func add() {
        guard !empty else { return }
        send(.sourceAdd(url: text))
        text = ""
    }
}
