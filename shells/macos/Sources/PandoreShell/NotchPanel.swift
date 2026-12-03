import AppKit
import SwiftUI

/// The notch window: borderless, non-activating, above menu bar items, on
/// every Space, skipped by window cycling (docs/PORTING.md section 3.6).
final class NotchPanel: NSPanel {
    /// Set by the controller: open and showing something that takes the
    /// keyboard (S6). Borderless windows cannot become key unless this says so.
    var allowsKey = false

    init() {
        super.init(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel],
                   backing: .buffered, defer: false)
        level = .statusBar
        // No .stationary: the Step 2 trackpad swipe residue may come from it.
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
        isOpaque = false
        backgroundColor = .clear
        hasShadow = false
        hidesOnDeactivate = false
        isMovable = false
        appearance = NSAppearance(named: .darkAqua)
        setAccessibilityLabel(L.text("shell.panel.label"))
    }

    /// Ordering in puts the window back in the current Space, so it rejoins
    /// the overlay Space each time (DECISIONS.md, 2026-12-03 exception).
    override func orderFrontRegardless() {
        super.orderFrontRegardless()
        OverlaySpace.shared?.adopt(self)
    }

    override var canBecomeKey: Bool { allowsKey }
    override var canBecomeMain: Bool { false }
}

/// Takes the first click, so a button works on a panel that is not key, and
/// reports the pointer entering so the controller starts sampling.
final class NotchHostingView<Content: View>: NSHostingView<Content> {
    var onEnter: (() -> Void)?

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        trackingAreas.filter { $0.owner === self }.forEach(removeTrackingArea)
        addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseEnteredAndExited, .activeAlways, .inVisibleRect],
                                       owner: self))
    }

    override func mouseEntered(with event: NSEvent) { onEnter?() }
}
