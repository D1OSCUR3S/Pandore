import AppKit
import Observation
import PandoreShellCore
import SwiftTerm
import SwiftUI

/// The terminal views, one per addon and `terminal` node. A view outlives
/// the trees that show it: output keeps arriving while the panel is closed
/// or another module is shown, and the screen is there when it comes back.
@MainActor
final class Terminals {
    static let shared = Terminals()

    private var entries: [String: Entry] = [:]

    private static func key(_ addon: String, _ node: String) -> String { "\(addon)\n\(node)" }

    /// The view for this node, made on first use.
    func entry(addon: String, node: String) -> Entry {
        let key = Self.key(addon, node)
        if let e = entries[key] { return e }
        let e = Entry(node: node)
        entries[key] = e
        return e
    }

    func feed(addon: String, node: String, data: String) {
        let e = entry(addon: addon, node: node)
        e.view.feed(text: data)
        e.queueFit()
    }

    func close(addon: String, node: String) {
        entries[Self.key(addon, node)] = nil
    }

    /// Drops the views of addons that no longer run: a new instance starts a
    /// new shell on a blank screen.
    func keep(running ids: Set<String>) {
        entries = entries.filter { key, _ in ids.contains(String(key.prefix { $0 != "\n" })) }
    }

    /// One SwiftTerm view, where its keys and size go, and the height it
    /// asks for.
    @MainActor
    @Observable
    final class Entry: TerminalViewDelegate {
        /// The terminal's real height: the program always gets this many
        /// rows. The panel shows only the top rows in use (`height`).
        static let maxHeight: CGFloat = 320
        private static let fontSize: CGFloat = 12
        private static let systemFont = NSFont.monospacedSystemFont(ofSize: fontSize, weight: .regular)

        @ObservationIgnored let view: TerminalView
        @ObservationIgnored private let node: String
        /// Set by the node each time it is drawn: the current addon sender.
        @ObservationIgnored var send: ((WidgetEvent) -> Void)?
        /// The last size SwiftTerm reported, as `<columns>x<rows>`.
        @ObservationIgnored private var size: String?
        /// The font family the addon asked for, as last applied.
        @ObservationIgnored private var fontName: String?
        /// Height of one row, as SwiftTerm computes it for the font (ascent,
        /// descent and leading, rounded up).
        @ObservationIgnored private var rowHeight = Entry.rowHeight(of: Entry.systemFont)

        private static func rowHeight(of font: NSFont) -> CGFloat {
            ceil(CTFontGetAscent(font) + CTFontGetDescent(font) + CTFontGetLeading(font))
        }
        @ObservationIgnored private var fitQueued = false
        /// How much of the terminal the node shows, from the top: the rows in
        /// use, at least a few. Starts at the fewest.
        private(set) var height = CGFloat(TerminalRows.minRows) * Entry.rowHeight(of: Entry.systemFont)

        init(node: String) {
            self.node = node
            // Narrower than any panel, so the first layout always changes the
            // size and reports it: the addon starts the shell on that report.
            view = TerminalView(frame: CGRect(x: 0, y: 0, width: 40, height: Self.maxHeight), font: Self.systemFont)
            view.nativeBackgroundColor = .black
            view.nativeForegroundColor = NSColor(Color.bone)
            view.terminalDelegate = self
        }

        func send(source: TerminalView, data: ArraySlice<UInt8>) {
            send?(WidgetEvent(node: node, kind: .input, value: String(decoding: data, as: UTF8.self)))
        }

        func sizeChanged(source: TerminalView, newCols: Int, newRows: Int) {
            size = "\(newCols)x\(newRows)"
            send?(WidgetEvent(node: node, kind: .resize, value: size))
            queueFit()
        }

        func rangeChanged(source: TerminalView, startY: Int, endY: Int) { queueFit() }

        /// Draws with this font family (a full or PostScript name works too),
        /// or the system's monospaced font when nil or not installed, as a
        /// Nerd Font is needed for the icons of some prompts.
        func use(fontNamed name: String?) {
            guard name != fontName else { return }
            fontName = name
            let font = name.flatMap {
                NSFont(name: $0, size: Self.fontSize)
                    ?? NSFontManager.shared.font(withFamily: $0, traits: [], weight: 5, size: Self.fontSize)
            } ?? Self.systemFont
            view.font = font
            rowHeight = Self.rowHeight(of: font)
            queueFit()
        }

        /// A tab shortcut typed in this terminal, for the addon: `new`,
        /// `close`, `previous` or `next`.
        func shortcut(_ action: String) {
            send?(WidgetEvent(node: node, kind: .shortcut, value: action))
        }

        /// The size again, for a node drawn anew (a new sender). Before the
        /// first layout there is none; the layout reports it.
        func announceSize() {
            if let size { send?(WidgetEvent(node: node, kind: .resize, value: size)) }
        }

        /// Fits the height to the content shortly after new output: SwiftTerm
        /// may parse it off the main thread, and a delegate call may hold its
        /// lock, so the snapshot waits. Several outputs share one fit.
        func queueFit() {
            guard !fitQueued else { return }
            fitQueued = true
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.03) { [weak self] in
                guard let self else { return }
                fitQueued = false
                fit()
            }
        }

        private func fit() {
            let state = view.terminalStateSnapshot()
            let lastText = state.visibleRows.last { !$0.text.trimmingCharacters(in: .whitespaces).isEmpty }?.row ?? 0
            let rows = TerminalRows.needed(rows: state.dimensions.rows,
                                           thumb: Double(view.scrollThumbsize),
                                           lastUsedRow: max(state.cursor.row, lastText),
                                           maxRows: Int(Self.maxHeight / rowHeight))
            let wanted = min(CGFloat(rows) * rowHeight, Self.maxHeight)
            if abs(wanted - height) > 0.5 { height = wanted }
        }

        // A program asking to set the clipboard (OSC 52) is refused: only the
        // user copies, with the selection.
        func clipboardCopy(source: TerminalView, content: Data) {}
        func setTerminalTitle(source: TerminalView, title: String) {}
        func hostCurrentDirectoryUpdate(source: TerminalView, directory: String?) {}
        func scrolled(source: TerminalView, position: Double) {}
    }
}

/// `terminal`: the addon's SwiftTerm view, always `Entry.maxHeight` tall for
/// the program, shown cut to the rows in use: the panel opens small and grows
/// only when there is more to show. It takes the keyboard when shown.
struct TerminalNode: View {
    let addon: String
    let node: String
    let font: String?
    let send: (WidgetEvent) -> Void

    var body: some View {
        let entry = Terminals.shared.entry(addon: addon, node: node)
        // One host per node: switching tabs must show (and type into) the
        // other terminal's view, not update the one already there.
        TerminalHost(entry: entry, font: font, send: send)
            .id("\(addon)\n\(node)")
            .frame(height: entry.height)
    }
}

private struct TerminalHost: NSViewRepresentable {
    let entry: Terminals.Entry
    let font: String?
    let send: (WidgetEvent) -> Void

    func makeNSView(context: Context) -> TopClip {
        entry.send = send
        entry.use(fontNamed: font)
        entry.announceSize()
        let view = entry.view
        DispatchQueue.main.async { view.window?.makeFirstResponder(view) }
        return TopClip(child: view, childHeight: Terminals.Entry.maxHeight) { [entry] in entry.shortcut($0) }
    }

    func updateNSView(_ view: TopClip, context: Context) {
        entry.send = send
        entry.use(fontNamed: font)
    }
}

/// Holds a terminal of a fixed height at its top and shows only what fits.
/// It also gives the terminal Command-C, Command-V, Command-A and Command-K,
/// and turns Command-T, Command-W, Command-Shift-[ and Command-Shift-] into
/// `shortcut` events for the addon's tabs: Pandore runs without a menu bar,
/// where these shortcuts would otherwise come from, and AppKit offers a
/// shortcut to this view before the terminal inside it.
final class TopClip: NSView {
    private let child: TerminalView
    private let childHeight: CGFloat
    private let onShortcut: (String) -> Void

    init(child: TerminalView, childHeight: CGFloat, onShortcut: @escaping (String) -> Void) {
        self.child = child
        self.childHeight = childHeight
        self.onShortcut = onShortcut
        super.init(frame: .zero)
        clipsToBounds = true
        addSubview(child)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    override var isFlipped: Bool { true }

    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        let flags = event.modifierFlags.intersection(.deviceIndependentFlagsMask)
        guard event.type == .keyDown, window?.firstResponder === child,
              flags == .command || flags == [.command, .shift]
        else { return super.performKeyEquivalent(with: event) }
        // Shift stays in these characters: Command-Shift-[ reads `{`.
        switch (flags.contains(.shift), event.charactersIgnoringModifiers) {
        case (false, "c"): child.copy(self)
        case (false, "v"): child.paste(self)
        case (false, "a"): child.selectAll(self)
        // Clear, as in Terminal: the history goes, and Control-L has the
        // program redraw its screen from the top.
        case (false, "k"):
            child.clearScrollback()
            child.send(txt: "\u{0C}")
        case (false, "t"): onShortcut("new")
        case (false, "w"): onShortcut("close")
        case (true, "{"), (true, "["): onShortcut("previous")
        case (true, "}"), (true, "]"): onShortcut("next")
        default: return super.performKeyEquivalent(with: event)
        }
        return true
    }

    override func layout() {
        super.layout()
        // Before SwiftUI gives a width the bounds are empty: a 0-wide terminal
        // would wrap the prompt one character a line and fill its rows.
        guard bounds.width > 0 else { return }
        let frame = CGRect(x: 0, y: 0, width: bounds.width, height: childHeight)
        if child.frame != frame { child.frame = frame }
    }
}
