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

/// Which device the prompts are drawn for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Scheme {
    #[default]
    Keyboard,
    Controller,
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
    /// The chapter lists' mode button (`BtnMode`: Story / Mercenaries).
    Mode,
    /// Cutscenes and message windows: the next line (`BtnNext`).
    Next,
    /// Cutscenes and message windows: skip (`BtnSkip`).
    Skip,
    /// The inventory's item menu (RE:VS's shortcuts, without Give): Equip
    /// (`BtnEquip`), Use (`BtnUse`), Combine (`BtnComb`), Discard
    /// (`BtnThrow`).
    Equip,
    Use,
    Combine,
    Discard,
}

impl Act {
    fn label(self) -> &'static str {
        match self {
            Act::Select => "Select",
            Act::Back => "Back",
            Act::Quit => "Quit",
            Act::Help => "Help",
            Act::Ok => "OK",
            Act::Page => "Page",
            Act::Mode => "Mode",
            Act::Next => "Next",
            Act::Skip => "Skip",
            Act::Equip => "Equip",
            Act::Use => "Use",
            Act::Combine => "Combine",
            Act::Discard => "Discard",
        }
    }

    /// Its controller button.
    fn pad(self) -> Pad {
        match self {
            Act::Select | Act::Next => Pad::Face("A"),
            Act::Back | Act::Quit | Act::Skip => Pad::Face("B"),
            Act::Help => Pad::View,
            Act::Ok => Pad::Menu,
            Act::Page | Act::Mode => Pad::Bumpers,
            Act::Equip | Act::Use => Pad::Pill("RT"),
            Act::Combine => Pad::Face("X"),
            Act::Discard => Pad::Pill("LB"),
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
            Act::Page | Act::Mode => &["Q", "E"],
            Act::Equip | Act::Use => &["1"],
            Act::Combine => &["2"],
            Act::Discard => &["3"],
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
}

/// Bumper pill width (points) and the space between the two.
const PILL_W: f32 = 17.0;
const PILL_GAP: f32 = 2.0;

fn pad_w(p: Pad) -> f32 {
    match p {
        Pad::Bumpers => 2.0 * PILL_W + PILL_GAP,
        Pad::Pill(_) => PILL_W,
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

/// Width of a prompt.
fn prompt_w(scheme: Scheme, a: Act) -> f32 {
    match scheme {
        Scheme::Controller => pad_w(a.pad()),
        Scheme::Keyboard => {
            let keys = a.keys();
            keys.iter().map(|k| key_w(k)).sum::<f32>() + (keys.len() as f32 - 1.0) * 8.0
        }
    }
}

/// A key's text size: one letter a little bigger (the game's font draws
/// some capitals ornate: E read as B at 10 points).
fn key_text(k: &str) -> f32 {
    if k.chars().count() == 1 { FACE_TEXT } else { KEY_TEXT }
}

fn key_w(k: &str) -> f32 {
    (label_width(k, key_text(k)) + 6.0).max(PROMPT)
}

/// The actions the scheme has a button for.
fn shown(scheme: Scheme, acts: &[Act]) -> Vec<Act> {
    acts.iter().copied().filter(|a| scheme == Scheme::Controller || !a.keys().is_empty()).collect()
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
                        keycap(&mut ui, name, [x + i as f32 * (PILL_W + PILL_GAP), cy - PROMPT / 2.0 + 1.0, PILL_W, PROMPT - 2.0]);
                    }
                }
                Pad::Pill(name) => keycap(&mut ui, name, [x, cy - PROMPT / 2.0 + 1.0, PILL_W, PROMPT - 2.0]),
                p => pad_prompt(&mut ui, p, (x + PROMPT / 2.0, cy)),
            },
            Scheme::Keyboard => {
                let mut kx = x;
                for (i, k) in a.keys().iter().enumerate() {
                    if i > 0 {
                        ui.push(Ui::Label((kx + 2.0, cy), "/".into(), KEY_TEXT, rgba(ACCENT_HI, 1.0)));
                        kx += 8.0;
                    }
                    let w = key_w(k);
                    keycap(&mut ui, k, [kx, cy - PROMPT / 2.0, w, PROMPT]);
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

/// A controller button: an orange disc with a dark centre and its symbol.
pub(crate) fn pad_prompt(ui: &mut Vec<Ui>, p: Pad, c: (f32, f32)) {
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
        Pad::Bumpers | Pad::Pill(_) => {}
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
    match scheme {
        Scheme::Controller => pad_prompt(&mut ui, pad, (0.0, 0.0)),
        Scheme::Keyboard => {
            let w = key_w(key);
            keycap(&mut ui, key, [-w / 2.0, -PROMPT / 2.0, w, PROMPT]);
        }
    }
    let k = size / PROMPT;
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
}
