import AppKit
import Observation
import PandoreShellCore
import SwiftUI

/// What the panel's SwiftUI root needs from the controller.
@MainActor
@Observable
final class PanelLayout {
    var window: CGRect = .zero
    var collapsed: CGRect = .zero
    /// The camera housing (or the notch-like shape), without wings.
    var housing: CGRect = .zero
    var open = OpenLayout(shape: .zero, window: .zero, left: [], right: [], bottom: [])
    var isOpen = false
    /// The content and the circles are shown. Follows `isOpen`, slightly
    /// later on opening and earlier on closing.
    var showsContent = false
    /// Height of what the panel shows, measured by the view.
    @ObservationIgnored var contentHeight: CGFloat = 0 {
        didSet { if abs(contentHeight - oldValue) > 0.5 { onContentHeight?() } }
    }
    @ObservationIgnored var onContentHeight: (() -> Void)?
}

/// Owns the notch panel: geometry, open and closed, and every reason to
/// hide (docs/PORTING.md section 3.6, docs/design/IDENTITY.md). Talks to the rest only through `AppModel`
/// and `send`.
@MainActor
final class NotchController {
    private enum HideReason: Hashable { case noScreen, asleep, sessionInactive, fullScreen }

    private let model: AppModel
    private let send: (ShellInput) -> Void
    private let panel = NotchPanel()
    private let layout = PanelLayout()
    private var state = PanelState()
    private var screen: ScreenInfo?
    private var hidden: Set<HideReason> = []
    private var sampler: Timer?
    private var clickMonitor: Any?
    private var keyMonitor: Any?
    private var observers: [NSObjectProtocol] = []
    private var presentation: NSKeyValueObservation?
    /// The phase the model was last told about, for its open tab rule.
    private var toldExpanded = false

    init(model: AppModel, send: @escaping (ShellInput) -> Void, onSettings: @escaping () -> Void) {
        self.model = model
        self.send = send
        let root = NotchRootView(model: model, layout: layout, send: send,
                                 onTapClosed: { [weak self] in self?.open() },
                                 onSettings: onSettings)
        layout.onContentHeight = { [weak self] in self?.resize() }
        let hosting = NotchHostingView(rootView: root)
        hosting.onEnter = { [weak self] in self?.startSampling() }
        panel.contentView = hosting
        observe()
        relayout()
    }

    /// The camera housing in screen coordinates, where the settings drop leaves from.
    var housing: CGRect? { screen.map { NotchGeometry.collapsed(on: $0) } }

    // MARK: open and close

    func open() {
        guard hidden.isEmpty, screen != nil else { return }
        state.open()
        apply()
    }

    func close() {
        guard state.phase == .expanded else { return }
        state.close()
        apply()
    }

    /// The model changed: the keyboard rule may change with the shown tree,
    /// and the bottom row of circles with the running addons.
    func modelChanged() {
        updateKey()
        guard let screen else { return }
        if openLayout(on: screen) != layout.open { resize() }
        updateWings(on: screen)
    }

    private var reduceMotion: Bool { Motion.reduced }

    /// Opening: a spring with little bounce. Closing is quicker and does not bounce.
    private static let openMotion = Animation.spring(duration: 0.34, bounce: 0.1)
    private static let closeMotion = Animation.easeIn(duration: 0.2)

    /// The closed shape with the wings, or a transient, on either side.
    private func collapsed(on screen: ScreenInfo) -> CGRect {
        if model.transient != nil {
            let w = NotchGeometry.transientWing
            return NotchGeometry.collapsed(on: screen, left: w, right: w)
        }
        return NotchGeometry.collapsed(on: screen, left: NotchGeometry.width(of: model.wings.left),
                                       right: NotchGeometry.width(of: model.wings.right))
    }

    /// Wings appeared, moved or went away: the closed shape follows. The
    /// window grows before the shape and shrinks after it.
    private func updateWings(on screen: ScreenInfo) {
        layout.housing = NotchGeometry.collapsed(on: screen)
        let next = collapsed(on: screen)
        guard next != layout.collapsed else { return }
        // Open or closing: the closed shape is only a target, no window change.
        guard state.phase == .collapsed, !layout.isOpen else {
            layout.collapsed = next
            return
        }
        // One side may grow while the other shrinks: the window covers both.
        let grows = !layout.collapsed.contains(next)
        if reduceMotion {
            layout.collapsed = next
            setFrame(next)
            return
        }
        if grows { setFrame(next.union(layout.collapsed)) }
        afterWindowChange { [weak self] in
            withAnimation(Self.openMotion) { self?.layout.collapsed = next } completion: {
                guard let self, self.state.phase == .collapsed, !self.layout.isOpen else { return }
                self.setFrame(self.layout.collapsed)
            }
        }
    }

    private func openLayout(on screen: ScreenInfo) -> OpenLayout {
        NotchGeometry.open(on: screen, contentHeight: layout.contentHeight,
                           bottomCircles: model.circles(CircleSlot.bottom).count)
    }

    /// The content or the circles changed while open: the shape follows its
    /// content. The window grows before the shape and shrinks after it.
    private func resize() {
        guard let screen else { return }
        let next = openLayout(on: screen)
        guard next != layout.open else { return }
        // Closed: only remember the size, so the next opening goes straight to it.
        guard state.phase == .expanded, layout.isOpen else {
            layout.open = next
            return
        }
        let grows = next.window.height >= layout.window.height
        if grows { setFrame(next.window) }
        let done = { [weak self] in
            guard let self, self.state.phase == .expanded else { return }
            self.setFrame(self.layout.open.window)
        }
        if reduceMotion {
            layout.open = next
            done()
        } else {
            afterWindowChange { [weak self] in
                withAnimation(.easeOut(duration: 0.18)) { self?.layout.open = next } completion: { if !grows { done() } }
            }
        }
    }

    private func apply() {
        guard let screen else { return }
        let open = state.phase == .expanded
        tellModel(open)
        layout.housing = NotchGeometry.collapsed(on: screen)
        layout.collapsed = collapsed(on: screen)
        if open {
            layout.open = openLayout(on: screen)
            setFrame(layout.open.window)
            if reduceMotion {
                layout.isOpen = true
                layout.showsContent = true
            } else {
                afterWindowChange { [weak self] in
                    guard let self, self.state.phase == .expanded else { return }
                    // The shape first, then the content and the circles.
                    withAnimation(Self.openMotion) { self.layout.isOpen = true }
                    withAnimation(.easeOut(duration: 0.2).delay(0.12)) { self.layout.showsContent = true }
                }
            }
            installMonitors()
            startSampling()
        } else {
            removeMonitors()
            let shrink = { [weak self] in
                guard let self, self.state.phase == .collapsed else { return }
                self.setFrame(self.layout.collapsed)
                // After the animation, so giving the keyboard back does not
                // cut it short.
                self.updateKey()
            }
            if reduceMotion || !layout.isOpen {
                layout.isOpen = false
                layout.showsContent = false
                shrink()
            } else {
                // The content leaves first, then the shape shrinks.
                withAnimation(.easeOut(duration: 0.08)) { layout.showsContent = false }
                withAnimation(Self.closeMotion.delay(0.06)) { layout.isOpen = false } completion: { shrink() }
            }
            return
        }
        updateKey()
    }

    /// Runs `f` once the view has drawn the new window size. Animated in the
    /// same pass, the change of window coordinates was animated too, and the
    /// shape slid in from the left while it grew.
    private func afterWindowChange(_ f: @escaping @MainActor () -> Void) {
        panel.contentView?.layoutSubtreeIfNeeded()
        DispatchQueue.main.async { MainActor.assumeIsolated(f) }
    }

    private func setFrame(_ rect: CGRect) {
        layout.window = rect
        panel.setFrame(rect, display: true)
    }

    /// The panel may take the keyboard only while open and showing a text
    /// field (S6).
    private func updateKey() {
        let open = state.phase == .expanded
        // While open, the panel keeps the keyboard it has: giving it back
        // means ordering the window out, which made the content flash when a
        // tree lost its text field (deleting a note).
        panel.allowsKey = open && (model.wantsKeyboard || panel.isKeyWindow)
        if !open, panel.isKeyWindow {
            // Gives the keyboard back to the app that had it.
            panel.orderOut(nil)
            if hidden.isEmpty { panel.orderFrontRegardless() }
        }
    }

    // MARK: pointer

    private func startSampling() {
        guard sampler == nil else { return }
        sampler = Timer.scheduledTimer(withTimeInterval: 0.05, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.sample() }
        }
    }

    /// The shown page has a `keep-open` node. Read when needed: switching
    /// module or opening the list changes it without a core message.
    private var keepsOpen: Bool { model.shownTree?.keepsOpen ?? false }

    private func sample() {
        guard screen != nil else { return }
        state.pinned = keepsOpen
        let p = NSEvent.mouseLocation
        // 1 point of slack at the edges, so the top edge of the screen counts.
        let inside = { (r: CGRect) in r.insetBy(dx: -1, dy: -1).contains(p) }
        let changed = state.sample(inCollapsed: inside(layout.collapsed),
                                   inExpanded: inside(layout.open.window),
                                   isKey: panel.isKeyWindow,
                                   now: ProcessInfo.processInfo.systemUptime)
        if changed {
            apply()
            // Only here: the pointer opened or closed the panel without a
            // click, so the trackpad has not already tapped.
            Haptic.tap(state.phase == .expanded ? Haptic.opened : Haptic.closed)
        }
        if state.idle {
            sampler?.invalidate()
            sampler = nil
        }
    }

    // MARK: monitors

    private func installMonitors() {
        if clickMonitor == nil {
            // Clicks in other apps close the panel, unless the shown page
            // keeps it open. Mouse events need no accessibility permission;
            // no key events are monitored globally.
            clickMonitor = NSEvent.addGlobalMonitorForEvents(matching: [.leftMouseDown, .rightMouseDown]) { [weak self] _ in
                MainActor.assumeIsolated {
                    guard let self, !self.keepsOpen else { return }
                    self.close()
                }
            }
        }
        if keyMonitor == nil {
            keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
                guard event.keyCode == 53 else { return event } // Escape
                MainActor.assumeIsolated { self?.close() }
                return nil
            }
        }
    }

    private func removeMonitors() {
        if let m = clickMonitor { NSEvent.removeMonitor(m) }
        if let m = keyMonitor { NSEvent.removeMonitor(m) }
        clickMonitor = nil
        keyMonitor = nil
    }

    // MARK: screens and system events

    private func relayout() {
        let screens = NSScreen.screens
        let infos = screens.map(Self.info)
        guard let i = NotchGeometry.pickScreen(infos) else {
            screen = nil
            setHidden(.noScreen, true)
            return
        }
        screen = infos[i]
        log.notice("screen \(screens[i].localizedName), notch: \(infos[i].hasNotch), closed frame \(NotchGeometry.collapsed(on: infos[i]))")
        setHidden(.noScreen, false)
        layout.open = openLayout(on: infos[i])
        // Entering a full-screen app changes the screen parameters (the menu
        // bar hides): a page that keeps the panel open stays open.
        if !(keepsOpen && state.phase == .expanded) {
            state.close()
            layout.isOpen = false
            layout.showsContent = false
        }
        apply()
        updateFullScreen()
    }

    private static func info(_ s: NSScreen) -> ScreenInfo {
        ScreenInfo(frame: s.frame, visibleFrame: s.visibleFrame, safeTop: s.safeAreaInsets.top,
                   auxiliaryTopLeft: s.auxiliaryTopLeftArea, auxiliaryTopRight: s.auxiliaryTopRightArea,
                   menuBarThickness: NSStatusBar.system.thickness)
    }

    /// Before the layout, so the tab chosen for opening sets the size.
    private func tellModel(_ open: Bool) {
        guard open != toldExpanded else { return }
        toldExpanded = open
        let now = ProcessInfo.processInfo.systemUptime
        open ? model.panelOpened(now: now) : model.panelClosed(now: now)
    }

    private func setHidden(_ reason: HideReason, _ on: Bool) {
        let was = hidden.isEmpty
        if on { hidden.insert(reason) } else { hidden.remove(reason) }
        if !hidden.isEmpty {
            state.close()
            tellModel(false)
            layout.isOpen = false
            layout.showsContent = false
            removeMonitors()
            panel.orderOut(nil)
        } else if !was || !panel.isVisible {
            panel.orderFrontRegardless()
        }
        if was != hidden.isEmpty { log.notice("panel \(hidden.isEmpty ? "shown" : "hidden: \(hidden)")") }
    }

    /// On a screen without a notch the shape would cover a full-screen app (S11).
    private func updateFullScreen() {
        let full = NSApp.currentSystemPresentationOptions.contains(.fullScreen)
        setHidden(.fullScreen, full && !(screen?.hasNotch ?? true))
    }

    private func observe() {
        let app = NotificationCenter.default
        let ws = NSWorkspace.shared.notificationCenter
        func on(_ center: NotificationCenter, _ name: Notification.Name, _ f: @escaping @MainActor (NotchController) -> Void) {
            observers.append(center.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { if let self { f(self) } }
            })
        }
        on(app, NSApplication.didChangeScreenParametersNotification) { $0.relayout() }
        // The panel is on every Space: a page that keeps it open stays open
        // across a switch, a full-screen app included.
        on(ws, NSWorkspace.activeSpaceDidChangeNotification) {
            if !$0.keepsOpen { $0.close() }
            $0.updateFullScreen()
        }
        on(ws, NSWorkspace.willSleepNotification) { $0.setHidden(.asleep, true) }
        on(ws, NSWorkspace.screensDidSleepNotification) { $0.setHidden(.asleep, true) }
        on(ws, NSWorkspace.didWakeNotification) { $0.setHidden(.asleep, false); $0.relayout() }
        on(ws, NSWorkspace.screensDidWakeNotification) { $0.setHidden(.asleep, false); $0.relayout() }
        on(ws, NSWorkspace.sessionDidResignActiveNotification) { $0.setHidden(.sessionInactive, true) }
        on(ws, NSWorkspace.sessionDidBecomeActiveNotification) { $0.setHidden(.sessionInactive, false); $0.relayout() }
        presentation = NSApp.observe(\.currentSystemPresentationOptions) { [weak self] _, _ in
            DispatchQueue.main.async { MainActor.assumeIsolated { self?.updateFullScreen() } }
        }
    }
}
