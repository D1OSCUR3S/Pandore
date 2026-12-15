//! Sizes and positions of the shadow and the panel
//! (docs/design/IDENTITY.md sections 3 and 9).
//!
//! Sizes are logical pixels; a `scale` of 2.0 is 200 %. Positions on the screen
//! are physical pixels. Nothing here touches the OS.

/// The shadow when nothing is shown, and when wings are shown.
pub const IDLE: Size = Size { w: 200.0, h: 20.0 };
pub const WINGS: Size = Size { w: 340.0, h: 56.0 };
/// The open panel's width, its smallest height and its bottom corner radius.
pub const OPEN_WIDTH: f32 = 560.0;
pub const OPEN_MIN_HEIGHT: f32 = 180.0;
pub const OPEN_RADIUS: f32 = 28.0;
/// The hot strip that opens the panel: top 6, 180 wide, centred.
pub const HOT_STRIP: Size = Size { w: 180.0, h: 6.0 };
/// A wing slot, 8 under the top edge; the left one ends 4 left of the centre,
/// the right one starts 4 right of it.
pub const WING_SLOT: Size = Size { w: 36.0, h: 24.0 };
const WING_TOP: f32 = 8.0;
const WING_GAP: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub w: f32,
    pub h: f32,
}

/// A rectangle in physical pixels, edges included on the left and top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

/// A rectangle in logical pixels, inside the shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogicalRect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

fn px(logical: f32, scale: f32) -> i32 {
    (logical * scale).round() as i32
}

/// The shape's rectangle: centred on `monitor`, flush with its top edge.
pub fn shape_rect(monitor: Rect, size: Size, scale: f32) -> Rect {
    let w = px(size.w, scale);
    let left = monitor.left + (monitor.width() - w) / 2;
    Rect {
        left,
        top: monitor.top,
        right: left + w,
        bottom: monitor.top + px(size.h, scale),
    }
}

/// The hot strip on the top edge of `monitor`.
pub fn hot_strip(monitor: Rect, scale: f32) -> Rect {
    shape_rect(monitor, HOT_STRIP, scale)
}

/// Where a wing slot sits, inside a shape of logical width `shape_width`.
pub fn wing_slot(side: Side, shape_width: f32) -> LogicalRect {
    let centre = shape_width / 2.0;
    let left = match side {
        Side::Left => centre - WING_GAP - WING_SLOT.w,
        Side::Right => centre + WING_GAP,
    };
    LogicalRect {
        left,
        top: WING_TOP,
        right: left + WING_SLOT.w,
        bottom: WING_TOP + WING_SLOT.h,
    }
}

/// A wing slot on the screen, for the shape `shape` (from `shape_rect`): the
/// zone the shell hit-tests the pointer against.
pub fn wing_rect(shape: Rect, side: Side, shape_width: f32, scale: f32) -> Rect {
    let s = wing_slot(side, shape_width);
    Rect {
        left: shape.left + px(s.left, scale),
        top: shape.top + px(s.top, scale),
        right: shape.left + px(s.right, scale),
        bottom: shape.top + px(s.bottom, scale),
    }
}

/// 0 for the idle shadow, 1 for the shadow with wings: how far the shadow has
/// grown to show them. `width` is the shape's logical width.
pub fn wings_progress(width: f32) -> f32 {
    ((width - IDLE.w) / (WINGS.w - IDLE.w)).clamp(0.0, 1.0)
}

/// 0 for a closed shape, 1 for the open panel, from the shape's logical width.
/// The shadow with wings counts as closed.
pub fn open_progress(width: f32) -> f32 {
    ((width - WINGS.w) / (OPEN_WIDTH - WINGS.w)).clamp(0.0, 1.0)
}

/// The shadow's peak opacity: 10 % idle, 48 % with wings, between them as the
/// shadow grows.
pub fn halo_opacity(wings_progress: f32) -> f32 {
    0.10 + 0.38 * wings_progress.clamp(0.0, 1.0)
}

/// How much of the shadow is left while the panel grows: it fades out as the
/// panel opens, and is gone at 80 % of the growth.
pub fn halo_fade(open_progress: f32) -> f32 {
    (1.0 - open_progress * 1.25).clamp(0.0, 1.0)
}

/// How much of the panel shows while it grows: nothing for the first 5 % of
/// the growth, then a smooth rise to full at 55 %.
pub fn panel_alpha(open_progress: f32) -> f32 {
    let s = ((open_progress - 0.05) / 0.5).clamp(0.0, 1.0);
    s * s * (3.0 - 2.0 * s)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect {
        left: 0,
        top: 0,
        right: 2880,
        bottom: 1800,
    };

    #[test]
    fn the_shape_is_centred_and_flush_with_the_top_edge() {
        let r = shape_rect(SCREEN, IDLE, 2.0);
        assert_eq!((r.left, r.top, r.right, r.bottom), (1240, 0, 1640, 40));
        // On a second monitor to the right, it follows that monitor.
        let second = Rect {
            left: 2880,
            top: 0,
            right: 2880 + 1920,
            bottom: 1080,
        };
        let r = shape_rect(second, IDLE, 1.0);
        assert_eq!((r.left, r.right), (2880 + 860, 2880 + 1060));
        // A monitor whose top is not 0 keeps the shape on its own top edge.
        let above = Rect {
            left: 0,
            top: -1080,
            right: 1920,
            bottom: 0,
        };
        assert_eq!(shape_rect(above, IDLE, 1.0).top, -1080);
    }

    #[test]
    fn a_fractional_scale_rounds_to_whole_pixels() {
        let r = shape_rect(SCREEN, WINGS, 1.25);
        assert_eq!(r.width(), 425);
        assert_eq!(r.height(), 70);
    }

    #[test]
    fn the_hot_strip_is_the_top_6_by_180_at_the_centre() {
        let r = hot_strip(SCREEN, 2.0);
        assert_eq!((r.left, r.top, r.right, r.bottom), (1260, 0, 1620, 12));
        assert!(r.contains(1440, 0));
        assert!(!r.contains(1440, 12));
        assert!(!r.contains(1259, 0));
    }

    #[test]
    fn wing_slots_sit_on_each_side_of_the_centre() {
        let l = wing_slot(Side::Left, 340.0);
        let r = wing_slot(Side::Right, 340.0);
        assert_eq!((l.left, l.right), (130.0, 166.0));
        assert_eq!((r.left, r.right), (174.0, 210.0));
        assert_eq!((l.top, l.bottom), (8.0, 32.0));
        // Mirror images around the centre, 8 apart.
        assert_eq!(170.0 - l.right, r.left - 170.0);
        assert_eq!(r.left - l.right, 8.0);
    }

    #[test]
    fn a_wing_rect_is_the_slot_on_the_screen() {
        let shape = shape_rect(SCREEN, WINGS, 2.0);
        let l = wing_rect(shape, Side::Left, WINGS.w, 2.0);
        let r = wing_rect(shape, Side::Right, WINGS.w, 2.0);
        // Shape: left 1100, top 0. Slots at 130..166 and 174..210, 8..32 high.
        assert_eq!((l.left, l.top, l.right, l.bottom), (1360, 16, 1432, 64));
        assert_eq!((r.left, r.top, r.right, r.bottom), (1448, 16, 1520, 64));
        assert!(l.contains(1360, 16));
        assert!(!l.contains(1432, 16));
        assert!(!l.contains(1440, 30), "the gap between the two is nobody's");
    }

    #[test]
    fn progress_follows_the_width() {
        assert_eq!(wings_progress(200.0), 0.0);
        assert_eq!(wings_progress(340.0), 1.0);
        assert_eq!(wings_progress(270.0), 0.5);
        assert_eq!(wings_progress(560.0), 1.0);
        assert_eq!(open_progress(340.0), 0.0);
        assert_eq!(open_progress(200.0), 0.0);
        assert_eq!(open_progress(450.0), 0.5);
        assert_eq!(open_progress(560.0), 1.0);
    }

    #[test]
    fn the_shadow_and_the_panel_trade_places() {
        assert!((halo_opacity(0.0) - 0.10).abs() < 1e-6);
        assert!((halo_opacity(1.0) - 0.48).abs() < 1e-6);
        assert_eq!(halo_fade(0.0), 1.0);
        assert_eq!(halo_fade(0.8), 0.0);
        assert_eq!(halo_fade(1.0), 0.0);
        assert_eq!(panel_alpha(0.0), 0.0);
        assert_eq!(panel_alpha(0.05), 0.0);
        assert_eq!(panel_alpha(0.55), 1.0);
        assert_eq!(panel_alpha(1.0), 1.0);
        // Rising, and half way at the middle of the ramp.
        assert!((panel_alpha(0.30) - 0.5).abs() < 1e-6);
        let mut last = 0.0;
        for i in 0..=100 {
            let a = panel_alpha(i as f32 / 100.0);
            assert!(a >= last);
            last = a;
        }
    }
}
