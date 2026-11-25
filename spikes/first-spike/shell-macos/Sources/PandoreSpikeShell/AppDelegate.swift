import AppKit
import SwiftUI

/// Borderless panel that never becomes key or main, so it never takes focus.
final class NotchPanel: NSPanel {
    override var canBecomeKey: Bool { false }
    override var canBecomeMain: Bool { false }
}

/// Hosting view that takes the first click and reports hover.
final class HoverHostingView<Content: View>: NSHostingView<Content> {
    var onHover: ((Bool) -> Void)?
    private var hoverArea: NSTrackingArea?

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let hoverArea { removeTrackingArea(hoverArea) }
        let area = NSTrackingArea(
            rect: .zero,
            options: [.mouseEnteredAndExited, .activeAlways, .inVisibleRect],
            owner: self,
            userInfo: nil
        )
        addTrackingArea(area)
        hoverArea = area
    }

    override func mouseEntered(with event: NSEvent) {
        super.mouseEntered(with: event)
        onHover?(true)
    }

    override func mouseExited(with event: NSEvent) {
        super.mouseExited(with: event)
        onHover?(false)
    }
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    private let bridge = HostBridge()
    private let state = PanelState()
    private var panel: NotchPanel?
    private var closeTimer: Timer?

    /// Expanded content size below the notch. Spike constants.
    private let expandedWidth: CGFloat = 300
    private let expandedExtraHeight: CGFloat = 100
    /// Shape drawn when the screen has no notch.
    private let fallbackWidth: CGFloat = 180

    func applicationDidFinishLaunching(_ notification: Notification) {
        let packagePath = CommandLine.arguments.dropFirst().first ?? ""
        bridge.start(packagePath: packagePath, locale: Locale.preferredLanguages.first ?? "en")

        let panel = NotchPanel(
            contentRect: .zero,
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = false
        panel.isMovable = false
        // NSPanel hides on deactivation by default; this app is never active.
        panel.hidesOnDeactivate = false
        panel.level = .statusBar
        panel.collectionBehavior = [.canJoinAllSpaces, .stationary, .ignoresCycle, .fullScreenAuxiliary]

        let view = HoverHostingView(rootView: NotchView(bridge: bridge, state: state))
        // Only "entered" is trusted. Closing is decided by the pointer position,
        // see watchPointerUntilItLeaves().
        view.onHover = { [weak self] inside in
            guard inside, let self else { return }
            self.setExpanded(true)
            self.watchPointerUntilItLeaves()
        }
        panel.contentView = view
        self.panel = panel

        place(animate: false)
        panel.orderFrontRegardless()

        NotificationCenter.default.addObserver(
            forName: NSApplication.didChangeScreenParametersNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated {
                print("[spike] screen parameters changed")
                self?.place(animate: false)
            }
        }
    }

    func applicationWillTerminate(_ notification: Notification) {
        bridge.stop()
    }

    /// Tracking areas report false exits and miss real ones while the window is
    /// resized under the pointer (owner's check: open-close loop, stuck open).
    /// So once open, the panel polls the pointer and closes when it is outside
    /// the expanded frame. That frame contains the notch, so closing can never
    /// leave the pointer inside the collapsed shape and start a loop.
    /// shortcut: 0.2 s polling while open; a mouse-moved monitor could replace it.
    private func watchPointerUntilItLeaves() {
        guard closeTimer == nil else { return }
        closeTimer = Timer.scheduledTimer(withTimeInterval: 0.2, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.closeIfPointerLeft() }
        }
    }

    private func closeIfPointerLeft() {
        guard let panel else { return }
        // 1 point of slack: the pointer pinned at the top edge sits on maxY.
        if !panel.frame.insetBy(dx: -1, dy: -1).contains(NSEvent.mouseLocation) {
            closeTimer?.invalidate()
            closeTimer = nil
            setExpanded(false)
        }
    }

    private func setExpanded(_ expanded: Bool) {
        guard state.expanded != expanded else { return }
        state.expanded = expanded
        place(animate: true)
    }

    /// The screen with a notch if there is one, else the main screen, and the
    /// size of the notch (or of the fallback shape) on it.
    private func target() -> (screen: NSScreen, notch: NSSize, hasNotch: Bool)? {
        let notched = NSScreen.screens.first { $0.safeAreaInsets.top > 0 }
        guard let screen = notched ?? NSScreen.main else { return nil }
        if screen.safeAreaInsets.top > 0,
           let left = screen.auxiliaryTopLeftArea,
           let right = screen.auxiliaryTopRightArea {
            let width = screen.frame.width - left.width - right.width
            return (screen, NSSize(width: width, height: screen.safeAreaInsets.top), true)
        }
        let menuBar = screen.frame.maxY - screen.visibleFrame.maxY
        return (screen, NSSize(width: fallbackWidth, height: max(menuBar, 24)), false)
    }

    private func place(animate: Bool) {
        guard let panel, let t = target() else {
            panel?.orderOut(nil)
            print("[spike] no screen, panel hidden")
            return
        }
        state.notchHeight = t.notch.height
        let size = state.expanded
            ? NSSize(width: max(expandedWidth, t.notch.width), height: t.notch.height + expandedExtraHeight)
            : t.notch
        let frame = NSRect(
            x: t.screen.frame.midX - size.width / 2,
            y: t.screen.frame.maxY - size.height,
            width: size.width,
            height: size.height
        )
        panel.setFrame(frame, display: true, animate: animate)
        if !panel.isVisible { panel.orderFrontRegardless() }
        print("[spike] panel frame \(frame) on \(t.screen.localizedName), notch: \(t.hasNotch)")
    }
}
