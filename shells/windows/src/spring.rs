//! The spring that moves the shape (docs/design/IDENTITY.md section 6).
//!
//! A damped spring of angular frequency `omega` and damping ratio `zeta`,
//! solved in closed form: a step of any length gives the exact position, so
//! the result does not depend on the frame rate and a frame costs a few
//! multiplications, a sine and a cosine.

use std::f32::consts::TAU;

/// Opening: duration 0.34 s, bounce 0.1.
pub const OPEN: Params = Params::new(0.34, 0.9);
/// Closing: duration 0.26 s, no bounce.
pub const CLOSE: Params = Params::new(0.26, 1.0);

/// How near the target, in the unit of the value, and how slow, to call it
/// settled.
const SETTLE_DISTANCE: f32 = 0.2;
const SETTLE_SPEED: f32 = 1.0;

/// A spring's shape: its period in seconds, and its damping ratio. A ratio
/// below 1 overshoots, 1 or more does not (1 is used for more).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    omega: f32,
    zeta: f32,
}

impl Params {
    pub const fn new(duration: f32, zeta: f32) -> Self {
        Self {
            omega: TAU / duration,
            zeta,
        }
    }
}

/// One value moving to a target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub value: f32,
    pub velocity: f32,
}

impl Spring {
    pub const fn at(value: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
        }
    }

    /// Moves `dt` seconds towards `target`.
    pub fn step(&mut self, target: f32, dt: f32, p: Params) {
        if dt <= 0.0 {
            return;
        }
        let c1 = self.value - target;
        let (x, v) = if p.zeta < 1.0 {
            let wd = p.omega * (1.0 - p.zeta * p.zeta).sqrt();
            let decay = (-p.zeta * p.omega * dt).exp();
            let (sin, cos) = (wd * dt).sin_cos();
            let c2 = (self.velocity + p.zeta * p.omega * c1) / wd;
            (
                c1 * cos + c2 * sin,
                (c2 * wd - p.zeta * p.omega * c1) * cos - (c1 * wd + p.zeta * p.omega * c2) * sin,
            )
                .scale(decay)
        } else {
            let decay = (-p.omega * dt).exp();
            let c2 = self.velocity + p.omega * c1;
            (c1 + c2 * dt, self.velocity - p.omega * c2 * dt).scale(decay)
        };
        self.value = target + x;
        self.velocity = v;
    }

    /// Near the target and nearly still.
    pub fn settled(&self, target: f32) -> bool {
        (self.value - target).abs() < SETTLE_DISTANCE && self.velocity.abs() < SETTLE_SPEED
    }

    /// Puts the value on the target at once.
    pub fn snap(&mut self, target: f32) {
        self.value = target;
        self.velocity = 0.0;
    }
}

trait Scale {
    fn scale(self, k: f32) -> Self;
}

impl Scale for (f32, f32) {
    fn scale(self, k: f32) -> Self {
        (self.0 * k, self.1 * k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reference: the same equation by small explicit steps.
    fn euler(mut s: Spring, target: f32, total: f32, p: Params) -> Spring {
        let n = 200_000;
        let h = total / n as f32;
        for _ in 0..n {
            let a = -p.omega * p.omega * (s.value - target) - 2.0 * p.zeta * p.omega * s.velocity;
            s.velocity += a * h;
            s.value += s.velocity * h;
        }
        s
    }

    #[test]
    fn the_closed_form_matches_a_fine_numeric_solution() {
        for (p, from, v0) in [
            (OPEN, 0.0, 0.0),
            (OPEN, 200.0, 50.0),
            (CLOSE, 560.0, 0.0),
            (CLOSE, 340.0, -120.0),
        ] {
            let mut s = Spring {
                value: from,
                velocity: v0,
            };
            s.step(100.0, 0.12, p);
            let want = euler(
                Spring {
                    value: from,
                    velocity: v0,
                },
                100.0,
                0.12,
                p,
            );
            assert!(
                (s.value - want.value).abs() < 0.05,
                "{p:?} {from}: {s:?} {want:?}"
            );
            assert!(
                (s.velocity - want.velocity).abs() < 1.0,
                "{p:?} {from}: {s:?} {want:?}"
            );
        }
    }

    #[test]
    fn the_frame_rate_does_not_change_the_result() {
        let mut one = Spring::at(200.0);
        one.step(560.0, 0.2, OPEN);
        let mut many = Spring::at(200.0);
        for _ in 0..20 {
            many.step(560.0, 0.01, OPEN);
        }
        assert!((one.value - many.value).abs() < 0.01);
        assert!((one.velocity - many.velocity).abs() < 0.5);
    }

    #[test]
    fn opening_takes_about_the_declared_duration_and_does_not_overshoot_visibly() {
        let mut s = Spring::at(200.0);
        let (mut t, mut peak) = (0.0, 0.0f32);
        while !s.settled(560.0) && t < 2.0 {
            s.step(560.0, 1.0 / 120.0, OPEN);
            peak = peak.max(s.value - 560.0);
            t += 1.0 / 120.0;
        }
        // The spike measured about 0.42 s to rest at 60 frames per second.
        assert!((0.3..0.6).contains(&t), "settled after {t} s");
        // Bounce 0.1: the overshoot stays under 2 px on a 360 px move.
        assert!(peak < 2.0, "overshoot {peak}");
    }

    #[test]
    fn closing_never_overshoots() {
        let mut s = Spring::at(560.0);
        let mut t = 0.0;
        while !s.settled(200.0) && t < 2.0 {
            s.step(200.0, 1.0 / 120.0, CLOSE);
            assert!(s.value >= 200.0 - 0.001, "went under at {t}: {}", s.value);
            t += 1.0 / 120.0;
        }
        assert!((0.2..0.6).contains(&t), "settled after {t} s");
    }

    #[test]
    fn a_step_of_zero_or_less_changes_nothing_and_snap_stops_it() {
        let mut s = Spring {
            value: 3.0,
            velocity: 4.0,
        };
        s.step(10.0, 0.0, OPEN);
        s.step(10.0, -1.0, OPEN);
        assert_eq!(
            s,
            Spring {
                value: 3.0,
                velocity: 4.0
            }
        );
        s.snap(10.0);
        assert!(s.settled(10.0));
        assert_eq!(s.velocity, 0.0);
    }
}
