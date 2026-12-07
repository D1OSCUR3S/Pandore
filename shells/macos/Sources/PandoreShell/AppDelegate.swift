import AppKit
import Security
import os
import PandoreShellCore
import SwiftUI

/// Developer log: the unified log, and standard error so `build.sh run` shows it.
struct ShellLog: Sendable {
    private let logger = Logger(subsystem: "io.github.d1oscur3s.pandore", category: "shell")

    func notice(_ text: String) {
        logger.notice("\(text, privacy: .public)")
        FileHandle.standardError.write(Data("[pandore] \(text)\n".utf8))
    }

    func error(_ text: String) {
        logger.error("\(text, privacy: .public)")
        FileHandle.standardError.write(Data("[pandore] error: \(text)\n".utf8))
    }

    func debug(_ text: String) { logger.debug("\(text, privacy: .public)") }
}

let log = ShellLog()

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    let model = AppModel()
    private lazy var bridge = Bridge { [weak self] message in self?.received(message) }
    private var signalSources: [DispatchSourceSignal] = []
    private var notch: NotchController?
    private var settingsWindow: NSWindow?
    private var confirmationWindow: NSWindow?
    /// The request the confirmation window shows, until it is answered.
    private var pendingConfirmation: UInt64?
    private let ink = InkDrop()
    /// Shell preference, not core state: which module each circle opens.
    private static let slotsKey = "circleSlots"
    /// Shell preference: what the panel shows when it opens.
    private static let openTabKey = "openTab"
    private static let keepLastKey = "openTabKeepLast"

    func applicationDidFinishLaunching(_ notification: Notification) {
        catchSignals()
        installMenu()
        let saved = UserDefaults.standard.stringArray(forKey: Self.slotsKey) ?? []
        model.slots = CircleSlot.allCases.map { $0.rawValue < saved.count && !saved[$0.rawValue].isEmpty ? saved[$0.rawValue] : nil }
        model.openTab = OpenTab(start: OpenTab.start(stored: UserDefaults.standard.string(forKey: Self.openTabKey)),
                                keepLastFor: UserDefaults.standard.double(forKey: Self.keepLastKey))
        notch = NotchController(model: model, send: { [weak self] in self?.send($0) },
                                onSettings: { [weak self] in self?.showSettings() })
        log.notice("started, core: \(bridge.start() ? "running" : "failed")")
        Updater.shared.start()
    }

    private func received(_ message: ShellMessage) {
        // Terminal output is frequent and changes no model state.
        if case let .terminal(id, node, data) = message {
            return Terminals.shared.feed(addon: id, node: node, data: data)
        }
        if case let .terminalClosed(id, node) = message {
            return Terminals.shared.close(addon: id, node: node)
        }
        switch message {
        case let .addons(list):
            log.notice("addons: \(list.map { "\($0.id)=\($0.state.rawValue)" }.joined(separator: " "))")
            Terminals.shared.keep(running: Set(list.filter { $0.state == .running || $0.state == .starting }.map(\.id)))
        case let .tree(id, _): log.debug("tree from \(id)")
        case let .notice(id, m): log.notice("notice \(id ?? "-"): \(m.key)")
        default: break
        }
        model.apply(message)
        notch?.modelChanged()
        if case let .transient(_, _, _, ms) = message, let seq = model.transient?.seq {
            DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(ms)) { [weak self] in
                self?.model.endTransient(seq)
                self?.notch?.modelChanged()
            }
        }
        switch message {
        case let .confirmationRequest(r): showConfirmation(r)
        case let .importRejected(errors): showImportErrors(errors)
        case let .uninstalled(id): deleteSecrets(id: id)
        case let .sourceConfirmation(token, name, _, warning): confirmSource(token: token, name: name, warning: warning)
        case let .storeError(message): showStoreError(message)
        default: break
        }
    }

    /// Adding a source: its name and the warning that nobody reviews its addons.
    private func confirmSource(token: UInt64, name: String, warning: HostMessage) {
        let alert = NSAlert()
        alert.alertStyle = .warning
        alert.messageText = L.text("shell.store.add.title", [("name", name)])
        alert.informativeText = L.text(warning)
        alert.addButton(withTitle: L.text("shell.store.source.add"))
        alert.addButton(withTitle: L.text("shell.common.cancel"))
        NSApp.activate()
        let confirm = alert.runModal() == .alertFirstButtonReturn
        send(.sourceAnswer(token: token, confirm: confirm))
    }

    private func showStoreError(_ message: HostMessage) {
        let alert = NSAlert()
        alert.messageText = L.text("shell.store.error")
        alert.informativeText = L.text(message)
        alert.addButton(withTitle: L.text("shell.common.ok"))
        NSApp.activate()
        alert.runModal()
    }

    /// After the core forgot an imported addon: its keychain items go too.
    /// The folder it was imported from is the user's and is left untouched.
    private func deleteSecrets(id: String) {
        var query = Keychain.query(addon: id, key: "")
        query.removeValue(forKey: kSecAttrAccount as String)
        let status = SecItemDelete(query as CFDictionary)
        if status != errSecSuccess && status != errSecItemNotFound { Keychain.logFailure("delete all", status) }
        log.notice("uninstalled \(id)")
    }

    // MARK: windows

    /// The app is an accessory: it activates only to show its own windows.
    /// Never shown (accessory app), but it carries the keyboard shortcuts
    /// while a Pandore window has focus: Cmd-Q, Cmd-W and text editing.
    private func installMenu() {
        func item(_ key: String, _ action: Selector, _ equivalent: String) -> NSMenuItem {
            NSMenuItem(title: L.text(key), action: action, keyEquivalent: equivalent)
        }
        let app = NSMenu()
        app.addItem(item("shell.menu.close", #selector(NSWindow.performClose(_:)), "w"))
        app.addItem(item("shell.menu.quit", #selector(NSApplication.terminate(_:)), "q"))
        let edit = NSMenu(title: L.text("shell.menu.edit"))
        edit.addItem(item("shell.menu.cut", #selector(NSText.cut(_:)), "x"))
        edit.addItem(item("shell.menu.copy", #selector(NSText.copy(_:)), "c"))
        edit.addItem(item("shell.menu.paste", #selector(NSText.paste(_:)), "v"))
        edit.addItem(item("shell.menu.select-all", #selector(NSText.selectAll(_:)), "a"))
        let main = NSMenu()
        for sub in [app, edit] {
            let holder = NSMenuItem()
            holder.submenu = sub
            main.addItem(holder)
        }
        NSApp.mainMenu = main
    }

    private func present(_ window: NSWindow) {
        NSApp.activate()
        window.makeKeyAndOrderFront(nil)
    }

    private func window(_ title: String, _ view: some View) -> NSWindow {
        // Pure black like the notch, whatever the system appearance.
        let root = view.brandText().buttonStyle(BrandButton()).background(Color.black).preferredColorScheme(.dark)
        let w = NSWindow(contentViewController: NSHostingController(rootView: root))
        w.appearance = NSAppearance(named: .darkAqua)
        w.backgroundColor = .black
        w.title = title
        w.isReleasedWhenClosed = false
        return w
    }

    private func showSettings() {
        if settingsWindow == nil {
            let view = SettingsView(model: model,
                                    send: { [weak self] in self?.send($0) },
                                    setSlot: { [weak self] slot, id in self?.setSlot(slot, id) },
                                    setOpenTab: { [weak self] in self?.setOpenTab($0) },
                                    importAddon: { [weak self] in self?.importAddon() },
                                    quit: { NSApp.terminate(nil) })
            let w = window(L.text("shell.settings.title"), view)
            // Black from edge to edge: only the window buttons show.
            w.styleMask.insert(.fullSizeContentView)
            // Fixed size: the layout is drawn for one size.
            w.styleMask.remove(.resizable)
            w.titlebarAppearsTransparent = true
            w.titleVisibility = .hidden
            w.toolbar = NSToolbar()
            w.toolbarStyle = .unified
            w.delegate = self
            // Opens in the current space, over a full screen app too, not back on the desktop.
            w.collectionBehavior.formUnion([.moveToActiveSpace, .fullScreenAuxiliary])
            // SwiftUI sizes the window only at its first layout, after the
            // centering below: size it now so the first opening is centered too.
            if let v = w.contentView { w.setContentSize(v.fittingSize) }
            settingsWindow = w
        }
        let w = settingsWindow!
        // Centered on the notch's screen at every opening, wherever it was moved
        // before, so the drop has somewhere to fall.
        if !w.isVisible, let n = notch?.housing,
           let screen = NSScreen.screens.first(where: { $0.frame.contains(CGPoint(x: n.midX, y: n.midY)) }) {
            let v = screen.visibleFrame
            w.setFrameOrigin(CGPoint(x: v.midX - w.frame.width / 2, y: v.midY - w.frame.height / 2))
        }
        guard !w.isVisible, Motion.inkDrop, let n = notch?.housing else {
            return present(w)
        }
        notch?.close()
        // The drop leaves once the notch has closed.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { [weak self] in
            guard let self else { return }
            let played = ink.play(notch: n, window: w.frame, opening: true) { [weak self] in
                // The real window takes over from the ink.
                Haptic.tap(Haptic.opened)
                w.alphaValue = 0
                self?.present(w)
                w.animator().alphaValue = 1
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) { self?.ink.finish() }
            }
            if !played { present(w) }
        }
    }

    private func setSlot(_ slot: CircleSlot, _ id: String?) {
        model.slots[slot.rawValue] = id
        UserDefaults.standard.set(model.slots.map { $0 ?? "" }, forKey: Self.slotsKey)
        notch?.modelChanged()
    }

    private func setOpenTab(_ tab: OpenTab) {
        model.openTab = tab
        UserDefaults.standard.set(tab.stored, forKey: Self.openTabKey)
        UserDefaults.standard.set(tab.keepLastFor, forKey: Self.keepLastKey)
    }

    private func importAddon() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.allowsMultipleSelection = false
        panel.prompt = L.text("shell.import.prompt")
        panel.message = L.text("shell.import.message")
        NSApp.activate()
        guard panel.runModal() == .OK, let url = panel.url else { return }
        // The source is what the shell observed, never the manifest.
        send(.importPackage(path: url.path, source: url.path))
    }

    private func showConfirmation(_ request: ConfirmationRequest) {
        // Replaced by a newer request: the old one is not cancelled by this close.
        pendingConfirmation = nil
        confirmationWindow?.close()
        let view = ConfirmationView(request: request) { [weak self] confirm, ack in
            self?.answerConfirmation(confirm: confirm, ack: ack)
        }
        let w = window(L.text("shell.confirm.title", [("name", request.name)]), view)
        // Black from edge to edge, like the settings: only the window buttons show.
        w.styleMask.insert(.fullSizeContentView)
        w.titlebarAppearsTransparent = true
        w.titleVisibility = .hidden
        // Fixed size, like the settings.
        w.styleMask.remove(.resizable)
        w.delegate = self
        confirmationWindow = w
        pendingConfirmation = request.token
        present(w)
    }

    /// Sends the answer once; the window then closes. Closing the window
    /// without an answer cancels: the addon is not installed.
    private func answerConfirmation(confirm: Bool, ack: Bool) {
        guard let token = pendingConfirmation else { return }
        pendingConfirmation = nil
        send(.answer(token: token, confirm: confirm, nativeAcknowledged: ack))
        model.confirmation = nil
        confirmationWindow?.close()
    }

    private func showImportErrors(_ errors: [HostMessage]) {
        let alert = NSAlert()
        alert.messageText = L.text("shell.import.rejected")
        alert.informativeText = errors.map { L.text($0) }.joined(separator: "\n")
        alert.addButton(withTitle: L.text("shell.common.ok"))
        NSApp.activate()
        alert.runModal()
        model.importErrors = nil
    }

    func send(_ input: ShellInput) { bridge.send(input) }

    /// Joins the core off the main thread before quitting (docs/PORTING.md section 3.1).
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        bridge.stop {
            log.notice("core stopped")
            sender.reply(toApplicationShouldTerminate: true)
        }
        return .terminateLater
    }

    /// Ctrl-C and kill go through the normal terminate path, so the core is
    /// shut down and its threads joined (the spike skipped it).
    private func catchSignals() {
        for sig in [SIGINT, SIGTERM] {
            signal(sig, SIG_IGN)
            let source = DispatchSource.makeSignalSource(signal: sig, queue: .main)
            // Terminate waits in a run loop for the core to stop; started from
            // inside a main-queue block it would hold the main queue meanwhile.
            source.setEventHandler {
                RunLoop.main.perform { MainActor.assumeIsolated { NSApp.terminate(nil) } }
            }
            source.resume()
            signalSources.append(source)
        }
    }
}

extension AppDelegate: NSWindowDelegate {
    func windowWillClose(_ notification: Notification) {
        if notification.object as? NSWindow === confirmationWindow { answerConfirmation(confirm: false, ack: false) }
    }

    /// The settings window goes back up into the notch as ink.
    func windowShouldClose(_ sender: NSWindow) -> Bool {
        guard sender === settingsWindow, Motion.inkDrop,
              let n = notch?.housing,
              ink.play(notch: n, window: sender.frame, opening: false, done: { [weak self] in Haptic.tap(Haptic.closed); self?.ink.finish() })
        else { return true }
        // The ink is drawn over the window first, then the window goes.
        DispatchQueue.main.async { sender.orderOut(nil) }
        return false
    }
}
