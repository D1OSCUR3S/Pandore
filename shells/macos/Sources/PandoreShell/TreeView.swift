import AppKit
import PandoreShellCore
import SwiftUI

/// What a node needs from its surroundings.
struct TreeContext {
    let addonID: String
    let addonName: String
    let package: String
    let send: (WidgetEvent) -> Void
}

/// One `Node` as SwiftUI (docs/PORTING.md section 3.5). Spacing is the shell's
/// choice; no animation of tree changes.
struct NodeView: View {
    let node: Node
    let cx: TreeContext

    var body: some View {
        switch node {
        case let .column(children):
            VStack(alignment: .leading, spacing: 8) { kids(children).environment(\.inColumn, true) }
                .accessibilityElement(children: .contain)
        case let .row(children):
            HStack(spacing: 8) { kids(children).environment(\.inColumn, false) }
                .accessibilityElement(children: .contain)
        case let .scroll(child, height):
            ScrollView(.vertical) { NodeView(node: child, cx: cx).frame(maxWidth: .infinity, alignment: .leading) }
                .frame(height: height.map { CGFloat($0) })
        case let .pressable(id, child, selected, plain):
            PressableView(selected: selected, plain: plain) { NodeView(node: child, cx: cx) } action: {
                cx.send(WidgetEvent(node: id, kind: .press))
            }
        case let .text(text, style) where style.color == .error:
            Flagged(text: text).font(font(style)).textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
        case let .text(text, style) where style.marquee:
            MarqueeText(text: text, font: font(style), color: color(style.color))
        case let .text(text, style):
            Text(verbatim: text)
                .font(font(style))
                .foregroundStyle(color(style.color))
                .textSelection(.enabled)
                .fixedSize(horizontal: false, vertical: true)
                // In a row or a wing, plain text gets its width before a marquee sibling.
                .layoutPriority(1)
        case let .button(id, label, icon):
            if let icon, let symbol = IconButton.symbols[icon] {
                IconButton(symbol: symbol, label: label, prominent: icon == "play" || icon == "pause") {
                    cx.send(WidgetEvent(node: id, kind: .press))
                }
            } else {
                TextButton(label: label) { cx.send(WidgetEvent(node: id, kind: .press)) }
            }
        case let .textInput(input):
            TextInputView(input: input, cx: cx).id(input.id)
        case let .terminal(id, font):
            TerminalNode(addon: cx.addonID, node: id, font: font, send: cx.send)
        case let .image(path, data, size):
            ImageNode(path: path, data: data, size: size.map { CGFloat($0) }, cx: cx)
        case let .visualizer(active):
            VisualizerView(active: active)
        case let .wave(level):
            WaveView(level: min(max(level, 0), 1))
        case let .meter(value):
            MeterView(value: min(max(value, 0), 1))
                .accessibilityElement()
                .accessibilityLabel(Text(verbatim: cx.addonName))
                .accessibilityValue(Text(verbatim: L.text("shell.meter.value", [("percent", "\(Int((value * 100).rounded()))")])))
        case let .icon(name):
            Image(systemName: IconButton.symbols[name] ?? "questionmark")
                .font(.system(size: 13, weight: .semibold))
                .accessibilityHidden(true)
        case .spacer:
            Spacer(minLength: 0).accessibilityHidden(true)
        case .keepOpen:
            EmptyView()
        }
    }

    private func kids(_ children: [Node]) -> some View {
        ForEach(children.indices, id: \.self) { NodeView(node: children[$0], cx: cx) }
    }

    private func font(_ s: Node.TextStyle) -> Font {
        let base: Font = switch s.size {
        case .small: .caption
        case .normal: .body
        case .large: .title3
        }
        let weighted = base.weight(s.weight == .bold ? .bold : .regular)
        return s.monospace ? weighted.monospaced() : weighted
    }

    private func color(_ c: Node.TextColor) -> Color {
        switch c {
        case .default: .bone
        case .secondary: .warmGrey
        case .error: .bone // the red mark is drawn by `Flagged`
        }
    }
}

/// `text-input`: change on each edit, submit on Return (single line) or
/// Command-Return (multiline), focus and blur. While focused, a new tree
/// does not overwrite what the user types (docs/PORTING.md section 3.5).
private struct TextInputView: View {
    let input: Node.TextInput
    let cx: TreeContext
    @State private var text = ""
    @FocusState private var focused: Bool

    private var label: String { input.placeholder ?? L.text("shell.text-input.label") }

    var body: some View {
        field
            .focused($focused)
            .accessibilityLabel(Text(verbatim: label))
            .onAppear { text = input.value }
            .onChange(of: input.value) { _, new in
                if !focused { text = new }
            }
            .onChange(of: text) { _, new in
                if new != input.value { cx.send(WidgetEvent(node: input.id, kind: .change, value: new)) }
            }
            .onChange(of: focused) { _, now in
                cx.send(WidgetEvent(node: input.id, kind: now ? .focus : .blur))
            }
    }

    @ViewBuilder private var field: some View {
        if input.secure {
            SecureField(text: $text, prompt: Text(verbatim: label)) { Text(verbatim: label) }
                .textFieldStyle(.plain)
                .padding(.horizontal, 10)
                .padding(.vertical, 7)
                .modifier(FieldBackground(focused: focused))
                .onSubmit(submit)
        } else if input.multiline {
            TextEditor(text: $text)
                .font(.body)
                .scrollContentBackground(.hidden)
                .overlay(alignment: .topLeading) {
                    if text.isEmpty {
                        // Lined up with the editor's own text inset.
                        Text(verbatim: label).foregroundStyle(Color.bone.opacity(0.35)).padding(.leading, 5)
                            .allowsHitTesting(false).accessibilityHidden(true)
                    }
                }
                .padding(8)
                .frame(minHeight: 120)
                .modifier(FieldBackground(focused: focused))
                .onKeyPress(.return, phases: .down) { press in
                    guard press.modifiers.contains(.command) else { return .ignored }
                    submit()
                    return .handled
                }
        } else {
            TextField(text: $text, prompt: Text(verbatim: label)) { Text(verbatim: label) }
                .textFieldStyle(.plain)
                .padding(.horizontal, 10)
                .padding(.vertical, 7)
                .modifier(FieldBackground(focused: focused))
                .onSubmit(submit)
        }
    }

    private func submit() {
        cx.send(WidgetEvent(node: input.id, kind: .submit, value: text))
    }
}

/// A soft rounded fill under text fields, brighter edge while focused.
private struct FieldBackground: ViewModifier {
    let focused: Bool

    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: 10, style: .continuous)
        content
            .background(shape.fill(Color.cell))
            .overlay(shape.strokeBorder(focused ? Color.lineFocus : Color.line, lineWidth: 1))
            .animation(.easeOut(duration: 0.15), value: focused)
    }
}

/// `image`: a file of the addon package or base64 bytes. Without a size, at
/// most the panel width; with one, a square with rounded corners, cropped to fill.
/// The shared cover (see `Morph`) leaves an empty spot that reports its frame:
/// the panel draws it there.
private struct ImageNode: View {
    let path: String?
    let data: String?
    let size: CGFloat?
    let cx: TreeContext
    @Environment(\.morph) private var morph

    var body: some View {
        if let image = Morph.load(path: path, data: data, package: cx.package) {
            Group {
                if let size, let morph, morph.image == Morph.Image(path: path, data: data) {
                    Color.clear.frame(width: size, height: size)
                        .anchorPreference(key: Morph.Frames.self, value: .bounds) { [morph.slot: $0] }
                        .accessibilityHidden(true)
                } else if let size {
                    Morph.Cover(image: image, side: size)
                } else {
                    Image(nsImage: image).resizable().scaledToFit().frame(maxWidth: .infinity, maxHeight: 200)
                }
            }
            .accessibilityLabel(Text(verbatim: "\(cx.addonName), \(L.text("shell.image.label"))"))
        }
    }
}

/// A sized image found both in a wing and in the page of the shown addon (a
/// music cover): drawn once by the panel, so the small one of the closed
/// wing grows into the big one of the open page and back.
enum Morph {
    struct Image: Equatable { let path: String?; let data: String? }
    enum Slot { case band, body }

    struct Frames: PreferenceKey {
        static let defaultValue: [Slot: Anchor<CGRect>] = [:]
        static func reduce(value: inout [Slot: Anchor<CGRect>], nextValue: () -> [Slot: Anchor<CGRect>]) {
            value.merge(nextValue()) { first, _ in first }
        }
    }

    /// Decoded images, so a redraw does not decode them again: a body is
    /// evaluated on every tree update (metrics sends its icons on every tick).
    /// Keyed by content or by package file; package files do not change while running.
    @MainActor private static let cache: NSCache<NSString, NSImage> = {
        let c = NSCache<NSString, NSImage>()
        c.countLimit = 64
        return c
    }()

    @MainActor static func load(path: String?, data: String?, package: String) -> NSImage? {
        let key = (path.map { "\(package)/\($0)" } ?? data.map { "data:\($0)" }) as NSString?
        guard let key else { return nil }
        if let hit = cache.object(forKey: key) { return hit }
        let image = path.map { NSImage(contentsOf: URL(fileURLWithPath: package).appendingPathComponent($0)) }
            ?? data.flatMap { Data(base64Encoded: $0) }.flatMap(NSImage.init(data:))
        if let image { cache.setObject(image, forKey: key) }
        return image
    }

    /// The first sized image of the wings that the body shows too.
    static func shared(wings: [Node], body: Node) -> Image? {
        let inBody = sized(body)
        return wings.flatMap(sized).first(where: inBody.contains)
    }

    private static func sized(_ node: Node) -> [Image] {
        switch node {
        case let .image(path, data, size) where size != nil: return [Image(path: path, data: data)]
        case let .column(c), let .row(c): return c.flatMap(sized)
        case let .scroll(child, _), let .pressable(_, child, _, _): return sized(child)
        default: return []
        }
    }

    /// A square cover with rounded corners, cropped to fill.
    struct Cover: View {
        let image: NSImage
        let side: CGFloat

        var body: some View {
            SwiftUI.Image(nsImage: image).resizable().scaledToFill()
                .frame(width: side, height: side)
                .clipShape(RoundedRectangle(cornerRadius: min(side * 0.2, 12), style: .continuous))
        }
    }
}

extension EnvironmentValues {
    /// The shared cover and where this subtree shows it.
    @Entry var morph: (image: Morph.Image, slot: Morph.Slot)? = nil
    /// Whether the node's parent is a `column`: a text button there is a
    /// full-width row (a list), elsewhere a pill.
    @Entry var inColumn = false
    /// False while the subtree is laid out but hidden (the closed panel's
    /// content): its animations pause instead of drawing every frame.
    @Entry var onScreen = true
}

/// A `text` with `marquee`: one line; when too long it comes in from the
/// right edge and scrolls left without stopping, each next copy coming in
/// after a gap of half the visible width. Edges fade. Still with Reduce
/// Motion, cut with an ellipsis instead.
private struct MarqueeText: View {
    let text: String
    let font: Font
    let color: Color
    @State private var natural: CGFloat = 0
    /// When the first copy came in: shown, or the text changed.
    @State private var start = Date()
    @Environment(\.accessibilityReduceMotion) private var systemReduceMotion
    @Environment(\.onScreen) private var onScreen
    @AppStorage(Motion.reduceKey) private var appReduceMotion = false
    private var reduceMotion: Bool { systemReduceMotion || appReduceMotion }

    private static let gap: CGFloat = 36
    private static let speed: CGFloat = 30 // points per second

    private var line: some View {
        Text(verbatim: text).font(font).foregroundStyle(color).lineLimit(1)
    }

    var body: some View {
        // The hidden copy gives the height and takes the offered width.
        line.truncationMode(.tail).opacity(0).accessibilityHidden(true)
            .frame(maxWidth: .infinity, alignment: .leading)
            .overlay(alignment: .leading) {
                GeometryReader { g in
                    let moves = natural > g.size.width + 0.5 && !reduceMotion
                    if moves {
                        TimelineView(.animation(minimumInterval: 1 / 30, paused: !onScreen)) { tl in
                            let width = g.size.width
                            let cycle = natural + max(Self.gap, width / 2)
                            let moved = CGFloat(tl.date.timeIntervalSince(start)) * Self.speed
                            // Copy k came in at the right edge after k cycles; only
                            // those still on screen are drawn, none before the first.
                            let first = max(0, Int(((moved - width - natural) / cycle).rounded(.up)))
                            let last = max(first, Int((moved / cycle).rounded(.down)))
                            ZStack(alignment: .leading) {
                                measured.opacity(0)
                                ForEach(first...last, id: \.self) { k in
                                    line.fixedSize().offset(x: width + CGFloat(k) * cycle - moved)
                                }
                            }
                            .frame(width: width, alignment: .leading)
                            .clipped()
                            .mask(LinearGradient(stops: [.init(color: .clear, location: 0), .init(color: .black, location: 0.06),
                                                         .init(color: .black, location: 0.94), .init(color: .clear, location: 1)],
                                                 startPoint: .leading, endPoint: .trailing))
                            .accessibilityElement(children: .ignore)
                            .accessibilityLabel(Text(verbatim: text))
                        }
                    } else {
                        ZStack(alignment: .leading) {
                            measured.opacity(0).accessibilityHidden(true)
                            line.truncationMode(.tail).frame(width: g.size.width, alignment: .leading)
                        }
                    }
                }
            }
            .onAppear { start = .now }
            .onChange(of: text) { start = .now }
    }

    /// The whole line at its natural width, measured.
    private var measured: some View {
        line.fixedSize()
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { natural = $0 }
    }
}

/// A `button` with an icon: a symbol in a soft circle, larger for play and
/// pause, lighter on hover and pressed. The label is its accessible name.
private struct IconButton: View {
    static let symbols = ["play": "play.fill", "pause": "pause.fill",
                          "previous": "backward.fill", "next": "forward.fill",
                          "add": "plus", "back": "chevron.left", "copy": "doc.on.doc",
                          "delete": "trash", "pin": "pin", "unpin": "pin.fill",
                          "restart": "arrow.clockwise", "forward": "chevron.right",
                          "volume": "speaker.wave.2.fill", "volume-mute": "speaker.slash.fill",
                          "volume-low": "speaker.wave.1.fill", "volume-high": "speaker.wave.3.fill",
                          "brightness": "sun.max.fill",
                          "expand": "chevron.down", "collapse": "chevron.up"]
    let symbol: String
    let label: String
    let prominent: Bool
    let action: () -> Void
    @State private var hovering = false

    var body: some View {
        let side: CGFloat = prominent ? 38 : 30
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: prominent ? 16 : 12, weight: .semibold))
                .contentTransition(.symbolEffect(.replace))
                .frame(width: side, height: side)
                .background(Circle().fill(prominent ? (hovering ? Color.aegeanHover : Color.aegean) : (hovering ? Color.cellHover : .clear)))
                .contentShape(Circle())
        }
        .buttonStyle(PressScale())
        .onHover { hovering = $0 }
        .animation(.easeOut(duration: 0.12), value: hovering)
        .help(Text(verbatim: label))
        .accessibilityLabel(Text(verbatim: label))
    }
}

/// A `button` without an icon: its label on a soft rounded fill, lighter on
/// hover. In a column it spans the width with the label at the start, so a
/// column of buttons reads as a list.
private struct TextButton: View {
    let label: String
    let action: () -> Void
    @Environment(\.inColumn) private var inColumn
    @State private var hovering = false

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 10, style: .continuous)
        Button(action: action) {
            Text(verbatim: label)
                .font(.system(size: 13, weight: .medium))
                .lineLimit(1)
                .truncationMode(.tail)
                .padding(.horizontal, 12)
                .padding(.vertical, 7)
                .frame(maxWidth: inColumn ? .infinity : nil, alignment: .leading)
                .background(shape.fill(hovering ? Color.cellHover : Color.cell))
                .contentShape(shape)
        }
        .buttonStyle(PressScale(scale: inColumn ? 0.98 : 0.94))
        .onHover { hovering = $0 }
        .animation(.easeOut(duration: 0.12), value: hovering)
        .help(Text(verbatim: label))
    }
}

/// `pressable`: its child on a card, like a `button` without an icon: a
/// soft fill, lighter on hover with the pointing hand, strongest when
/// selected. The child's text is the accessible name.
private struct PressableView<Content: View>: View {
    let selected: Bool
    /// No card: the child as is, dimmed a little under the pointer.
    let plain: Bool
    @ViewBuilder let content: Content
    let action: () -> Void
    @State private var hovering = false

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 12, style: .continuous)
        let fill: Color = selected ? .cellStrong : hovering ? .cellHover : .cell
        Button(action: action) {
            content
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(plain ? 0 : 10)
                .background(shape.fill(plain ? .clear : fill))
                .opacity(plain && hovering ? 0.7 : 1)
                .contentShape(Rectangle())
        }
        .buttonStyle(PressScale(scale: 0.98))
        .modifier(PointingHand())
        .onHover { hovering = $0 }
        .animation(.easeOut(duration: 0.12), value: hovering)
        .animation(.easeOut(duration: 0.12), value: selected)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
    }
}

/// The link pointer over a clickable area, where the system offers it.
private struct PointingHand: ViewModifier {
    func body(content: Content) -> some View {
        if #available(macOS 15, *) {
            content.pointerStyle(.link)
        } else {
            content
        }
    }
}

private struct PressScale: ButtonStyle {
    var scale: CGFloat = 0.88

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? scale : 1)
            .animation(.easeOut(duration: 0.1), value: configuration.isPressed)
    }
}

/// `meter`: a bone capsule on a cell track, as wide as its place allows. Not
/// the system bar: its Aegean tint is too dark to read on black.
private struct MeterView: View {
    let value: Double
    @Environment(\.accessibilityReduceMotion) private var systemReduceMotion
    @AppStorage(Motion.reduceKey) private var appReduceMotion = false

    var body: some View {
        Capsule().fill(Color.cellStrong)
            .overlay(alignment: .leading) {
                GeometryReader { g in
                    // Never narrower than its height, so a low value stays a dot.
                    Capsule().fill(Color.bone)
                        .frame(width: value > 0 ? max(g.size.height, g.size.width * value) : 0)
                }
            }
            .frame(height: 4)
            .frame(minWidth: 24, maxWidth: .infinity)
            .animation(systemReduceMotion || appReduceMotion ? nil : .easeOut(duration: 0.15), value: value)
    }
}

/// `wave`: a sine line whose height and speed grow with the level. Above
/// 0.35 it gets chaotic: a beating second sine and jagged noise spikes that
/// flicker, both growing with the square of the level. Green under 0.5,
/// orange under 0.8, red above. Decoration: the addon shows the value as text.
private struct WaveView: View {
    let level: Double
    @Environment(\.accessibilityReduceMotion) private var systemReduceMotion
    @Environment(\.onScreen) private var onScreen
    @AppStorage(Motion.reduceKey) private var appReduceMotion = false
    private var reduceMotion: Bool { systemReduceMotion || appReduceMotion }
    @State private var phase = Phase()

    /// Phase accumulated frame by frame, so a new speed does not make the
    /// line jump. A class, so the canvas can advance it while drawing.
    private final class Phase {
        var value = 0.0
        var last: TimeInterval?
        func advance(to t: TimeInterval, speed: Double) -> Double {
            // At most a tenth of a second per frame, after a pause or a hidden panel.
            if let last { value += min(max(t - last, 0), 0.1) * speed }
            last = t
            return value
        }
    }

    /// A fixed pseudo-random value in -1...1 for a grid point.
    nonisolated static func hash(_ a: Double, _ b: Double) -> Double {
        let s = sin(a * 12.9898 + b * 78.233) * 43758.5453
        return (s - floor(s)) * 2 - 1
    }

    /// The line for one frame. A `Shape`, not a `Canvas`: Core Animation
    /// draws it, while a `Canvas` starts Metal in the app process, about
    /// 45 MB that stay for the life of the app.
    private struct Line: Shape {
        let level: Double
        let phase: Double
        let still: Bool

        func path(in rect: CGRect) -> Path {
            let mid = rect.height / 2
            let amp = (1 + 0.42 * rect.height * pow(level, 1.5)) * (still ? 0 : 1)
            let ph = phase
            let chaos = pow(max(0, (level - 0.35) / 0.65), 2)
            // Noise: a random height every 5 points, joined by straight
            // lines (spikes), each height drifting to a new one over time.
            let tf = ph * 2.5, ti = floor(tf), tw = tf - ti
            // One noise value per grid point, computed once per frame: each is
            // used by the five points on either side. Not needed without chaos.
            let noise: [Double] = chaos == 0 ? [] : (0...Int(rect.width / 5) + 1).map {
                let k = Double($0)
                return WaveView.hash(k, ti) * (1 - tw) + WaveView.hash(k, ti + 1) * tw
            }
            // A point every 2 points (owner, 2026-12-02): at a 2 point line
            // width it looks the same as every point, for about half the path work.
            var xs = Array(stride(from: 0.0, through: rect.width, by: 2))
            if let last = xs.last, last < rect.width { xs.append(rect.width) }
            var points: [CGPoint] = []
            points.reserveCapacity(xs.count)
            for x in xs {
                let u = x / rect.width * 2 * .pi
                var y = sin(u * 3 - ph)
                if chaos != 0 {
                    let k = floor(x / 5), kw = x / 5 - k
                    let spikes = noise[Int(k)] * (1 - kw) + noise[Int(k) + 1] * kw
                    y += chaos * 0.6 * sin(u * 11 + ph * 1.7) * sin(u * 2.3 - ph * 0.6)
                        + chaos * 1.8 * spikes
                }
                // Kept inside the frame so spikes do not cross the next row.
                let dy = min(max(amp * y / (1.5 + 0.6 * chaos), -mid + 1), mid - 1)
                points.append(CGPoint(x: rect.minX + x, y: rect.minY + mid + dy))
            }
            var path = Path()
            path.addLines(points)
            return path
        }
    }

    private var color: Color {
        Color(nsColor: level < 0.5 ? .systemGreen : level < 0.8 ? .systemOrange : .systemRed)
    }

    var body: some View {
        // 30 fps (IDENTITY.md): looks the same as 60 here, for about half the cost while open.
        TimelineView(.animation(minimumInterval: 1 / 30, paused: reduceMotion || !onScreen)) { timeline in
            let speed = 2 + 16 * level
            let ph = reduceMotion ? 0 : phase.advance(to: timeline.date.timeIntervalSinceReferenceDate, speed: speed)
            Line(level: level, phase: ph, still: reduceMotion)
                .stroke(color, style: StrokeStyle(lineWidth: 2, lineCap: .round, lineJoin: .round))
        }
        .frame(height: 24)
        .frame(maxWidth: .infinity)
        .accessibilityHidden(true)
    }
}

/// `visualizer`: four bars that bounce while active and rest low otherwise.
/// Decoration only, not an audio level, so hidden from accessibility.
private struct VisualizerView: View {
    let active: Bool

    var body: some View {
        VisualizerBars(active: active, count: 4, spacing: 2)
    }
}

/// Bars that bounce while active. Bar `i` moves like bar `i % 4` of the four
/// bars, shifted in phase, so a long row keeps the same motion.
struct VisualizerBars: View {
    let active: Bool
    let count: Int
    let spacing: CGFloat
    var first = 0
    @Environment(\.accessibilityReduceMotion) private var systemReduceMotion
    @Environment(\.onScreen) private var onScreen
    @AppStorage(Motion.reduceKey) private var appReduceMotion = false
    private var reduceMotion: Bool { systemReduceMotion || appReduceMotion }

    var body: some View {
        Bars(animating: active && !reduceMotion && onScreen, count: count, spacing: spacing, first: first)
            .frame(width: CGFloat(count) * Bars.width + CGFloat(max(count - 1, 0)) * spacing, height: Bars.tall)
            .accessibilityHidden(true)
    }
}

/// The bars as layers that Core Animation moves in the render server: the
/// app does no work per frame while music plays (a SwiftUI timeline cost
/// about 6 % CPU, all day long).
private struct Bars: NSViewRepresentable {
    let animating: Bool
    let count: Int
    let spacing: CGFloat
    let first: Int

    static let width: CGFloat = 3
    static let rest: CGFloat = 4
    static let tall: CGFloat = 14
    /// One loop of the motion, in seconds. The speeds are rounded to whole
    /// turns per loop, so it starts again without a jump.
    static let period = 20.0

    func makeNSView(context: Context) -> NSView {
        let view = NSView()
        view.wantsLayer = true
        for _ in 0 ..< count {
            let bar = CALayer()
            bar.backgroundColor = NSColor(Color.bone).cgColor
            bar.cornerRadius = Self.width / 2
            view.layer?.addSublayer(bar)
        }
        return view
    }

    func updateNSView(_ view: NSView, context: Context) {
        for (n, bar) in (view.layer?.sublayers ?? []).enumerated() {
            CATransaction.begin()
            CATransaction.setDisableActions(true)
            bar.frame = CGRect(x: CGFloat(n) * (Self.width + spacing), y: (Self.tall - Self.rest) / 2,
                               width: Self.width, height: Self.rest)
            CATransaction.commit()
            let moving = bar.animation(forKey: "bounce") != nil
            if animating, !moving {
                // Rises from rest over 0.2 s, then bounces.
                let bounce = Self.bounce(first + n)
                let rise = CABasicAnimation(keyPath: "bounds.size.height")
                rise.fromValue = bar.presentation()?.bounds.height ?? Self.rest
                rise.toValue = bounce.values?.first
                rise.duration = 0.2
                rise.timingFunction = CAMediaTimingFunction(name: .easeOut)
                bar.add(rise, forKey: "settle")
                bounce.beginTime = bar.convertTime(CACurrentMediaTime(), from: nil) + 0.2
                bar.add(bounce, forKey: "bounce")
            } else if !animating, moving {
                // Settles at rest from where it is, like the old 0.2 s ease out.
                let from = bar.presentation()?.bounds.height ?? Self.rest
                bar.removeAnimation(forKey: "bounce")
                let settle = CABasicAnimation(keyPath: "bounds.size.height")
                settle.fromValue = from
                settle.toValue = Self.rest
                settle.duration = 0.2
                settle.timingFunction = CAMediaTimingFunction(name: .easeOut)
                bar.add(settle, forKey: "settle")
            }
        }
    }

    /// Two sines per bar at unrelated speeds, so the bars do not move in step,
    /// sampled 30 times a second over one loop.
    static func bounce(_ i: Int) -> CAKeyframeAnimation {
        let k = Double(i % 4), shift = Double(i / 4) * 2.3
        let turn = 2 * Double.pi / period
        let a = ((5 + k * 1.7) / turn).rounded() * turn
        let b = ((3.1 + k * 0.9) / turn).rounded() * turn
        let samples = Int(period * 30)
        let values = (0 ... samples).map { j -> CGFloat in
            let t = Double(j) / 30
            let wave = (sin(t * a + shift) + sin(t * b + k + shift)) / 4 + 0.5
            return rest + (tall - rest) * wave
        }
        let anim = CAKeyframeAnimation(keyPath: "bounds.size.height")
        anim.values = values
        anim.duration = period
        anim.repeatCount = .infinity
        anim.isRemovedOnCompletion = false
        return anim
    }
}
