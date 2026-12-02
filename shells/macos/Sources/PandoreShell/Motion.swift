import AppKit

/// The animation choices of the General settings page, stored in
/// UserDefaults. The system Reduce Motion setting always wins.
enum Motion {
    static let reduceKey = "reduceMotion"
    static let inkDropKey = "settingsInkDrop"

    /// True when the system or the user asks for fewer animations.
    static var reduced: Bool {
        NSWorkspace.shared.accessibilityDisplayShouldReduceMotion || UserDefaults.standard.bool(forKey: reduceKey)
    }

    /// The ink drop of the settings window, on by default, off when motion is reduced.
    static var inkDrop: Bool {
        !reduced && (UserDefaults.standard.object(forKey: inkDropKey) as? Bool ?? true)
    }
}
