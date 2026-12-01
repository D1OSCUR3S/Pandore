import AppKit
import SwiftUI

/// The settings window falls out of the notch as a drop of ink, splashes and
/// spreads into the window, and goes back up into the notch when it closes
/// (docs/design/IDENTITY.md section 6). Drawn on a transparent panel that
/// ignores the mouse, between the menu bar and the notch panel.
@MainActor
final class InkDrop {
    static let openDuration = 0.85
    static let closeDuration = 0.7

    private var panel: NSPanel?

    /// Plays the drop between the camera housing `notch` and `window`, both in
    /// screen coordinates. Opening runs notch to window, closing the other
    /// way. `done` runs on the last frame, with the panel still showing it;
    /// `finish()` takes the panel away. Returns false, and plays nothing, when
    /// the window is not on the notch's screen.
    @discardableResult
    func play(notch: CGRect, window: CGRect, opening: Bool, done: @escaping () -> Void) -> Bool {
        guard let screen = NSScreen.screens.first(where: { $0.frame.contains(CGPoint(x: notch.midX, y: notch.midY)) }),
              screen.frame.contains(CGPoint(x: window.midX, y: window.midY)) else { return false }
        finish()
        // Room around the window for the splash.
        let frame = notch.union(window).insetBy(dx: -48, dy: -48).intersection(screen.frame)
        // Overlay coordinates: origin top left, y down.
        let local = { (r: CGRect) in CGRect(x: r.minX - frame.minX, y: frame.maxY - r.maxY, width: r.width, height: r.height) }
        let duration = opening ? Self.openDuration : Self.closeDuration
        let view = InkView(notch: local(notch), target: local(window), start: .now, duration: duration, opening: opening)
        let p = NSPanel(contentRect: frame, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        // Over the menu bar, under the notch panel (.statusBar).
        p.level = .mainMenu
        p.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
        p.isOpaque = false
        p.backgroundColor = .clear
        p.hasShadow = false
        p.ignoresMouseEvents = true
        p.contentView = NSHostingView(rootView: view)
        p.orderFrontRegardless()
        panel = p
        DispatchQueue.main.asyncAfter(deadline: .now() + duration) { [weak self, weak p] in
            guard let self, let p, self.panel === p else { return }
            done()
        }
        return true
    }

    func finish() {
        panel?.orderOut(nil)
        panel = nil
    }
}

/// One frame of the drop, from its progress `p` in 0...1 (0: inside the
/// notch, 1: the window). Shapes are filled black, blurred and cut at half
/// alpha, so close shapes melt into each other like a liquid.
private struct InkView: View {
    let notch: CGRect
    let target: CGRect
    let start: Date
    let duration: Double
    let opening: Bool

    var body: some View {
        TimelineView(.animation) { timeline in
            let t = min(1, max(0, timeline.date.timeIntervalSince(start) / duration))
            let p = opening ? t : 1 - t
            Canvas { cx, _ in
                cx.addFilter(.alphaThreshold(min: 0.5, color: .black))
                cx.addFilter(.blur(radius: 8))
                cx.drawLayer { layer in
                    for path in Self.shapes(p, notch: notch, target: target) { layer.fill(path, with: .color(.black)) }
                }
            }
        }
        .ignoresSafeArea()
    }

    private static let radius: CGFloat = 28
    /// Where each phase ends: the drop beads under the notch, falls, then spreads.
    private static let bead = 0.3
    private static let fall = 0.62

    static func shapes(_ p: Double, notch: CGRect, target: CGRect) -> [Path] {
        let r = radius
        let origin = CGPoint(x: notch.midX, y: notch.maxY)
        let center = CGPoint(x: target.midX, y: target.midY)
        var out = [Path(notch)]
        func circle(_ c: CGPoint, _ rad: CGFloat) {
            guard rad > 0.5 else { return }
            out.append(Path(ellipseIn: CGRect(x: c.x - rad, y: c.y - rad, width: 2 * rad, height: 2 * rad)))
        }

        if p < bead {
            // A bead swells under the notch.
            let e = smooth(p / bead)
            circle(CGPoint(x: origin.x, y: origin.y - r + e * r * 1.6), r * (0.4 + 0.6 * e))
        } else if p < fall {
            // It lets go and falls, stretched by the speed; the neck goes back up.
            let f = (p - bead) / (fall - bead)
            let g = f * f
            let y = origin.y + r * 0.6 + g * (center.y - origin.y - r * 0.6)
            let x = origin.x + g * (center.x - origin.x)
            let w = 2 * r * (1 - 0.15 * f), h = 2 * r * (1 + 0.35 * f)
            out.append(Path(ellipseIn: CGRect(x: x - w / 2, y: y - h / 2, width: w, height: h)))
            circle(CGPoint(x: origin.x, y: origin.y), r * 0.7 * (1 - f))
            // A smaller drop trails behind. Shapes under the blur radius would vanish.
            let lag = max(0, f - 0.18) / 0.82
            let gl = lag * lag
            circle(CGPoint(x: origin.x + gl * (center.x - origin.x),
                           y: origin.y + r * 0.6 + gl * (center.y - origin.y - r * 0.6) - h / 2),
                   r * 0.45 * min(1, f * 3))
        } else {
            // It hits and spreads, wider first, with a slight overshoot.
            let g = (p - fall) / (1 - fall)
            let wide = backOut(g), tall = backOut(max(0, g - 0.1) / 0.9)
            let w = 2 * r + (target.width - 2 * r) * wide
            let h = 2 * r + (target.height - 2 * r) * tall
            let corner = r + (16 - r) * g
            out.append(Path(roundedRect: CGRect(x: center.x - w / 2, y: center.y - h / 2, width: w, height: h),
                            cornerRadius: max(0, min(corner, w / 2, h / 2)), style: .continuous))
            // Splash drops thrown out of the edge, then drawn back in.
            let s = sin(.pi * g)
            for i in 0..<8 {
                let a = Double(i) / 8 * 2 * .pi + 0.4
                let reach = 30 + 16 * Double(i % 3)
                circle(CGPoint(x: center.x + cos(a) * (w / 2 + reach * s), y: center.y + sin(a) * (h / 2 + reach * s)),
                       (11 + Double(i % 2) * 5) * s)
            }
        }
        return out
    }

    private static func smooth(_ x: Double) -> Double { x * x * (3 - 2 * x) }

    /// Ease out that passes the end by a few percent and comes back.
    private static func backOut(_ x: Double) -> Double {
        let s = 1.2, u = x - 1
        return 1 + (s + 1) * u * u * u + s * u * u
    }
}
