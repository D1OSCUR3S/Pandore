import AppKit

// Usage: PandoreSpikeShell <addon package directory>
// Line-buffered logs, so they show up when output goes to a file.
setvbuf(stdout, nil, _IOLBF, 0)
let app = NSApplication.shared
let delegate = AppDelegate()
app.delegate = delegate
// Accessory: no Dock icon, no menu bar of its own, never the frontmost app.
app.setActivationPolicy(.accessory)
app.run()
