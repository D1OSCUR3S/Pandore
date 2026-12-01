import PandoreShellCore
import SwiftUI

/// Everything inside the notch window: the black shape, which grows from the
/// notch centre to fit its content, and when open the circles around it
/// (docs/design/IDENTITY.md).
struct NotchRootView: View {
    let model: AppModel
    let layout: PanelLayout
    let send: (ShellInput) -> Void
    let onTapClosed: () -> Void
    let onSettings: () -> Void

    private var shape: CGRect { layout.isOpen ? layout.open.shape : layout.collapsed }

    var body: some View {
        ZStack(alignment: .topLeading) {
            panel
                .frame(width: shape.width, height: shape.height)
                // Positioned by its centre, which is the same open and closed:
                // the shape grows evenly from the notch.
                .position(x: shape.midX - layout.window.minX, y: shape.height / 2)
            if layout.showsContent { circles.transition(.opacity.combined(with: .scale(scale: 0.85))) }
        }
        .frame(width: layout.window.width, height: layout.window.height, alignment: .topLeading)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: L.text("shell.panel.label")))
    }

    private var radius: CGFloat { layout.isOpen ? NotchGeometry.openRadius : NotchGeometry.collapsedRadius }

    private var panel: some View {
        let outline = UnevenRoundedRectangle(bottomLeadingRadius: radius, bottomTrailingRadius: radius)
        return ZStack(alignment: .top) {
            outline.fill(.black)
            // Always laid out at its open size, closed too: its height is
            // known before opening, and the shape only reveals or hides it,
            // so opening is the closing animation played backwards.
            VStack(spacing: 0) {
                Color.clear.frame(height: layout.collapsed.height)
                content.padding(.bottom, NotchGeometry.bottomPadding)
            }
            .frame(width: layout.open.shape.width, height: layout.open.shape.height)
            .opacity(layout.showsContent ? 1 : 0)
            .blur(radius: layout.showsContent ? 0 : 6)
            .allowsHitTesting(layout.showsContent)
            .accessibilityHidden(!layout.showsContent)
            // The header: in the wings while closed, in the top band while open.
            band
                .frame(width: shape.width, height: layout.collapsed.height)
                .allowsHitTesting(layout.isOpen)
                .environment(\.morph, morph.map { ($0, .band) })
        }
        .frame(width: shape.width, height: shape.height, alignment: .top)
        .overlayPreferenceValue(Morph.Frames.self) { frames in sharedCover(frames) }
        .clipShape(outline)
        .contentShape(outline)
        .onTapGesture { if !layout.isOpen { onTapClosed() } }
    }

    // MARK: content

    /// The cover shown both in the header and in the body, if any.
    private var morph: Morph.Image? {
        guard let split, let header = split.header else { return nil }
        return Morph.shared(header: header.leading + header.trailing, body: split.body)
    }

    /// The body shows the module's tree, so the shared cover is drawn there.
    private var coverInBody: Bool {
        guard morph != nil, !model.showingList, let id = model.selected else { return false }
        return model.addonNotices[id] == nil
    }

    /// Whether the header's first visualizer is active, or nil without one.
    private func visualizer(_ nodes: [Node]) -> Bool? {
        for case let .visualizer(active) in nodes { return active }
        return nil
    }

    private func isCover(_ node: Node) -> Bool {
        if case let .image(path, data, _) = node { return Morph.Image(path: path, data: data) == morph }
        return false
    }

    /// The shared cover, at the body's spot while open and the band's while
    /// closed: it moves with the opening animation. The band's while the
    /// body shows something else (the module list).
    @ViewBuilder private func sharedCover(_ frames: [Morph.Slot: Anchor<CGRect>]) -> some View {
        if let morph, let cx = context,
           let image = Morph.load(path: morph.path, data: morph.data, package: cx.package),
           let anchor = layout.isOpen && coverInBody ? frames[.body] : frames[.band] {
            GeometryReader { g in
                let r = g[anchor]
                Morph.Cover(image: image, side: r.width)
                    .position(x: r.midX, y: r.midY)
            }
            .allowsHitTesting(false)
            .accessibilityLabel(Text(verbatim: "\(cx.addonName), \(L.text("shell.image.label"))"))
        }
    }

    /// The shown module, split into the header (the band beside the camera
    /// housing) and the rest.
    private var split: (header: (leading: [Node], trailing: [Node])?, body: Node)? {
        model.shownTree?.splitHeader
    }

    private var context: TreeContext? { model.selected.flatMap(context(for:)) }

    /// A transient replaces the header in the closed wings only.
    private var transient: AppModel.Transient? { layout.isOpen ? nil : model.transient }

    private func context(for id: String) -> TreeContext? {
        guard let addon = model.addons.first(where: { $0.id == id }) else { return nil }
        return TreeContext(addonID: id, addonName: addon.name, package: addon.package) { event in
            send(.widget(id: id, event: event))
        }
    }

    /// The top band: the header's leading nodes left of the camera housing,
    /// its trailing nodes right of it, one line each, cut when too long.
    /// Closed, the band is the wings; open, it spans the shape.
    @ViewBuilder private var band: some View {
        let openOnly = transient == nil && (model.shownTree?.headerOpenOnly ?? false)
        if let header = transient.map({ ($0.leading, $0.trailing) }) ?? split?.header,
           let cx = transient.map({ context(for: $0.id) }) ?? context, layout.isOpen || !openOnly {
            let wing = NotchGeometry.wing(for: openOnly ? nil : header, transient: transient != nil)
            let compact = wing == NotchGeometry.compactWing
            // Compact headers and transients hug the camera housing: a
            // transient's value keeps its end there as it grows.
            let hug = (compact || transient != nil) && !layout.isOpen
            let pad: CGFloat = layout.isOpen ? 16 : compact ? 6 : 10
            let housing = layout.collapsed.width - 2 * wing
            let side = max(0, (shape.width - housing) / 2 - pad - (compact ? 4 : 8))
            // Open, when the leading side held only the cover and it moved
            // to the body, the visualizer fills both sides of the housing.
            let spread = layout.isOpen && coverInBody && header.leading.allSatisfy(isCover)
                ? visualizer(header.trailing) : nil
            // Bars 3 points wide, 6 apart.
            let bars = max(4, Int((side + 6) / 9))
            HStack(spacing: 0) {
                HStack(spacing: 6) { ForEach(header.leading.indices, id: \.self) { NodeView(node: header.leading[$0], cx: cx) } }
                    .frame(width: side, alignment: hug ? .trailing : .leading)
                    .overlay(alignment: .leading) {
                        if let active = spread {
                            VisualizerBars(active: active, count: bars, spacing: 6, first: bars).transition(.opacity)
                        }
                    }
                Spacer(minLength: 0)
                HStack(spacing: 6) { ForEach(header.trailing.indices, id: \.self) { NodeView(node: header.trailing[$0], cx: cx) } }
                    .frame(width: side, alignment: hug ? .leading : .trailing)
                    .overlay(alignment: .trailing) {
                        if let active = spread {
                            VisualizerBars(active: active, count: bars, spacing: 6).transition(.opacity)
                        }
                    }
                    .environment(\.visualizerSpread, spread != nil)
            }
            .lineLimit(1)
            .padding(.horizontal, pad)
            .foregroundStyle(.white)
            .accessibilityElement(children: .contain)
        } else {
            Color.clear
        }
    }

    private var content: some View {
        ScrollView(.vertical) {
            VStack(alignment: .leading, spacing: 8) {
                if model.showingList { moduleList } else { selected }
            }
            .padding(.horizontal, 16)
            .padding(.top, 6)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(GeometryReader { g in
                Color.clear.preference(key: ContentHeight.self, value: g.size.height)
            })
        }
        .scrollBounceBehavior(.basedOnSize)
        .onPreferenceChange(ContentHeight.self) { h in
            MainActor.assumeIsolated { layout.contentHeight = h }
        }
        .foregroundStyle(.white)
    }

    private var moduleList: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(verbatim: L.text("shell.addons.title"))
                .font(.system(size: 11, weight: .semibold))
                .textCase(.uppercase)
                .foregroundStyle(.white.opacity(0.5))
            if model.pages.isEmpty {
                Text(verbatim: L.text("shell.panel.empty")).foregroundStyle(.white.opacity(0.6))
            } else {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 76, maximum: 96), spacing: 8)], spacing: 8) {
                    ForEach(model.pages) { addon in
                        ModuleTile(addon: addon, selected: model.selected == addon.id,
                                   failed: model.addonNotices[addon.id] != nil) {
                            withAnimation(.easeOut(duration: 0.2)) { model.show(addon.id) }
                        }
                    }
                }
            }
        }
    }

    @ViewBuilder private var selected: some View {
        if let id = model.selected, model.addons.contains(where: { $0.id == id }) {
            if let notice = model.addonNotices[id] {
                Text(verbatim: L.text(notice)).foregroundStyle(Color(nsColor: .systemRed))
            } else if let body = split?.body, let cx = context {
                NodeView(node: body, cx: cx).environment(\.morph, morph.map { ($0, .body) })
            }
        } else {
            Text(verbatim: L.text("shell.panel.empty")).foregroundStyle(.secondary)
        }
    }

    // MARK: circles

    @ViewBuilder private var circles: some View {
        let o = layout.open
        CircleButton(symbol: "gearshape", label: L.text("shell.circle.settings"), selected: false, action: onSettings)
            .position(o.left[0])
        CircleButton(symbol: "square.grid.2x2", label: L.text("shell.addons.title"), selected: model.showingList) {
            model.showingList.toggle()
        }
        .position(o.left[1])
        ForEach(model.circles(CircleSlot.left), id: \.0) { _, addon in
            moduleCircle(addon).position(o.left[2])
        }
        ForEach(model.circles(CircleSlot.right), id: \.0) { slot, addon in
            moduleCircle(addon).position(o.right[CircleSlot.right.firstIndex(of: slot) ?? 0])
        }
        let bottom = model.circles(CircleSlot.bottom)
        ForEach(Array(bottom.enumerated()), id: \.element.0) { i, entry in
            if i < o.bottom.count { moduleCircle(entry.1).position(o.bottom[i]) }
        }
    }

    private func moduleCircle(_ addon: AddonSummary) -> some View {
        CircleButton(addon: addon, label: addon.name,
                     selected: !model.showingList && model.selected == addon.id) {
            model.show(addon.id)
        }
    }
}

/// An addon's icon from its package, drawn as a template in the current
/// foreground style. Falls back to the name's initial if the file cannot be read.
struct AddonIcon: View {
    let addon: AddonSummary
    let size: CGFloat

    var body: some View {
        if let image = NSImage(contentsOfFile: addon.icon) {
            Image(nsImage: image).renderingMode(.template).resizable().scaledToFit()
                .frame(width: size, height: size)
        } else {
            Text(verbatim: String(addon.name.prefix(1))).font(.system(size: size, weight: .semibold))
        }
    }
}

/// One module in the notch list: its icon over its name, a fill on hover and
/// on the shown module, and a red dot when the addon has a notice.
private struct ModuleTile: View {
    let addon: AddonSummary
    let selected: Bool
    let failed: Bool
    let action: () -> Void
    @State private var hovering = false

    var body: some View {
        Button(action: action) {
            VStack(spacing: 6) {
                ZStack(alignment: .topTrailing) {
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .fill(.white.opacity(selected ? 0.22 : 0.1))
                        .frame(width: 40, height: 40)
                        .overlay(AddonIcon(addon: addon, size: 20))
                    if failed {
                        Circle().fill(Color(nsColor: .systemRed)).frame(width: 9, height: 9)
                            .overlay(Circle().stroke(.black, lineWidth: 1.5))
                            .offset(x: 3, y: -3)
                    }
                }
                Text(verbatim: addon.name)
                    .font(.system(size: 11, weight: selected ? .semibold : .regular))
                    .lineLimit(1)
                    .truncationMode(.tail)
                    .foregroundStyle(.white.opacity(selected ? 1 : 0.8))
            }
            .padding(.vertical, 8)
            .padding(.horizontal, 4)
            .frame(maxWidth: .infinity)
            .background(
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .fill(.white.opacity(selected ? 0.12 : hovering ? 0.07 : 0))
            )
            .overlay(
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .strokeBorder(.white.opacity(selected ? 0.25 : 0), lineWidth: 1)
            )
            .contentShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
            .scaleEffect(hovering ? 1.03 : 1)
            .animation(.easeOut(duration: 0.15), value: hovering)
        }
        .buttonStyle(.plain)
        .onHover { hovering = $0 }
        .help(Text(verbatim: addon.name))
        .accessibilityLabel(Text(verbatim: addon.name))
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

/// One black circle with a symbol or an addon icon.
private struct CircleButton: View {
    var symbol: String?
    var addon: AddonSummary?
    let label: String
    let selected: Bool
    let action: () -> Void

    init(symbol: String, label: String, selected: Bool, action: @escaping () -> Void) {
        self.symbol = symbol
        self.label = label
        self.selected = selected
        self.action = action
    }

    init(addon: AddonSummary, label: String, selected: Bool, action: @escaping () -> Void) {
        self.addon = addon
        self.label = label
        self.selected = selected
        self.action = action
    }

    var body: some View {
        Button(action: action) {
            ZStack {
                Circle().fill(.black)
                // Only the selected circle has a ring.
                if selected { Circle().strokeBorder(.white.opacity(0.9), lineWidth: 1.5) }
                if let symbol {
                    Image(systemName: symbol).font(.system(size: 18, weight: .medium))
                } else if let addon {
                    AddonIcon(addon: addon, size: 20)
                }
            }
            .foregroundStyle(.white)
            .frame(width: NotchGeometry.circle, height: NotchGeometry.circle)
            .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(Text(verbatim: label))
        .accessibilityAddTraits(selected ? .isSelected : [])
        .help(Text(verbatim: label))
    }
}

private struct ContentHeight: PreferenceKey {
    static let defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = max(value, nextValue()) }
}
