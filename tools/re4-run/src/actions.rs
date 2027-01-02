//! The available-actions bar: bottom left in every menu, what the controller
//! or the keyboard does there ("(A) Select  (B) Back  (View) Help"), for the
//! control scheme in use (the device that sent the last input). Drawn in the
//! port's palette (palette.rs) with the game's own font: a see-through dark
//! plate with an orange underline and orange prompts. lyt.rs moves any game
//! button under it up, out of its way. Its prompts are reused by the
//! interact prompt in gameplay (`prompt`).
//!
//! What a prompt shows for something the player can put on another button
//! (bindings.rs) is that button (glyphs.rs); the menus' own controls are fixed.
//!
//! Ported from RE:VS (its UI handoff, 2026-12-04).

use crate::gfx::{label_width, Ui};
use crate::bindings::{Action, Bind, Group};
use crate::glyphs::{self, Glyph, PROMPT};
use crate::palette::{rgba, ACCENT_HI, INK, WHITE};
use crate::window::{Button, Scancode as K};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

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
    forced_device().unwrap_or(match DEVICE.load(Ordering::Relaxed) {
        1 => Device::Ps5,
        2 => Device::Switch,
        3 => Device::Deck,
        _ => Device::Xbox,
    })
}

/// RE4_DEVICE: a test run that acts as if this controller were connected.
pub fn forced_device() -> Option<Device> {
    static FORCED: std::sync::OnceLock<Option<Device>> = std::sync::OnceLock::new();
    *FORCED.get_or_init(|| match std::env::var("RE4_DEVICE").ok()?.to_ascii_lowercase().as_str() {
        "xbox" => Some(Device::Xbox),
        "ps5" => Some(Device::Ps5),
        "switch" => Some(Device::Switch),
        "deck" => Some(Device::Deck),
        _ => None,
    })
}

/// A controller with back buttons is or was connected (or a test acts as if).
static PADDLES: AtomicBool = AtomicBool::new(false);

pub fn paddles() -> bool {
    device() == Device::Deck || forced_device().is_some() || PADDLES.load(Ordering::Relaxed)
}

/// The buttons only some controllers have, of the one that sent the last input
/// (a bit each, `extra`).
static EXTRAS: AtomicU8 = AtomicU8::new(0);

/// `EXTRAS`' bit for a button. None: every controller has it.
fn extra(b: Button) -> Option<u8> {
    Some(match b {
        Button::Paddle1 => 1,
        Button::Paddle2 => 2,
        Button::Paddle3 => 4,
        Button::Paddle4 => 8,
        Button::Touchpad => 16,
        _ => return None,
    })
}

/// The extra buttons a controller has.
pub fn extras(has: impl Fn(Button) -> bool) -> u8 {
    [Button::Paddle1, Button::Paddle2, Button::Paddle3, Button::Paddle4, Button::Touchpad].into_iter().filter(|&b| has(b)).filter_map(extra).sum()
}

pub fn set_extras(bits: u8) {
    EXTRAS.store(bits, Ordering::Relaxed);
}

/// The controller in use can press `b`, and it counts in this group: not a
/// paddle on a controller without them, nor R3 in menus behind Steam's pad (the
/// trackpad's click). Keys and the mouse: always.
pub fn reaches(b: Bind, group: Group) -> bool {
    let Bind::Button(b) = b else { return true };
    let bits = match forced_device() {
        Some(Device::Deck) => 15,
        Some(Device::Ps5) => 16,
        Some(_) => 0,
        None => EXTRAS.load(Ordering::Relaxed),
    };
    extra(b).is_none_or(|x| bits & x != 0) && !(b == Button::RightStick && group == Group::Menus && crate::trackpad::steams_pad())
}

pub fn has_paddles() {
    PADDLES.store(true, Ordering::Relaxed);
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
    /// "Customize controls": the box moves all four ways; the other tab; a
    /// place to fill, to empty, to put back; no button after all.
    MoveAll,
    Tab,
    Set,
    /// "Change", for a place that has a button.
    Alter,
    Clear,
    Default,
    Cancel,
}

impl Act {
    /// Its place on the bar, the same on every screen: what moves and turns
    /// pages, then what is chosen and done there, Help, the way out last.
    fn place(self) -> u8 {
        match self {
            Act::Move | Act::MoveMap | Act::MoveAll => 0,
            Act::Page | Act::Mode | Act::Difficulty | Act::Tab => 1,
            Act::Adjust | Act::Change | Act::Zoom | Act::Set | Act::Alter => 2,
            Act::Select | Act::Next => 3,
            Act::Ok => 4,
            Act::Use | Act::Clear => 5,
            Act::Combine | Act::Default => 6,
            Act::Help => 8,
            Act::Back | Act::Skip | Act::Quit | Act::Cancel => 9,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Act::Select => "Select",
            Act::Back => "Back",
            Act::Quit => "Quit",
            Act::Help => "Help",
            Act::Ok => "OK",
            Act::Page | Act::Tab => "Page",
            Act::MoveMap => "Move",
            Act::Mode => "Mode",
            Act::Difficulty => "Difficulty",
            Act::Next => "Next",
            Act::Skip => "Skip",
            Act::Use => "Use",
            Act::Combine => "Combine",
            Act::Move | Act::MoveAll => "Move",
            Act::Zoom => "Zoom",
            Act::Adjust => "Adjust",
            Act::Change | Act::Alter => "Change",
            Act::Set => "Set",
            Act::Clear => "Clear",
            Act::Default => "Default",
            Act::Cancel => "Cancel",
        }
    }

    /// Its button or keys. None: not on the scheme's bar.
    fn mark(self, scheme: Scheme) -> Option<Glyph> {
        let pages = || glyphs::actions(scheme, Action::PrevPage, Action::NextPage);
        let keys = |k: &[K]| k.iter().map(|&k| glyphs::key(k)).collect::<Vec<_>>();
        Some(match (self, scheme) {
            // The player's.
            (Act::Next, _) => glyphs::take(scheme),
            (Act::Help, _) => return glyphs::action(scheme, Action::Help),
            (Act::Page | Act::Mode | Act::Difficulty, _) => return pages(),
            (Act::Use, _) => return glyphs::action(scheme, Action::Use),
            (Act::Combine, _) => return glyphs::action(scheme, Action::Combine),
            (Act::Zoom, _) => return glyphs::actions(scheme, Action::ZoomIn, Action::ZoomOut),
            // Fixed.
            (Act::Select | Act::Set | Act::Alter, Scheme::Controller) => Glyph::Face("A"),
            (Act::Select | Act::Set | Act::Alter, _) => Glyph::key("Enter"),
            (Act::Back | Act::Quit | Act::Skip, Scheme::Controller) => Glyph::Face("B"),
            (Act::Ok | Act::Cancel, Scheme::Controller) => Glyph::Menu,
            (Act::Back | Act::Quit | Act::Skip | Act::Cancel, _) => Glyph::key("Esc"),
            (Act::Ok, _) => return None,
            (Act::Move, Scheme::Controller) => Glyph::Dpad([true, true, false, false]),
            (Act::Move, _) => Glyph::Either(keys(&[K::W, K::S])),
            (Act::MoveAll, Scheme::Controller) => Glyph::Dpad([true; 4]),
            (Act::MoveMap, Scheme::Controller) => Glyph::Stick("L"),
            (Act::MoveAll | Act::MoveMap, _) => Glyph::together(keys(&[K::W, K::A, K::S, K::D])),
            (Act::Adjust | Act::Change, Scheme::Controller) => Glyph::Dpad([false, false, true, true]),
            (Act::Adjust | Act::Change, _) => Glyph::Either(keys(&[K::A, K::D])),
            (Act::Tab, Scheme::Controller) => Glyph::Row(glyphs::PILL_GAP, vec![Glyph::Pill(device().pill("LB")), Glyph::Pill(device().pill("RB"))]),
            (Act::Tab, _) => Glyph::Either(keys(&[K::Q, K::E])),
            (Act::Clear, Scheme::Controller) => Glyph::Face("X"),
            // (A MacBook has no other delete key: customize.rs.)
            (Act::Clear, _) => glyphs::key(if glyphs::mac_keys() { K::Backspace } else { K::Delete }),
            (Act::Default, Scheme::Controller) => Glyph::Face("Y"),
            (Act::Default, _) => glyphs::key(K::R),
        })
    }
}

/// Bar height, margin from the screen's edge, text size, prompt size (points).
pub const H: f32 = 18.0;
const MARGIN: f32 = 4.0;
const TEXT: f32 = 13.0;
/// Space inside the plate's ends, between a prompt and its label, between actions.
const PAD_X: f32 = 6.0;
const GAP_IN: f32 = 3.0;
const GAP: f32 = 9.0;

/// The actions the scheme has a button for, in the bar's order, with it.
fn shown(scheme: Scheme, acts: &[Act]) -> Vec<(Act, Glyph)> {
    let mut acts: Vec<(Act, Glyph)> = acts.iter().filter_map(|&a| Some((a, a.mark(scheme)?))).collect();
    acts.sort_by_key(|a| a.0.place());
    acts
}

/// The screen is there and can be used: something to choose, set or move (a
/// page or an item menu on its way in or out has Back, Help or Page only).
pub fn whole(acts: &[Act]) -> bool {
    acts.iter().any(|a| matches!(a, Act::Select | Act::Next | Act::Adjust | Act::Change | Act::MoveMap))
}

/// The bar's rectangle (x, y, w, h) for these actions.
pub fn rect(scheme: Scheme, acts: &[Act]) -> Option<[f32; 4]> {
    around(&shown(scheme, acts))
}

fn around(acts: &[(Act, Glyph)]) -> Option<[f32; 4]> {
    if acts.is_empty() {
        return None;
    }
    let w: f32 = acts.iter().map(|(a, g)| g.w() + GAP_IN + label_width(a.label(), TEXT)).sum::<f32>()
        + GAP * (acts.len() as f32 - 1.0)
        + 2.0 * PAD_X;
    Some([MARGIN, 320.0 - MARGIN - H, w, H])
}

/// The bar to draw.
pub fn frame(scheme: Scheme, acts: &[Act]) -> Vec<Ui> {
    let acts = shown(scheme, acts);
    let Some(r) = around(&acts) else { return Vec::new() };
    let mut ui = vec![Ui::Rect(r, rgba(INK, 0.5)), Ui::Rect([r[0], r[1] + r[3] - 1.0, r[2], 1.0], rgba(ACCENT_HI, 1.0))];
    let cy = r[1] + (r[3] - 1.0) / 2.0;
    let mut x = r[0] + PAD_X;
    for (a, g) in acts {
        g.draw(&mut ui, x, cy);
        x += g.w() + GAP_IN;
        ui.push(Ui::Label((x, cy), a.label().into(), TEXT, rgba(WHITE, 1.0)));
        x += label_width(a.label(), TEXT) + GAP;
    }
    ui
}

/// An action's button or key in the bar's style, `size` points tall, centred on
/// `c` (the interact prompt, lyt.rs `event_icon`; the controls picture's).
/// Nothing when it has none.
pub fn prompt(scheme: Scheme, a: Action, c: (f32, f32), size: f32) -> Vec<Ui> {
    glyphs::action(scheme, a).map_or(Vec::new(), |g| g.at(c, size))
}

/// The key of an arrow beside it, `gap` from the arrow's edge `x` to the key's
/// middle (`side`: -1 left of it, 1 right). A wide one goes further out.
pub fn beside(g: &Glyph, x: f32, cy: f32, gap: f32, side: f32, size: f32) -> Vec<Ui> {
    const USUAL: f32 = 17.0;
    let more = (g.w() - USUAL).max(0.0) / 2.0 * size / PROMPT;
    g.at((x + side * (gap + more), cy), size)
}

/// The Map page's zoom in (`up`) or out, centred on `c`, `k` times the bar's
/// size: a button, or the mouse with its wheel lit and an arrow the way to
/// turn it.
pub(crate) fn zoom_key(scheme: Scheme, up: bool, c: (f32, f32), k: f32) -> Vec<Ui> {
    let Some(g) = glyphs::action(scheme, if up { Action::MapIn } else { Action::MapOut }) else { return Vec::new() };
    let Glyph::WheelTo(up) = g else { return g.at(c, PROMPT * k) };
    let mut ui = Vec::new();
    glyphs::mouse(&mut ui, -5.0, 0.0, true);
    crate::achievements_ui::arrow(&mut ui, -2.8, if up { -13.0 } else { 8.8 }, 5.6, 4.2, up);
    ui.into_iter().map(|u| u.scaled(k, c)).collect()
}

/// A word on a plate of its own, as the bar: its middle at `c`.
pub fn tag(text: &str, c: (f32, f32), size: f32) -> Vec<Ui> {
    let w = label_width(text, size);
    let x = c.0 - w / 2.0;
    let plate = [x - 4.0, c.1 - 7.2, w + 8.0, 15.0];
    let line = [plate[0], plate[1] + 14.2, plate[2], 0.8];
    vec![Ui::Rect(plate, rgba(INK, 0.5)), Ui::Rect(line, rgba(ACCENT_HI, 1.0)), Ui::Label((x, c.1), text.into(), size, rgba(WHITE, 1.0))]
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
            &[MoveAll, Tab, Alter, Clear, Default, Back], // customize controls
        ];
        for want in screens {
            for turn in 0..want.len() {
                let mut found = want.to_vec();
                found.rotate_left(turn);
                for found in [found.clone(), found.into_iter().rev().collect()] {
                    let order = |scheme| shown(scheme, &found).into_iter().map(|a| a.0).collect::<Vec<Act>>();
                    assert_eq!(order(Scheme::Controller), *want);
                    // The keyboard: the same, without the OK button's.
                    let keys: Vec<Act> = want.iter().copied().filter(|&a| a != Ok).collect();
                    assert_eq!(order(Scheme::Keyboard), keys);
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
