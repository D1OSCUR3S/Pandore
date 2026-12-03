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
                    entries(store)
                    SettingsGroup(title: L.text("shell.store.updates")) { updates(store) }
                    SettingsGroup(title: L.text("shell.store.sources")) { sources(store) }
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

    /// The addons as a grid of cards.
    @ViewBuilder
    private func entries(_ store: StoreState) -> some View {
        SettingsGroup(title: L.text("shell.store.addons")) {
            if store.entries.isEmpty {
                Text(verbatim: L.text(store.sources.contains(where: \.fetching) ? "shell.store.fetching" : "shell.store.empty"))
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(10)
            } else {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 260), spacing: 8)], spacing: 8) {
                    ForEach(store.entries, id: \.key) { entry in
                        EntryCard(entry: entry, installing: store.isInstalling(entry),
                                  install: { send(.storeInstall(source: entry.source, id: entry.id)) },
                                  update: { send(.storeUpdate(id: entry.id)) })
                    }
                }
                .padding(4)
            }
        }
    }

    /// The two update choices, sent together as the core keeps them.
    @ViewBuilder
    private func updates(_ store: StoreState) -> some View {
        PrefRow(symbol: "bell.badge", title: L.text("shell.store.updates.check")) {
            RowSwitch(label: L.text("shell.store.updates.check"), isOn: Binding(get: { store.checkUpdates }, set: {
                send(.storeSetUpdates(check: $0, autoUpdate: store.autoUpdate))
            }))
        }
        RowDivider()
        PrefRow(symbol: "arrow.down.circle", title: L.text("shell.store.updates.auto"), tint: .verdigris) {
            RowSwitch(label: L.text("shell.store.updates.auto"), isOn: Binding(get: { store.autoUpdate }, set: {
                send(.storeSetUpdates(check: store.checkUpdates, autoUpdate: $0))
            }))
        }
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
        if let svg, let image = cachedIcon(svg: svg) {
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

/// One addon of one source, as a card: icon, name, description and a small
/// state mark. A click opens the sheet with everything and the action.
private struct EntryCard: View {
    let entry: StoreState.Entry
    let installing: Bool
    let install: () -> Void
    let update: () -> Void
    @State private var showDetails = false

    var body: some View {
        TileButton(highlight: entry.update, action: { showDetails = true }) {
            HStack(alignment: .top, spacing: 12) {
                EntryIcon(svg: entry.icon, size: 44)
                VStack(alignment: .leading, spacing: 3) {
                    HStack(spacing: 5) {
                        Text(verbatim: entry.name).font(.body.weight(.semibold)).lineLimit(1)
                        if entry.official { OfficialSeal() }
                        Spacer(minLength: 4)
                        mark
                    }
                    Text(verbatim: entry.description.isEmpty ? entry.sourceName : entry.description)
                        .font(.callout).foregroundStyle(.secondary)
                        .lineLimit(2, reservesSpace: true)
                        .multilineTextAlignment(.leading)
                }
            }
        }
        .accessibilityHint(Text(verbatim: L.text("shell.store.details")))
        .sheet(isPresented: $showDetails) {
            EntrySheet(entry: entry, installing: installing, install: install, update: update)
        }
    }

    /// Installed, update available, or installing; nothing when not installed.
    @ViewBuilder private var mark: some View {
        if installing {
            ProgressView().controlSize(.mini)
        } else if entry.update {
            Image(systemName: "arrow.down.circle.fill").foregroundStyle(Color.yellowOchre)
                .help(Text(verbatim: L.text("shell.store.update", [("version", entry.version)])))
                .accessibilityLabel(Text(verbatim: L.text("shell.store.update", [("version", entry.version)])))
        } else if entry.installed {
            Image(systemName: "checkmark.circle.fill").foregroundStyle(Color.verdigris)
                .help(Text(verbatim: L.text("shell.store.installed")))
                .accessibilityLabel(Text(verbatim: L.text("shell.store.installed")))
        }
    }
}

private struct OfficialSeal: View {
    var body: some View {
        Image(systemName: "checkmark.seal.fill")
            .font(.system(size: 11))
            .foregroundStyle(Color.bone)
            .help(Text(verbatim: L.text("shell.store.official")))
            .accessibilityLabel(Text(verbatim: L.text("shell.store.official")))
    }
}

/// One fact of the store sheet: a symbol, a small title over the value.
private struct InfoTile: View {
    let symbol: String
    let title: String
    let value: String
    var link: URL? = nil

    var body: some View {
        HStack(spacing: 10) {
            Image(systemName: symbol)
                .font(.system(size: 12, weight: .medium))
                .foregroundStyle(Color.bone)
                .frame(width: 26, height: 26)
                .background(Color.aegean, in: RoundedRectangle(cornerRadius: 7, style: .continuous))
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 1) {
                Text(verbatim: title).font(.caption).foregroundStyle(.secondary)
                Group {
                    if let link {
                        Link(destination: link) { Text(verbatim: value) }
                    } else {
                        Text(verbatim: value).textSelection(.enabled)
                    }
                }
                .lineLimit(1)
                .truncationMode(.middle)
            }
            Spacer(minLength: 0)
        }
        .padding(8)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.well, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(Color.line, lineWidth: 1))
    }
}

/// Everything about one store entry, and its install or update button.
private struct EntrySheet: View {
    let entry: StoreState.Entry
    let installing: Bool
    let install: () -> Void
    let update: () -> Void
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 14) {
                EntryIcon(svg: entry.icon, size: 52)
                VStack(alignment: .leading, spacing: 4) {
                    HStack(spacing: 6) {
                        Text(verbatim: entry.name).font(.title2.bold())
                        if entry.official { OfficialSeal() }
                    }
                    Text(verbatim: entry.sourceName).font(.callout).foregroundStyle(.secondary)
                }
                Spacer(minLength: 12)
                action
            }
            .padding(16)
            .background(
                LinearGradient(colors: [Color.aegean.opacity(0.55), Color.well], startPoint: .topLeading, endPoint: .bottomTrailing),
                in: RoundedRectangle(cornerRadius: 12, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(Color.line, lineWidth: 1))
            if !entry.description.isEmpty {
                Text(verbatim: entry.description).fixedSize(horizontal: false, vertical: true).textSelection(.enabled)
            }
            if entry.update, let installed = entry.installedVersion {
                Flagged(text: L.text(entry.updateAsks ? "shell.store.update.asks" : "shell.store.update.from", [("version", installed)]),
                        color: entry.updateAsks ? .burntOchre : .yellowOchre,
                        symbol: entry.updateAsks ? "exclamationmark.triangle.fill" : "arrow.down.circle.fill")
                    .font(.callout)
            }
            Grid(alignment: .leading, horizontalSpacing: 8, verticalSpacing: 8) {
                GridRow {
                    InfoTile(symbol: "number", title: L.text("shell.confirm.version"), value: entry.version)
                    InfoTile(symbol: "cpu", title: L.text("shell.confirm.tier"),
                             value: L.text(entry.tier == .wasm ? "shell.tier.wasm" : "shell.tier.native"))
                }
                GridRow {
                    InfoTile(symbol: "tag", title: L.text("shell.confirm.id"), value: entry.id)
                    // Declared by the source, shown as given (docs/specs/SOURCES.md).
                    InfoTile(symbol: "link", title: L.text("shell.store.project"), value: entry.origin, link: URL(string: entry.origin))
                }
            }
            HStack(spacing: 10) {
                Text(verbatim: L.text("shell.confirm.badges"))
                    .font(.system(size: 11, weight: .semibold))
                    .textCase(.uppercase)
                    .foregroundStyle(Color.warmGrey)
                BadgeRow(badges: entry.orderedBadges)
            }
            .padding(.horizontal, 4)
            HStack {
                Spacer()
                Button { dismiss() } label: { Text(verbatim: L.text("shell.common.close")) }
                    .buttonStyle(BrandButton())
                    .keyboardShortcut(.cancelAction)
            }
        }
        .padding(18)
        .frame(width: 520)
        .background(Color.black)
        .brandText()
        .preferredColorScheme(.dark)
    }

    @ViewBuilder
    private var action: some View {
        if installing {
            ProgressView().controlSize(.small)
        } else if entry.update {
            Button(action: update) { Text(verbatim: L.text("shell.store.update", [("version", entry.version)])) }
                .buttonStyle(BrandButton(prominent: true))
        } else if entry.installed {
            Label { Text(verbatim: L.text(entry.installedFrom == entry.source ? "shell.store.installed" : "shell.store.installed-elsewhere")) } icon: {
                Image(systemName: "checkmark.circle.fill").foregroundStyle(Color.verdigris)
            }
            .font(.callout)
            .padding(.horizontal, 10)
            .padding(.vertical, 5)
            .background(Color.cellStrong, in: Capsule())
        } else if !entry.installableHere {
            Text(verbatim: L.text("shell.store.not-here")).font(.callout).foregroundStyle(.secondary)
        } else {
            Button(action: install) {
                Label { Text(verbatim: L.text("shell.store.install")) } icon: { Image(systemName: "arrow.down") }
            }
            .buttonStyle(BrandButton(prominent: true))
        }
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
