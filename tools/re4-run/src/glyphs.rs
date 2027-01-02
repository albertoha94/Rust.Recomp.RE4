//! The pictures of buttons, keys and the mouse in the port's prompts, bars and
//! pages: what a `Bind` (bindings.rs) looks like on the controller in use or on
//! the player's keyboard. Drawn from their left end, centred on a line.
//!
//! What a key is called comes from the keyboard's layout: the key where a US
//! keyboard has W says Z on a French one. RE4_KEYS="W=Z,A=Q" gives some of them
//! another letter (tests).

use crate::actions::{device, Device, Scheme};
use crate::bindings::{self, Action, Bind, Dir, Group, Mouse, Set, Stick};
use crate::gfx::{label_width, Ui};
use crate::marks;
use crate::palette::{rgba, ACCENT, ACCENT_HI, FACE, INK};
use crate::window::{Button, Scancode as K};

/// A prompt's height, and the text in it (points).
pub const PROMPT: f32 = 13.0;
const KEY_TEXT: f32 = 10.0;
const FACE_TEXT: f32 = 12.0;
/// No keycap is wider.
const CAP_MAX: f32 = 40.0;
/// A bumper, a trigger, L3 and the like.
const PILL_W: f32 = 17.0;
/// Between two buttons side by side.
pub const PILL_GAP: f32 = 2.0;
/// Between two keys of which either one does it ("Q / E"), and between keys
/// that go together (W A S D).
const EITHER_GAP: f32 = 8.0;
const TOGETHER_GAP: f32 = 1.5;
/// A stick's cap; with arrows beside it.
const CAP_W: f32 = 13.4;
const STICK_W: f32 = 19.4;
/// The unlit parts of the D-pad.
const GREY: [f32; 3] = [0.40, 0.31, 0.24];

const DIRS: [Dir; 4] = [Dir::Up, Dir::Down, Dir::Left, Dir::Right];

#[derive(Clone, PartialEq, Debug)]
pub enum Glyph {
    /// A keycap with its name.
    Key(String),
    /// An arrow key.
    ArrowKey(Dir),
    /// A round face button, by its printed letter (PS5: its shape).
    Face(&'static str),
    /// View (two overlapping windows), Create, Minus; Menu, Options, Plus.
    View,
    Menu,
    /// A bumper, a trigger, a stick's press, a back button.
    Pill(&'static str),
    /// The D-pad with some of its arms lit (up, down, left, right).
    Dpad([bool; 4]),
    /// One arm of it, pressed.
    Arm(Dir),
    /// A stick ("L", "R"); with an up and a down arrow; pushed one way.
    Stick(&'static str),
    StickUpDown(&'static str),
    Tilt(&'static str, Dir),
    /// The PS5 touchpad, pressed.
    Touchpad,
    MouseButton(Mouse),
    /// The wheel: both ways, or one.
    Wheel,
    WheelTo(bool),
    /// The mouse moved sideways.
    MouseMoves,
    Text(String, f32),
    /// A key that isn't there.
    Dash,
    /// Side by side, with this gap; with "/" between them.
    Row(f32, Vec<Glyph>),
    Either(Vec<Glyph>),
}

impl Glyph {
    pub fn key(name: &str) -> Glyph {
        Glyph::Key(name.into())
    }

    pub fn text(text: &str, size: f32) -> Glyph {
        Glyph::Text(text.into(), size)
    }

    /// Keys that go together, without a word between them.
    pub fn together(keys: Vec<Glyph>) -> Glyph {
        Glyph::Row(TOGETHER_GAP, keys)
    }

    pub fn w(&self) -> f32 {
        let sum = |v: &[Glyph], gap: f32| v.iter().map(Glyph::w).sum::<f32>() + (v.len() as f32 - 1.0) * gap;
        match self {
            Glyph::Key(name) => key_w(name),
            Glyph::Pill(_) | Glyph::Touchpad => PILL_W,
            Glyph::Stick(_) => CAP_W,
            Glyph::StickUpDown(_) | Glyph::Tilt(..) => STICK_W,
            Glyph::MouseButton(Mouse::Side1 | Mouse::Side2) => 19.5,
            Glyph::MouseButton(_) => 10.0,
            Glyph::Wheel | Glyph::WheelTo(_) => 16.0,
            Glyph::MouseMoves => 22.0,
            Glyph::Text(t, size) => label_width(t, *size),
            Glyph::Row(gap, v) => sum(v, *gap),
            Glyph::Either(v) => sum(v, EITHER_GAP),
            Glyph::Dash | Glyph::ArrowKey(_) | Glyph::Face(_) | Glyph::View | Glyph::Menu | Glyph::Dpad(_) | Glyph::Arm(_) => PROMPT,
        }
    }

    /// From `x` on, its middle at `cy`.
    pub fn draw(&self, ui: &mut Vec<Ui>, x: f32, cy: f32) {
        let hi = rgba(ACCENT_HI, 1.0);
        match self {
            Glyph::Key(name) => keycap(ui, name, [x, cy - PROMPT / 2.0, key_w(name), PROMPT]),
            Glyph::ArrowKey(d) => {
                keycap(ui, "", [x, cy - PROMPT / 2.0, PROMPT, PROMPT]);
                turned(ui, (x + PROMPT / 2.0, cy - 0.5), *d, &[(0.0, -2.8), (2.8, 1.8), (-2.8, 1.8)], hi);
            }
            Glyph::Pill(name) => keycap(ui, name, [x, cy - PROMPT / 2.0 + 1.0, PILL_W, PROMPT - 2.0]),
            Glyph::Face(_) | Glyph::View | Glyph::Menu => round(ui, self, (x + PROMPT / 2.0, cy)),
            Glyph::Dpad(on) => dpad(ui, (x + PROMPT / 2.0, cy), *on),
            Glyph::Arm(d) => arm(ui, (x + PROMPT / 2.0, cy), *d),
            Glyph::Stick(name) => stick(ui, x, cy, name),
            Glyph::StickUpDown(name) => {
                stick(ui, x, cy, name);
                up_down(ui, x + 14.8, cy);
            }
            Glyph::Tilt(name, d) => {
                let left = *d == Dir::Left;
                stick(ui, if left { x + 6.0 } else { x }, cy, name);
                turned(ui, (if left { x + 2.4 } else { x + 16.8 }, cy), *d, &[(0.0, -3.0), (3.0, 2.2), (-3.0, 2.2)], hi);
            }
            Glyph::Touchpad => {
                ui.push(Ui::RoundRect([x, cy - 5.5, 17.0, 11.0], 2.6, hi, rgba(ACCENT, 1.0)));
                ui.push(Ui::RoundRect([x + 1.0, cy - 4.5, 15.0, 9.0], 1.9, rgba(FACE, 1.0), rgba(INK, 1.0)));
                for (r, c) in [(2.9, ACCENT), (2.0, INK), (1.3, ACCENT_HI)] {
                    ui.push(Ui::Circle((x + 8.5, cy), r, rgba(c, 1.0)));
                }
            }
            Glyph::MouseButton(m) => mouse_button(ui, x, cy, *m),
            Glyph::Wheel => {
                mouse(ui, x, cy, true);
                up_down(ui, x + 11.4, cy);
            }
            Glyph::WheelTo(up) => {
                mouse(ui, x, cy, true);
                crate::achievements_ui::arrow(ui, x + 11.4, cy - 1.8, 4.6, 3.6, *up);
            }
            Glyph::MouseMoves => {
                mouse(ui, x + 6.0, cy, false);
                for (tip, back) in [(x, 3.4), (x + 22.0, -3.4)] {
                    ui.push(Ui::Poly(vec![(tip, cy), (tip + back, cy - 2.6), (tip + back, cy + 2.6)], hi, hi));
                }
            }
            Glyph::Text(t, size) => ui.push(Ui::Label((x, cy), t.clone(), *size, hi)),
            Glyph::Dash => ui.push(Ui::Rect([x + 3.0, cy - 0.5, 7.0, 1.0], rgba(crate::palette::WHITE, 0.35))),
            Glyph::Row(gap, v) => {
                let mut x = x;
                for g in v {
                    g.draw(ui, x, cy);
                    x += g.w() + gap;
                }
            }
            Glyph::Either(v) => {
                let mut x = x;
                for (i, g) in v.iter().enumerate() {
                    if i > 0 {
                        ui.push(Ui::Label((x + 2.0, cy), "/".into(), KEY_TEXT, hi));
                        x += EITHER_GAP;
                    }
                    g.draw(ui, x, cy);
                    x += g.w();
                }
            }
        }
    }

    /// Centred on `c`, `size` points high (a prompt beside a picture of the
    /// game's): drawn at its own size and scaled.
    pub fn at(&self, c: (f32, f32), size: f32) -> Vec<Ui> {
        let mut ui = Vec::new();
        self.draw(&mut ui, -self.w() / 2.0, 0.0);
        ui.into_iter().map(|u| u.scaled(size / PROMPT, c)).collect()
    }
}

/// A shape that points up, turned to `d`, around `c`.
fn turned(ui: &mut Vec<Ui>, c: (f32, f32), d: Dir, shape: &[(f32, f32)], colour: [f32; 4]) {
    let turn = |&(u, v): &(f32, f32)| match d {
        Dir::Up => (c.0 + u, c.1 + v),
        Dir::Down => (c.0 - u, c.1 - v),
        Dir::Right => (c.0 - v, c.1 + u),
        Dir::Left => (c.0 + v, c.1 - u),
    };
    ui.push(Ui::Poly(shape.iter().map(turn).collect(), colour, colour));
}

/// A key's text size: one letter a little bigger (the game's font draws
/// some capitals ornate: E read as B at 10 points).
fn key_text(k: &str) -> f32 {
    if k.chars().count() == 1 { FACE_TEXT } else { KEY_TEXT }
}

fn key_w(k: &str) -> f32 {
    if sign(k).is_some() {
        return PROMPT;
    }
    (label_width(k, key_text(k)) + 6.0).max(PROMPT)
}

/// A key's name that isn't in the font's letters: one sign, drawn (marks.rs).
fn sign(name: &str) -> Option<char> {
    let mut all = name.chars();
    let c = all.next().filter(|_| all.next().is_none())?;
    let font = crate::font::get();
    let has = |c: char| font.as_ref().is_none_or(|f| f.has(c));
    (!has(c) && marks::known(c, &has)).then_some(c)
}

/// A key: an orange keycap with its name.
pub fn keycap(ui: &mut Vec<Ui>, name: &str, r: [f32; 4]) {
    ui.push(Ui::RoundRect(r, 2.5, rgba(ACCENT_HI, 1.0), rgba(ACCENT, 1.0)));
    ui.push(Ui::RoundRect([r[0] + 1.0, r[1] + 1.0, r[2] - 2.0, r[3] - 2.5], 1.8, rgba(FACE, 1.0), rgba(INK, 1.0)));
    if name.is_empty() {
        return;
    }
    if let Some(c) = sign(name) {
        marks::draw(ui, c, (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0 - 0.5), FACE_TEXT);
        return;
    }
    let t = key_text(name);
    let w = label_width(name, t);
    ui.push(Ui::Label((r[0] + (r[2] - w) / 2.0, r[1] + r[3] / 2.0 - 0.5), name.into(), t, rgba(ACCENT_HI, 1.0)));
}

/// The up and down arrows beside a symbol, centred on `cy`.
fn up_down(ui: &mut Vec<Ui>, x: f32, cy: f32) {
    crate::achievements_ui::arrow(ui, x, cy - 5.0, 4.6, 3.6, true);
    crate::achievements_ui::arrow(ui, x, cy + 1.4, 4.6, 3.6, false);
}

/// The mouse's body, from `x`.
fn mouse_body(ui: &mut Vec<Ui>, x: f32, cy: f32) {
    let y = cy - 7.0;
    ui.push(Ui::RoundRect([x, y, 10.0, 14.0], 4.5, rgba(ACCENT_HI, 1.0), rgba(ACCENT, 1.0)));
    ui.push(Ui::RoundRect([x + 1.0, y + 1.0, 8.0, 12.0], 3.6, [0.17, 0.11, 0.06, 1.0], rgba(INK, 1.0)));
}

/// The mouse with its wheel (lit), from `x`.
pub fn mouse(ui: &mut Vec<Ui>, x: f32, cy: f32, lit: bool) {
    let (y, ink) = (cy - 7.0, rgba(INK, 1.0));
    let wheel = rgba(if lit { ACCENT_HI } else { GREY }, 1.0);
    mouse_body(ui, x, cy);
    ui.push(Ui::Rect([x + 1.0, y + 6.6, 8.0, 0.7], rgba(ACCENT_HI, 0.8)));
    ui.push(Ui::RoundRect([x + 3.6, y + 1.6, 2.8, 5.6], 1.4, ink, ink));
    ui.push(Ui::RoundRect([x + 4.0, y + 2.0, 2.0, 4.8], 1.0, wheel, wheel));
}

/// The mouse with one of its buttons lit; the side ones stand out at its left,
/// with their number beside it.
fn mouse_button(ui: &mut Vec<Ui>, x: f32, cy: f32, m: Mouse) {
    let (y, hi, ink) = (cy - 7.0, rgba(ACCENT_HI, 1.0), rgba(INK, 1.0));
    match m {
        Mouse::Middle => mouse(ui, x, cy, true),
        Mouse::Left | Mouse::Right => {
            mouse_body(ui, x, cy);
            // Its corner of the body: an arc, then down to the line.
            let left = m == Mouse::Left;
            let (cx, from) = if left { (x + 4.6, 180.0) } else { (x + 5.4, 270.0) };
            let mut p: Vec<(f32, f32)> = (0..=8)
                .map(|i| {
                    let a = (from + 90.0 * i as f32 / 8.0_f32).to_radians();
                    (cx + 3.6 * a.cos(), y + 4.6 + 3.6 * a.sin())
                })
                .collect();
            let (outer, inner) = if left { (x + 1.0, cx) } else { (x + 9.0, cx) };
            p.extend(if left { [(inner, y + 6.6), (outer, y + 6.6)] } else { [(outer, y + 6.6), (inner, y + 6.6)] });
            ui.push(Ui::Poly(p, hi, hi));
            ui.push(Ui::Rect([x + 1.0, y + 6.6, 8.0, 0.7], rgba(ACCENT_HI, 0.8)));
            ui.push(Ui::Rect([x + 4.6, y + 1.0, 0.8, 5.6], ink));
        }
        Mouse::Side1 | Mouse::Side2 => {
            let (o, n) = (x + 3.0, if m == Mouse::Side1 { 1 } else { 2 });
            mouse_body(ui, o, cy);
            ui.push(Ui::Rect([o + 1.0, y + 6.6, 8.0, 0.7], rgba(ACCENT_HI, 0.8)));
            let dim = rgba(crate::achievements_ui::mul(GREY, 0.8), 1.0);
            for (i, top) in [(2, cy - 4.6), (1, cy + 0.4)] {
                if i == n {
                    ui.push(Ui::RoundRect([o - 3.6, top - 0.7, 6.0, 5.6], 1.6, ink, ink));
                    ui.push(Ui::RoundRect([o - 3.0, top, 4.8, 4.2], 1.2, hi, hi));
                } else {
                    ui.push(Ui::RoundRect([o - 1.6, top + 0.6, 2.0, 3.0], 0.8, dim, dim));
                }
            }
            ui.push(Ui::RoundRect([o + 3.6, y + 1.6, 2.8, 5.6], 1.4, ink, ink));
            ui.push(Ui::RoundRect([o + 4.0, y + 2.0, 2.0, 4.8], 1.0, rgba(GREY, 1.0), rgba(GREY, 1.0)));
            ui.push(Ui::Label((o + 11.6, cy), n.to_string(), 15.0, hi));
        }
    }
}

/// A stick's cap with its letter, as on the controls picture, from `x`.
fn stick(ui: &mut Vec<Ui>, x: f32, cy: f32, name: &str) {
    let (c, k) = ((x + 6.7, cy), 6.7 / 7.0);
    for (r, col) in [(7.0, ACCENT_HI), (5.8, INK), (4.6, ACCENT), (3.8, INK)] {
        ui.push(Ui::Circle(c, r * k, rgba(col, 1.0)));
    }
    ui.push(Ui::Label((c.0 - label_width(name, 9.0) / 2.0, cy), name.into(), 9.0, rgba(ACCENT_HI, 1.0)));
}

/// The D-pad with some arms lit, centred on `c`.
fn dpad(ui: &mut Vec<Ui>, c: (f32, f32), on: [bool; 4]) {
    let k = PROMPT / 14.0;
    let (q, e, half) = (4.62 * k, 4.99 * k, PROMPT / 2.0);
    let (grey, hi) = (rgba(GREY, 1.0), rgba(ACCENT_HI, 1.0));
    ui.push(Ui::RoundRect([c.0 - half, c.1 - q / 2.0, PROMPT, q], 1.2, grey, grey));
    ui.push(Ui::RoundRect([c.0 - q / 2.0, c.1 - half, q, PROMPT], 1.2, grey, grey));
    for (d, _) in DIRS.into_iter().zip(on).filter(|a| a.1) {
        let arm = match d {
            Dir::Up => [c.0 - q / 2.0, c.1 - half, q, e],
            Dir::Down => [c.0 - q / 2.0, c.1 + (half - e), q, e],
            Dir::Left => [c.0 - half, c.1 - q / 2.0, e, q],
            Dir::Right => [c.0 + (half - e), c.1 - q / 2.0, e, q],
        };
        ui.push(Ui::RoundRect(arm, 1.0, hi, hi));
    }
    ui.push(Ui::Rect([c.0 - q / 2.0, c.1 - q / 2.0, q, q], grey));
}

/// One arm of the D-pad: a dark edge, a dimmer cross, the pressed arm bigger
/// and pointed (it must be told from the others at 13 points).
fn arm(ui: &mut Vec<Ui>, c: (f32, f32), d: Dir) {
    const Q: f32 = 4.4;
    let (ink, dim) = (rgba(INK, 1.0), rgba(crate::achievements_ui::mul(GREY, 0.8), 1.0));
    ui.push(Ui::RoundRect([c.0 - 7.5, c.1 - Q / 2.0 - 1.0, 15.0, Q + 2.0], 2.0, ink, ink));
    ui.push(Ui::RoundRect([c.0 - Q / 2.0 - 1.0, c.1 - 7.5, Q + 2.0, 15.0], 2.0, ink, ink));
    ui.push(Ui::RoundRect([c.0 - 6.5, c.1 - Q / 2.0, 13.0, Q], 1.2, dim, dim));
    ui.push(Ui::RoundRect([c.0 - Q / 2.0, c.1 - 6.5, Q, 13.0], 1.2, dim, dim));
    turned(ui, c, d, &[(-4.0, -0.8), (-4.0, -5.2), (0.0, -8.3), (4.0, -5.2), (4.0, -0.8)], ink);
    turned(ui, c, d, &[(-3.1, -1.6), (-3.1, -4.9), (0.0, -7.1), (3.1, -4.9), (3.1, -1.6)], rgba(ACCENT_HI, 1.0));
}

/// A round button: an orange disc with a dark centre and its symbol
/// (the controller in use's: PS5 shapes, Create / Options, Minus / Plus).
fn round(ui: &mut Vec<Ui>, g: &Glyph, c: (f32, f32)) {
    use crate::controls_art as art;
    let own = match (device(), g) {
        (Device::Ps5, Glyph::Face("A")) => Some(art::GLYPH_PS5_A),
        (Device::Ps5, Glyph::Face("B")) => Some(art::GLYPH_PS5_B),
        (Device::Ps5, Glyph::Face("X")) => Some(art::GLYPH_PS5_X),
        (Device::Ps5, Glyph::Face("Y")) => Some(art::GLYPH_PS5_Y),
        (Device::Ps5, Glyph::View) => Some(art::GLYPH_PS5_VIEW),
        (Device::Ps5, Glyph::Menu) => Some(art::GLYPH_PS5_MENU),
        (Device::Switch, Glyph::View) => Some(art::GLYPH_SWITCH_VIEW),
        (Device::Switch, Glyph::Menu) => Some(art::GLYPH_SWITCH_MENU),
        _ => None,
    };
    if let Some(shapes) = own {
        ui.extend(crate::controls::draw(shapes, c, 1.0));
        return;
    }
    let r = PROMPT / 2.0;
    let hi = rgba(ACCENT_HI, 1.0);
    ui.push(Ui::Circle(c, r, hi));
    ui.push(Ui::Circle(c, r - 1.2, rgba(INK, 1.0)));
    match g {
        Glyph::Face(letter) => {
            let w = label_width(letter, FACE_TEXT);
            ui.push(Ui::Label((c.0 - w / 2.0, c.1), letter.to_string(), FACE_TEXT, hi));
        }
        Glyph::View => {
            // Two overlapping window outlines.
            for (dx, dy) in [(-1.3, -1.3), (1.3, 1.3)] {
                let f = [c.0 + dx - 2.0, c.1 + dy - 1.6, 4.0, 3.2];
                ui.push(Ui::Rect(f, rgba(INK, 1.0)));
                // (Not `Ui::Frame`: that one can't fade.)
                let ([x, y, w, h], t) = (f, 0.8);
                for r in [[x, y, w, t], [x, y + h - t, w, t], [x, y, t, h], [x + w - t, y, t, h]] {
                    ui.push(Ui::Rect(r, hi));
                }
            }
        }
        _ => {
            for dy in [-1.6, 0.0, 1.6] {
                ui.push(Ui::Rect([c.0 - 2.4, c.1 + dy - 0.4, 4.8, 0.8], hi));
            }
        }
    }
}

// ---- What a button is.

/// A stick's press or a back button, by the name printed or used for it.
fn extra(b: Button) -> Option<&'static str> {
    // (SDL's paddles: 1 upper right, 2 upper left, 3 lower right, 4 lower left.)
    Some(match (b, device() == Device::Deck) {
        (Button::LeftStick, _) => "L3",
        (Button::RightStick, _) => "R3",
        (Button::Paddle1, true) => "R4",
        (Button::Paddle2, true) => "L4",
        (Button::Paddle3, true) => "R5",
        (Button::Paddle4, true) => "L5",
        (Button::Paddle1, false) => "P1",
        (Button::Paddle2, false) => "P3",
        (Button::Paddle3, false) => "P2",
        (Button::Paddle4, false) => "P4",
        _ => return None,
    })
}

/// A controller's button by its name on it: what is printed on the controller in
/// use (in play X and Y are places: `bindings::printed`).
fn letter(b: Button, group: Group) -> Option<&'static str> {
    Some(match bindings::printed(b, group, device() == Device::Switch) {
        Button::A => "A",
        Button::B => "B",
        Button::X => "X",
        Button::Y => "Y",
        _ => return None,
    })
}

/// The stick that doesn't move Leon.
fn other_stick() -> &'static str {
    if bindings::now().of(Set::Controller).stick() == Stick::Left { "R" } else { "L" }
}

/// The picture of a button, a key, or a part of the mouse, for an action of
/// this group.
pub fn of(b: Bind, group: Group) -> Glyph {
    match b {
        Bind::Button(b) => match b {
            Button::Back => Glyph::View,
            Button::Start => Glyph::Menu,
            Button::LeftShoulder => Glyph::Pill(device().pill("LB")),
            Button::RightShoulder => Glyph::Pill(device().pill("RB")),
            Button::DPadUp => Glyph::Arm(Dir::Up),
            Button::DPadDown => Glyph::Arm(Dir::Down),
            Button::DPadLeft => Glyph::Arm(Dir::Left),
            Button::DPadRight => Glyph::Arm(Dir::Right),
            Button::Touchpad => Glyph::Touchpad,
            b => letter(b, group).map(Glyph::Face).or(extra(b).map(Glyph::Pill)).unwrap_or(Glyph::Dash),
        },
        Bind::LeftTrigger => Glyph::Pill(device().pill("LT")),
        Bind::RightTrigger => Glyph::Pill(device().pill("RT")),
        Bind::OtherStick(d) => Glyph::Tilt(other_stick(), d),
        Bind::Key(k) => key(k),
        Bind::Mouse(m) => Glyph::MouseButton(m),
        Bind::WheelUp => Glyph::WheelTo(true),
        Bind::WheelDown => Glyph::WheelTo(false),
    }
}

/// Two buttons that go together (a page back and on, zoom in and out): one
/// picture where there is one for the pair.
pub fn pair(a: Option<Bind>, b: Option<Bind>, group: Group) -> Option<Glyph> {
    use Bind::{Key, OtherStick, WheelDown, WheelUp};
    let (a, b) = match (a, b) {
        (Some(a), Some(b)) => (a, b),
        (a, b) => return a.or(b).map(|b| of(b, group)),
    };
    let arm = |b| match b {
        Bind::Button(Button::DPadUp) => Some(0),
        Bind::Button(Button::DPadDown) => Some(1),
        Bind::Button(Button::DPadLeft) => Some(2),
        Bind::Button(Button::DPadRight) => Some(3),
        _ => None,
    };
    if let (Some(x), Some(y)) = (arm(a), arm(b)) {
        return Some(Glyph::Dpad(std::array::from_fn(|i| i == x || i == y)));
    }
    Some(match (a, b) {
        (WheelUp, WheelDown) | (WheelDown, WheelUp) => Glyph::Wheel,
        (OtherStick(Dir::Up), OtherStick(Dir::Down)) | (OtherStick(Dir::Down), OtherStick(Dir::Up)) => Glyph::StickUpDown(other_stick()),
        (Key(_) | Bind::Mouse(_) | WheelUp | WheelDown, _) => Glyph::Either(vec![of(a, group), of(b, group)]),
        _ => Glyph::Row(PILL_GAP, vec![of(a, group), of(b, group)]),
    })
}

/// The scheme's set of buttons.
pub fn set(scheme: Scheme) -> Set {
    match scheme {
        Scheme::Controller => Set::Controller,
        Scheme::Keyboard => Set::Keyboard,
    }
}

/// An action's prompt: its main button, or the second if the controller in use
/// doesn't have that. None: it has none.
pub fn action(scheme: Scheme, a: Action) -> Option<Glyph> {
    bindings::now().of(set(scheme)).prompt(a).map(|b| of(b, a.group()))
}

pub fn actions(scheme: Scheme, a: Action, b: Action) -> Option<Glyph> {
    let now = bindings::now();
    let one = |a| now.of(set(scheme)).prompt(a);
    pair(one(a), one(b), a.group())
}

/// What takes in the "Take ...?" and message windows: the player's action
/// button, or A / Enter when it has none that works there (B is No).
pub fn take(scheme: Scheme) -> Glyph {
    let b = bindings::now().of(set(scheme)).takes_now().next();
    b.map(|b| of(b, Group::Play)).unwrap_or_else(|| match scheme {
        Scheme::Controller => Glyph::Face("A"),
        Scheme::Keyboard => Glyph::key("Enter"),
    })
}

/// What uses the item in the "Take ...?" window (None: nothing of its own).
pub fn use_item(scheme: Scheme) -> Option<Glyph> {
    let b = bindings::now().of(set(scheme)).uses_now(device() == Device::Switch);
    b.first().map(|&b| of(b, Group::Menus))
}

// ---- Keys.

/// A key's picture: its name on the player's keyboard, or an arrow.
pub fn key(k: K) -> Glyph {
    match k {
        K::Up => Glyph::ArrowKey(Dir::Up),
        K::Down => Glyph::ArrowKey(Dir::Down),
        K::Left => Glyph::ArrowKey(Dir::Left),
        K::Right => Glyph::ArrowKey(Dir::Right),
        k => Glyph::Key(key_name(k)),
    }
}

/// What a key is called on its cap: what the player's keyboard has there, or a
/// name. Only letters of the game's font and signs marks.rs draws; no two keys
/// that can be chosen are called the same.
pub fn key_name(k: K) -> String {
    let font = crate::font::get();
    let has = |c: char| font.as_ref().is_none_or(|f| f.has(c));
    let name = if WRITING.contains(&k) {
        // (The whole keyboard is looked at for one key: kept while it's the same.)
        type Kept = (Vec<Option<char>>, bool, Vec<String>);
        static KEPT: std::sync::Mutex<Option<Kept>> = std::sync::Mutex::new(None);
        let printed: Vec<Option<char>> = WRITING.iter().map(|&k| test_layout(k.name()).or_else(|| crate::window::printed_on(k))).collect();
        let mut kept = KEPT.lock().unwrap();
        if kept.as_ref().is_none_or(|(p, f, _)| (p, *f) != (&printed, font.is_some())) {
            let names = writing_names(&printed, &has);
            *kept = Some((printed, font.is_some(), names));
        }
        WRITING.iter().position(|&w| w == k).and_then(|i| Some(kept.as_ref()?.2[i].clone())).unwrap_or_default()
    } else {
        named(k, mac_keys())
    };
    // (Before the game's font is there: the stand-in is twice as wide.)
    fit(&name, &has, |n| if font.is_some() { key_w(n) } else { 0.0 })
}

/// The keys that write something: what is on them is the layout's.
const WRITING: [K; 51] = [
    K::A, K::B, K::C, K::D, K::E, K::F, K::G, K::H, K::I, K::J, K::K, K::L, K::M, K::N, K::O, K::P, K::Q, K::R, K::S, K::T, K::U, K::V, K::W, K::X, K::Y, K::Z,
    K::_1, K::_2, K::_3, K::_4, K::_5, K::_6, K::_7, K::_8, K::_9, K::_0,
    K::Minus, K::Equals, K::LeftBracket, K::RightBracket, K::Backslash, K::NonUsHash, K::Semicolon, K::Apostrophe, K::Grave, K::Comma, K::Period, K::Slash,
    K::NonUsBackslash, K::International1, K::International3,
];

/// The names of `WRITING`, from what the layout prints on them. First the keys
/// whose sign can be shown, then the others: the US one, if no key has that, or a
/// word.
/// (A key that waits for a letter, an accent: SDL gives the accent itself on
/// Windows and macOS, on Linux the US keyboard's sign there.)
fn writing_names(printed: &[Option<char>], has: &dyn Fn(char) -> bool) -> Vec<String> {
    let shown = |c: char| !c.is_whitespace() && !c.is_control() && (has(c) || marks::known(c, has));
    let mut names: Vec<String> = vec![String::new(); WRITING.len()];
    for i in 0..WRITING.len() {
        let Some(c) = printed.get(i).copied().flatten() else { continue };
        let c = marks::alone(c);
        // The capital, as keycaps have it, or the letter itself if another key
        // has that (Turkish i).
        let mut upper = c.to_uppercase();
        let capital = upper.next().filter(|_| upper.next().is_none());
        let name = capital.into_iter().chain([c]).filter(|&c| shown(c)).map(String::from).find(|n| !names.contains(n));
        names[i] = name.unwrap_or_default();
    }
    for i in 0..WRITING.len() {
        if names[i].is_empty() {
            let us = WRITING[i].name();
            let one = us.chars().count() == 1 && us.chars().all(shown) && !names.iter().any(|n| n == us);
            names[i] = if one { us.into() } else { word(WRITING[i]) };
        }
    }
    names
}

/// A writing key without a sign of its own.
fn word(k: K) -> String {
    match k {
        K::NonUsBackslash => "ISO key",
        K::NonUsHash => "Hash",
        K::International1 => "Int 1",
        K::International3 => "Int 3",
        K::Minus => "Minus",
        K::Equals => "Equals",
        K::LeftBracket => "L Bracket",
        K::RightBracket => "R Bracket",
        K::Backslash => "Backslash",
        K::Semicolon => "Semicolon",
        K::Apostrophe => "Quote",
        K::Grave => "Grave",
        K::Comma => "Comma",
        K::Period => "Period",
        K::Slash => "Slash",
        k => return format!("Key {}", k.name()),
    }
    .into()
}

/// The keyboard is a Mac's: its Backspace says "delete". (RE4_MAC_KEYS=1: tests.)
pub fn mac_keys() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| cfg!(target_os = "macos") || std::env::var_os("RE4_MAC_KEYS").is_some())
}

/// RE4_KEYS: the layout's letter on a US key.
fn test_layout(us: &str) -> Option<char> {
    static KEYS: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    let list = KEYS.get_or_init(|| std::env::var("RE4_KEYS").ok()).as_ref()?;
    // (The "=" key's own entry: "==+".)
    let entry = |e: &'static str| e.char_indices().skip(1).find(|c| c.1 == '=').map(|(i, _)| (&e[..i], &e[i + 1..]));
    list.split(',').filter_map(entry).find(|e| e.0 == us)?.1.chars().next()
}

/// A key that writes nothing: SDL's name, or a shorter one.
fn named(k: K, mac: bool) -> String {
    match k {
        K::Return => "Enter",
        K::Escape => "Esc",
        // (Never "Del": that is the other one's elsewhere.)
        K::Backspace if mac => "delete",
        K::Delete if mac => "fwd delete",
        K::Backspace => "Bksp",
        K::Delete => "Del",
        K::Insert => "Ins",
        K::PageUp => "PgUp",
        K::PageDown => "PgDn",
        K::LShift => "L Shift",
        K::RShift => "R Shift",
        K::LCtrl => "L Ctrl",
        K::RCtrl => "R Ctrl",
        K::ScrollLock => "ScrLk",
        K::NumLockClear => "NumLk",
        K::Application => "Menu",
        K::Menu => "Menu 2",
        k => return long(k.name()),
    }
    .into()
}

/// SDL's longer names, and those with signs the font lacks.
fn long(name: &str) -> String {
    if let Some(pad) = name.strip_prefix("Keypad ") {
        let pad = match pad {
            "<" => "Less",
            ">" => "More",
            "^" => "Power",
            "{" => "Open",
            "}" => "Close",
            "|" => "Or",
            "||" => "Or 2",
            "= (AS400)" => "= 2",
            "Backspace" => "Bksp",
            "MemStore" => "MS",
            "MemRecall" => "MR",
            "MemClear" => "MC",
            "MemAdd" => "M+",
            "MemSubtract" => "M-",
            "MemMultiply" => "M*",
            "MemDivide" => "M/",
            "ClearEntry" => "CE",
            "Hexadecimal" => "Hex",
            "Decimal" => "Dec",
            "Binary" => "Bin",
            "Octal" => "Oct",
            p => p,
        };
        return format!("Num {pad}");
    }
    for (long, short) in [("International ", "Int "), ("Language ", "Lang "), ("AC ", "Web ")] {
        if let Some(n) = name.strip_prefix(long) {
            let n = match n {
                "Properties" => "Info",
                "Bookmarks" => "Marks",
                "Forward" => "Fwd",
                n => n,
            };
            return format!("{short}{n}");
        }
    }
    match name {
        "Clear / Again" => "Clear 2",
        "ThousandsSeparator" => "Thousands",
        "DecimalSeparator" => "Decimal",
        "CurrencyUnit" => "Currency",
        "CurrencySubUnit" => "Cents",
        "ChannelUp" => "Chan Up",
        "ChannelDown" => "Chan Down",
        n => n,
    }
    .into()
}

/// A name with only what the font has, as much of it as a cap takes. (For names
/// none of the above knows.)
fn fit(name: &str, has: &dyn Fn(char) -> bool, wide: impl Fn(&str) -> f32) -> String {
    let mut all = name.chars();
    if let (Some(c), None) = (all.next(), all.next()) {
        if marks::known(c, has) {
            return name.into();
        }
    }
    let mut name: String = name.chars().filter(|&c| has(c)).collect();
    while name.chars().count() > 1 && wide(&name) > CAP_MAX {
        name.pop();
    }
    match name.trim_end() {
        "" => "Key".into(),
        n => n.into(),
    }
}

/// Both places of an action as its row in the keyboard's list has them: "Shift"
/// for the two of them.
pub fn both(places: [Option<Bind>; 2]) -> Vec<Glyph> {
    let shifts = [Some(Bind::Key(K::LShift)), Some(Bind::Key(K::RShift))];
    if places == shifts || places == [shifts[1], shifts[0]] {
        return vec![Glyph::key("Shift")];
    }
    places.into_iter().flatten().map(|b| of(b, Group::Play)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_names() {
        assert_eq!((key_name(K::LShift).as_str(), key_name(K::Kp5).as_str(), key_name(K::PageDown).as_str()), ("L Shift", "Num 5", "PgDn"));
        assert_eq!(key_name(K::KpEnter), "Num Enter");
        assert_eq!((key_name(K::W).as_str(), key_name(K::F1).as_str(), key_name(K::Tab).as_str()), ("W", "F1", "Tab"));
        assert_eq!(key(K::Left), Glyph::ArrowKey(Dir::Left));
    }

    /// The characters of the game's menu font.
    fn font_has(c: char) -> bool {
        c.is_ascii_graphic() && !"<>[\\]^_`{|}~".contains(c) || c == ' ' || "¡¢£©ª®°º¿ÆÇÑØßæçñøŐőŒœŠšŸŽž–‘’“”„…™→∞".contains(c) || "ÀÁÂÃÄÅÈÉÊËÌÍÎÏÒÓÔÕÖÙÚÛÜÝÞàáâãäåèéêëìíîïòóôõöùúûüýþÿ".contains(c)
    }

    /// At least as wide as the game's font draws a name on a cap.
    fn font_w(name: &str) -> f32 {
        let texels = |c: char| match c {
            'i' | 'j' | 'l' | 'f' | 't' | 'r' | 'I' | ' ' | ',' | '.' => 5.0,
            'm' | 'w' | '*' | '%' => 10.0,
            c if c.is_ascii_lowercase() || c.is_ascii_digit() => 7.0,
            _ => 9.0,
        };
        name.chars().map(texels).sum::<f32>() * 10.0 / 25.0 + 6.0
    }

    /// The keys in the order of a layout's rows below: under Esc, then the letters'
    /// three rows, then the one beside the left Shift.
    const ROWS: [&[K]; 5] = [
        &[K::Grave, K::_1, K::_2, K::_3, K::_4, K::_5, K::_6, K::_7, K::_8, K::_9, K::_0, K::Minus, K::Equals],
        &[K::Q, K::W, K::E, K::R, K::T, K::Y, K::U, K::I, K::O, K::P, K::LeftBracket, K::RightBracket, K::Backslash],
        &[K::A, K::S, K::D, K::F, K::G, K::H, K::J, K::K, K::L, K::Semicolon, K::Apostrophe],
        &[K::Z, K::X, K::C, K::V, K::B, K::N, K::M, K::Comma, K::Period, K::Slash],
        &[K::NonUsBackslash],
    ];

    fn printed(rows: [&str; 5]) -> Vec<Option<char>> {
        let mut v = vec![None; WRITING.len()];
        for (keys, row) in ROWS.iter().zip(rows) {
            for (k, c) in keys.iter().zip(row.chars()) {
                v[WRITING.iter().position(|w| w == k).unwrap()] = Some(c).filter(|&c| c != '\0');
            }
        }
        v
    }

    const LATIN_AMERICAN: [&str; 5] = ["|1234567890'¿", "qwertyuiop´+}", "asdfghjklñ{", "zxcvbnm,.-", "<"];

    fn name_in(rows: [&str; 5], k: K) -> String {
        writing_names(&printed(rows), &font_has)[WRITING.iter().position(|&w| w == k).unwrap()].clone()
    }

    /// Every key that can be chosen, on many layouts: its cap has a name, all of
    /// it in the font or drawn, it fits, and no other key has the same.
    #[test]
    fn every_key_can_be_read() {
        let layouts: [(&str, [&str; 5]); 21] = [
            ("US", ["`1234567890-=", "qwertyuiop[]\\", "asdfghjkl;'", "zxcvbnm,./", "\\"]),
            ("UK", ["`1234567890-=", "qwertyuiop[]#", "asdfghjkl;'", "zxcvbnm,./", "\\"]),
            ("UK, Mac", ["§1234567890-=", "qwertyuiop[]\\", "asdfghjkl;'", "zxcvbnm,./", "`"]),
            ("Latin American", LATIN_AMERICAN),
            // (Dead keys: Linux.)
            ("Latin American, Linux", ["|1234567890'¿", "qwertyuiop[+}", "asdfghjklñ{", "zxcvbnm,.-", "<"]),
            ("Spanish", ["º1234567890'¡", "qwertyuiop`+ç", "asdfghjklñ´", "zxcvbnm,.-", "<"]),
            ("French", ["²&é\"'(-è_çà)=", "azertyuiop^$*", "qsdfghjklmù", "wxcvbn,;:!", "<"]),
            ("French, digits", ["²1234567890)=", "azertyuiop\u{302}$*", "qsdfghjklmù", "wxcvbn,;:!", "<"]),
            ("French, Mac", ["@&é\"'(§è!çà)-", "azertyuiop^$`", "qsdfghjklmù", "wxcvbn,;:=", "<"]),
            ("BEPO", ["$\"«»()@+-/*=%", "bépoè^vdljzwê", "auie,ctsrnm", "àyx.k'qghf", "ç"]),
            ("German", ["^1234567890ß´", "qwertzuiopü+#", "asdfghjklöä", "yxcvbnm,.-", "<"]),
            ("Swiss", ["§1234567890'^", "qwertzuiopü¨$", "asdfghjklöä", "yxcvbnm,.-", "<"]),
            ("Portuguese", ["\\1234567890'«", "qwertyuiop+´~", "asdfghjklçº", "zxcvbnm,.-", "<"]),
            ("Russian", ["ё1234567890-=", "йцукенгшщзхъ\\", "фывапролджэ", "ячсмитьбю.", "/"]),
            ("Czech", [";+ěščřžýáíé=´", "qwertzuiopú)¨", "asdfghjklů§", "yxcvbnm,.-", "\\"]),
            ("Hungarian", ["0123456789öüó", "qwertzuiopőúű", "asdfghjkléá", "yxcvbnm,.-", "í"]),
            ("Turkish", ["\"1234567890*-", "qwertyuıopğü,", "asdfghjklşi", "zxcvbnmöç.", "<"]),
            ("Polish 214", ["˛1234567890+'", "qwertzuiopżśó", "asdfghjklłą", "yxcvbnm,.-", "<"]),
            ("Greek", [";1234567890-=", ";ςερτυθιοπ[]\\", "ασδφγηξκλ΄'", "ζχψωβνμ,./", "<"]),
            ("nothing", ["", "", "", "", ""]),
            ("unknown", ["\u{fffd}\u{fffd}\u{fffd}", "ろろろ\t \u{8}", "", "", ""]),
        ];
        let table = bindings::Table::new(Set::Keyboard);
        let keys: Vec<K> = (0..512).filter_map(K::from_i32).filter(|&k| table.check(Action::Act, Bind::Key(k)).is_ok() || matches!(k, K::W | K::NonUsHash)).collect();
        assert!(keys.len() > 180);
        for (layout, rows) in layouts {
            let writing = writing_names(&printed(rows), &font_has);
            for mac in [false, true] {
                let mut seen: std::collections::HashMap<String, K> = std::collections::HashMap::new();
                for &k in &keys {
                    let full = WRITING.iter().position(|&w| w == k).map_or_else(|| named(k, mac), |i| writing[i].clone());
                    let n = fit(&full, &font_has, font_w);
                    assert_eq!(n, full, "{layout}: {k:?} is cut");
                    let one = n.chars().count() == 1 && marks::known(n.chars().next().unwrap(), &font_has);
                    assert!(!n.trim().is_empty() && (one || n.chars().all(font_has)), "{layout}: {k:?} {n:?}");
                    assert!(one || font_w(&n) <= CAP_MAX, "{layout}: {k:?} {n:?}");
                    if let Some(o) = seen.insert(n.clone(), k) {
                        panic!("{layout}: {o:?} and {k:?} are both {n:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn letters_and_signs_of_a_layout() {
        let la = |k| name_in(LATIN_AMERICAN, k);
        // The Mac tester's: the accent, the braces, the key beside Shift.
        assert_eq!([K::LeftBracket, K::Backslash, K::Apostrophe, K::NonUsBackslash, K::Minus, K::Semicolon].map(la), ["´", "}", "{", "<", "'", "Ñ"]);
        // Two keys with the same sign, a sign nobody can show, a US sign another key has.
        let us = ["`1234567890-=", "qwertyuiop[]\\", "asdfghjkl;'", "zxcvbnm,./", "\\"];
        assert_eq!([K::Backslash, K::NonUsBackslash].map(|k| name_in(us, k)), ["\\", "ISO key"]);
        assert_eq!(name_in(["ろ1234567890-`", "", "", "", ""], K::Grave), "Grave");
        // Turkish: both i.
        let tr = ["", "qwertyuıop", "asdfghjklşi", "", ""];
        assert_eq!([K::I, K::Apostrophe, K::Semicolon].map(|k| name_in(tr, k)), ["I", "i", "Ş"]);
        // (No capital of its own as one letter.)
        assert_eq!(name_in(["^1234567890ß", "", "", "", ""], K::Minus), "ß");
    }

    #[test]
    fn a_macs_delete_keys() {
        assert_eq!((named(K::Backspace, true), named(K::Delete, true)), ("delete".into(), "fwd delete".into()));
        assert_eq!((named(K::Backspace, false), named(K::Delete, false)), ("Bksp".into(), "Del".into()));
    }

    #[test]
    fn pairs() {
        use Bind::{OtherStick, WheelDown, WheelUp};
        let g = Group::Play;
        let arm = |b| Some(Bind::Button(b));
        assert_eq!(pair(Some(WheelUp), Some(WheelDown), g), Some(Glyph::Wheel));
        assert_eq!(pair(Some(OtherStick(Dir::Up)), Some(OtherStick(Dir::Down)), g), Some(Glyph::StickUpDown("R")));
        assert_eq!(pair(arm(Button::DPadUp), arm(Button::DPadDown), g), Some(Glyph::Dpad([true, true, false, false])));
        assert_eq!(pair(None, Some(WheelDown), g), Some(Glyph::WheelTo(false)));
        assert_eq!(pair(None, None, g), None);
        let keys = pair(Some(Bind::Key(K::Q)), Some(Bind::Key(K::F2)), g);
        assert_eq!(keys, Some(Glyph::Either(vec![Glyph::key("Q"), Glyph::key("F2")])));
    }

    #[test]
    fn two_shifts_are_one() {
        assert_eq!(both([Some(Bind::Key(K::RShift)), Some(Bind::Key(K::LShift))]), [Glyph::key("Shift")]);
        assert_eq!(both([Some(Bind::Key(K::LShift)), None]), [Glyph::key("L Shift")]);
        assert_eq!(both([None, None]), []);
    }
}
