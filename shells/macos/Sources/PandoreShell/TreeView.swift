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
        case let .scroll(child):
            ScrollView(.vertical) { NodeView(node: child, cx: cx).frame(maxWidth: .infinity, alignment: .leading) }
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
        case let .terminal(id):
            TerminalNode(addon: cx.addonID, node: id, send: cx.send)
        case let .image(path, data, size):
            ImageNode(path: path, data: data, size: size.map { CGFloat($0) }, cx: cx)
        case let .visualizer(active):
            VisualizerView(active: active)
        case let .wave(level):
            WaveView(level: min(max(level, 0), 1))
        case let .meter(value):
            ProgressView(value: min(max(value, 0), 1))
                .accessibilityLabel(Text(verbatim: cx.addonName))
                .accessibilityValue(Text(verbatim: L.text("shell.meter.value", [("percent", "\(Int((value * 100).rounded()))")])))
        case let .icon(name):
            Image(systemName: IconButton.symbols[name] ?? "questionmark")
                .font(.system(size: 13, weight: .semibold))
                .accessibilityHidden(true)
        case .spacer:
            Spacer(minLength: 0).accessibilityHidden(true)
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

    static func load(path: String?, data: String?, package: String) -> NSImage? {
        if let path { return NSImage(contentsOf: URL(fileURLWithPath: package).appendingPathComponent(path)) }
        return data.flatMap { Data(base64Encoded: $0) }.flatMap(NSImage.init(data:))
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
        case let .scroll(child): return sized(child)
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
}

/// A `text` with `marquee`: one line; when too long it waits, scrolls left
/// until a second copy takes its place, and starts again. Edges fade while
/// it scrolls. Still with Reduce Motion, cut with an ellipsis instead.
private struct MarqueeText: View {
    let text: String
    let font: Font
    let color: Color
    @State private var natural: CGFloat = 0
    @Environment(\.accessibilityReduceMotion) private var systemReduceMotion
    @AppStorage(Motion.reduceKey) private var appReduceMotion = false
    private var reduceMotion: Bool { systemReduceMotion || appReduceMotion }

    private static let gap: CGFloat = 36
    private static let speed: CGFloat = 30 // points per second
    private static let wait = 2.0 // seconds still before each pass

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
                        TimelineView(.animation) { tl in
                            let cycle = natural + Self.gap
                            let period = Double(cycle / Self.speed) + Self.wait
                            let phase = tl.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: period)
                            HStack(spacing: Self.gap) { measured; line.accessibilityHidden(true) }
                                .offset(x: -CGFloat(max(0, phase - Self.wait)) * Self.speed)
                        }
                        .frame(width: g.size.width, alignment: .leading)
                        .clipped()
                        .mask(LinearGradient(stops: [.init(color: .clear, location: 0), .init(color: .black, location: 0.06),
                                                     .init(color: .black, location: 0.94), .init(color: .clear, location: 1)],
                                             startPoint: .leading, endPoint: .trailing))
                    } else {
                        ZStack(alignment: .leading) {
                            measured.opacity(0).accessibilityHidden(true)
                            line.truncationMode(.tail).frame(width: g.size.width, alignment: .leading)
                        }
                    }
                }
            }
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
                          "brightness": "sun.max.fill"]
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

private struct PressScale: ButtonStyle {
    var scale: CGFloat = 0.88

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? scale : 1)
            .animation(.easeOut(duration: 0.1), value: configuration.isPressed)
    }
}

/// `wave`: a sine line whose height and speed grow with the level. Above
/// 0.35 it gets chaotic: a beating second sine and jagged noise spikes that
/// flicker, both growing with the square of the level. Green under 0.5,
/// orange under 0.8, red above. Decoration: the addon shows the value as text.
private struct WaveView: View {
    let level: Double
    @Environment(\.accessibilityReduceMotion) private var systemReduceMotion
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
    private static func hash(_ a: Double, _ b: Double) -> Double {
        let s = sin(a * 12.9898 + b * 78.233) * 43758.5453
        return (s - floor(s)) * 2 - 1
    }

    private var color: Color {
        Color(nsColor: level < 0.5 ? .systemGreen : level < 0.8 ? .systemOrange : .systemRed)
    }

    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 60, paused: reduceMotion)) { timeline in
            let t = timeline.date.timeIntervalSinceReferenceDate
            Canvas { cx, size in
                let mid = size.height / 2
                let amp = (1 + 0.42 * size.height * pow(level, 1.5)) * (reduceMotion ? 0 : 1)
                let speed = 2 + 16 * level
                let ph = reduceMotion ? 0 : phase.advance(to: t, speed: speed)
                let chaos = pow(max(0, (level - 0.35) / 0.65), 2)
                // Noise: a random height every 5 points, joined by straight
                // lines (spikes), each height drifting to a new one over time.
                let tf = ph * 2.5, ti = floor(tf), tw = tf - ti
                func noise(_ k: Double) -> Double {
                    Self.hash(k, ti) * (1 - tw) + Self.hash(k, ti + 1) * tw
                }
                var path = Path()
                for x in stride(from: 0.0, through: size.width, by: 1) {
                    let u = x / size.width * 2 * .pi
                    let k = floor(x / 5), kw = x / 5 - k
                    let spikes = noise(k) * (1 - kw) + noise(k + 1) * kw
                    let y = sin(u * 3 - ph)
                        + chaos * 0.6 * sin(u * 11 + ph * 1.7) * sin(u * 2.3 - ph * 0.6)
                        + chaos * 1.8 * spikes
                    // Kept inside the frame so spikes do not cross the next row.
                    let dy = min(max(amp * y / (1.5 + 0.6 * chaos), -mid + 1), mid - 1)
                    let p = CGPoint(x: x, y: mid + dy)
                    if x == 0 { path.move(to: p) } else { path.addLine(to: p) }
                }
                cx.stroke(path, with: .color(color), style: StrokeStyle(lineWidth: 2, lineCap: .round, lineJoin: .round))
            }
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
    @AppStorage(Motion.reduceKey) private var appReduceMotion = false
    private var reduceMotion: Bool { systemReduceMotion || appReduceMotion }

    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 30, paused: !active || reduceMotion)) { timeline in
            let t = timeline.date.timeIntervalSinceReferenceDate
            HStack(alignment: .center, spacing: spacing) {
                ForEach(first ..< first + count, id: \.self) { i in
                    let k = Double(i % 4), shift = Double(i / 4) * 2.3
                    // Two sines per bar at unrelated speeds, so the bars do not move in step.
                    let wave = (sin(t * (5 + k * 1.7) + shift) + sin(t * (3.1 + k * 0.9) + k + shift)) / 4 + 0.5
                    Capsule().frame(width: 3, height: active && !reduceMotion ? 4 + 10 * wave : 4)
                }
            }
            .frame(height: 14)
        }
        .animation(.easeOut(duration: 0.2), value: active)
        .accessibilityHidden(true)
    }
}
