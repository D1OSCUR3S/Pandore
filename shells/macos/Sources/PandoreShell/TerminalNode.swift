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
        private static let font = NSFont.monospacedSystemFont(ofSize: 12, weight: .regular)

        @ObservationIgnored let view: TerminalView
        @ObservationIgnored private let node: String
        /// Set by the node each time it is drawn: the current addon sender.
        @ObservationIgnored var send: ((WidgetEvent) -> Void)?
        /// The last size SwiftTerm reported, as `<columns>x<rows>`.
        @ObservationIgnored private var size: String?
        /// Height of one row, as SwiftTerm computes it for the font (ascent,
        /// descent and leading, rounded up).
        private static let rowHeight = ceil(CTFontGetAscent(font) + CTFontGetDescent(font) + CTFontGetLeading(font))
        @ObservationIgnored private var fitQueued = false
        /// How much of the terminal the node shows, from the top: the rows in
        /// use, at least a few. Starts at the fewest.
        private(set) var height = CGFloat(TerminalRows.minRows) * Entry.rowHeight

        init(node: String) {
            self.node = node
            view = TerminalView(frame: CGRect(x: 0, y: 0, width: 520, height: Self.maxHeight), font: Self.font)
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
                                           maxRows: Int(Self.maxHeight / Self.rowHeight))
            let wanted = min(CGFloat(rows) * Self.rowHeight, Self.maxHeight)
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
    let send: (WidgetEvent) -> Void

    var body: some View {
        let entry = Terminals.shared.entry(addon: addon, node: node)
        // One host per node: switching tabs must show (and type into) the
        // other terminal's view, not update the one already there.
        TerminalHost(entry: entry, send: send)
            .id("\(addon)\n\(node)")
            .frame(height: entry.height)
    }
}

private struct TerminalHost: NSViewRepresentable {
    let entry: Terminals.Entry
    let send: (WidgetEvent) -> Void

    func makeNSView(context: Context) -> TopClip {
        entry.send = send
        entry.announceSize()
        let view = entry.view
        DispatchQueue.main.async { view.window?.makeFirstResponder(view) }
        return TopClip(child: view, childHeight: Terminals.Entry.maxHeight)
    }

    func updateNSView(_ view: TopClip, context: Context) {
        entry.send = send
    }
}

/// Holds a terminal of a fixed height at its top and shows only what fits.
/// It also gives the terminal Command-C, Command-V and Command-A: Pandore runs
/// without a menu bar, where these shortcuts would otherwise come from, and
/// AppKit offers a shortcut to this view before the terminal inside it.
final class TopClip: NSView {
    private let child: TerminalView
    private let childHeight: CGFloat

    init(child: TerminalView, childHeight: CGFloat) {
        self.child = child
        self.childHeight = childHeight
        super.init(frame: .zero)
        clipsToBounds = true
        addSubview(child)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    override var isFlipped: Bool { true }

    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        guard event.type == .keyDown, window?.firstResponder === child,
              event.modifierFlags.intersection(.deviceIndependentFlagsMask) == .command
        else { return super.performKeyEquivalent(with: event) }
        switch event.charactersIgnoringModifiers {
        case "c": child.copy(self)
        case "v": child.paste(self)
        case "a": child.selectAll(self)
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
