//! The finger on a Steam Deck's right trackpad while Steam has the controller
//! (Gaming Mode, or the game started from Steam).
//!
//! Steam puts a pad of its own in the controller's place, without trackpads.
//! Its default layout ("Gamepad") makes the right trackpad the right stick:
//! how far the finger is from the centre, not how far it moves, so it can't
//! aim like the mouse. The controller itself still sends its reports to
//! everyone who reads them (/dev/hidrawN, open to the user logged in), so the
//! finger's place is read there. Only read: nothing is ever written to the
//! controller, which is Steam's. The format is SDL's
//! (`SDL_hidapi_steamdeck.c`, `controller_structs.h`).
//!
//! What Steam makes of the same finger must not act too:
//! - The right stick (default layout): it doesn't zoom the scope while the
//!   finger is what moves it (`moves_stick`). The controller's reports have the
//!   real stick apart, which keeps zooming. Menus still take Steam's stick: it
//!   moves the pointer there.
//! - A mouse ("Gamepad with Mouse Trackpad"): then the mouse aims, as before,
//!   and the finger doesn't (`Sends`).
//!
//! Steam's own menus: Steam stops passing the controller on while they are
//! open, but the reports go on, and the window may keep the focus. So the
//! finger is ignored from a press of the Steam or "..." button until Steam's
//! pad does something again, and when the finger is far off the centre but
//! Steam's right stick stays centred.
//!
//! The back buttons (L4, L5, R4, R5) come from the same reports (`Backs`):
//! Steam's pad has none, so in Gaming Mode they never reached the game (the
//! user, 2027-01-01). One that the player gave a job in Steam's layout does
//! both, that and what it has in the game.
//!
//! `RE4_DECK_HID=0`: don't read it (then the right stick of Steam's pad turns
//! the aim, input.rs). `=1`: also in hidden runs, which else don't.

use crate::window::Button;

/// One report of the controller, the parts needed here.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Report {
    /// Goes up by one with each report (every 4 ms).
    packet: u32,
    /// The finger on the right trackpad, 0 to 1 from the top left.
    finger: Option<(f32, f32)>,
    /// The real right stick.
    stick: (i16, i16),
    /// The Steam or the "..." button is held.
    steam: bool,
    /// The back buttons held, a bit each (`BACKS`).
    back: u8,
}

/// The back buttons, in the order of their bits.
pub const BACKS: [Button; 4] = [Button::Paddle1, Button::Paddle2, Button::Paddle3, Button::Paddle4];
/// Theirs in the report, in its first and its second word: R4, L4, R5, L5.
const BACK_BITS: [(u32, u32); 4] = [(0, 0x0400), (0, 0x0200), (0x0001_0000, 0), (0x8000, 0)];

const SIZE: usize = 64;
const PAD_TOUCHED: u32 = 0x0010_0000;
const STEAM: u32 = 0x2000;
const QUICK_ACCESS: u32 = 0x0004_0000;

impl Report {
    /// None: not a state report of a Steam Deck's controller.
    pub fn parse(b: &[u8]) -> Option<Report> {
        // Version 1, type 9 (the Deck's state), 64 bytes.
        if b.len() != SIZE || b[..4] != [1, 0, 9, 64] {
            return None;
        }
        let long = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
        let short = |o: usize| i16::from_le_bytes([b[o], b[o + 1]]);
        let (low, high) = (long(8), long(12));
        Some(Report {
            packet: long(4),
            finger: (low & PAD_TOUCHED != 0).then(|| (short(20) as f32 / 65536.0 + 0.5, 0.5 - short(22) as f32 / 65536.0)),
            stick: (short(52), short(54)),
            steam: low & STEAM != 0 || high & QUICK_ACCESS != 0,
            back: (0..4).filter(|&i| low & BACK_BITS[i].0 | high & BACK_BITS[i].1 != 0).map(|i| 1 << i).sum(),
        })
    }

    /// The bytes `parse` reads (scripted runs, tests).
    pub fn bytes(packet: u32, finger: Option<(f32, f32)>, stick: (i16, i16), steam: bool) -> [u8; SIZE] {
        let mut b = [0; SIZE];
        b[..4].copy_from_slice(&[1, 0, 9, 64]);
        b[4..8].copy_from_slice(&packet.to_le_bytes());
        let low = if finger.is_some() { PAD_TOUCHED } else { 0 } | if steam { STEAM } else { 0 };
        b[8..12].copy_from_slice(&low.to_le_bytes());
        if let Some((x, y)) = finger {
            b[20..22].copy_from_slice(&(((x - 0.5) * 65536.0) as i16).to_le_bytes());
            b[22..24].copy_from_slice(&(((0.5 - y) * 65536.0) as i16).to_le_bytes());
        }
        b[52..54].copy_from_slice(&stick.0.to_le_bytes());
        b[54..56].copy_from_slice(&stick.1.to_le_bytes());
        b
    }
}

/// The back buttons from the reports, as presses for the game.
#[derive(Default)]
pub struct Backs {
    /// Held in the last report. None: there was none yet.
    was: Option<u8>,
    /// Pressed for the game and not let go.
    given: u8,
}

impl Backs {
    /// What changed: the button, pressed or let go. `ours`: the game has the
    /// controller (not Steam's menu, not another window); else what it holds
    /// is let go. None: the reports can't be read.
    pub fn changed(&mut self, reports: Option<&[Report]>, ours: bool) -> Vec<(Button, bool)> {
        let mut out = Vec::new();
        for r in reports.unwrap_or_default() {
            let was = self.was.replace(r.back).unwrap_or(r.back);
            for (i, b) in BACKS.into_iter().enumerate() {
                let bit = 1 << i;
                if ours && r.back & !was & bit != 0 {
                    self.given |= bit;
                    out.push((b, true));
                } else if r.back & bit == 0 && self.given & bit != 0 {
                    self.given &= !bit;
                    out.push((b, false));
                }
            }
        }
        if reports.is_none() {
            self.was = None;
        }
        if reports.is_none() || !ours {
            let given = std::mem::take(&mut self.given);
            out.extend((0..4).filter(|i| given & 1 << i != 0).map(|i| (BACKS[i], false)));
        }
        out
    }
}

/// What Steam's layout makes of the right trackpad, seen from what arrives.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Sends {
    /// Not seen yet.
    #[default]
    Unknown,
    /// The right stick (or nothing): the finger aims.
    Stick,
    /// A mouse: that aims.
    Mouse,
}

/// The real stick is off centre (it rests up to 3 % off).
const STICK_REAL: u16 = 4915;
/// Steam's stick is off centre: an input of the player's; a finger's place
/// (Steam's stick rests at 0).
const STICK_OFF: u16 = 6554;
const STICK_FINGER: u16 = 1500;
/// The first moves wait this long to see whether Steam makes a mouse of them
/// (seconds).
const WAIT: f64 = 0.1;
/// After a lift Steam's stick may still be on its way back (seconds).
const BACK: f64 = 0.3;
/// Steam's pad must do something this long after the Steam button to count as
/// the player's again (seconds).
const STEAM_AWAY: f64 = 0.3;
/// A finger this far off the centre (1: the edge) with Steam's stick still
/// centred this long (seconds): Steam doesn't pass the controller on.
const FAR: f32 = 0.6;
const FAR_FOR: f64 = 0.15;
/// This many reports missed (0.1 s): the finger may have been lifted.
const GAP: u32 = 25;

#[derive(Default)]
pub struct Finger {
    touched: bool,
    lifted: Option<f64>,
    /// Where it was. None: its next place only sets this.
    at: Option<(f32, f32)>,
    packet: u32,
    /// The controller's own right stick is off centre.
    real_stick: bool,
    /// The right stick of Steam's pad.
    stick: (i16, i16),
    sends: Sends,
    /// Moves not given yet, and since when (`WAIT`).
    waiting: Option<(f64, (f32, f32))>,
    waited: bool,
    /// Steam has the controller for itself, since then.
    steam_has: Option<f64>,
    far: Option<f64>,
}

impl Finger {
    /// A button of Steam's pad was pressed: Steam passes the controller on.
    pub fn pressed(&mut self, now: f64) {
        if self.steam_has.is_some_and(|t| now - t > STEAM_AWAY) {
            self.steam_has = None;
            crate::steam_kbm::trace(|| format!("{now:.3} right trackpad: the game has it again"));
        }
    }

    /// Steam passes the controller on to the game now, as far as is known.
    pub fn games(&self) -> bool {
        self.steam_has.is_none()
    }

    /// An axis of Steam's pad moved (0..6 in window::Axis order).
    pub fn axis(&mut self, axis: usize, v: i16, now: f64) {
        match axis {
            2 => self.stick.0 = v,
            3 => self.stick.1 = v,
            _ => {}
        }
        if v.unsigned_abs() > STICK_OFF {
            self.pressed(now);
        }
    }

    /// The window lost the focus.
    pub fn focus_lost(&mut self) {
        self.at = None;
        self.waiting = None;
    }

    /// The reports since the last call; `mouse`: the mouse moved too. How far
    /// the finger moved for the aim, in parts of the pad (right, down).
    pub fn moved(&mut self, reports: &[Report], mouse: bool, now: f64) -> (f32, f32) {
        let mut d = (0.0, 0.0);
        for r in reports {
            if r.packet.wrapping_sub(self.packet) > GAP {
                self.at = None;
            }
            self.packet = r.packet;
            self.real_stick = r.stick.0.unsigned_abs().max(r.stick.1.unsigned_abs()) > STICK_REAL;
            if r.steam {
                if self.steam_has.is_none() {
                    crate::steam_kbm::trace(|| format!("{now:.3} right trackpad: Steam's (its button)"));
                }
                self.steam_has = Some(now);
            }
            match r.finger {
                Some(at) => {
                    let was = self.at.replace(at).unwrap_or(at);
                    d = (d.0 + at.0 - was.0, d.1 + at.1 - was.1);
                    self.touched = true;
                }
                None => {
                    if std::mem::take(&mut self.touched) {
                        self.lifted = Some(now);
                    }
                    self.at = None;
                }
            }
        }
        let centred = self.stick.0.unsigned_abs().max(self.stick.1.unsigned_abs()) <= STICK_FINGER;
        let far = self.touched && self.at.is_some_and(|(x, y)| (x - 0.5).hypot(y - 0.5) * 2.0 > FAR);
        let was = self.sends;
        if self.touched && !self.real_stick && !centred {
            self.sends = Sends::Stick;
            self.pressed(now);
        } else if mouse && self.touched && centred && (far || self.sends != Sends::Stick) {
            self.sends = Sends::Mouse;
        }
        if self.sends != was {
            crate::steam_kbm::trace(|| format!("{now:.3} right trackpad: Steam makes it {:?}", self.sends));
        }
        // Steam's stick follows the finger, but not now.
        if self.sends == Sends::Stick && far && centred && !self.real_stick {
            let since = *self.far.get_or_insert(now);
            if now - since > FAR_FOR && self.steam_has.is_none() {
                self.steam_has = Some(now - 1.0);
                crate::steam_kbm::trace(|| format!("{now:.3} right trackpad: Steam's (it doesn't pass it on)"));
            }
        } else {
            self.far = None;
        }
        if self.steam_has.is_some() || self.sends == Sends::Mouse {
            self.waiting = None;
            return (0.0, 0.0);
        }
        if let Some((since, w)) = self.waiting.take() {
            d = (d.0 + w.0, d.1 + w.1);
            if self.sends == Sends::Unknown {
                if now - since < WAIT {
                    self.waiting = Some((since, d));
                    return (0.0, 0.0);
                }
                // (Nothing arrived for it: the finger aims from now on.)
                self.waited = true;
            }
        } else if self.sends == Sends::Unknown && !self.waited && d != (0.0, 0.0) {
            self.waiting = Some((now, d));
            return (0.0, 0.0);
        }
        d
    }

    /// The finger, not the real stick, moves the right stick of Steam's pad.
    pub fn moves_stick(&self, now: f64) -> bool {
        !self.real_stick && (self.touched || self.lifted.is_some_and(|t| now - t < BACK))
    }
}

/// The controller's reports.
#[derive(Default)]
pub struct Reports {
    #[cfg(target_os = "linux")]
    device: linux::Device,
}

/// Scripted runs: the reports of RE4_PLUG_STEAM's controller.
static SCRIPTED: std::sync::Mutex<Vec<Report>> = std::sync::Mutex::new(Vec::new());

/// Holds back buttons in a report's bytes.
fn hold(b: &mut [u8; SIZE], back: u8) {
    for (_, (low, high)) in BACK_BITS.into_iter().enumerate().filter(|(i, _)| back & 1 << i != 0) {
        for (o, bits) in [(8, low), (12, high)] {
            (0..4).for_each(|n| b[o + n] |= bits.to_le_bytes()[n]);
        }
    }
}

/// A scripted report, through the bytes a real one has.
pub fn script(finger: Option<(f32, f32)>, stick: (i16, i16), steam: bool, back: u8) {
    static PACKET: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = PACKET.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut b = Report::bytes(n, finger, stick, steam);
    hold(&mut b, back);
    SCRIPTED.lock().unwrap().extend(Report::parse(&b));
}

impl Reports {
    /// Those since the last call. None: they can't be read.
    pub fn read(&mut self, now: f64) -> Option<Vec<Report>> {
        use std::sync::OnceLock;
        static ASKED: OnceLock<Option<bool>> = OnceLock::new();
        static SCRIPT: OnceLock<bool> = OnceLock::new();
        static HIDDEN: OnceLock<bool> = OnceLock::new();
        let is = |v: &str, to: &str| std::env::var_os(v).is_some_and(|v| v == to);
        let asked = *ASKED.get_or_init(|| [("0", false), ("1", true)].into_iter().find(|a| is("RE4_DECK_HID", a.0)).map(|a| a.1));
        match asked {
            Some(false) => return None,
            Some(true) => {}
            None if *SCRIPT.get_or_init(|| std::env::var_os("RE4_PLUG_STEAM").is_some()) => return Some(std::mem::take(&mut *SCRIPTED.lock().unwrap())),
            // (A hidden run must not take the player's finger.)
            None if *HIDDEN.get_or_init(|| is("RE4_HIDDEN", "1")) => return None,
            None => {}
        }
        #[cfg(target_os = "linux")]
        return self.device.read(now);
        #[cfg(not(target_os = "linux"))]
        {
            let _ = now;
            None
        }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::{Report, SIZE};
    use std::fs::File;
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;

    /// Looked for again this often (seconds): it is another one after the
    /// Deck slept.
    const RESCAN: f64 = 2.0;

    #[derive(Default)]
    pub struct Device {
        file: Option<File>,
        scanned: Option<f64>,
        told: bool,
    }

    impl Device {
        pub fn read(&mut self, now: f64) -> Option<Vec<Report>> {
            if self.file.is_none() && self.scanned.is_none_or(|t| now - t >= RESCAN) {
                self.scanned = Some(now);
                self.open();
            }
            let f = self.file.as_mut()?;
            let mut out = Vec::new();
            let mut b = [0; SIZE];
            loop {
                match f.read(&mut b) {
                    Ok(0) => break,
                    Ok(n) => out.extend(Report::parse(&b[..n])),
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return Some(out),
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
            self.file = None;
            None
        }

        fn open(&mut self) {
            let tell = !std::mem::replace(&mut self.told, true);
            let Some(name) = find() else {
                if tell {
                    println!("input: the Deck's controller wasn't found: the right stick of Steam's pad turns the aim");
                }
                return;
            };
            // Read only.
            match std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC).open(format!("/dev/{name}")) {
                Ok(f) => {
                    println!("input: reading the right trackpad from the controller ({name})");
                    self.file = Some(f);
                }
                Err(e) if tell => println!("input: can't read the Deck's controller ({name}): {e}; the right stick of Steam's pad turns the aim"),
                Err(_) => {}
            }
        }
    }

    /// The Deck's controller has three: a keyboard, a mouse, and the one with
    /// the reports (its descriptor starts with a usage page of Valve's own).
    fn find() -> Option<String> {
        let dir = std::fs::read_dir("/sys/class/hidraw").ok()?;
        dir.flatten().find_map(|d| {
            let dev = d.path().join("device");
            let id = std::fs::read_to_string(dev.join("uevent")).ok()?;
            let deck = id.lines().any(|l| l.strip_prefix("HID_ID=").is_some_and(|l| l.to_ascii_uppercase().ends_with(":000028DE:00001205")));
            let reports = deck && std::fs::read(dev.join("report_descriptor")).ok()?.starts_with(&[0x06, 0xff, 0xff]);
            reports.then(|| d.file_name().to_string_lossy().into_owned())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A report read from a Steam Deck in Gaming Mode (2026-12-19), nothing
    /// touched: 0x00, 0x10, 0x20, 0x30.
    const AT_REST: [u128; 4] = [
        0x0100_0940_2582_ed00_0000_0000_0000_0000,
        0x0000_0000_0000_0000_48fe_9c02_3c40_0000,
        0x0000_0100_828a_e8fd_1cfe_4ecd_0000_0000,
        0x7efc_5dfe_7c00_a001_0000_0000_0000_0000,
    ];

    fn report(n: u32, finger: Option<(f32, f32)>) -> Report {
        Report::parse(&Report::bytes(n, finger, (100, -400), false)).unwrap()
    }

    #[test]
    fn back_buttons() {
        let held = |n: u32, back: u8| {
            let mut b = Report::bytes(n, None, (0, 0), false);
            hold(&mut b, back);
            Report::parse(&b).unwrap()
        };
        // Each bit is its own button, and no other part of the report.
        for i in 0..4 {
            assert_eq!(held(1, 1 << i), Report { back: 1 << i, ..held(1, 0) });
        }
        let (l4, r4) = (Button::Paddle2, Button::Paddle1);
        let mut b = Backs::default();
        // Held since before the game: no press.
        assert!(b.changed(Some(&[held(1, 1)]), true).is_empty());
        assert!(b.changed(Some(&[held(2, 0)]), true).is_empty());
        assert_eq!(b.changed(Some(&[held(3, 2), held(4, 2), held(5, 3)]), true), [(l4, true), (r4, true)]);
        assert!(b.changed(Some(&[held(6, 3)]), true).is_empty());
        // A tap within one pass.
        assert_eq!(b.changed(Some(&[held(7, 2), held(8, 3), held(9, 2)]), true), [(r4, false), (r4, true), (r4, false)]);
        // Steam's menu opens: let go, and nothing until the next press after it.
        assert_eq!(b.changed(Some(&[held(10, 2)]), false), [(l4, false)]);
        assert!(b.changed(Some(&[held(11, 3)]), false).is_empty());
        assert!(b.changed(Some(&[held(12, 3)]), true).is_empty());
        assert!(b.changed(Some(&[held(13, 0)]), true).is_empty());
        assert_eq!(b.changed(Some(&[held(14, 2)]), true), [(l4, true)]);
        // The Deck slept.
        assert_eq!(b.changed(None, true), [(l4, false)]);
        assert!(b.changed(Some(&[held(15, 2)]), true).is_empty());
    }

    /// A finger going from `a` to `b` in 20 passes of 4 reports (0.32 s), with
    /// Steam's `stick` following it, or the `mouse`.
    fn swipe(f: &mut Finger, n: &mut u32, t: &mut f64, a: (f32, f32), b: (f32, f32), stick: bool, mouse: bool) -> (f32, f32) {
        let mut sum = (0.0, 0.0);
        for i in 0..20 {
            let at = |k: f32| (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
            let r: Vec<Report> = (1..=4).map(|j| report(*n + j, Some(at((i as f32 * 4.0 + j as f32 - 1.0) / 79.0)))).collect();
            *n += 4;
            *t += 0.016;
            if stick {
                let p = at(i as f32 / 19.0);
                f.axis(2, ((p.0 - 0.5) * 65534.0) as i16, *t);
                f.axis(3, ((p.1 - 0.5) * 65534.0) as i16, *t);
            }
            let d = f.moved(&r, mouse, *t);
            sum = (sum.0 + d.0, sum.1 + d.1);
        }
        // Lifted, and a moment.
        for _ in 0..10 {
            *n += 4;
            *t += 0.016;
            f.axis(2, 0, *t);
            f.axis(3, 0, *t);
            let d = f.moved(&[report(*n, None)], false, *t);
            sum = (sum.0 + d.0, sum.1 + d.1);
        }
        sum
    }

    fn near(a: (f32, f32), b: (f32, f32)) {
        assert!((a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3, "{a:?}, not {b:?}");
    }

    #[test]
    fn a_real_report() {
        let mut b: Vec<u8> = AT_REST.iter().flat_map(|l| l.to_be_bytes()).collect();
        assert_eq!(Report::parse(&b), Some(Report { packet: 0xed8225, finger: None, stick: (124, 416), steam: false, back: 0 }));
        // The place of a finger, from the top left; the buttons.
        b[10] = 0x10;
        b[20..24].copy_from_slice(&[0x00, 0x40, 0x00, 0xc0]);
        assert_eq!(Report::parse(&b).unwrap().finger, Some((0.75, 0.75)));
        b[9] = 0x20;
        assert!(Report::parse(&b).unwrap().steam);
        b[9] = 0;
        b[14] = 0x04;
        assert!(Report::parse(&b).unwrap().steam);
        // Another kind of report, a short one.
        assert_eq!(Report::parse(&b[..60]), None);
        b[2] = 4;
        assert_eq!(Report::parse(&b), None);
        near(report(1, Some((0.2, 0.9))).finger.unwrap(), (0.2, 0.9));
    }

    /// Steam's default layout: all of the finger's way, from the first move,
    /// and touching down elsewhere is none.
    #[test]
    fn finger_aims() {
        let (mut f, mut n, mut t) = (Finger::default(), 0, 1.0);
        near(swipe(&mut f, &mut n, &mut t, (0.2, 0.5), (0.7, 0.4), true, false), (0.5, -0.1));
        near(swipe(&mut f, &mut n, &mut t, (0.9, 0.9), (0.6, 0.9), true, false), (-0.3, 0.0));
        // Near the centre Steam's stick stays centred.
        let mut f = Finger::default();
        near(swipe(&mut f, &mut n, &mut t, (0.48, 0.5), (0.52, 0.5), true, false), (0.04, 0.0));
        // A layout that makes nothing of it.
        let mut f = Finger::default();
        near(swipe(&mut f, &mut n, &mut t, (0.2, 0.5), (0.7, 0.4), false, false), (0.5, -0.1));
        near(swipe(&mut f, &mut n, &mut t, (0.2, 0.5), (0.7, 0.4), false, false), (0.5, -0.1));
    }

    /// "Gamepad with Mouse Trackpad": the mouse aims, so the finger never does.
    #[test]
    fn mouse_aims() {
        let (mut f, mut n, mut t) = (Finger::default(), 0, 1.0);
        near(swipe(&mut f, &mut n, &mut t, (0.2, 0.5), (0.7, 0.4), false, true), (0.0, 0.0));
        near(swipe(&mut f, &mut n, &mut t, (0.2, 0.5), (0.7, 0.4), false, true), (0.0, 0.0));
        // The layout was changed.
        assert!(swipe(&mut f, &mut n, &mut t, (0.1, 0.5), (0.9, 0.5), true, false).0 > 0.7);
        // A mouse beside the finger (the gyro's) changes nothing then.
        near(swipe(&mut f, &mut n, &mut t, (0.1, 0.5), (0.4, 0.5), true, true), (0.3, 0.0));
    }

    #[test]
    fn steams_menu() {
        let (mut f, mut n, mut t) = (Finger::default(), 0, 1.0);
        swipe(&mut f, &mut n, &mut t, (0.2, 0.5), (0.7, 0.4), true, false);
        // The Steam button; the menu has the trackpad.
        n += 1;
        f.moved(&[Report { steam: true, ..report(n, None) }], false, t);
        near(swipe(&mut f, &mut n, &mut t, (0.1, 0.5), (0.9, 0.5), false, false), (0.0, 0.0));
        // Closed: Steam's stick moves again.
        near(swipe(&mut f, &mut n, &mut t, (0.1, 0.5), (0.3, 0.5), true, false), (0.2, 0.0));
        // Opened some other way: after a moment.
        let d = swipe(&mut f, &mut n, &mut t, (0.1, 0.5), (0.1, 0.9), false, false);
        assert!(d.1 < 0.25, "{d:?}");
        near(swipe(&mut f, &mut n, &mut t, (0.1, 0.5), (0.1, 0.9), false, false), (0.0, 0.0));
    }

    #[test]
    fn no_jump_after_missed_reports() {
        let mut f = Finger { sends: Sends::Stick, ..Default::default() };
        f.moved(&[report(1, Some((0.1, 0.1))), report(2, Some((0.2, 0.1)))], false, 1.0);
        assert_eq!(f.moved(&[report(90, Some((0.9, 0.9)))], false, 1.4), (0.0, 0.0));
        f.focus_lost();
        assert_eq!(f.moved(&[report(91, Some((0.5, 0.5)))], false, 1.5), (0.0, 0.0));
    }

    /// Whose the right stick of Steam's pad is.
    #[test]
    fn real_stick_stays_a_stick() {
        let mut f = Finger::default();
        assert!(!f.moves_stick(0.0));
        f.moved(&[report(1, Some((0.5, 0.1)))], false, 1.0);
        assert!(f.moves_stick(1.0));
        f.moved(&[report(2, None)], false, 2.0);
        assert!(f.moves_stick(2.1) && !f.moves_stick(2.4));
        f.moved(&[Report { stick: (0, 20000), ..report(3, Some((0.5, 0.1))) }], false, 3.0);
        assert!(!f.moves_stick(3.0));
    }
}
