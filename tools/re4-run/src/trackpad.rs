//! The right trackpad of Valve's controllers (Steam Deck) turns the aim while
//! L2 is held or the knife is out (input.rs `gameplay`): as far as the finger
//! moved, like the mouse (`aim::swipe`). SDL opens the controller itself and
//! gives the finger's place on the pad.
//!
//! Steam makes the same trackpad a mouse on the Deck's desktop, which goes on
//! rolling after the finger is lifted. Those moves don't turn the aim too
//! (`takes_mouse`). When Steam keeps the controller (Gaming Mode), SDL sees a
//! pad with no trackpads (`steams_pad`). Then the finger is read from the
//! controller itself (steam_finger.rs), or the mouse aims while L2 is held if
//! Steam's layout makes one of the trackpad.
//!
//! A tap on the left trackpad, off its centre, is the D-pad's flick that way
//! (`Tap`): what Steam's default layout makes of it in Gaming Mode.
//!
//! In menus the mouse Steam makes of it moves the pointer, and pressing the
//! trackpad is the pointer's click (input.rs `pad_click`): the controller's own
//! button, or, with Steam's pad in its place, what Steam's layout sends (its
//! gamepad layouts: the right stick's press; others: a left click).
//!
//! `RE4_KBM_TRACE=1` prints the touches, and the moves of finger and mouse.

use std::sync::atomic::{AtomicBool, Ordering};

/// SDL's number of the right trackpad (`SDL_hidapi_steamdeck.c`; 0: left).
pub const RIGHT: i32 = 1;
pub const LEFT: i32 = 0;

/// The mouse has stopped once it sent nothing for this long (seconds).
const MOUSE_STOPPED: f64 = 0.25;

/// SDL reads the trackpads of the controller that sent the last input.
static DIRECT: AtomicBool = AtomicBool::new(false);

pub fn set_direct(on: bool) {
    DIRECT.store(on, Ordering::Relaxed);
}

/// Steam has the Deck's controller: its pad's inputs, and mouse moves, stand
/// for the trackpad.
pub fn steams_pad() -> bool {
    crate::actions::device() == crate::actions::Device::Deck && !DIRECT.load(Ordering::Relaxed)
}

/// The finger moves the right stick of Steam's pad.
static ON_STICK: AtomicBool = AtomicBool::new(false);
/// Steam's pad is there and the controller can't be read.
static UNREAD: AtomicBool = AtomicBool::new(false);

pub fn set_stick(finger: bool, unread: bool) {
    ON_STICK.store(finger, Ordering::Relaxed);
    UNREAD.store(unread, Ordering::Relaxed);
}

/// The right stick is the finger's doing: not the stick itself.
pub fn on_stick() -> bool {
    steams_pad() && ON_STICK.load(Ordering::Relaxed)
}

/// The finger can't be read: the right stick Steam makes of it turns the aim.
pub fn stick_aims() -> bool {
    steams_pad() && UNREAD.load(Ordering::Relaxed)
}

#[derive(Default)]
pub struct Trackpad {
    /// Trackpads with a finger on them.
    touched: Vec<i32>,
    /// Where the right one's finger was (0 to 1, from the top left). None:
    /// its next place only sets this.
    at: Option<(f32, f32)>,
    /// When a finger, or the mouse it moves, last did something.
    used: Option<f64>,
}

impl Trackpad {
    /// A finger touched trackpad `pad` or moved on it: how far it moved on the
    /// right one, in parts of the pad (right, down).
    pub fn moved(&mut self, pad: i32, at: (f32, f32), now: f64) -> (f32, f32) {
        self.used = Some(now);
        if !self.touched.contains(&pad) {
            self.touched.push(pad);
        }
        if pad != RIGHT {
            return (0.0, 0.0);
        }
        let was = self.at.replace(at).unwrap_or(at);
        (at.0 - was.0, at.1 - was.1)
    }

    pub fn lifted(&mut self, pad: i32, now: f64) {
        self.used = Some(now);
        self.touched.retain(|&p| p != pad);
        if pad == RIGHT {
            self.at = None;
        }
    }

    /// SDL sends no moves without the focus: the finger may be elsewhere after.
    pub fn focus_lost(&mut self) {
        self.at = None;
    }

    /// The mouse moved: is it Steam's, moved by a finger on a trackpad or
    /// still rolling since?
    pub fn takes_mouse(&mut self, now: f64) -> bool {
        let takes = !self.touched.is_empty() || self.used.is_some_and(|t| now - t < MOUSE_STOPPED);
        if takes {
            self.used = Some(now);
        }
        takes
    }
}

/// A longer touch is a resting thumb (seconds).
const TAP: f64 = 0.25;
/// A touch that goes further is a slide (parts of the pad).
const TAP_SLIDE: f32 = 0.12;
/// This close to the centre a tap has no direction (parts of the pad).
const TAP_CENTRE: f32 = 0.15;
/// The larger part of its direction is at least this much the larger (a tap
/// in a corner has none).
const TAP_CLEAR: f32 = 1.25;

/// The left trackpad: a tap is a press of the D-pad that way. A resting or
/// sliding thumb is none, and neither is one while the thumb is on the left
/// stick (a palm).
#[derive(Default)]
pub struct Tap {
    /// Where and when the finger came down; None: none, or no tap any more.
    down: Option<((f32, f32), f64)>,
    touched: bool,
}

impl Tap {
    /// The finger is at `at`; `stick`: the left stick is touched or pushed.
    pub fn moved(&mut self, at: (f32, f32), stick: bool, now: f64) {
        if !std::mem::replace(&mut self.touched, true) {
            self.down = Some((at, now));
        }
        if stick || self.down.is_some_and(|(d, _)| (at.0 - d.0).hypot(at.1 - d.1) > TAP_SLIDE) {
            self.down = None;
        }
    }

    /// The finger left: the tap's direction (right, down: -1, 0, 1).
    pub fn lifted(&mut self, stick: bool, now: f64) -> Option<(i32, i32)> {
        self.touched = false;
        let ((x, y), since) = self.down.take()?;
        let (x, y) = (x - 0.5, y - 0.5);
        let (big, small) = (x.abs().max(y.abs()), x.abs().min(y.abs()));
        if stick || now - since > TAP || big < TAP_CENTRE || big < small * TAP_CLEAR {
            return None;
        }
        Some(if x.abs() > y.abs() { (x.signum() as i32, 0) } else { (0, y.signum() as i32) })
    }

    pub fn focus_lost(&mut self) {
        self.down = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taps_are_flicks() {
        let tap = |at: (f32, f32), to: (f32, f32), long: f64, stick: bool| {
            let mut t = Tap::default();
            t.moved(at, stick, 1.0);
            t.moved(to, false, 1.0 + long / 2.0);
            t.lifted(false, 1.0 + long)
        };
        let at = |x, y| tap((x, y), (x + 0.03, y), 0.1, false);
        assert_eq!([at(0.1, 0.5), at(0.9, 0.6), at(0.5, 0.2), at(0.4, 0.9)], [Some((-1, 0)), Some((1, 0)), Some((0, -1)), Some((0, 1))]);
        // The centre, a corner.
        assert_eq!([at(0.5, 0.55), at(0.1, 0.1)], [None, None]);
        // Resting, sliding, with the thumb on the stick.
        assert_eq!(tap((0.1, 0.5), (0.1, 0.5), 0.4, false), None);
        assert_eq!(tap((0.1, 0.5), (0.3, 0.5), 0.1, false), None);
        assert_eq!(tap((0.1, 0.5), (0.1, 0.5), 0.1, true), None);
        // A slide that comes back.
        let mut t = Tap::default();
        for x in [0.1, 0.4, 0.1] {
            t.moved((x, 0.5), false, 1.0);
        }
        assert_eq!(t.lifted(false, 1.1), None);
        t.moved((0.1, 0.5), false, 2.0);
        t.focus_lost();
        t.moved((0.1, 0.5), false, 2.1);
        assert_eq!(t.lifted(false, 2.2), None);
        t.moved((0.1, 0.5), false, 3.0);
        assert_eq!(t.lifted(false, 3.1), Some((-1, 0)));
    }

    /// The whole way, whatever the number of moves; none for touching down,
    /// also after a lift.
    #[test]
    fn as_far_as_the_finger() {
        for n in [1, 3, 60] {
            let mut t = Trackpad::default();
            assert_eq!(t.moved(RIGHT, (0.2, 0.9), 0.0), (0.0, 0.0));
            let (mut x, mut y) = (0.0, 0.0);
            for i in 1..=n {
                let k = i as f32 / n as f32;
                let d = t.moved(RIGHT, (0.2 + 0.5 * k, 0.9 - 0.3 * k), 0.0);
                (x, y) = (x + d.0, y + d.1);
            }
            assert!((x - 0.5).abs() < 1e-5 && (y + 0.3).abs() < 1e-5, "{n} moves: {x}, {y}");
            t.lifted(RIGHT, 0.0);
            assert_eq!(t.moved(RIGHT, (0.1, 0.1), 0.0), (0.0, 0.0));
        }
    }

    #[test]
    fn no_jump_after_the_focus() {
        let mut t = Trackpad::default();
        t.moved(RIGHT, (0.1, 0.1), 0.0);
        t.focus_lost();
        assert_eq!(t.moved(RIGHT, (0.9, 0.9), 1.0), (0.0, 0.0));
    }

    #[test]
    fn left_pad_does_not_aim() {
        let mut t = Trackpad::default();
        t.moved(RIGHT, (0.5, 0.5), 0.0);
        t.moved(0, (0.1, 0.1), 0.0);
        assert_eq!(t.moved(0, (0.9, 0.9), 0.0), (0.0, 0.0));
        assert_eq!(t.moved(RIGHT, (0.5, 0.5), 0.0), (0.0, 0.0));
    }

    /// Steam's mouse: while the finger is on the pad, and until it stops
    /// rolling. A mouse of its own otherwise.
    #[test]
    fn steams_mouse_is_the_finger() {
        let mut t = Trackpad::default();
        assert!(!t.takes_mouse(0.0));
        t.moved(RIGHT, (0.5, 0.5), 1.0);
        assert!(t.takes_mouse(9.0));
        t.lifted(RIGHT, 9.0);
        assert!(t.takes_mouse(9.2) && t.takes_mouse(9.4) && t.takes_mouse(9.6));
        assert!(!t.takes_mouse(9.9) && !t.takes_mouse(9.95));
    }
}
