//! The state of the shape: closed, showing wings, or open, and its size at
//! each frame (docs/design/IDENTITY.md sections 3, 6 and 9).
//!
//! No clock and no OS call. The shell gives it the time that passed and reads
//! the size back. `tick` says whether another frame is needed: at rest it
//! says no, and the shell stops drawing and sets no timer.

use crate::geometry::{self, Size};
use crate::spring::{self, Params, Spring};

/// The open panel is between 180 and 400 high (the shell lowers the top limit
/// on a short screen).
pub const OPEN_MAX_HEIGHT: f32 = 400.0;

/// One frame: the shape's logical size, and whether the next frame is needed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub size: Size,
    pub animating: bool,
}

#[derive(Clone, Debug)]
pub struct Panel {
    width: Spring,
    height: Spring,
    open: bool,
    wings: bool,
    open_height: f32,
    reduced_motion: bool,
    params: Params,
}

impl Default for Panel {
    fn default() -> Self {
        Self::new()
    }
}

impl Panel {
    pub fn new() -> Self {
        Self {
            width: Spring::at(geometry::IDLE.w),
            height: Spring::at(geometry::IDLE.h),
            open: false,
            wings: false,
            open_height: geometry::OPEN_MIN_HEIGHT,
            reduced_motion: false,
            params: spring::OPEN,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The size the shape is heading for.
    pub fn target(&self) -> Size {
        if self.open {
            Size {
                w: geometry::OPEN_WIDTH,
                h: self.open_height,
            }
        } else if self.wings {
            geometry::WINGS
        } else {
            geometry::IDLE
        }
    }

    pub fn set_open(&mut self, open: bool) {
        self.change(|p| p.open = open);
    }

    /// Wings are shown: the shadow grows to hold them.
    pub fn set_wings(&mut self, wings: bool) {
        self.change(|p| p.wings = wings);
    }

    /// The height of the open panel's content, kept between 180 and `max`.
    pub fn set_open_height(&mut self, height: f32, max: f32) {
        let max = max.clamp(geometry::OPEN_MIN_HEIGHT, OPEN_MAX_HEIGHT);
        self.change(|p| p.open_height = height.clamp(geometry::OPEN_MIN_HEIGHT, max));
    }

    /// The OS asks for reduced motion: the shape jumps to its size.
    pub fn set_reduced_motion(&mut self, on: bool) {
        self.reduced_motion = on;
        if on {
            self.snap();
        }
    }

    /// Applies a change, and picks the spring for the move it makes: growing
    /// opens with the 0.34 s spring, shrinking closes with the 0.26 s one.
    fn change(&mut self, f: impl FnOnce(&mut Panel)) {
        let before = self.target();
        f(self);
        let after = self.target();
        if after != before {
            self.params = if after.w * after.h >= before.w * before.h {
                spring::OPEN
            } else {
                spring::CLOSE
            };
            if self.reduced_motion {
                self.snap();
            }
        }
    }

    fn snap(&mut self) {
        let t = self.target();
        self.width.snap(t.w);
        self.height.snap(t.h);
    }

    /// Moves the shape `dt` seconds and returns where it is.
    pub fn tick(&mut self, dt: f32) -> Frame {
        let t = self.target();
        self.width.step(t.w, dt, self.params);
        self.height.step(t.h, dt, self.params);
        let animating = !(self.width.settled(t.w) && self.height.settled(t.h));
        if !animating {
            self.snap();
        }
        Frame {
            // The shape never goes below 2 px, as in the spike.
            size: Size {
                w: self.width.value.max(2.0),
                h: self.height.value.max(2.0),
            },
            animating,
        }
    }

    /// The size now, without moving.
    pub fn size(&self) -> Size {
        Size {
            w: self.width.value.max(2.0),
            h: self.height.value.max(2.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(p: &mut Panel) -> (f32, Frame) {
        let mut t = 0.0;
        loop {
            let f = p.tick(1.0 / 60.0);
            t += 1.0 / 60.0;
            if !f.animating || t > 3.0 {
                return (t, f);
            }
        }
    }

    #[test]
    fn it_starts_as_the_idle_shadow_and_needs_no_frame() {
        let mut p = Panel::new();
        let f = p.tick(0.016);
        assert_eq!(f.size, geometry::IDLE);
        assert!(!f.animating);
        assert_eq!(p.target(), geometry::IDLE);
    }

    #[test]
    fn showing_wings_grows_the_shadow_and_hiding_them_shrinks_it_back() {
        let mut p = Panel::new();
        p.set_wings(true);
        assert_eq!(p.target(), geometry::WINGS);
        assert!(p.tick(0.016).animating);
        let (_, f) = run(&mut p);
        assert_eq!(f.size, geometry::WINGS);
        p.set_wings(false);
        let (_, f) = run(&mut p);
        assert_eq!(f.size, geometry::IDLE);
    }

    #[test]
    fn opening_grows_to_the_panel_and_closing_returns_to_the_wings() {
        let mut p = Panel::new();
        p.set_wings(true);
        run(&mut p);
        p.set_open(true);
        let (t_open, f) = run(&mut p);
        assert_eq!(f.size, Size { w: 560.0, h: 180.0 });
        assert!((0.25..0.7).contains(&t_open), "{t_open}");
        p.set_open(false);
        let (t_close, f) = run(&mut p);
        assert_eq!(f.size, geometry::WINGS);
        assert!(
            t_close < t_open + 0.1,
            "closing is not slower: {t_close} {t_open}"
        );
    }

    #[test]
    fn the_open_height_is_clamped() {
        let mut p = Panel::new();
        p.set_open(true);
        p.set_open_height(900.0, 1000.0);
        assert_eq!(p.target().h, 400.0);
        p.set_open_height(900.0, 300.0);
        assert_eq!(p.target().h, 300.0);
        p.set_open_height(10.0, 400.0);
        assert_eq!(p.target().h, 180.0);
        // A limit under the minimum still leaves the minimum.
        p.set_open_height(250.0, 100.0);
        assert_eq!(p.target().h, 180.0);
    }

    #[test]
    fn reduced_motion_jumps_at_once_and_needs_no_frame() {
        let mut p = Panel::new();
        p.set_reduced_motion(true);
        p.set_open(true);
        let f = p.tick(0.016);
        assert_eq!(f.size, Size { w: 560.0, h: 180.0 });
        assert!(!f.animating);
        p.set_open(false);
        assert_eq!(p.tick(0.016).size, geometry::IDLE);
        // Turning it on in the middle of a move finishes the move.
        let mut p = Panel::new();
        p.set_open(true);
        p.tick(0.05);
        p.set_reduced_motion(true);
        assert_eq!(p.tick(0.016).size, Size { w: 560.0, h: 180.0 });
    }

    #[test]
    fn a_change_that_moves_nothing_starts_no_animation() {
        let mut p = Panel::new();
        p.set_wings(false);
        p.set_open(false);
        assert!(!p.tick(0.016).animating);
        // Wings do not change the open panel's size.
        p.set_open(true);
        run(&mut p);
        p.set_wings(true);
        assert!(!p.tick(0.016).animating);
    }
}
