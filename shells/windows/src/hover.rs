//! When the panel opens and closes (docs/design/IDENTITY.md sections 6 and 9).
//!
//! A state machine with no clock and no OS call: the shell tells it where the
//! pointer is and what time it is, and it answers when to open or close. It
//! also says when it next needs to be asked, so that the shell sets no timer
//! while nothing is pending.

/// The pointer must rest this long in the hot strip to open the panel.
pub const REST: f64 = 0.35;
/// It rests while it moves at most this many physical pixels.
pub const REST_TOLERANCE_PX: i32 = 6;
/// The panel closes this long after the pointer left it.
pub const LEAVE: f64 = 0.3;
/// A click in the hot strip goes to the app below and blocks opening this long.
pub const CLICK_BLOCK: f64 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Open,
    Close,
}

/// What the shell knows at one moment.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    /// Seconds, from any fixed origin that only goes forward.
    pub now: f64,
    /// The pointer in physical pixels.
    pub x: i32,
    pub y: i32,
    /// The pointer is in the hot strip.
    pub in_strip: bool,
    /// The pointer is in the open panel.
    pub in_panel: bool,
    /// The panel has the keyboard: it stays open.
    pub keyboard: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Hover {
    open: bool,
    /// Closed: since when the pointer rests in the strip, and where.
    resting: Option<(f64, i32, i32)>,
    /// Open: since when the pointer left the panel.
    left_at: Option<f64>,
    blocked_until: f64,
}

impl Hover {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The panel opened or closed for another reason (a wing was clicked, Esc
    /// was pressed): follow it.
    pub fn set_open(&mut self, open: bool) {
        self.open = open;
        self.resting = None;
        self.left_at = None;
    }

    /// A click landed in the hot strip: it goes to the app below, and the
    /// panel does not open for a while.
    pub fn click_in_strip(&mut self, now: f64) {
        self.blocked_until = now + CLICK_BLOCK;
        self.resting = None;
    }

    /// Feeds one sample. Returns what to do, if anything.
    pub fn update(&mut self, s: Sample) -> Option<Command> {
        if self.open {
            self.update_open(s)
        } else {
            self.update_closed(s)
        }
    }

    fn update_closed(&mut self, s: Sample) -> Option<Command> {
        if !s.in_strip || s.now < self.blocked_until {
            self.resting = None;
            return None;
        }
        let (since, rx, ry) = *self.resting.get_or_insert((s.now, s.x, s.y));
        if (s.x - rx).abs().max((s.y - ry).abs()) > REST_TOLERANCE_PX {
            // It has to rest: moving starts the wait again, from here.
            self.resting = Some((s.now, s.x, s.y));
            return None;
        }
        if s.now - since >= REST {
            self.set_open(true);
            return Some(Command::Open);
        }
        None
    }

    fn update_open(&mut self, s: Sample) -> Option<Command> {
        if s.in_panel || s.keyboard {
            self.left_at = None;
            return None;
        }
        let left = *self.left_at.get_or_insert(s.now);
        if s.now - left >= LEAVE {
            self.set_open(false);
            return Some(Command::Close);
        }
        None
    }

    /// The time at which `update` must be called again for a pending change,
    /// whatever the pointer does: `None` when nothing is pending, so no timer
    /// is needed until the pointer moves.
    pub fn deadline(&self) -> Option<f64> {
        if self.open {
            self.left_at.map(|t| t + LEAVE)
        } else {
            self.resting.map(|(t, _, _)| t + REST)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(now: f64, x: i32, y: i32, in_strip: bool) -> Sample {
        Sample {
            now,
            x,
            y,
            in_strip,
            in_panel: false,
            keyboard: false,
        }
    }

    fn inside(now: f64) -> Sample {
        Sample {
            in_panel: true,
            ..at(now, 1440, 100, false)
        }
    }

    #[test]
    fn resting_in_the_strip_opens_after_a_third_of_a_second() {
        let mut h = Hover::new();
        assert_eq!(h.update(at(0.0, 1440, 0, true)), None);
        assert_eq!(h.update(at(0.34, 1441, 0, true)), None);
        assert_eq!(h.update(at(0.35, 1441, 1, true)), Some(Command::Open));
        assert!(h.is_open());
    }

    #[test]
    fn crossing_the_strip_fast_does_not_open() {
        let mut h = Hover::new();
        assert_eq!(h.update(at(0.0, 1300, 0, true)), None);
        assert_eq!(h.update(at(0.1, 1500, 0, true)), None);
        assert_eq!(h.update(at(0.2, 1600, 0, false)), None);
        assert!(!h.is_open());
        assert_eq!(h.deadline(), None);
    }

    #[test]
    fn moving_more_than_6_pixels_restarts_the_wait_from_there() {
        let mut h = Hover::new();
        h.update(at(0.0, 1400, 0, true));
        assert_eq!(h.update(at(0.3, 1410, 0, true)), None);
        // Rested only 0.05 s since the move.
        assert_eq!(h.update(at(0.35, 1410, 0, true)), None);
        assert_eq!(h.update(at(0.65, 1410, 0, true)), Some(Command::Open));
        // 6 pixels is still resting.
        let mut h = Hover::new();
        h.update(at(0.0, 1400, 0, true));
        assert_eq!(h.update(at(0.4, 1406, 0, true)), Some(Command::Open));
    }

    #[test]
    fn a_click_in_the_strip_blocks_opening_for_a_second_and_a_half() {
        let mut h = Hover::new();
        h.update(at(0.0, 1440, 0, true));
        h.click_in_strip(0.1);
        assert_eq!(h.update(at(0.5, 1440, 0, true)), None);
        assert_eq!(h.update(at(1.5, 1440, 0, true)), None);
        // Free again at 1.6 s, then the pointer has to rest.
        assert_eq!(h.update(at(1.6, 1440, 0, true)), None);
        assert_eq!(h.update(at(1.96, 1440, 0, true)), Some(Command::Open));
    }

    #[test]
    fn the_panel_closes_a_third_of_a_second_after_the_pointer_leaves() {
        let mut h = Hover::new();
        h.set_open(true);
        assert_eq!(h.update(inside(0.0)), None);
        assert_eq!(h.update(at(1.0, 100, 900, false)), None);
        assert_eq!(h.update(at(1.29, 100, 900, false)), None);
        // Coming back in before the end cancels it.
        assert_eq!(h.update(inside(1.2)), None);
        assert_eq!(h.update(at(2.0, 100, 900, false)), None);
        assert_eq!(h.update(at(2.31, 100, 900, false)), Some(Command::Close));
        assert!(!h.is_open());
    }

    #[test]
    fn the_keyboard_keeps_the_panel_open() {
        let mut h = Hover::new();
        h.set_open(true);
        let away = |now| Sample {
            keyboard: true,
            ..at(now, 100, 900, false)
        };
        assert_eq!(h.update(away(0.0)), None);
        assert_eq!(h.update(away(10.0)), None);
        assert_eq!(h.deadline(), None);
        // When it lets go, the wait starts then.
        assert_eq!(h.update(at(10.0, 100, 900, false)), None);
        assert_eq!(h.update(at(10.31, 100, 900, false)), Some(Command::Close));
    }

    #[test]
    fn the_deadline_is_only_set_while_a_change_is_pending() {
        let mut h = Hover::new();
        assert_eq!(h.deadline(), None);
        h.update(at(2.0, 1440, 0, true));
        assert_eq!(h.deadline(), Some(2.0 + REST));
        h.update(at(2.1, 1440, 0, false));
        assert_eq!(h.deadline(), None);
        h.set_open(true);
        assert_eq!(h.deadline(), None);
        h.update(at(3.0, 100, 900, false));
        assert_eq!(h.deadline(), Some(3.0 + LEAVE));
        h.update(inside(3.1));
        assert_eq!(h.deadline(), None);
    }

    #[test]
    fn opening_another_way_resets_the_waits() {
        let mut h = Hover::new();
        h.update(at(0.0, 1440, 0, true));
        h.set_open(true);
        assert_eq!(h.deadline(), None);
        h.update(at(1.0, 100, 900, false));
        h.set_open(false);
        assert_eq!(h.deadline(), None);
        assert!(!h.is_open());
    }
}
