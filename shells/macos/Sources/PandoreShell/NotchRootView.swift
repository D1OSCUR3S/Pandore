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
            .environment(\.onScreen, layout.showsContent)
            // The wings beside the housing, closed and open.
            band
                .frame(width: shape.width, height: layout.collapsed.height)
                .environment(\.morph, morph.map { ($0, .band) })
        }
        .frame(width: shape.width, height: shape.height, alignment: .top)
        .overlayPreferenceValue(Morph.Frames.self) { frames in sharedCover(frames) }
        .clipShape(outline)
        .contentShape(outline)
        .onTapGesture { if !layout.isOpen { onTapClosed() } }
    }

    // MARK: content

    /// The cover shown both in a wing and in the page of the shown addon, if any.
    private var morph: Morph.Image? {
        guard let id = model.selected, let page = model.shownTree else { return nil }
        let nodes = (model.wings.left + model.wings.right).filter { $0.id == id }.flatMap(\.children)
        return Morph.shared(wings: nodes, body: page)
    }

    /// The body shows the module's tree, so the shared cover is drawn there.
    private var coverInBody: Bool {
        guard morph != nil, !model.showingList, let id = model.selected else { return false }
        return model.addonNotices[id] == nil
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

    private var context: TreeContext? { model.selected.flatMap(context(for:)) }

    /// A transient replaces every wing, while closed only.
    private var transient: AppModel.Transient? { layout.isOpen ? nil : model.transient }

    private func context(for id: String) -> TreeContext? {
        guard let addon = model.addons.first(where: { $0.id == id }) else { return nil }
        return TreeContext(addonID: id, addonName: addon.name, package: addon.package) { event in
            send(.widget(id: id, event: event))
        }
    }

    /// The top band: the left wings, the camera housing, the right wings.
    /// Each side lists its wings from the housing outward; one line each,
    /// cut when too long.
    @ViewBuilder private var band: some View {
        let left = max(0, layout.housing.minX - shape.minX)
        let right = max(0, shape.maxX - layout.housing.maxX)
        HStack(spacing: 0) {
            Group {
                if let t = transient {
                    transientSide(t.leading, id: t.id)
                } else {
                    HStack(spacing: 0) { ForEach(model.wings.left.reversed(), id: \.wing) { wing($0) } }
                }
            }
            .frame(width: left, alignment: .trailing)
            Spacer(minLength: 0)
            Group {
                if let t = transient {
                    transientSide(t.trailing, id: t.id)
                } else {
                    HStack(spacing: 0) { ForEach(model.wings.right, id: \.wing) { wing($0) } }
                }
            }
            .frame(width: right, alignment: .leading)
        }
        .lineLimit(1)
        .brandText()
        .accessibilityElement(children: .contain)
    }

    /// One wing in its slots. A click opens its addon's page.
    @ViewBuilder private func wing(_ w: ShownWing) -> some View {
        if let cx = context(for: w.id) {
            HStack(spacing: 4) { ForEach(w.children.indices, id: \.self) { NodeView(node: w.children[$0], cx: cx) } }
                .padding(.horizontal, 6)
                .frame(width: CGFloat(w.size) * NotchGeometry.slot)
                .clipped()
                .contentShape(Rectangle())
                .onTapGesture { openPage(of: w.id) }
                .accessibilityElement(children: .combine)
                .accessibilityLabel(Text(verbatim: cx.addonName))
                .accessibilityAddTraits(.isButton)
                .accessibilityAction { openPage(of: w.id) }
        }
    }

    /// A transient side hugs the housing: its value keeps its end there as it grows.
    @ViewBuilder private func transientSide(_ nodes: [Node], id: String) -> some View {
        if let cx = context(for: id) {
            HStack(spacing: 6) { ForEach(nodes.indices, id: \.self) { NodeView(node: nodes[$0], cx: cx) } }
                .padding(.horizontal, 10)
        }
    }

    /// Opens the panel, on the page of `id` if it has one.
    private func openPage(of id: String) {
        if model.pages.contains(where: { $0.id == id }) { model.show(id) }
        if !layout.isOpen { onTapClosed() }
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
        .brandText()
    }

    private var moduleList: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(verbatim: L.text("shell.addons.title"))
                .font(.system(size: 11, weight: .semibold))
                .textCase(.uppercase)
                .foregroundStyle(Color.warmGrey)
            if model.pages.isEmpty {
                Text(verbatim: L.text("shell.panel.empty")).foregroundStyle(Color.warmGrey)
            } else {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 76, maximum: 96), spacing: 8)], spacing: 8) {
                    ForEach(model.pages) { addon in
                        ModuleTile(addon: addon, selected: model.selected == addon.id,
                                   failed: model.addonNotices[addon.id] != nil) {
                            withAnimation(Motion.reduced ? nil : .easeOut(duration: 0.2)) { model.show(addon.id) }
                        }
                    }
                }
            }
        }
    }

    @ViewBuilder private var selected: some View {
        if let id = model.selected, model.addons.contains(where: { $0.id == id }) {
            if let notice = model.addonNotices[id] {
                Flagged(text: L.text(notice))
            } else if let body = model.shownTree, let cx = context {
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
            .overlay(alignment: .topTrailing) { if Updater.shared.available != nil { UpdateBadge() } }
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

/// Decoded icons, so a body evaluated on every model change does not read and
/// decode the SVG again. Files are keyed with their modification date: an
/// update may replace the icon at the same path.
@MainActor private let iconCache: NSCache<NSString, NSImage> = {
    let c = NSCache<NSString, NSImage>()
    c.countLimit = 128
    return c
}()

/// The icon file at `path`, decoded once per version of the file.
@MainActor func cachedIcon(path: String) -> NSImage? {
    let date = (try? FileManager.default.attributesOfItem(atPath: path))?[.modificationDate] as? Date
    let key = "\(path)\n\(date?.timeIntervalSince1970 ?? 0)" as NSString
    if let hit = iconCache.object(forKey: key) { return hit }
    guard let image = NSImage(contentsOfFile: path) else { return nil }
    iconCache.setObject(image, forKey: key)
    return image
}

/// An SVG given as text (store index icons), decoded once.
@MainActor func cachedIcon(svg: String) -> NSImage? {
    let key = "svg:\(svg)" as NSString
    if let hit = iconCache.object(forKey: key) { return hit }
    guard let image = NSImage(data: Data(svg.utf8)) else { return nil }
    iconCache.setObject(image, forKey: key)
    return image
}

/// An addon's icon from its package, drawn as a template in the current
/// foreground style. Falls back to the name's initial if the file cannot be read.
struct AddonIcon: View {
    let addon: AddonSummary
    let size: CGFloat

    var body: some View {
        if let image = cachedIcon(path: addon.icon) {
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
                        .fill(selected ? Color.cellStrong : Color.cell)
                        .frame(width: 40, height: 40)
                        .overlay(AddonIcon(addon: addon, size: 20))
                    if failed {
                        Circle().fill(Color.pompeianRed).frame(width: 9, height: 9)
                            .overlay(Circle().stroke(.black, lineWidth: 1.5))
                            .offset(x: 3, y: -3)
                    }
                }
                Text(verbatim: addon.name)
                    .font(.system(size: 11, weight: selected ? .semibold : .regular))
                    .lineLimit(1)
                    .truncationMode(.tail)
                    .foregroundStyle(Color.bone.opacity(selected ? 1 : 0.8))
            }
            .padding(.vertical, 8)
            .padding(.horizontal, 4)
            .frame(maxWidth: .infinity)
            .background(
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .fill(selected ? Color.cellHover : hovering ? Color.well : .clear)
            )
            .overlay(
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .strokeBorder(selected ? Color.lineFocus : .clear, lineWidth: 1)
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
                if selected { Circle().strokeBorder(Color.bone.opacity(0.9), lineWidth: 1.5) }
                if let symbol {
                    Image(systemName: symbol).font(.system(size: 18, weight: .medium))
                } else if let addon {
                    AddonIcon(addon: addon, size: 20)
                }
            }
            .foregroundStyle(Color.bone)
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
