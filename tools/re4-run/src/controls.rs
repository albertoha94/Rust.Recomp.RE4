//! The controls picture: F1 / View in gameplay shows how to play with the
//! control scheme in use (notice.rs): a drawing of the controller in use
//! (Xbox, PS5, Switch 2 Pro or Steam Deck, actions.rs `device`), or of the
//! keyboard and mouse, each action's label with its glyph and a leader line
//! to its button, grouped by cluster (the user's references, 2026-12-07).
//! The drawings are shape tables (controls_art.rs) generated from the
//! approved mock. It fades in and out, and crossfades when the scheme or
//! the controller changes while it is up.
//!
//! Ported from RE:VS (its UI handoff, section 6.3), with RE4's actions
//! (input.rs) and palette.

use crate::actions::{device, Device, Scheme};
use crate::bindings::{self, Action, AimMode, Bind, Group, Row, Set, Table};
use crate::controls_rows;
use crate::controls_art::{self as art, Art};
use crate::gfx::{label_width, Ui};
use crate::glyphs::{self, Glyph};
use crate::palette::{rgba, ACCENT, ACCENT_HI, FACE, INK, WHITE};
use crate::window::Scancode as K;
use std::sync::Mutex;

/// Fade time (seconds).
const FADE: f32 = 0.2;

/// The pictures that can be up: the keyboard's, then each controller's.
const PICTURES: [Option<Device>; 5] = [None, Some(Device::Xbox), Some(Device::Ps5), Some(Device::Switch), Some(Device::Deck)];

struct State {
    /// Asked to show.
    shown: bool,
    /// Opacity of each picture (PICTURES order).
    alpha: [f32; 5],
    /// Time of the last frame (seconds).
    last: f64,
}

static STATE: Mutex<State> = Mutex::new(State { shown: false, alpha: [0.0; 5], last: 0.0 });

/// Shows the picture, or hides it if shown.
pub fn toggle() {
    let mut s = STATE.lock().unwrap();
    s.shown = !s.shown;
}

/// Hides it (fading out).
pub fn hide() {
    STATE.lock().unwrap().shown = false;
}

/// Asked to show (Esc / B close it then, input.rs).
pub fn shown() -> bool {
    STATE.lock().unwrap().shown
}

/// What an action is called on the picture.
pub fn words(a: Action, aim: AimMode) -> &'static str {
    use Action::*;
    match a {
        Aim if aim == AimMode::Toggle => "Aim (toggle)",
        Aim => "Aim (hold)",
        Fire => "Fire (aiming) / Slash",
        Act => "Action / Pick up",
        Knife => "Knife / Put away",
        Reload => "Reload",
        Ashley => "Ashley: follow / wait",
        Menu => "Inventory / Map",
        DodgeHold => "Dodge / step",
        TurnAround => "Turn around / Step back",
        StepForward => "Aiming - Step forward",
        DodgeLeft => "Aiming - Dodge left",
        DodgeRight => "Aiming - Dodge right",
        ZoomIn => "Scope - Zoom in",
        ZoomOut => "Scope - Zoom out",
        Picture => "Controls",
        MoveForward | MoveBack | MoveLeft | MoveRight => "Move / aim",
        // (Menus are not on it.)
        PrevPage | NextPage | Help | Use | Combine | MapIn | MapOut => "",
    }
}

/// The picture to draw this frame (nothing once faded out).
pub fn frame(now: f64, scheme: Scheme) -> Vec<Ui> {
    let mut s = STATE.lock().unwrap();
    let dt = if s.last == 0.0 { 0.0 } else { (now - s.last).clamp(0.0, 0.1) as f32 };
    s.last = now;
    let step = dt / FADE;
    let current = match scheme {
        Scheme::Keyboard => None,
        Scheme::Controller => Some(device()),
    };
    for (i, p) in PICTURES.into_iter().enumerate() {
        let target = if s.shown && p == current { 1.0 } else { 0.0 };
        let a = &mut s.alpha[i];
        *a = if *a < target { (*a + step).min(target) } else { (*a - step).max(target) };
    }
    let plate = s.alpha.iter().copied().fold(0.0, f32::max);
    if plate <= 0.0 {
        return Vec::new();
    }
    let mut ui: Vec<Ui> = panel().into_iter().map(|u| u.faded(plate)).collect();
    for (i, p) in PICTURES.into_iter().enumerate() {
        if s.alpha[i] > 0.0 {
            ui.extend(whole(p).into_iter().map(|u| u.faded(s.alpha[i])));
        }
    }
    ui
}

/// A picture as the bindings are now.
fn whole(p: Option<Device>) -> Vec<Ui> {
    let binds = bindings::now();
    let Some(device) = p else { return keyboard(binds.of(Set::Keyboard)) };
    let mut ui = draw(picture(p), (0.0, 0.0), 1.0);
    ui.extend(controls_rows::ui(device, binds.of(Set::Controller), crate::actions::paddles()));
    ui
}

/// The keyboard's: the drawing while every key is where it was, else a list. The
/// drawn letters are those of the player's keyboard.
fn keyboard(t: &Table) -> Vec<Ui> {
    let title = art::KEYBOARD.iter().take(1);
    if bindings::rows(Set::Keyboard).into_iter().any(|r| matches!(r, Row::Places(a) if a.group() == Group::Play) && t.changed(r)) {
        let mut ui: Vec<Ui> = title.flat_map(|s| draw(std::slice::from_ref(s), (0.0, 0.0), 1.0)).collect();
        list(&mut ui, list_rows(t));
        return ui;
    }
    let mut ui = Vec::new();
    for s in art::KEYBOARD {
        let Art::T(t0, at, w, size, c, align) = s else {
            ui.extend(draw(std::slice::from_ref(s), (0.0, 0.0), 1.0));
            continue;
        };
        let t1 = match *t0 {
            "Aim (hold)" => words(Action::Aim, t.aim_mode()).to_string(),
            k if k.len() <= 2 && k.chars().all(|c| "QWERASDF".contains(c)) => k.chars().map(letter).collect(),
            t => t.to_string(),
        };
        ui.push(text(&t1, *at, *w, *size, *c, *align));
    }
    ui
}

/// What the keyboard has where a US one has this letter. (As text: a sign the
/// font lacks stays the US letter.)
fn letter(us: char) -> String {
    let name = bindings::key_named(&us.to_string()).map(glyphs::key_name);
    let font = crate::font::get();
    name.filter(|n| font.as_ref().is_none_or(|f| n.chars().all(|c| f.has(c)))).unwrap_or_else(|| us.into())
}

/// The list's columns (x) and their width, a line's height and from one to the
/// next, the middle of them all.
const LIST_X: [f32; 2] = [52.0, 244.0];
const LIST_W: f32 = 184.0;
const LIST_H: f32 = 24.0;
const LIST_STEP: f32 = 27.5;
const LIST_CY: f32 = 183.0;
/// From the words to the keys at least.
const LIST_GAP: f32 = 6.0;

fn row_of(gap: f32, v: Vec<Glyph>) -> Glyph {
    Glyph::Row(gap, v)
}

/// The room for a line's keys.
fn list_room(name: &str) -> f32 {
    LIST_W - 16.0 - LIST_GAP - label_width(name, 13.0)
}

fn small(keys: &Glyph, at: (f32, f32), k: f32) -> Vec<Ui> {
    let mut v = Vec::new();
    keys.draw(&mut v, 0.0, 0.0);
    v.into_iter().map(|u| u.scaled(k, at)).collect()
}

/// A line's keys: both places, or the main one alone where there is no room.
fn either(name: &str, mut v: Vec<Glyph>) -> Glyph {
    let whole = |v: &[Glyph]| {
        let mut all = Vec::new();
        for (i, g) in v.iter().enumerate() {
            all.extend((i > 0).then(|| Glyph::text("/", 11.0)));
            all.push(g.clone());
        }
        row_of(3.0, all)
    };
    if whole(&v).w() > list_room(name) {
        v.truncate(1);
    }
    whole(&v)
}

/// Every action in play that has a key, and its keys.
fn list_rows(t: &Table) -> Vec<(&'static str, Glyph)> {
    use Action::*;
    let moves = [MoveForward, MoveLeft, MoveBack, MoveRight];
    // (The arrows in the mock's order: up, down, left, right.)
    let arrows = [K::Up, K::Left, K::Down, K::Right].map(|k| Some(Bind::Key(k)));
    let four = |p: usize| {
        let mut keys = moves.map(|a| t.places(a)[p]);
        if keys == arrows {
            keys.swap(1, 2);
        }
        keys.iter().any(|k| k.is_some()).then(|| Glyph::together(keys.map(|k| k.map_or(Glyph::Dash, |k| glyphs::of(k, Group::Play))).into()))
    };
    let mut v = Vec::new();
    let both: Vec<Glyph> = (0..2).filter_map(four).collect();
    if !both.is_empty() {
        v.push((words(MoveForward, t.aim_mode()), either("Move / aim", both)));
    }
    v.push(("While aiming - Aim", Glyph::MouseMoves));
    for row in bindings::rows(Set::Keyboard) {
        let Row::Places(a) = row else { continue };
        if a.group() != Group::Play || moves.contains(&a) {
            continue;
        }
        let name = words(a, t.aim_mode());
        let keys = glyphs::both(t.places(a));
        if keys.is_empty() {
            continue;
        }
        v.push((name, match four(0) {
            Some(wasd) if a == DodgeHold => {
                let with = |hold: Glyph| row_of(3.0, vec![hold, Glyph::text("+", 11.0), wasd.clone()]);
                let two = row_of(3.0, vec![either("", keys.clone()), Glyph::text("+", 11.0), wasd.clone()]);
                if two.w() > list_room(name) { with(keys[0].clone()) } else { two }
            }
            _ => either(name, keys),
        }));
    }
    v
}

/// Two columns with the same number of lines, an odd last one under them in the
/// middle; all of it in the middle of the panel.
fn list(ui: &mut Vec<Ui>, rows: Vec<(&'static str, Glyph)>) {
    let half = rows.len() / 2;
    let odd = rows.len() % 2;
    let y0 = LIST_CY - ((half + odd) as f32 * LIST_STEP - LIST_STEP + LIST_H) / 2.0;
    for (i, (name, keys)) in rows.into_iter().enumerate() {
        let (x, line) = match i {
            i if i == 2 * half => (240.0 - LIST_W / 2.0, half),
            i => (LIST_X[i / half], i % half),
        };
        let y = y0 + line as f32 * LIST_STEP;
        ui.push(Ui::RoundRect([x, y, LIST_W, LIST_H], 2.0, rgba(FACE, 0.6), rgba(INK, 0.6)));
        ui.push(Ui::Rect([x, y + LIST_H - 1.0, LIST_W, 1.0], rgba(ACCENT, 0.3)));
        ui.push(Ui::Label((x + 8.0, y + LIST_H / 2.0), name.into(), 13.0, rgba(WHITE, 1.0)));
        // (Four long names in a row get smaller.)
        let k = (list_room(name) / keys.w()).min(1.0);
        let at = (x + LIST_W - 8.0 - keys.w() * k, y + LIST_H / 2.0);
        if k < 1.0 {
            ui.extend(small(&keys, at, k));
        } else {
            keys.draw(ui, at.0, at.1);
        }
    }
}

/// A picture's shapes; for a controller the drawing alone.
fn picture(p: Option<Device>) -> &'static [Art] {
    match p {
        None => art::KEYBOARD,
        Some(Device::Xbox) => art::XBOX,
        Some(Device::Ps5) => art::PS5,
        Some(Device::Switch) => art::SWITCH,
        Some(Device::Deck) => art::DECK,
    }
}

/// The panel (x, y, w, h) and the title's line.
const PANEL: [f32; 4] = [40.0, 30.0, 400.0, 282.0];
const TITLE_Y: f32 = 44.0;

fn panel() -> Vec<Ui> {
    let [x, y, w, h] = PANEL;
    vec![
        Ui::Rect([x, y, w, h], rgba(INK, 0.88)),
        Ui::Rect([x, y + h - 1.0, w, 1.0], rgba(ACCENT_HI, 1.0)),
        Ui::Rect([x, y, w, 1.0], rgba(ACCENT_HI, 1.0)),
        Ui::Rect([x + 16.0, TITLE_Y + 10.0, w - 32.0, 1.0], rgba(ACCENT_HI, 0.5)),
    ]
}

/// Shapes from controls_art.rs, `k` times their size, their (0, 0) at `at`.
/// Text keeps its alignment on the box it had in the mock (the game's font
/// measures a little differently from the mock's).
pub(crate) fn draw(shapes: &[Art], at: (f32, f32), k: f32) -> Vec<Ui> {
    let p = |(x, y): (f32, f32)| (at.0 + x * k, at.1 + y * k);
    let r = |q: &[f32; 4]| {
        let (x, y) = p((q[0], q[1]));
        [x, y, q[2] * k, q[3] * k]
    };
    shapes
        .iter()
        .map(|s| match s {
            Art::R(q, c) => Ui::Rect(r(q), *c),
            Art::RR(q, rad, top, bottom) => Ui::RoundRect(r(q), rad * k, *top, *bottom),
            Art::C(c, rad, col) => Ui::Circle(p(*c), rad * k, *col),
            Art::P(pts, top, bottom) => Ui::Poly(pts.iter().map(|&q| p(q)).collect(), *top, *bottom),
            Art::T(t, at, w, size, c, align) => match text(t, *at, *w, *size, *c, *align) {
                Ui::Label(at, t, size, c) => Ui::Label(p(at), t, size * k, c),
                other => other,
            },
        })
        .collect()
}

/// Words on the box they had in the mock: `x` its left end, `w` its width, `align`
/// where they are in it (0 left, 1 centre, 2 right).
pub(crate) fn text(t: &str, (x, cy): (f32, f32), w: f32, size: f32, c: [f32; 4], align: u8) -> Ui {
    let lw = label_width(t, size);
    let x = match align {
        1 => x + w / 2.0 - lw / 2.0,
        2 => x + w - lw,
        _ => x,
    };
    Ui::Label((x, cy), t.to_string(), size, c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_list() {
        let mut t = Table::new(Set::Keyboard);
        let same = |a: Vec<Ui>, b: Vec<Ui>| format!("{a:?}") == format!("{b:?}");
        // Nothing changed, or a key of the menus only: the drawing as it is.
        assert!(same(keyboard(&t), draw(art::KEYBOARD, (0.0, 0.0), 1.0)));
        t.put(Action::PrevPage, 0, Bind::Key(K::J)).unwrap();
        assert!(same(keyboard(&t), draw(art::KEYBOARD, (0.0, 0.0), 1.0)));
        t.choose_aim_mode(AimMode::Toggle);
        assert!(keyboard(&t).iter().any(|u| matches!(u, Ui::Label(_, s, ..) if s == "Aim (toggle)")));
        // A key of the game: the list, the four dodges left out while empty.
        t.put(Action::Reload, 0, Bind::Key(K::G)).unwrap();
        let rows = list_rows(&t);
        assert_eq!(rows.len(), 13);
        assert_eq!(rows.iter().map(|r| r.0).collect::<Vec<_>>()[..4], ["Move / aim", "While aiming - Aim", "Aim (toggle)", "Fire (aiming) / Slash"]);
        // The longest keys everywhere: all of it still in its line and in the panel.
        let long = [K::KpEnter, K::Insert, K::PageUp, K::PageDown, K::NumLockClear, K::ScrollLock, K::KpMultiply, K::KpDivide, K::KpPlus, K::KpMinus, K::Kp0, K::Kp1, K::Kp2, K::Kp3, K::Kp4, K::Kp5, K::Kp6, K::Kp7, K::Kp8, K::Kp9, K::RCtrl, K::LCtrl, K::Home, K::End, K::F5, K::F6, K::F7, K::F8, K::F9, K::F10, K::F12];
        let mut keys = long.into_iter();
        let play: Vec<Action> = bindings::rows(Set::Keyboard).into_iter().filter_map(|r| if let Row::Places(a) = r { Some(a) } else { None }).filter(|a| a.group() == Group::Play).collect();
        for p in 0..2 {
            for &a in play.iter().filter(|a| !a.locked(p)) {
                if let Some(k) = keys.next() {
                    let _ = t.put(a, p, Bind::Key(k));
                }
            }
        }
        let rows = list_rows(&t);
        assert_eq!(rows.len(), 17);
        let mut ui = Vec::new();
        list(&mut ui, rows);
        for u in ui {
            if let Ui::RoundRect([x, y, w, h], ..) = u {
                assert!(x >= PANEL[0] && x + w <= PANEL[0] + PANEL[2] && y > TITLE_Y + 10.0 && y + h < PANEL[1] + PANEL[3], "{x} {y}");
            }
        }
    }

    #[test]
    fn pictures_triangulate_and_fit() {
        for p in PICTURES {
            for s in picture(p) {
                match s {
                    Art::P(pts, ..) => assert_eq!(crate::gfx::triangulate(pts).len(), pts.len() - 2, "{p:?}"),
                    Art::T(_, (x, y), w, ..) => assert!(*x >= PANEL[0] && x + w <= PANEL[0] + PANEL[2] && *y > PANEL[1], "{p:?}"),
                    _ => {}
                }
            }
        }
    }
}
