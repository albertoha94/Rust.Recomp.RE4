//! The mouse wheel's notches, from what SDL says it turned.
//!
//! A mouse wheel sends whole notches. A trackpad or a smooth wheel sends many
//! small parts of one (on a Mac a tenth for each point the fingers move, and on
//! after they leave it): they are added up and sent as whole notches.

/// A part of a notch is forgotten, and a swipe has ended, after this long with
/// nothing (seconds).
const PAUSE: f64 = 0.3;

/// Whole notches, positive away from the user.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Notches {
    pub n: i32,
    /// For what goes one step at a time (arrows): the same for a mouse wheel,
    /// but only one for a whole swipe.
    pub steps: i32,
}

#[derive(Default)]
pub struct Wheel {
    /// When it last turned (seconds).
    last: f64,
    /// Which way (1 or -1).
    way: f32,
    /// Turned since the last whole notch.
    part: f32,
    /// This turn or swipe sends parts of notches, and has sent a whole one.
    smooth: bool,
    sent: bool,
}

impl Wheel {
    /// It turned by `y` notches (away from the user is more) at time `t`.
    pub fn turn(&mut self, y: f32, t: f64) -> Option<Notches> {
        if t - self.last > PAUSE || y.signum() != self.way {
            *self = Wheel::default();
        }
        self.last = t;
        self.way = y.signum();
        self.smooth |= y.fract() != 0.0;
        self.part += y;
        // (Ten tenths may add up to just under one.)
        let n = (self.part + 0.001 * y.signum()).trunc();
        if n == 0.0 {
            return None;
        }
        self.part -= n;
        let steps = match (self.smooth, self.sent) {
            (false, _) => n,
            (true, false) => self.way,
            (true, true) => 0.0,
        };
        self.sent = true;
        Some(Notches { n: n as i32, steps: steps as i32 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Events 1/60 s apart from `t`: the notches and the steps they make.
    fn swipe(w: &mut Wheel, t: f64, ys: &[f32]) -> (i32, i32) {
        let sent = ys.iter().enumerate().filter_map(|(i, &y)| w.turn(y, t + i as f64 / 60.0));
        sent.fold((0, 0), |(n, steps), e| (n + e.n, steps + e.steps))
    }

    #[test]
    fn a_mouse_wheel_is_as_it_was() {
        let mut w = Wheel::default();
        for (i, y) in [1.0, 1.0, 1.0, -1.0, -2.0, 3.0].into_iter().enumerate() {
            assert_eq!(w.turn(y, 5.0 + i as f64 * 0.02), Some(Notches { n: y as i32, steps: y as i32 }));
        }
    }

    #[test]
    fn a_slow_swipe_adds_up() {
        let mut w = Wheel::default();
        assert_eq!(swipe(&mut w, 1.0, &[0.1; 9]), (0, 0));
        assert_eq!(w.turn(0.1, 1.16), Some(Notches { n: 1, steps: 1 }));
        assert_eq!(swipe(&mut w, 1.18, &[0.1; 25]), (2, 0));
    }

    #[test]
    fn a_fast_swipe_is_one_step() {
        // 0.3, 1.2, 2.5 ... and what goes on after the fingers left: 14.4 in all.
        let ys = [0.3, 1.2, 2.5, 3.0, 2.0, 1.5, 1.2, 0.9, 0.6, 0.4, 0.3, 0.2, 0.1, 0.1, 0.1];
        let mut w = Wheel::default();
        assert_eq!(swipe(&mut w, 1.0, &ys), (14, 1));
        // The next swipe is another step.
        assert_eq!(swipe(&mut w, 2.0, &ys), (14, 1));
    }

    #[test]
    fn the_rest_is_dropped() {
        let mut w = Wheel::default();
        // After a pause.
        assert_eq!(swipe(&mut w, 1.0, &[0.9]), (0, 0));
        assert_eq!(swipe(&mut w, 1.4, &[0.9]), (0, 0));
        // When it turns the other way.
        assert_eq!(swipe(&mut w, 1.5, &[-0.6, -0.3]), (0, 0));
        assert_eq!(swipe(&mut w, 1.6, &[-0.1]), (-1, -1));
    }

    #[test]
    fn the_other_way_is_another_step() {
        let mut w = Wheel::default();
        assert_eq!(swipe(&mut w, 1.0, &[0.6; 5]), (3, 1));
        assert_eq!(swipe(&mut w, 1.1, &[-0.6; 5]), (-3, -1));
    }
}
