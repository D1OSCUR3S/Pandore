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

/// Trackpad taps for changes that no click of the user's just caused, so they
/// never double the trackpad's own click. Only felt with a finger on a Force
/// Touch trackpad.
@MainActor
enum Haptic {
    static let opened = [0, 0.09]
    static let closed = [0.0]

    /// A rhythm: one tap per delay, in seconds.
    static func tap(_ delays: [Double]) {
        for d in delays {
            DispatchQueue.main.asyncAfter(deadline: .now() + d) {
                NSHapticFeedbackManager.defaultPerformer.perform(.levelChange, performanceTime: .now)
            }
        }
    }
}
