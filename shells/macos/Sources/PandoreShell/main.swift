import AppKit
import PandoreShellCore

/// Host strings, from the compiled String Catalog in the app bundle.
let L = Localizer.bundle(.main)

MainActor.assumeIsolated {
    let app = NSApplication.shared
    let delegate = AppDelegate()
    app.delegate = delegate
    app.setActivationPolicy(.accessory)
    app.run()
}
