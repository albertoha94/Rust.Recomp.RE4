//! The "Recomp settings" page (docs/DESIGN-SETTINGS.md, mocks approved by the
//! user 2026-12-19): the port's own settings over the game's Options, in both
//! menus. Only the drawing, the places and what a row can do: settings.rs
//! keeps the values, input.rs opens the page, gives it its input and puts the
//! changes to use.

use crate::achievements_ui::{mix, mul, right_label, Colour};
use crate::actions::{Act, Scheme};
use crate::gfx::{label_width, Ui};
use crate::laser;
use crate::palette::{rgba, ACCENT, ACCENT_HI, FACE, INK, PLATE, WHITE};
use crate::settings::{self, From, Key, KEYS};

/// The rows: KEYS in their order, then the two buttons under them, side by side:
/// "Customize controls" (customize.rs) and "Reset to defaults".
pub const VOLUME: usize = 5;
const ROWS: usize = KEYS.len();
pub const CUSTOMIZE: usize = ROWS;
pub const RESET: usize = ROWS + 1;

/// The panel; the rows, the first one and from one to the next.
pub const PANEL: [f32; 4] = [40.0, 6.0, 400.0, 288.0];
const ROW: [f32; 4] = [56.0, 38.5, 368.0, 30.0];
const STEP: f32 = 32.0;
/// The value's box (x, width), each arrow's touch area (x), its width.
const SLOT: (f32, f32) = (296.0, 88.0);
const ARROWS: [f32; 2] = [266.0, 386.0];
const ARROW_W: f32 = 28.0;
/// The slider's track: 0 to 100 from x on, a point each.
const TRACK_X: f32 = 270.0;
const TRACK_W: f32 = 100.0;
/// Its touch area goes this much further on both sides.
const TRACK_MORE: f32 = 8.0;
const BUTTONS_AT: [[f32; 4]; 2] = [[56.0, 236.5, 178.0, 23.5], [246.0, 236.5, 178.0, 23.5]];
/// A button's touch area is this much higher and lower.
const BUTTON_MORE: f32 = 2.75;
/// One step of the volume.
const VOLUME_STEP: i32 = 5;

const GREY: Colour = [0.40, 0.31, 0.24];

/// The settings as the page shows them.
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// (Full screen: the window now, whatever it started as.)
    pub values: [i32; KEYS.len()],
    pub given: [Option<(i32, From)>; KEYS.len()],
    pub waits: [bool; KEYS.len()],
    /// Steam's Gaming Mode: always full screen.
    pub gaming: bool,
    /// What Auto gives on this screen.
    pub auto: i32,
    /// The last change couldn't be written.
    pub failed: bool,
}

impl View {
    pub fn now(full: bool, gaming: bool, auto: i32) -> View {
        let mut values = KEYS.map(settings::value);
        values[0] = full as i32;
        View { values, given: KEYS.map(settings::given), waits: KEYS.map(settings::waits), gaming, auto, failed: settings::failed() }
    }

    /// The row can be changed (the box goes there).
    pub fn enabled(&self, row: usize) -> bool {
        match row {
            0 => !self.gaming,
            CUSTOMIZE => true,
            RESET => (0..ROWS).any(|r| self.resets(r) && self.values[r] != KEYS[r].default()),
            r => r < ROWS && self.given[r].is_none(),
        }
    }

    /// "Reset to defaults" is for this row too: no start option sets it.
    pub fn resets(&self, row: usize) -> bool {
        row < ROWS && self.enabled(row) && self.given[row].is_none()
    }

    /// The first row that can be changed.
    pub fn first(&self) -> Option<usize> {
        (0..=RESET).find(|&r| self.enabled(r))
    }

    /// The next one above (-1) or below (1). The two buttons are one line: down
    /// goes to the left one.
    pub fn next(&self, row: usize, dy: i32) -> Option<usize> {
        match (dy < 0, row >= ROWS) {
            (true, _) => (0..row.min(ROWS)).rev().find(|&r| self.enabled(r)),
            (false, true) => None,
            (false, false) => (row + 1..=CUSTOMIZE).find(|&r| self.enabled(r)),
        }
    }

    /// The other button of the line, to the left (-1) or the right (1).
    pub fn beside(&self, row: usize, dx: i32) -> Option<usize> {
        match row {
            CUSTOMIZE if dx > 0 => Some(RESET).filter(|&r| self.enabled(r)),
            RESET if dx < 0 => Some(CUSTOMIZE),
            _ => None,
        }
    }

    /// The row's value after `n` steps to the right (left: negative). The
    /// switch goes to its other side either way.
    pub fn stepped(&self, row: usize, n: i32) -> i32 {
        let v = self.values[row];
        match row {
            0 => 1 - v,
            VOLUME => {
                // (From 63: 65 or 60.)
                let at = if n > 0 { v.div_euclid(VOLUME_STEP) } else { (v + VOLUME_STEP - 1).div_euclid(VOLUME_STEP) };
                ((at + n) * VOLUME_STEP).clamp(0, 100)
            }
            _ => {
                let all = KEYS[row].values();
                let at = all.iter().position(|&x| x == v).unwrap_or(0) as i32;
                all[(at + n).clamp(0, all.len() as i32 - 1) as usize]
            }
        }
    }
}

/// What a press on a row is for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part {
    /// An arrow: -1 left, 1 right.
    Arrow(i32),
    /// A side of the switch: its value.
    Side(i32),
    Track,
    Customize,
    Reset,
}

fn inside(r: [f32; 4], p: (f32, f32)) -> bool {
    p.0 >= r[0] && p.1 >= r[1] && p.0 < r[0] + r[2] && p.1 < r[1] + r[3]
}

fn row_rect(row: usize) -> [f32; 4] {
    [ROW[0], ROW[1] + STEP * row as f32, ROW[2], ROW[3]]
}

/// Where the box goes around a row.
pub fn box_rect(row: usize) -> [f32; 4] {
    if row >= ROWS {
        return BUTTONS_AT[row - ROWS];
    }
    let [x, y, w, h] = row_rect(row);
    [x + 1.5, y + 1.5, w - 3.0, h - 3.0]
}

/// The row at a point of the screen, whether it can be changed or not.
pub fn row_at(p: (f32, f32)) -> Option<usize> {
    let on = |[x, y, w, h]: [f32; 4]| inside([x, y - BUTTON_MORE, w, h + 2.0 * BUTTON_MORE], p);
    if let Some(i) = BUTTONS_AT.into_iter().position(on) {
        return Some(ROWS + i);
    }
    (0..ROWS).find(|&r| inside(row_rect(r), p))
}

/// What is there to press at a point.
pub fn part_at(p: (f32, f32)) -> Option<(usize, Part)> {
    let row = row_at(p)?;
    let on = |x: f32, w: f32| p.0 >= x && p.0 < x + w;
    let part = match row {
        CUSTOMIZE => Part::Customize,
        RESET => Part::Reset,
        VOLUME if on(TRACK_X - TRACK_MORE, TRACK_W + 2.0 * TRACK_MORE) => Part::Track,
        VOLUME => return None,
        0 if on(SLOT.0, SLOT.1) => Part::Side((p.0 < SLOT.0 + SLOT.1 / 2.0) as i32),
        0 => return None,
        _ if on(ARROWS[0], ARROW_W) => Part::Arrow(-1),
        _ if on(ARROWS[1], ARROW_W) => Part::Arrow(1),
        _ => return None,
    };
    Some((row, part))
}

/// The volume with the knob at `x`.
pub fn volume_at(x: f32) -> i32 {
    ((x - TRACK_X) / TRACK_W * 100.0).round().clamp(0.0, 100.0) as i32
}

/// The actions bar with the box on this row.
pub fn acts(view: &View, sel: Option<usize>) -> Vec<Act> {
    match sel {
        None => vec![Act::Back],
        Some(VOLUME) => vec![Act::Move, Act::Adjust, Act::Back],
        // (Left and right only while both can be chosen.)
        Some(CUSTOMIZE | RESET) => vec![if view.enabled(RESET) { Act::MoveAll } else { Act::Move }, Act::Select, Act::Back],
        Some(_) => vec![Act::Move, Act::Change, Act::Back],
    }
}

fn name(row: usize) -> &'static str {
    match KEYS[row] {
        Key::FullScreen => "Full screen",
        Key::Graphics => "Graphics",
        Key::Sharpness => "Sharpness",
        Key::FrameRate => "Frame rate",
        Key::Laser => "Laser color",
        Key::Volume => "Overall volume",
    }
}

/// A value as its row shows it.
fn text(row: usize, v: i32, auto: i32) -> String {
    match KEYS[row] {
        Key::FullScreen => if v != 0 { "On" } else { "Off" }.into(),
        Key::Graphics => if v == 1 { "Original" } else { "Upscaled" }.into(),
        Key::Sharpness if v == 0 => format!("Auto ({auto}x)"),
        Key::Sharpness => format!("{v}x"),
        Key::FrameRate => format!("{v} fps"),
        Key::Laser => {
            let name = laser::COLOURS[v as usize].0;
            name[..1].to_uppercase() + &name[1..]
        }
        Key::Volume => format!("{v} %"),
    }
}

/// The text under a row's name: where its value comes from.
fn source(view: &View, row: usize) -> Option<String> {
    if row == 0 && view.gaming {
        return Some("Always on in Gaming Mode".into());
    }
    let (v, from) = view.given[row]?;
    Some(match row {
        0 => format!("Starts in {}: set {}", if v != 0 { "full screen" } else { "a window" }, from.text()),
        _ => format!("Set {}", from.text()),
    })
}

/// The line at the bottom, for the row with the box.
fn line(view: &View, sel: Option<usize>, scheme: Scheme) -> &'static str {
    if view.failed {
        return "Couldn't save. These settings last until you close the game.";
    }
    match sel {
        Some(0) if scheme == Scheme::Controller => "Fill the screen, or play in a window.",
        Some(0) if cfg!(target_os = "macos") => "Option+Return switches too.",
        Some(0) => "Alt+Enter switches too.",
        Some(1) => "Upscaled: sharper images made by the setup. Original: as on the iPhone.",
        Some(2) => "Auto fits your screen. Lower it if the game is slow.",
        Some(3) => "20 is the original. The game's speed stays the same.",
        Some(4) => "The beam and the dot when you aim.",
        Some(VOLUME) => "Music, effects and movies together.",
        Some(CUSTOMIZE) => "Choose your own buttons and keys.",
        Some(RESET) => "Puts every setting above back. Your buttons stay.",
        _ => "",
    }
}

fn centred(ui: &mut Vec<Ui>, cx: f32, cy: f32, text: &str, size: f32, c: [f32; 4]) {
    ui.push(Ui::Label((cx - label_width(text, size) / 2.0, cy), text.into(), size, c));
}

/// The value's dark box.
fn slot(ui: &mut Vec<Ui>, y: f32, h: f32) {
    let (x, w) = SLOT;
    ui.push(Ui::RoundRect([x, y, w, h], 2.0, rgba(mul(ACCENT, 0.55), 1.0), rgba(mul(ACCENT, 0.35), 1.0)));
    ui.push(Ui::RoundRect([x + 0.8, y + 0.8, w - 1.6, h - 1.6], 1.4, rgba([0.03, 0.02, 0.012], 1.0), rgba(INK, 1.0)));
}

/// An arrow in its touch area at `x`; at the last value it is grey.
fn arrow(ui: &mut Vec<Ui>, x: f32, cy: f32, left: bool, on: bool) {
    let p = if left { [(18.0, -6.0), (18.0, 6.0), (9.0, 0.0)] } else { [(10.0, -6.0), (10.0, 6.0), (19.0, 0.0)] };
    let (top, bottom) = if on { (rgba(ACCENT_HI, 1.0), rgba(ACCENT, 1.0)) } else { (rgba(GREY, 0.45), rgba(GREY, 0.45)) };
    ui.push(Ui::Poly(p.iter().map(|&(a, b)| (x + a, cy + b)).collect(), top, bottom));
}

/// The laser in a colour: the beam, and the dot it ends in.
fn beam(ui: &mut Vec<Ui>, x: f32, cy: f32, c: Colour) {
    const LEN: f32 = 34.0;
    /// From nothing to its full colour, this far along.
    const FULL: f32 = 0.6;
    const SLICES: usize = 20;
    for (h, a) in [(4.2, 0.22), (1.7, 1.0)] {
        let w = LEN * FULL / SLICES as f32;
        for i in 0..SLICES {
            ui.push(Ui::Rect([x + w * i as f32, cy - h / 2.0, w, h], rgba(c, a * (i as f32 + 0.5) / SLICES as f32)));
        }
        ui.push(Ui::Rect([x + LEN * FULL, cy - h / 2.0, LEN * (1.0 - FULL), h], rgba(c, a)));
    }
    let dot = (x + LEN + 1.0, cy);
    ui.push(Ui::Circle(dot, 4.4, rgba(c, 0.3)));
    ui.push(Ui::Circle(dot, 2.9, rgba(c, 1.0)));
    ui.push(Ui::Circle(dot, 1.3, rgba(mix(c, [1.0; 3], 0.65), 1.0)));
}

fn switch(ui: &mut Vec<Ui>, cy: f32, on: bool) {
    let ((x, w), h) = (SLOT, 18.0);
    let y = cy - h / 2.0;
    slot(ui, y, h);
    let lit = if on { x + 1.6 } else { x + w / 2.0 };
    ui.push(Ui::RoundRect([lit, y + 1.6, w / 2.0 - 1.6, h - 3.2], 1.4, rgba(ACCENT_HI, 1.0), rgba(ACCENT, 1.0)));
    ui.push(Ui::RoundRect([lit + 0.8, y + 2.4, w / 2.0 - 3.2, h - 4.8], 1.0, rgba(mix(FACE, ACCENT, 0.55), 1.0), rgba(mix(FACE, ACCENT, 0.2), 1.0)));
    centred(ui, x + w / 4.0 + 0.5, cy, "On", 14.0, rgba(WHITE, if on { 1.0 } else { 0.5 }));
    centred(ui, x + w * 0.75 - 0.5, cy, "Off", 14.0, rgba(WHITE, if on { 0.5 } else { 1.0 }));
}

fn slider(ui: &mut Vec<Ui>, cy: f32, v: i32) {
    let back = rgba(mul(ACCENT, 0.30), 1.0);
    ui.push(Ui::RoundRect([TRACK_X, cy - 2.0, TRACK_W, 4.0], 2.0, back, back));
    let w = TRACK_W * v as f32 / 100.0;
    if v > 0 {
        ui.push(Ui::RoundRect([TRACK_X, cy - 2.0, w.max(4.0), 4.0], 2.0, rgba(ACCENT_HI, 1.0), rgba(ACCENT, 1.0)));
    }
    let x = TRACK_X + w;
    ui.push(Ui::RoundRect([x - 4.5, cy - 8.0, 9.0, 16.0], 2.5, rgba(PLATE, 1.0), rgba(PLATE, 1.0)));
    ui.push(Ui::RoundRect([x - 3.7, cy - 7.2, 7.4, 14.4], 2.0, rgba(ACCENT_HI, 1.0), rgba(ACCENT, 1.0)));
    ui.push(Ui::Rect([x - 0.4, cy - 4.0, 0.8, 8.0], rgba(PLATE, 0.6)));
    right_label(ui, 414.0, cy, &format!("{v} %"), 14.0, rgba(WHITE, 1.0));
}

fn draw_row(ui: &mut Vec<Ui>, view: &View, row: usize) {
    let r = row_rect(row);
    let [x, y, w, h] = r;
    let (cy, v) = (y + h / 2.0, view.values[row]);
    let on = view.enabled(row);
    let fill = if on { 0.6 } else { 0.35 };
    ui.push(Ui::RoundRect(r, 2.0, rgba(FACE, fill), rgba(INK, fill)));
    ui.push(Ui::Rect([x, y + h - 1.0, w, 1.0], rgba(ACCENT, if on { 0.3 } else { 0.15 })));
    let sub = source(view, row);
    let (size, name_y) = if sub.is_some() { (15.0, y + 10.3) } else { (15.5, cy) };
    ui.push(Ui::Label((x + 10.0, name_y), name(row).into(), size, rgba(WHITE, if on { 1.0 } else { 0.5 })));
    if let Some(sub) = sub {
        ui.push(Ui::Label((x + 10.0, y + 22.3), sub, 11.5, rgba(ACCENT_HI, if on { 0.95 } else { 0.75 })));
    }
    if KEYS[row] == Key::Laser {
        beam(ui, x + 20.0 + label_width(name(row), size), name_y, laser::COLOURS[v as usize].1);
    }
    let (middle, value) = (SLOT.0 + SLOT.1 / 2.0, text(row, v, view.auto));
    if !on {
        centred(ui, middle, cy, &value, 14.0, rgba(WHITE, 0.6));
        return;
    }
    match row {
        0 => return switch(ui, cy, v != 0),
        VOLUME => return slider(ui, cy, v),
        _ => {}
    }
    if view.waits[row] {
        slot(ui, y + 2.5, 15.5);
        centred(ui, middle, y + 10.2, &value, 14.0, rgba(WHITE, 1.0));
        centred(ui, middle, y + 23.3, "after a restart", 11.5, rgba(ACCENT_HI, 1.0));
    } else {
        slot(ui, cy - 9.0, 18.0);
        centred(ui, middle, cy, &value, 14.0, rgba(WHITE, 1.0));
    }
    let all = KEYS[row].values();
    arrow(ui, ARROWS[0], cy, true, all.first() != Some(&v));
    arrow(ui, ARROWS[1], cy, false, all.last() != Some(&v));
}

/// A button of the page, dimmed when it does nothing.
pub fn button(ui: &mut Vec<Ui>, r: [f32; 4], text: &str, on: bool) {
    let [x, y, w, h] = r;
    let a = if on { 1.0 } else { 0.3 };
    ui.push(Ui::RoundRect(r, 3.0, rgba(ACCENT_HI, a), rgba(ACCENT, a)));
    ui.push(Ui::RoundRect([x + 1.0, y + 1.0, w - 2.0, h - 2.5], 2.2, rgba(FACE, 1.0), rgba(INK, 1.0)));
    centred(ui, x + w / 2.0, y + h / 2.0 - 0.3, text, 14.5, rgba(WHITE, if on { 1.0 } else { 0.42 }));
}

/// The panel with its two lines: the same for this page and customize.rs's,
/// which fade over it from one to the other.
pub fn plate() -> Vec<Ui> {
    let [x, y, w, h] = PANEL;
    let (edge, divider) = (rgba(ACCENT_HI, 1.0), rgba(ACCENT_HI, 0.5));
    vec![
        Ui::Rect(PANEL, rgba(INK, 0.95)),
        Ui::Rect([x, y, w, 1.0], edge),
        Ui::Rect([x, y + h - 1.0, w, 1.0], edge),
        Ui::Rect([ROW[0], 32.5, ROW[2], 1.0], divider),
        Ui::Rect([ROW[0], 266.0, ROW[2], 1.0], divider),
    ]
}

/// The page on its panel, with the box on `sel`.
pub fn ui(view: &View, sel: Option<usize>, scheme: Scheme) -> Vec<Ui> {
    let mut ui = vec![Ui::Label((ROW[0], 20.5), "Recomp settings".into(), 17.0, rgba(WHITE, 1.0))];
    for row in 0..ROWS {
        draw_row(&mut ui, view, row);
    }
    for (r, text) in [(CUSTOMIZE, "Customize controls"), (RESET, "Reset to defaults")] {
        button(&mut ui, box_rect(r), text, view.enabled(r));
    }
    ui.push(Ui::Label((ROW[0], 280.0), line(view, sel, scheme).into(), 12.5, rgba(WHITE, 0.9)));
    ui.extend(sel.map(|s| Ui::Select(box_rect(s), 1.0)));
    ui
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFAULTS: View = View { values: [1, 0, 0, 60, 0, 100], given: [None; 6], waits: [false; 6], gaming: false, auto: 4, failed: false };

    #[test]
    fn the_box_goes_over_what_can_be_changed() {
        let v = DEFAULTS;
        // All at their defaults: no Reset. No wrapping round.
        assert_eq!((v.first(), v.next(0, -1), v.next(4, 1), v.next(5, 1)), (Some(0), None, Some(5), Some(CUSTOMIZE)));
        assert_eq!((v.next(CUSTOMIZE, -1), v.next(CUSTOMIZE, 1), v.beside(CUSTOMIZE, 1), acts(&v, Some(CUSTOMIZE))[0]), (Some(5), None, None, Act::Move));
        let mut v = View { values: [1, 0, 0, 60, 2, 100], ..DEFAULTS };
        assert_eq!((v.next(5, 1), v.next(RESET, -1), v.next(RESET, 1)), (Some(CUSTOMIZE), Some(5), None));
        assert_eq!((v.beside(CUSTOMIZE, 1), v.beside(CUSTOMIZE, -1), v.beside(RESET, -1), v.beside(RESET, 1)), (Some(RESET), None, Some(CUSTOMIZE), None));
        assert_eq!(acts(&v, Some(RESET))[0], Act::MoveAll);
        // Set from outside: passed over; only those off their default: no Reset.
        v.given[4] = Some((2, From::Launcher));
        v.given[5] = Some((100, From::Start));
        assert_eq!((v.next(3, 1), v.next(5, -1)), (Some(CUSTOMIZE), Some(3)));
        assert!(!v.enabled(RESET));
        // Gaming Mode.
        v.gaming = true;
        assert_eq!((v.first(), v.next(1, -1)), (Some(1), None));
        v.given = [Some((0, From::Start)); 6];
        assert_eq!(v.first(), Some(CUSTOMIZE));
        // Full screen is never dimmed by a start option, and Reset leaves it.
        v.gaming = false;
        v.values[0] = 0;
        assert!(v.first() == Some(0) && v.next(0, 1) == Some(CUSTOMIZE) && !v.resets(0));
        assert_eq!(acts(&v, None), [Act::Back]);
    }

    #[test]
    fn steps() {
        let mut v = DEFAULTS;
        // The switch flips either way; arrows stop at their ends.
        assert_eq!((v.stepped(0, 1), v.stepped(0, -1)), (0, 0));
        assert_eq!((v.stepped(1, -1), v.stepped(1, 1), v.stepped(2, 1), v.stepped(3, 1), v.stepped(3, -1)), (0, 1, 1, 60, 40));
        v.values[2] = 8;
        assert_eq!((v.stepped(2, 1), v.stepped(2, -1)), (8, 7));
        assert_eq!((v.stepped(VOLUME, 1), v.stepped(VOLUME, -1), v.stepped(VOLUME, -30)), (100, 95, 0));
        v.values[VOLUME] = 63;
        assert_eq!((v.stepped(VOLUME, 1), v.stepped(VOLUME, -1), v.stepped(VOLUME, 2)), (65, 60, 70));
    }

    #[test]
    fn what_a_press_is_for() {
        let cy = |r: usize| 38.5 + 32.0 * r as f32 + 15.0;
        assert_eq!(part_at((300.0, cy(0))), Some((0, Part::Side(1))));
        assert_eq!(part_at((380.0, cy(0))), Some((0, Part::Side(0))));
        assert_eq!(part_at((270.0, cy(2))), Some((2, Part::Arrow(-1))));
        assert_eq!(part_at((413.0, cy(3))), Some((3, Part::Arrow(1))));
        assert_eq!(part_at((340.0, cy(3))), None);
        assert_eq!(part_at((320.0, cy(5))), Some((VOLUME, Part::Track)));
        assert_eq!(part_at((100.0, cy(5))), None);
        assert_eq!((part_at((200.0, 235.0)), part_at((250.0, 235.0)), part_at((240.0, 245.0))), (Some((CUSTOMIZE, Part::Customize)), Some((RESET, Part::Reset)), None));
        assert_eq!((row_at((100.0, cy(5))), row_at((100.0, 250.0)), row_at((20.0, cy(1)))), (Some(5), Some(CUSTOMIZE), None));
        assert_eq!((volume_at(0.0), volume_at(270.0), volume_at(320.4), volume_at(370.0), volume_at(400.0)), (0, 0, 50, 100, 100));
    }

    #[test]
    fn says_where_it_was_set() {
        let mut v = DEFAULTS;
        assert_eq!(source(&v, 0), None);
        v.given[0] = Some((0, From::Launcher));
        v.given[4] = Some((1, From::OptionsTxt));
        v.given[5] = Some((80, From::Start));
        assert_eq!(source(&v, 0).unwrap(), "Starts in a window: set in RecompLauncher");
        assert_eq!((source(&v, 4).unwrap().as_str(), source(&v, 5).unwrap().as_str()), ("Set in options.txt", "Set at start"));
        v.gaming = true;
        assert_eq!(source(&v, 0).unwrap(), "Always on in Gaming Mode");
        assert_eq!((text(2, 0, 3), text(3, 40, 4), text(4, 3, 4), text(5, 60, 4)), ("Auto (3x)".into(), "40 fps".into(), "Yellow".into(), "60 %".into()));
    }
}
