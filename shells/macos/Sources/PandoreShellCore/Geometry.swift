import CoreGraphics

/// What the shell reads from one `NSScreen`, in global screen coordinates
/// (origin bottom left). A plain value so the rules are testable.
public struct ScreenInfo: Equatable, Sendable {
    public let frame: CGRect
    public let visibleFrame: CGRect
    /// `safeAreaInsets.top`: non-zero where the camera housing covers the top.
    public let safeTop: CGFloat
    public let auxiliaryTopLeft: CGRect?
    public let auxiliaryTopRight: CGRect?
    /// `NSStatusBar.system.thickness`, for screens without a notch.
    public let menuBarThickness: CGFloat

    public init(frame: CGRect, visibleFrame: CGRect, safeTop: CGFloat,
                auxiliaryTopLeft: CGRect?, auxiliaryTopRight: CGRect?, menuBarThickness: CGFloat) {
        self.frame = frame
        self.visibleFrame = visibleFrame
        self.safeTop = safeTop
        self.auxiliaryTopLeft = auxiliaryTopLeft
        self.auxiliaryTopRight = auxiliaryTopRight
        self.menuBarThickness = menuBarThickness
    }

    public var hasNotch: Bool {
        safeTop > 0 && auxiliaryTopLeft != nil && auxiliaryTopRight != nil
    }
}

/// Where the panel goes (docs/design/IDENTITY.md section 3).
public enum NotchGeometry {
    public static let fallbackWidth: CGFloat = 180
    public static let maxExpandedWidth: CGFloat = 560
    public static let maxExpandedHeight: CGFloat = 400
    public static let margin: CGFloat = 16

    /// The first screen with a notch, otherwise the first screen (the one
    /// with the menu bar). Nil when there is no screen.
    public static func pickScreen(_ screens: [ScreenInfo]) -> Int? {
        screens.firstIndex(where: \.hasNotch) ?? (screens.isEmpty ? nil : 0)
    }

    /// Width added on each side of the closed shape when it shows a header.
    /// shortcut: fixed width, long header items are cut; measure the header
    /// if addons need wider wings.
    public static let wing: CGFloat = 72
    /// A narrower wing for a header of images and visualizers only (artwork
    /// and bars), so they sit next to the camera housing.
    public static let compactWing: CGFloat = 36
    /// A transient (`ui.transient`) shows a symbol and a percentage on one
    /// side: it needs more room than a module header.
    public static let transientWing: CGFloat = 88

    /// The wing for a header: none without one, compact without text.
    public static func wing(for header: (leading: [Node], trailing: [Node])?, transient: Bool = false) -> CGFloat {
        guard let header else { return 0 }
        let compact = (header.leading + header.trailing).allSatisfy {
            switch $0 {
            case .image, .visualizer: true
            default: false
            }
        }
        return compact ? compactWing : transient ? transientWing : wing
    }

    /// Bottom corner radius of the closed and of the open shape.
    public static let collapsedRadius: CGFloat = 10
    public static let openRadius: CGFloat = 28

    /// The closed shape: the notch itself, or a notch-like shape at the top
    /// centre of a screen without one, widened by `wing` on each side.
    public static func collapsed(on s: ScreenInfo, wing: CGFloat = 0) -> CGRect {
        let base: CGRect
        if s.hasNotch, let l = s.auxiliaryTopLeft, let r = s.auxiliaryTopRight, r.minX > l.maxX {
            base = CGRect(x: l.maxX, y: s.frame.maxY - s.safeTop, width: r.minX - l.maxX, height: s.safeTop)
        } else {
            let height = max(s.menuBarThickness, s.frame.maxY - s.visibleFrame.maxY)
            base = CGRect(x: s.frame.midX - fallbackWidth / 2, y: s.frame.maxY - height,
                          width: fallbackWidth, height: height)
        }
        return base.insetBy(dx: -wing, dy: 0)
    }

    /// Circles around the open panel: diameter and gap.
    public static let circle: CGFloat = 44
    public static let gap: CGFloat = 12
    /// Space under the content inside the panel.
    public static let bottomPadding: CGFloat = 14

    /// The open panel: the shape grows down from the closed shape to fit its
    /// content (up to a maximum, then the content scrolls), with a column of
    /// three circles on each side, from the top of the screen, and, when
    /// `bottomCircles` > 0, a row under it. Kept inside the screen.
    public static func open(on s: ScreenInfo, contentHeight: CGFloat, bottomCircles: Int) -> OpenLayout {
        let closed = collapsed(on: s)
        let side = circle + gap
        let width = min(maxExpandedWidth, s.frame.width - 2 * (margin + side))
        // The side columns sit beside the shape and start one gap under the
        // top of the screen, over the menu bar. The shape is at least tall
        // enough to leave as much room under the last circle as above the first.
        let minimum = 3 * circle + 4 * gap
        let limit = min(maxExpandedHeight, closed.height + s.visibleFrame.height / 2)
        let height = min(limit, max(minimum, closed.height + contentHeight + bottomPadding))
        var x = closed.midX - width / 2
        x = min(max(x, s.frame.minX + margin + side), s.frame.maxX - margin - side - width)
        let shape = CGRect(x: x, y: s.frame.maxY - height, width: width, height: height)
        let rowHeight = bottomCircles > 0 ? gap + circle : 0
        let window = CGRect(x: shape.minX - side, y: shape.minY - rowHeight,
                            width: shape.width + 2 * side, height: height + rowHeight)
        // Centres in window coordinates, origin top left.
        let leftX = circle / 2
        let rightX = window.width - circle / 2
        let ys = (0..<3).map { gap + circle / 2 + CGFloat($0) * (circle + gap) }
        let mid = shape.midX - window.minX
        let row = (0..<bottomCircles).map { i in
            CGPoint(x: mid + (CGFloat(i) - CGFloat(bottomCircles - 1) / 2) * side, y: height + gap + circle / 2)
        }
        return OpenLayout(shape: shape, window: window,
                          left: ys.map { CGPoint(x: leftX, y: $0) },
                          right: ys.map { CGPoint(x: rightX, y: $0) },
                          bottom: row)
    }
}

/// Frames of the open panel. `shape` and `window` are in screen coordinates;
/// circle centres are in window coordinates with the origin at the top left.
public struct OpenLayout: Equatable, Sendable {
    public let shape: CGRect
    public let window: CGRect
    public let left: [CGPoint]
    public let right: [CGPoint]
    public let bottom: [CGPoint]

    public init(shape: CGRect, window: CGRect, left: [CGPoint], right: [CGPoint], bottom: [CGPoint]) {
        self.shape = shape
        self.window = window
        self.left = left
        self.right = right
        self.bottom = bottom
    }
}

/// Open and closed, from pointer samples and clicks (S7). The pointer
/// position is the truth; tracking areas only start the sampling.
public struct PanelState: Equatable, Sendable {
    public enum Phase: Equatable, Sendable { case collapsed, expanded }

    public static let openDelay = 0.1
    public static let closeDelay = 0.3

    public private(set) var phase: Phase = .collapsed
    private var hoverSince: Double?
    private var outsideSince: Double?

    public init() {}

    /// One pointer sample. `isKey`: the panel has the keyboard, so leaving it
    /// with the pointer does not close it. Returns true when the phase changed.
    @discardableResult
    public mutating func sample(inCollapsed: Bool, inExpanded: Bool, isKey: Bool, now: Double) -> Bool {
        switch phase {
        case .collapsed:
            guard inCollapsed else {
                hoverSince = nil
                return false
            }
            let since = hoverSince ?? now
            hoverSince = since
            if now - since >= Self.openDelay {
                open()
                return true
            }
            return false
        case .expanded:
            if inExpanded || isKey {
                outsideSince = nil
                return false
            }
            let since = outsideSince ?? now
            outsideSince = since
            if now - since >= Self.closeDelay {
                close()
                return true
            }
            return false
        }
    }

    /// Whether sampling can stop: closed and the pointer is away.
    public var idle: Bool { phase == .collapsed && hoverSince == nil }

    public mutating func open() {
        phase = .expanded
        hoverSince = nil
        outsideSince = nil
    }

    public mutating func close() {
        phase = .collapsed
        hoverSince = nil
        outsideSince = nil
    }
}

/// How many rows the `terminal` node shows: as few as its content needs, at
/// least `minRows`, at most `maxRows`, so the panel opens small and grows.
public enum TerminalRows {
    public static let minRows = 6

    /// `thumb` is the scroller's share of the content (rows / all lines), 0
    /// on the alternate screen, where a full-screen program wants every row.
    /// `lastUsedRow` is the last visible row with text, or the cursor's.
    public static func needed(rows: Int, thumb: Double, lastUsedRow: Int, maxRows: Int) -> Int {
        let want: Int
        if thumb <= 0 {
            want = maxRows
        } else {
            let lines = Int((Double(rows) / thumb).rounded())
            want = lines > rows ? lines : lastUsedRow + 1
        }
        return min(max(want, minRows), max(maxRows, minRows))
    }
}
