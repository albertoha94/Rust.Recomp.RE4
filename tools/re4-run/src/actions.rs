//! The available-actions bar: bottom left in every menu, what the controller
//! or the keyboard does there ("(A) Select  (B) Back  (View) Help"), for the
//! control scheme in use (the device that sent the last input). Drawn in the
//! port's palette (palette.rs) with the game's own font: a see-through dark
//! plate with an orange underline and orange prompts. lyt.rs moves any game
//! button under it up, out of its way. Its prompts are reused by the
//! interact prompt in gameplay (`prompt`).
//!
//! Ported from RE:VS (its UI handoff, 2026-12-04).

use crate::gfx::{label_width, Ui};
use crate::palette::{rgba, ACCENT, ACCENT_HI, FACE, INK, WHITE};
use std::sync::atomic::{AtomicU8, Ordering};

/// Which device the prompts are drawn for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Scheme {
    #[default]
    Keyboard,
    Controller,
}

/// Which controller the prompts and the controls picture are drawn for:
/// the one that sent the last controller input (window.rs `set_device`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Device {
    #[default]
    Xbox,
    /// PlayStation (DualSense, DualShock): shapes, Create / Options, L1 R1 L2 R2.
    Ps5,
    /// Nintendo Switch (2) Pro: letters (SDL reports the printed letter:
    /// SDL_GAMECONTROLLER_USE_BUTTON_LABELS is on by default), Minus / Plus,
    /// L R ZL ZR.
    Switch,
    /// Steam Deck: Xbox letters (A B X Y in the same places), View / Menu,
    /// L1 R1 L2 R2.
    Deck,
}

static DEVICE: AtomicU8 = AtomicU8::new(0);

impl Device {
    /// The device a controller is, from its SDL name and USB ids.
    pub fn of(name: &str, vendor: Option<u16>, product: Option<u16>) -> Device {
        Device::of_on(name, vendor, product, on_deck())
    }

    /// The same, knowing whether this machine is a Steam Deck: there the
    /// Deck's own controls are Valve's controller (28de:1205) or Steam's
    /// virtual pad (vendor 28de too, an Xbox 360 pad to SDL).
    fn of_on(name: &str, vendor: Option<u16>, product: Option<u16>, on_deck: bool) -> Device {
        let n = name.to_ascii_lowercase();
        match vendor {
            Some(0x054C) => Device::Ps5,
            Some(0x057E) => Device::Switch,
            Some(0x28DE) if product == Some(0x1205) || on_deck => Device::Deck,
            _ if n.contains("steam deck") => Device::Deck,
            _ if n.contains("dualsense") || n.contains("ps5") || n.contains("ps4") || n.contains("playstation") => Device::Ps5,
            _ if n.contains("nintendo") || n.contains("switch") => Device::Switch,
            _ => Device::Xbox,
        }
    }

    /// Its name for an Xbox bumper or trigger.
    pub fn pill(self, xbox: &'static str) -> &'static str {
        match (self, xbox) {
            (Device::Ps5 | Device::Deck, "LB") => "L1",
            (Device::Ps5 | Device::Deck, "RB") => "R1",
            (Device::Ps5 | Device::Deck, "LT") => "L2",
            (Device::Ps5 | Device::Deck, "RT") => "R2",
            (Device::Switch, "LB") => "L",
            (Device::Switch, "RB") => "R",
            (Device::Switch, "LT") => "ZL",
            (Device::Switch, "RT") => "ZR",
            _ => xbox,
        }
    }
}

/// Steam's Gaming Mode: its own compositor has the screen, and every game fills
/// it. RE4_GAMING_MODE=1 says so (tests).
pub fn gaming_mode() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let is = |name: &str, want: &str| std::env::var(name).is_ok_and(|v| v.split(':').any(|p| p.eq_ignore_ascii_case(want)));
        is("RE4_GAMING_MODE", "1") || cfg!(target_os = "linux") && is("XDG_CURRENT_DESKTOP", "gamescope")
    })
}

/// Running on a Steam Deck: the machine is one (DMI product Jupiter: LCD,
/// Galileo: OLED), or Steam says so (SteamDeck=1, not always set). Linux
/// only; checked once.
fn on_deck() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        cfg!(target_os = "linux")
            && (std::env::var("SteamDeck").is_ok_and(|v| v == "1")
                || std::fs::read_to_string("/sys/devices/virtual/dmi/id/product_name")
                    .is_ok_and(|n| matches!(n.trim(), "Jupiter" | "Galileo")))
    })
}

/// The controller in use (RE4_DEVICE=xbox / ps5 / switch / deck forces one,
/// for test runs without that controller).
pub fn device() -> Device {
    static FORCED: std::sync::OnceLock<Option<Device>> = std::sync::OnceLock::new();
    let forced = FORCED.get_or_init(|| match std::env::var("RE4_DEVICE").ok()?.to_ascii_lowercase().as_str() {
        "xbox" => Some(Device::Xbox),
        "ps5" => Some(Device::Ps5),
        "switch" => Some(Device::Switch),
        "deck" => Some(Device::Deck),
        _ => None,
    });
    if let Some(d) = *forced {
        return d;
    }
    match DEVICE.load(Ordering::Relaxed) {
        1 => Device::Ps5,
        2 => Device::Switch,
        3 => Device::Deck,
        _ => Device::Xbox,
    }
}

/// A controller of this kind sent input.
pub fn set_device(d: Device) {
    let old = DEVICE.swap(d as u8, Ordering::Relaxed);
    if old != d as u8 {
        println!("controller: {d:?}");
    }
}

/// One action on the bar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Select,
    Back,
    /// Instead of Back on the main menu: closes the game.
    Quit,
    Help,
    /// `BtnOK` is enabled: Menu presses it (Enter does, on it).
    Ok,
    /// The inventory's categories (a page control).
    Page,
    /// The Map page: the map moves.
    MoveMap,
    /// The chapter lists' mode button (`BtnMode`: Story / Mercenaries).
    Mode,
    /// The difficulty screen: one easier, one harder (its arrows).
    Difficulty,
    /// Cutscenes and message windows: the next line (`BtnNext`).
    Next,
    /// Cutscenes and message windows: skip (`BtnSkip`).
    Skip,
    /// The inventory's item menu: Use (`BtnUse`), Combine (`BtnComb`).
    /// Equip and Discard have no key of their own: the menu's buttons only
    /// (the user, 2026-12-20).
    Use,
    Combine,
    /// The achievements list: up and down a row.
    Move,
    /// Looking through a scope: zoom in and out.
    Zoom,
    /// The options pages: left and right on a slider, and on a switch or a
    /// value between arrows.
    Adjust,
    Change,
}

impl Act {
    /// Its place on the bar, the same on every screen: what moves and turns
    /// pages, then what is chosen and done there, Help, the way out last.
    fn place(self) -> u8 {
        match self {
            Act::Move | Act::MoveMap => 0,
            Act::Page | Act::Mode | Act::Difficulty => 1,
            Act::Adjust | Act::Change | Act::Zoom => 2,
            Act::Select | Act::Next => 3,
            Act::Ok => 4,
            Act::Use => 5,
            Act::Combine => 6,
            Act::Help => 8,
            Act::Back | Act::Skip | Act::Quit => 9,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Act::Select => "Select",
            Act::Back => "Back",
            Act::Quit => "Quit",
            Act::Help => "Help",
            Act::Ok => "OK",
            Act::Page => "Page",
            Act::MoveMap => "Move",
            Act::Mode => "Mode",
            Act::Difficulty => "Difficulty",
            Act::Next => "Next",
            Act::Skip => "Skip",
            Act::Use => "Use",
            Act::Combine => "Combine",
            Act::Move => "Move",
            Act::Zoom => "Zoom",
            Act::Adjust => "Adjust",
            Act::Change => "Change",
        }
    }

    /// Its controller button.
    fn pad(self) -> Pad {
        match self {
            Act::Select | Act::Next => Pad::Face("A"),
            Act::Back | Act::Quit | Act::Skip => Pad::Face("B"),
            Act::Help => Pad::View,
            Act::Ok => Pad::Menu,
            Act::Page | Act::Mode | Act::Difficulty => Pad::Bumpers,
            Act::Use => Pad::Pill("RT"),
            Act::Combine => Pad::Face("X"),
            Act::Move => Pad::Dpad,
            Act::MoveMap => Pad::LeftStick,
            Act::Zoom => Pad::RightStick,
            Act::Adjust | Act::Change => Pad::DpadSides,
        }
    }

    /// Its keys (several: either one, shown "Q / E"; none: not on the
    /// keyboard's bar).
    fn keys(self) -> &'static [&'static str] {
        match self {
            Act::Select => &["Enter"],
            // Cutscenes and message windows: E, the gameplay action key.
            Act::Next => &["E"],
            Act::Back | Act::Quit | Act::Skip => &["Esc"],
            Act::Help => &["F1"],
            Act::Ok => &[],
            Act::Page | Act::Mode | Act::Difficulty => &["Q", "E"],
            Act::Use => &["1"],
            Act::Combine => &["2"],
            Act::Move => &["W", "S"],
            Act::MoveMap => &["W", "A", "S", "D"],
            // The mouse wheel: `WHEEL`, not a key.
            Act::Zoom => &[WHEEL],
            Act::Adjust | Act::Change => &["A", "D"],
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Pad {
    /// A round face button with its letter.
    Face(&'static str),
    /// View (two overlapping windows).
    View,
    /// Menu (three lines).
    Menu,
    /// LB and RB, two small pills.
    Bumpers,
    /// One bumper or trigger, a small pill.
    Pill(&'static str),
    /// The D-pad, up and down lit.
    Dpad,
    /// The D-pad, left and right lit.
    DpadSides,
    /// The right stick, with an up and a down arrow.
    RightStick,
    /// The left stick.
    LeftStick,
}

/// In `Act::keys`: the mouse, its wheel lit, with an up and a down arrow.
const WHEEL: &str = "\u{1}wheel";
const WHEEL_W: f32 = 16.0;
const STICK_W: f32 = 19.4;
const CAP_W: f32 = 13.4;
/// Between two keys of which either one does it ("Q / E"), and between the
/// four that go together (W A S D).
const EITHER_GAP: f32 = 8.0;
const TOGETHER_GAP: f32 = 1.5;
/// The unlit parts of the D-pad.
const GREY: [f32; 3] = [0.40, 0.31, 0.24];

/// Bumper pill width (points) and the space between the two.
const PILL_W: f32 = 17.0;
const PILL_GAP: f32 = 2.0;

fn pad_w(p: Pad) -> f32 {
    match p {
        Pad::Bumpers => 2.0 * PILL_W + PILL_GAP,
        Pad::Pill(_) => PILL_W,
        Pad::RightStick => STICK_W,
        Pad::LeftStick => CAP_W,
        _ => PROMPT,
    }
}

/// Bar height, margin from the screen's edge, text size, prompt size (points).
pub const H: f32 = 18.0;
const MARGIN: f32 = 4.0;
const TEXT: f32 = 13.0;
const KEY_TEXT: f32 = 10.0;
const FACE_TEXT: f32 = 12.0;
pub(crate) const PROMPT: f32 = 13.0;
/// Space inside the plate's ends, between a prompt and its label, between actions.
const PAD_X: f32 = 6.0;
const GAP_IN: f32 = 3.0;
const GAP: f32 = 9.0;

/// Space between an action's keys.
fn key_gap(a: Act) -> f32 {
    if a == Act::MoveMap { TOGETHER_GAP } else { EITHER_GAP }
}

/// Width of a prompt.
fn prompt_w(scheme: Scheme, a: Act) -> f32 {
    match scheme {
        Scheme::Controller => pad_w(a.pad()),
        Scheme::Keyboard => {
            let keys = a.keys();
            keys.iter().map(|k| key_w(k)).sum::<f32>() + (keys.len() as f32 - 1.0) * key_gap(a)
        }
    }
}

/// A key's text size: one letter a little bigger (the game's font draws
/// some capitals ornate: E read as B at 10 points).
fn key_text(k: &str) -> f32 {
    if k.chars().count() == 1 { FACE_TEXT } else { KEY_TEXT }
}

fn key_w(k: &str) -> f32 {
    if k == WHEEL {
        return WHEEL_W;
    }
    (label_width(k, key_text(k)) + 6.0).max(PROMPT)
}

/// The actions the scheme has a button for, in the bar's order.
fn shown(scheme: Scheme, acts: &[Act]) -> Vec<Act> {
    let mut acts: Vec<Act> = acts.iter().copied().filter(|a| scheme == Scheme::Controller || !a.keys().is_empty()).collect();
    acts.sort_by_key(|a| a.place());
    acts
}

/// The screen is there and can be used: something to choose, set or move (a
/// page or an item menu on its way in or out has Back, Help or Page only).
pub fn whole(acts: &[Act]) -> bool {
    acts.iter().any(|a| matches!(a, Act::Select | Act::Next | Act::Adjust | Act::Change | Act::MoveMap))
}

/// The bar's rectangle (x, y, w, h) for these actions.
pub fn rect(scheme: Scheme, acts: &[Act]) -> Option<[f32; 4]> {
    let acts = &shown(scheme, acts)[..];
    if acts.is_empty() {
        return None;
    }
    let w: f32 = acts.iter().map(|&a| prompt_w(scheme, a) + GAP_IN + label_width(a.label(), TEXT)).sum::<f32>()
        + GAP * (acts.len() as f32 - 1.0)
        + 2.0 * PAD_X;
    Some([MARGIN, 320.0 - MARGIN - H, w, H])
}

/// The bar to draw.
pub fn frame(scheme: Scheme, acts: &[Act]) -> Vec<Ui> {
    let Some(r) = rect(scheme, acts) else { return Vec::new() };
    let acts = &shown(scheme, acts)[..];
    let mut ui = vec![Ui::Rect(r, rgba(INK, 0.5)), Ui::Rect([r[0], r[1] + r[3] - 1.0, r[2], 1.0], rgba(ACCENT_HI, 1.0))];
    let cy = r[1] + (r[3] - 1.0) / 2.0;
    let mut x = r[0] + PAD_X;
    for &a in acts {
        match scheme {
            Scheme::Controller => match a.pad() {
                Pad::Bumpers => {
                    for (i, name) in ["LB", "RB"].into_iter().enumerate() {
                        let r = [x + i as f32 * (PILL_W + PILL_GAP), cy - PROMPT / 2.0 + 1.0, PILL_W, PROMPT - 2.0];
                        keycap(&mut ui, device().pill(name), r);
                    }
                }
                Pad::Pill(name) => keycap(&mut ui, device().pill(name), [x, cy - PROMPT / 2.0 + 1.0, PILL_W, PROMPT - 2.0]),
                Pad::RightStick => {
                    stick(&mut ui, x, cy, "R");
                    up_down(&mut ui, x + 14.8, cy);
                }
                Pad::LeftStick => stick(&mut ui, x, cy, "L"),
                p => pad_prompt(&mut ui, p, (x + PROMPT / 2.0, cy)),
            },
            Scheme::Keyboard => {
                let mut kx = x;
                for (i, k) in a.keys().iter().enumerate() {
                    if i > 0 {
                        if key_gap(a) == EITHER_GAP {
                            ui.push(Ui::Label((kx + 2.0, cy), "/".into(), KEY_TEXT, rgba(ACCENT_HI, 1.0)));
                        }
                        kx += key_gap(a);
                    }
                    let w = key_w(k);
                    if *k == WHEEL {
                        mouse(&mut ui, kx, cy);
                        up_down(&mut ui, kx + 11.4, cy);
                    } else {
                        keycap(&mut ui, k, [kx, cy - PROMPT / 2.0, w, PROMPT]);
                    }
                    kx += w;
                }
            }
        }
        x += prompt_w(scheme, a) + GAP_IN;
        ui.push(Ui::Label((x, cy), a.label().into(), TEXT, rgba(WHITE, 1.0)));
        x += label_width(a.label(), TEXT) + GAP;
    }
    ui
}

/// The up and down arrows beside a symbol, centred on `cy`.
fn up_down(ui: &mut Vec<Ui>, x: f32, cy: f32) {
    crate::achievements_ui::arrow(ui, x, cy - 5.0, 4.6, 3.6, true);
    crate::achievements_ui::arrow(ui, x, cy + 1.4, 4.6, 3.6, false);
}

/// The mouse with its wheel lit, from `x`.
fn mouse(ui: &mut Vec<Ui>, x: f32, cy: f32) {
    let (y, hi, ink) = (cy - 7.0, rgba(ACCENT_HI, 1.0), rgba(INK, 1.0));
    ui.push(Ui::RoundRect([x, y, 10.0, 14.0], 4.5, hi, rgba(ACCENT, 1.0)));
    ui.push(Ui::RoundRect([x + 1.0, y + 1.0, 8.0, 12.0], 3.6, [0.17, 0.11, 0.06, 1.0], ink));
    ui.push(Ui::Rect([x + 1.0, y + 6.6, 8.0, 0.7], rgba(ACCENT_HI, 0.8)));
    ui.push(Ui::RoundRect([x + 3.6, y + 1.6, 2.8, 5.6], 1.4, ink, ink));
    ui.push(Ui::RoundRect([x + 4.0, y + 2.0, 2.0, 4.8], 1.0, hi, hi));
}

/// A stick's cap with its letter, as on the controls picture, from `x`.
fn stick(ui: &mut Vec<Ui>, x: f32, cy: f32, name: &str) {
    let (c, k) = ((x + 6.7, cy), 6.7 / 7.0);
    for (r, col) in [(7.0, ACCENT_HI), (5.8, INK), (4.6, ACCENT), (3.8, INK)] {
        ui.push(Ui::Circle(c, r * k, rgba(col, 1.0)));
    }
    ui.push(Ui::Label((c.0 - label_width(name, 9.0) / 2.0, cy), name.into(), 9.0, rgba(ACCENT_HI, 1.0)));
}

/// The D-pad with up and down lit (`sides`: left and right), centred on `c`.
fn dpad(ui: &mut Vec<Ui>, c: (f32, f32), sides: bool) {
    let k = PROMPT / 14.0;
    let (q, e, half) = (4.62 * k, 4.99 * k, PROMPT / 2.0);
    let (grey, hi) = (rgba(GREY, 1.0), rgba(ACCENT_HI, 1.0));
    ui.push(Ui::RoundRect([c.0 - half, c.1 - q / 2.0, PROMPT, q], 1.2, grey, grey));
    ui.push(Ui::RoundRect([c.0 - q / 2.0, c.1 - half, q, PROMPT], 1.2, grey, grey));
    for start in [-half, half - e] {
        let arm = if sides { [c.0 + start, c.1 - q / 2.0, e, q] } else { [c.0 - q / 2.0, c.1 + start, q, e] };
        ui.push(Ui::RoundRect(arm, 1.0, hi, hi));
    }
    ui.push(Ui::Rect([c.0 - q / 2.0, c.1 - q / 2.0, q, q], grey));
}

/// A controller button: an orange disc with a dark centre and its symbol
/// (the controller in use's: PS5 shapes, Create / Options, Minus / Plus).
pub(crate) fn pad_prompt(ui: &mut Vec<Ui>, p: Pad, c: (f32, f32)) {
    use crate::controls_art as art;
    if matches!(p, Pad::Dpad | Pad::DpadSides) {
        dpad(ui, c, matches!(p, Pad::DpadSides));
        return;
    }
    let own = match (device(), p) {
        (Device::Ps5, Pad::Face("A")) => Some(art::GLYPH_PS5_A),
        (Device::Ps5, Pad::Face("B")) => Some(art::GLYPH_PS5_B),
        (Device::Ps5, Pad::Face("X")) => Some(art::GLYPH_PS5_X),
        (Device::Ps5, Pad::Face("Y")) => Some(art::GLYPH_PS5_Y),
        (Device::Ps5, Pad::View) => Some(art::GLYPH_PS5_VIEW),
        (Device::Ps5, Pad::Menu) => Some(art::GLYPH_PS5_MENU),
        (Device::Switch, Pad::View) => Some(art::GLYPH_SWITCH_VIEW),
        (Device::Switch, Pad::Menu) => Some(art::GLYPH_SWITCH_MENU),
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
    match p {
        Pad::Face(letter) => {
            let w = label_width(letter, FACE_TEXT);
            ui.push(Ui::Label((c.0 - w / 2.0, c.1), letter.into(), FACE_TEXT, hi));
        }
        Pad::View => {
            // Two overlapping window outlines.
            for (dx, dy) in [(-1.3, -1.3), (1.3, 1.3)] {
                let f = [c.0 + dx - 2.0, c.1 + dy - 1.6, 4.0, 3.2];
                ui.push(Ui::Rect(f, rgba(INK, 1.0)));
                ui.push(Ui::Frame(f, ACCENT_HI, 0.8));
            }
        }
        Pad::Menu => {
            for dy in [-1.6, 0.0, 1.6] {
                ui.push(Ui::Rect([c.0 - 2.4, c.1 + dy - 0.4, 4.8, 0.8], hi));
            }
        }
        Pad::Bumpers | Pad::Pill(_) | Pad::Dpad | Pad::DpadSides | Pad::RightStick | Pad::LeftStick => {}
    }
}

/// A key: an orange keycap with its name.
pub(crate) fn keycap(ui: &mut Vec<Ui>, name: &str, r: [f32; 4]) {
    ui.push(Ui::RoundRect(r, 2.5, rgba(ACCENT_HI, 1.0), rgba(ACCENT, 1.0)));
    ui.push(Ui::RoundRect([r[0] + 1.0, r[1] + 1.0, r[2] - 2.0, r[3] - 2.5], 1.8, rgba(FACE, 1.0), rgba(INK, 1.0)));
    let t = key_text(name);
    let w = label_width(name, t);
    ui.push(Ui::Label((r[0] + (r[2] - w) / 2.0, r[1] + r[3] / 2.0 - 0.5), name.into(), t, rgba(ACCENT_HI, 1.0)));
}

/// One key or button prompt in the bar's style, `size` points tall,
/// centred on `c` (the interact prompt, lyt.rs `event_icon`): drawn at the
/// bar's size and scaled up.
pub fn prompt(scheme: Scheme, key: &str, face: &'static str, c: (f32, f32), size: f32) -> Vec<Ui> {
    prompt_pad(scheme, key, Pad::Face(face), c, size)
}

/// `prompt` with any controller button.
pub(crate) fn prompt_pad(scheme: Scheme, key: &str, pad: Pad, c: (f32, f32), size: f32) -> Vec<Ui> {
    let mut ui = Vec::new();
    match (scheme, pad) {
        (Scheme::Controller, Pad::Pill(name)) => keycap(&mut ui, device().pill(name), [-PILL_W / 2.0, 1.0 - PROMPT / 2.0, PILL_W, PROMPT - 2.0]),
        (Scheme::Controller, _) => pad_prompt(&mut ui, pad, (0.0, 0.0)),
        (Scheme::Keyboard, _) => {
            let w = key_w(key);
            keycap(&mut ui, key, [-w / 2.0, -PROMPT / 2.0, w, PROMPT]);
        }
    }
    let k = size / PROMPT;
    ui.into_iter().map(|u| u.scaled(k, c)).collect()
}

/// The Map page's zoom in (`up`) or out, centred on `c`, `k` times the bar's
/// size: the right or left trigger, or the mouse with its wheel lit and an
/// arrow the way to turn it.
pub(crate) fn zoom_key(scheme: Scheme, up: bool, c: (f32, f32), k: f32) -> Vec<Ui> {
    if scheme == Scheme::Controller {
        return prompt_pad(scheme, "", Pad::Pill(if up { "RT" } else { "LT" }), c, PROMPT * k);
    }
    let mut ui = Vec::new();
    mouse(&mut ui, -5.0, 0.0);
    crate::achievements_ui::arrow(&mut ui, -2.8, if up { -13.0 } else { 8.8 }, 5.6, 4.2, up);
    ui.into_iter().map(|u| u.scaled(k, c)).collect()
}

/// A line of text in the game's font, `size` points high, centred on `c`,
/// in the palette's bright accent, `fade` its opacity (the title's line).
pub fn centred_label(text: &str, c: (f32, f32), size: f32, fade: f32) -> Vec<Ui> {
    let w = label_width(text, size);
    vec![Ui::Label((c.0 - w / 2.0, c.1), text.into(), size, rgba(ACCENT_HI, fade))]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_fits_and_grows() {
        let one = rect(Scheme::Controller, &[Act::Select]).unwrap();
        let three = rect(Scheme::Controller, &[Act::Select, Act::Back, Act::Help]).unwrap();
        assert!(three[2] > one[2]);
        assert_eq!(one[1] + one[3], 320.0 - MARGIN);
        assert!(rect(Scheme::Keyboard, &[]).is_none());
    }

    #[test]
    fn whole_bars() {
        assert!(whole(&[Act::Select, Act::Back]) && whole(&[Act::MoveMap, Act::Page, Act::Help, Act::Back]));
        assert!(!whole(&[Act::Help, Act::Back]) && !whole(&[Act::Page]) && !whole(&[]));
    }

    /// Every kind of screen, whatever order input.rs finds its actions in.
    #[test]
    fn bar_order() {
        use Act::*;
        let screens: &[&[Act]] = &[
            &[Select, Quit],                              // main menu
            &[Mode, Select, Help, Back],                  // chapter lists
            &[Page, Select, Back],                        // inventory
            &[Select, Use, Combine, Help, Back],          // item menu
            &[Select, Help, Back],                        // a weapon's
            &[MoveMap, Page, Help, Back],                 // map
            &[Page, Select, Help, Back],                  // options in a pause
            &[Page, Adjust, Back],                        // a slider
            &[Change, Back],                              // a switch
            &[Difficulty, Select, Ok, Back],              // difficulty
            &[Next, Skip],                                // cutscene
            &[Move, Page, Back],                          // achievements
        ];
        for want in screens {
            for turn in 0..want.len() {
                let mut found = want.to_vec();
                found.rotate_left(turn);
                for found in [found.clone(), found.into_iter().rev().collect()] {
                    assert_eq!(shown(Scheme::Controller, &found), *want);
                    // The keyboard: the same, without the OK button's.
                    let keys: Vec<Act> = want.iter().copied().filter(|&a| a != Ok).collect();
                    assert_eq!(shown(Scheme::Keyboard, &found), keys);
                    assert_eq!(rect(Scheme::Controller, &found), rect(Scheme::Controller, want));
                }
            }
        }
    }
}

#[cfg(test)]
mod device_tests {
    use super::*;

    #[test]
    fn devices() {
        assert_eq!(Device::of("PS5 Controller", Some(0x054C), Some(0x0CE6)), Device::Ps5);
        assert_eq!(Device::of("Nintendo Switch Pro Controller", Some(0x057E), Some(0x2009)), Device::Switch);
        assert_eq!(Device::of("Xbox Series X Controller", Some(0x045E), Some(0x0B12)), Device::Xbox);
        assert_eq!(Device::Switch.pill("LT"), "ZL");
        assert_eq!(Device::of_on("Steam Deck Controller", Some(0x28DE), Some(0x1205), false), Device::Deck);
        assert_eq!(Device::of_on("Steam Virtual Gamepad", Some(0x28DE), Some(0x11FF), true), Device::Deck);
        assert_eq!(Device::of_on("Steam Virtual Gamepad", Some(0x28DE), Some(0x11FF), false), Device::Xbox);
        assert_eq!(Device::of_on("Xbox Series X Controller", Some(0x045E), Some(0x0B12), true), Device::Xbox);
        assert_eq!(Device::of_on("PS5 Controller", Some(0x054C), Some(0x0CE6), true), Device::Ps5);
        assert_eq!(Device::Deck.pill("RB"), "R1");
        assert_eq!(Device::Deck.pill("LT"), "L2");
    }
}
