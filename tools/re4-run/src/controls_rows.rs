//! The rows of the controllers' pictures (controls.rs): what each button does
//! now (bindings.rs), its glyph, and its line to the drawing. A row belongs to a
//! button and stays where it is; only its words change. With nothing changed
//! the pictures are, shape for shape, the ones the user approved (2026-12-07 to
//! 2026-12-19); the rules for the rest are in docs/DESIGN-REMAPPING.md,
//! section 7.
//!
//! The drawings, their spots and the rows' glyphs come from the generator
//! (tools/controls-art). Places are computed as it does, in f64 with 2 decimals
//! at the end.

use crate::actions::Device;
use crate::bindings::{Action, AimMode, Bind, Dir, Group, Stick, Table};
use crate::controls::{text, words};
use crate::controls_art::{self as art, Art, Spots};
use crate::gfx::Ui;
use crate::palette::{rgba, ACCENT, ACCENT_HI, WHITE};
use crate::window::Button;
use std::collections::BTreeMap;

type P = (f64, f64);

/// Half a round glyph; rows one under the other; four rows where there is less
/// room; rows without a line.
const HALF: f64 = 6.5;
const STEP: f64 = 19.0;
const CLOSE: f64 = 15.0;
const TIGHT: f64 = 14.0;
/// The upper of the two shoulder rows, and the lowest a row may be.
const TOP: f64 = 80.0;
const LOW: f64 = 303.5;
/// The drawn font is about a fifth narrower than the mock's (WIDTHS).
const NARROW: f64 = 0.82;

/// The side of the glyph the words are on.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Side {
    Left,
    Right,
}
use Side::{Left, Right};

#[derive(Clone, Debug)]
struct Row {
    glyph: String,
    words: String,
    at: P,
    side: Side,
}

/// A line of straight pieces, a dot at the end that is on the drawing. Lines of
/// one group may touch.
#[derive(Clone, Debug)]
struct Line {
    #[cfg_attr(not(test), allow(dead_code))]
    group: &'static str,
    points: Vec<P>,
    dot: bool,
}

#[derive(Default)]
struct Plan {
    rows: Vec<Row>,
    lines: Vec<Line>,
}

fn glyph_of(name: &str) -> &'static (&'static str, f64, &'static [Art]) {
    art::ROW_GLYPHS.iter().find(|g| g.0 == name).unwrap_or(&art::ROW_GLYPHS[0])
}

/// How wide the words were in the mock.
fn width(words: &str) -> f64 {
    art::WIDTHS.iter().find(|w| w.0 == words).map_or(words.chars().count() as f64 * 3.9, |w| w.1)
}

impl Plan {
    fn row(&mut self, glyph: &str, words: &str, at: P, side: Side) {
        self.rows.push(Row { glyph: glyph.into(), words: words.into(), at, side });
    }

    fn line(&mut self, group: &'static str, points: &[P]) {
        self.lines.push(Line { group, points: points.to_vec(), dot: false });
    }

    /// Ends on the drawing.
    fn lead(&mut self, group: &'static str, points: &[P]) {
        self.lines.push(Line { group, points: points.to_vec(), dot: true });
    }
}

/// The controller's buttons and what they do in play.
struct Does<'a> {
    device: Device,
    table: &'a Table,
    all: BTreeMap<Place, Vec<Action>>,
}

/// A button's place on the picture, in the order of its rows.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Place {
    LeftTrigger,
    LeftShoulder,
    RightTrigger,
    RightShoulder,
    View,
    Up,
    Down,
    Left,
    Right,
    A,
    B,
    X,
    Y,
    Stick(u8),
    Touchpad,
    L3,
    R3,
    /// L4, L5, R4, R5 on a Steam Deck.
    Back(u8),
}

const ARMS: [Place; 4] = [Place::Up, Place::Down, Place::Left, Place::Right];
const WAYS: [&str; 4] = ["up", "down", "left", "right"];

fn place(b: Bind) -> Option<Place> {
    Some(match b {
        Bind::LeftTrigger => Place::LeftTrigger,
        Bind::RightTrigger => Place::RightTrigger,
        Bind::OtherStick(d) => Place::Stick(match d {
            Dir::Up => 0,
            Dir::Down => 1,
            Dir::Left => 2,
            Dir::Right => 3,
        }),
        Bind::Button(b) => match b {
            Button::LeftShoulder => Place::LeftShoulder,
            Button::RightShoulder => Place::RightShoulder,
            Button::Back => Place::View,
            Button::DPadUp => Place::Up,
            Button::DPadDown => Place::Down,
            Button::DPadLeft => Place::Left,
            Button::DPadRight => Place::Right,
            Button::A => Place::A,
            Button::B => Place::B,
            Button::X => Place::X,
            Button::Y => Place::Y,
            Button::Touchpad => Place::Touchpad,
            Button::LeftStick => Place::L3,
            Button::RightStick => Place::R3,
            // (SDL's order: upper right, upper left, lower right, lower left.)
            Button::Paddle1 => Place::Back(2),
            Button::Paddle2 => Place::Back(0),
            Button::Paddle3 => Place::Back(3),
            Button::Paddle4 => Place::Back(1),
            // Start always opens the menu: not on the picture.
            _ => return None,
        },
        _ => return None,
    })
}

impl Does<'_> {
    fn new(device: Device, table: &Table, paddles: bool) -> Does<'_> {
        let mut all: BTreeMap<Place, Vec<Action>> = BTreeMap::new();
        for a in crate::bindings::ACTIONS.into_iter().filter(|a| a.group() == Group::Play) {
            for p in table.places(a).into_iter().flatten().filter_map(place) {
                // Not every controller has these.
                let there = match p {
                    Place::Touchpad => device == Device::Ps5,
                    Place::Back(_) => paddles,
                    _ => true,
                };
                let v = all.entry(p).or_default();
                if there && !v.contains(&a) {
                    v.push(a);
                }
            }
        }
        all.retain(|_, v| !v.is_empty());
        Does { device, table, all }
    }

    fn at(&self, p: Place) -> &[Action] {
        self.all.get(&p).map_or(&[], |v| v)
    }

    /// What a button does: two actions in short words on one line.
    fn words(&self, p: Place) -> Option<String> {
        let short = |a| match a {
            Action::TurnAround => "Turn around",
            Action::StepForward => "Step forward",
            Action::DodgeLeft => "Dodge left",
            Action::DodgeRight => "Dodge right",
            Action::ZoomIn => "Zoom in",
            Action::ZoomOut => "Zoom out",
            a => words(a, self.table.aim_mode()),
        };
        match self.at(p) {
            [] => None,
            [a] => Some(words(*a, self.table.aim_mode()).into()),
            // (The scope's zoom last.)
            v => {
                let (zoom, rest): (Vec<Action>, Vec<Action>) = v.iter().partition(|a| matches!(a, Action::ZoomIn | Action::ZoomOut));
                Some(rest.into_iter().chain(zoom).map(short).collect::<Vec<_>>().join(" / "))
            }
        }
    }

    fn glyph(&self, p: Place) -> String {
        let pill = |n| format!("pill {}", self.device.pill(n));
        let face = |n: &str| match self.device {
            Device::Ps5 => format!("ps5 {n}"),
            _ => format!("face {n}"),
        };
        // In play X and Y are places: a Switch controller has Y at the left.
        let switch = self.device == Device::Switch;
        match p {
            Place::LeftTrigger => pill("LT"),
            Place::LeftShoulder => pill("LB"),
            Place::RightTrigger => pill("RT"),
            Place::RightShoulder => pill("RB"),
            Place::View => match self.device {
                Device::Ps5 => "view ps5".into(),
                Device::Switch => "view switch".into(),
                _ => "view xbox".into(),
            },
            Place::Up | Place::Down | Place::Left | Place::Right => format!("arm {}", WAYS[ARMS.iter().position(|&a| a == p).unwrap_or(0)]),
            Place::A => face("A"),
            Place::B => face("B"),
            Place::X => face(if switch { "Y" } else { "X" }),
            Place::Y => face(if switch { "X" } else { "Y" }),
            Place::Stick(d) => format!("tilt {} {}", self.other(), WAYS[d as usize]),
            Place::Touchpad => "touch".into(),
            Place::L3 => "pill L3".into(),
            Place::R3 => "pill R3".into(),
            Place::Back(n) => {
                let names = if self.device == Device::Deck { ["L4", "L5", "R4", "R5"] } else { ["P3", "P4", "P1", "P2"] };
                format!("pill {}", names[n as usize])
            }
        }
    }

    /// The stick that doesn't move Leon.
    fn other(&self) -> &'static str {
        if self.table.stick() == Stick::Left { "R" } else { "L" }
    }

    /// The rows of a place's buttons that do something: glyph, words.
    fn rows(&self, places: &[Place]) -> Vec<(String, String)> {
        places.iter().filter_map(|&p| Some((self.glyph(p), self.words(p)?))).collect()
    }

    /// The D-pad's rows: as approved while it does what it always did, else one
    /// for each arm; the two dodges share theirs.
    fn dpad(&self) -> Vec<(String, String)> {
        use Action::{DodgeLeft, DodgeRight, StepForward, TurnAround};
        let row = |g: &str, w: &str| (g.to_string(), w.to_string());
        let dodges = self.at(Place::Left) == [DodgeLeft] && self.at(Place::Right) == [DodgeRight];
        let both = row("dpad sides", "Aiming - Dodge");
        if dodges && self.at(Place::Up) == [StepForward] && self.at(Place::Down) == [TurnAround] {
            return vec![row("dpad down", "Turn around"), both, row("dpad ends", "Aiming - Step fwd / back")];
        }
        let mut v = self.rows(&ARMS[..2]);
        if dodges {
            v.push(both);
        } else {
            v.extend(self.rows(&ARMS[2..]));
        }
        v
    }

    /// The rows of the stick with this letter.
    fn stick(&self, side: &'static str) -> Vec<(String, String)> {
        let whole = |w: &str| vec![(format!("stick {side}"), w.to_string())];
        if side != self.other() {
            return whole("Move / aim");
        }
        let all: Vec<Place> = (0..4).map(Place::Stick).collect();
        if self.at(all[0]) == [Action::ZoomIn] && self.at(all[1]) == [Action::ZoomOut] && self.at(all[2]).is_empty() && self.at(all[3]).is_empty() {
            return whole("Scope - Zoom in / out");
        }
        self.rows(&all)
    }

    /// The Aim button's name for the right trackpad: the one its prompts show.
    fn aim(&self) -> Option<String> {
        let g = self.glyph(place(self.table.shown(Action::Aim)?)?);
        let (kind, name) = g.split_once(' ')?;
        Some(match kind {
            "arm" => format!("D-pad {name}"),
            "tilt" => name.replacen(' ', " stick ", 1),
            "view" => "View".into(),
            _ => name.into(),
        })
    }
}

/// Rows whose buttons the drawings don't show, or that have no room beside
/// them: glyph and words only.
fn extras(d: &Does) -> Vec<(String, String)> {
    d.rows(&[Place::Touchpad, Place::L3, Place::R3, Place::Back(0), Place::Back(1), Place::Back(2), Place::Back(3)])
}

/// The rows that didn't fit are named on the last one.
fn fit(mut rows: Vec<(String, String)>, n: usize) -> Vec<(String, String)> {
    if rows.len() > n {
        rows.truncate(n - 1);
        rows.push((String::new(), "More: Recomp settings".into()));
    }
    rows
}

/// A pair of shoulder buttons: rows down to `low`, a line under them, a stub to
/// each button. `out`: the words' side.
fn shoulders(p: &mut Plan, group: &'static str, d: &Does, places: [Place; 2], spots: [P; 2], x: f64, low: f64, out: Side) {
    let used: Vec<(Place, P)> = places.into_iter().zip(spots).filter(|(p, _)| d.words(*p).is_some()).collect();
    if used.is_empty() {
        return;
    }
    let n = used.len();
    for (i, (b, _)) in used.iter().enumerate() {
        let y = low - (n - 1 - i) as f64 * STEP;
        p.row(&d.glyph(*b), &d.words(*b).unwrap_or_default(), (x, y), out);
    }
    p.line(group, &[(x, low + 6.0), (x, used.iter().map(|u| u.1.1).fold(0.0, f64::max))]);
    for (_, s) in used {
        p.lead(group, &[(x, s.1), s]);
    }
}

fn plan(d: &Does) -> Plan {
    match d.device {
        Device::Xbox => pad(d, &art::XBOX_SPOTS),
        Device::Ps5 => pad(d, &art::PS5_SPOTS),
        Device::Switch => pad(d, &art::SWITCH_SPOTS),
        Device::Deck => deck(d, &art::DECK_SPOTS),
    }
}

/// Xbox, PS5, Switch: rows on both sides and below.
fn pad(d: &Does, s: &Spots) -> Plan {
    let mut p = Plan::default();
    let ps5 = d.device == Device::Ps5;
    let left = (s.lt.0.min(s.lb.0) - 9.0).max(140.0);
    let right = (s.rt.0.max(s.rb.0) + 9.0).min(340.0);
    let low = TOP + STEP;
    shoulders(&mut p, "left", d, [Place::LeftTrigger, Place::LeftShoulder], [s.lt, s.lb], left, low, Left);
    shoulders(&mut p, "right", d, [Place::RightTrigger, Place::RightShoulder], [s.rt, s.rb], right, low, Right);
    // View: between them, or a little higher when its words are too long for that.
    if let Some(w) = d.words(Place::View) {
        let room = right - 10.0 - 4.0 - (s.view.0 + HALF + 4.0);
        let y = if width(&w) * NARROW <= room { TOP } else { TOP - 16.0 };
        p.row(&d.glyph(Place::View), &w, (s.view.0, y), Right);
        p.lead("view", &[(s.view.0, y + HALF), s.view]);
    }
    let below = s.bottom + 15.0;
    let mut more = extras(d);
    // The left stick: beside it, on a PS5 controller below it.
    let mut ls = d.stick("L");
    let mut rs = d.stick("R");
    let first = if ps5 { below + STEP } else { below };
    if !ps5 && ls.len() == 1 {
        let (g, w) = ls.remove(0);
        p.row(&g, &w, (left, s.ls.1), Left);
        p.lead("ls", &[(left + glyph_of(&g).1, s.ls.1), s.ls]);
    } else if !ps5 && !ls.is_empty() {
        let n = ls.len() as f64;
        let y0 = (s.ls.1 - (n - 1.0) / 2.0 * CLOSE).max(s.lb.1 + 10.0);
        let (x, edge) = (left - 14.0, left);
        for (i, (g, w)) in ls.drain(..).enumerate() {
            let y = y0 + i as f64 * CLOSE;
            p.row(&g, &w, (x, y), Left);
            p.line("ls", &[(x + glyph_of(&g).1, y), (edge, y)]);
        }
        p.line("ls", &[(edge, y0), (edge, y0 + (n - 1.0) * CLOSE)]);
        p.lead("ls", &[(edge, s.ls.1), s.ls]);
    }
    // The D-pad: three rows under the drawing, four with one for each arm.
    let rows = d.dpad();
    let gd = if ps5 { 163.0 } else { 166.0 };
    let edge = gd + HALF + 5.0;
    let n = rows.len();
    for (i, (g, w)) in rows.iter().enumerate() {
        let y = below + i as f64 * STEP;
        p.row(g, w, (gd, y), Left);
        p.line("dpad", &[(gd + HALF + 0.5, y), (edge, y)]);
    }
    if n > 0 {
        p.line("dpad", &[(edge, below), (edge, below + (n - 1) as f64 * STEP)]);
        let to = if ps5 { (edge, s.dp.1) } else { (s.dp.0, below) };
        p.lead("dpad", &[(edge, below), to, s.dp]);
    }
    // The sticks below the drawing, and under them what it has no part for: one
    // under the other while that fits, else in two columns.
    let column = |rows: usize, y: f64, step: f64| y + rows.saturating_sub(1) as f64 * step <= LOW;
    let (x, stick) = if ps5 { (s.ls.0, &mut ls) } else { (s.rs.0, &mut rs) };
    let gap = if ps5 || more.is_empty() { 0 } else { 1 };
    let together = stick.len().max(1) + gap + more.len();
    let all = column(together, first, STEP);
    // (Only a stick's rows, four of them on a PS5 controller.)
    let step = if !all && more.is_empty() && column(stick.len(), first, CLOSE) { CLOSE } else { STEP };
    let mut taken = 0;
    if stick.len() == 1 || all || step == CLOSE {
        for (i, (g, w)) in stick.iter().enumerate() {
            p.row(g, w, (x, first + i as f64 * step), Right);
        }
        if !stick.is_empty() {
            let spot = if ps5 { s.ls } else { s.rs };
            p.lead(if ps5 { "ls" } else { "rs" }, &[(x, first - HALF - 0.5), spot]);
        }
        taken = stick.len().max(1);
        stick.clear();
    }
    if ps5 {
        // The right stick's row is above the left one's words.
        if rs.len() == 1 {
            let (g, w) = rs.remove(0);
            p.row(&g, &w, (s.rs.0, below), Right);
            p.lead("rs", &[(s.rs.0, below - HALF - 0.5), s.rs]);
        }
    }
    more.splice(0..0, ls.into_iter().chain(rs));
    if !more.is_empty() && taken > 0 && column(taken + gap + more.len(), first, STEP) {
        for (i, (g, w)) in more.iter().enumerate() {
            p.row(g, w, (x, first + (taken + gap + i) as f64 * STEP), Right);
        }
    } else if !more.is_empty() {
        let y0 = if ps5 { first + STEP } else { below + 17.0 };
        let per = ((LOW - y0) / TIGHT).floor() as usize + 1;
        let xs = if ps5 { [s.ls.0, s.ls.0 + 114.0] } else { [197.0, 313.0] };
        for (i, (g, w)) in fit(more, 2 * per).iter().enumerate() {
            p.row(g, w, (xs[i / per], y0 + (i % per) as f64 * TIGHT), Right);
        }
    }
    // The face buttons: a column on the right. (Four rows a little further out:
    // the last one would be on the drawing's edge.)
    let rows = d.rows(&[Place::A, Place::B, Place::X, Place::Y]);
    let n = rows.len();
    if n > 0 {
        let further = match (n, d.device) {
            (4, Device::Xbox) => 7.0,
            (4, Device::Switch) => 10.0,
            _ => 0.0,
        };
        let x = s.face_x + 24.0 + further;
        let edge = x - HALF - 5.0;
        let y0 = s.face.1 - (n - 1) as f64 / 2.0 * STEP;
        for (i, (g, w)) in rows.iter().enumerate() {
            let y = y0 + i as f64 * STEP;
            p.row(g, w, (x, y), Right);
            p.line("face", &[(edge, y), (x - HALF - 0.5, y)]);
        }
        p.line("face", &[(edge, y0), (edge, y0 + (n - 1) as f64 * STEP)]);
        p.lead("face", &[(edge, s.face.1), s.face]);
    }
    p
}

/// Steam Deck: rows above and below the drawing, which is as wide as the panel.
fn deck(d: &Does, s: &Spots) -> Plan {
    let mut p = Plan::default();
    let half = HALF;
    let (left, right) = (54.0, 480.0 - 54.0);
    let mut more = Vec::new();
    shoulders(&mut p, "left", d, [Place::LeftTrigger, Place::LeftShoulder], [s.lt, s.lb], left, 89.0, Right);
    // View: down and along to it. Its words end before the left stick's line.
    if let Some(w) = d.words(Place::View) {
        if width(&w) <= 34.0 {
            p.row(&d.glyph(Place::View), &w, (148.5, 89.0), Right);
            p.lead("view", &[(148.5, 89.0 + half), (148.5, 135.2), (s.view.0, 135.2), s.view]);
        } else {
            more.push((d.glyph(Place::View), w));
        }
    }
    shoulders(&mut p, "right", d, [Place::RightTrigger, Place::RightShoulder], [s.rt, s.rb], right, 89.0, Left);
    // The sticks from above: from below their lines would be over the trackpads.
    for (group, side, x, y, along, spot, out) in
        [("ls", "L", 196.3, 70.0, 138.2, s.ls, Right), ("rs", "R", s.rs_row.0, 89.0, s.rs_row.1, s.rs, Left)]
    {
        let rows = d.stick(side);
        if let [(g, w)] = &rows[..] {
            p.row(g, w, (x, y), out);
            p.lead(group, &[(x, y + half + 0.5), (x, along), (spot.0, along), spot]);
        } else {
            more.extend(rows);
        }
    }
    let below = 238.0;
    // Three rows a side, or four closer together.
    let steps = |n: usize| if n > 3 { (257.5, CLOSE) } else { (below + STEP, STEP) };
    let rows = d.dpad();
    if !rows.is_empty() {
        let (y0, step) = steps(rows.len());
        let edge = s.dp.0 - half - 5.0;
        for (i, (g, w)) in rows.iter().enumerate() {
            let y = y0 + i as f64 * step;
            p.row(g, w, (s.dp.0, y), Right);
            p.line("dpad", &[(edge, y), (s.dp.0 - half - 0.5, y)]);
        }
        p.line("dpad", &[(edge, y0), (edge, y0 + (rows.len() - 1) as f64 * step)]);
        p.lead("dpad", &[(s.dp.0, y0 - half - 0.5), s.dp]);
    }
    // The left trackpad is the D-pad's left and right, the right one aims with
    // Aim's button.
    let sides = [Place::Left, Place::Right].map(|b| d.at(b));
    if sides.iter().any(|v| !v.is_empty()) {
        let dodge = sides == [&[Action::DodgeLeft][..], &[Action::DodgeRight][..]];
        p.row("pad L", if dodge { "Aiming - Dodge" } else { "As D-pad left / right" }, (s.tl.0, below), Right);
        p.lead("tl", &[(s.tl.0, below - half), s.tl]);
    }
    if let Some(b) = d.aim() {
        let how = if d.table.aim_mode() == AimMode::Toggle { "after" } else { "hold" };
        // (The rows in the middle come up to it when there are many.)
        let long = b.contains(' ') && more.len() + extras(d).len() > 4;
        let words = if long { "Aim".into() } else { format!("Aim ({how} {b})") };
        p.row("pad R", &words, (s.tr.0, below), Left);
        p.lead("tr", &[(s.tr.0, below - half), s.tr]);
    }
    let rows = d.rows(&[Place::A, Place::B, Place::X, Place::Y]);
    if !rows.is_empty() {
        let (y0, step) = steps(rows.len());
        let edge = s.face.0 + half + 5.0;
        for (i, (g, w)) in rows.iter().enumerate() {
            let y = y0 + i as f64 * step;
            p.row(g, w, (s.face.0, y), Left);
            p.line("face", &[(s.face.0 + half + 0.5, y), (edge, y)]);
        }
        p.line("face", &[(edge, y0), (edge, y0 + (rows.len() - 1) as f64 * step)]);
        p.lead("face", &[(s.face.0, y0 - half - 0.5), s.face]);
    }
    // In the middle between the lists beside them (the user's choice,
    // 2027-01-01: they stood on the panel's lower edge); many of them fill it.
    more.extend(extras(d));
    let more = fit(more, 6);
    let high = more.len().saturating_sub(1) as f64 * TIGHT;
    let y0 = (266.5 - high / 2.0).max((302.5 - high).min(250.0));
    for (i, (g, w)) in more.iter().enumerate() {
        p.row(g, w, (208.0, y0 + i as f64 * TIGHT), Right);
    }
    p
}

/// As the generator writes a place.
fn two(v: f64) -> f32 {
    format!("{v:.2}").parse().unwrap_or(v as f32)
}

/// A glyph's shapes with their middle at `c`.
fn glyph(ui: &mut Vec<Ui>, name: &str, c: P) {
    let x = |v: f32| two(c.0 + v as f64);
    let y = |v: f32| two(c.1 + v as f64);
    for s in glyph_of(name).2 {
        ui.push(match s {
            Art::R(r, c) => Ui::Rect([x(r[0]), y(r[1]), r[2], r[3]], *c),
            Art::RR(r, q, top, bottom) => Ui::RoundRect([x(r[0]), y(r[1]), r[2], r[3]], *q, *top, *bottom),
            Art::C(m, r, c) => Ui::Circle((x(m.0), y(m.1)), *r, *c),
            Art::P(p, top, bottom) => Ui::Poly(tidy(p.iter().map(|q| (x(q.0), y(q.1))).collect()), *top, *bottom),
            Art::T(t, m, w, size, c, align) => text(t, (x(m.0), y(m.1)), *w, *size, *c, *align),
        });
    }
}

/// Without the points that fell together, and without straight corners.
fn tidy(mut p: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
    p.dedup();
    if p.len() > 1 && p.first() == p.last() {
        p.pop();
    }
    let mut i = 0;
    while p.len() > 3 && i < p.len() {
        let (a, b, c) = (p[(i + p.len() - 1) % p.len()], p[i], p[(i + 1) % p.len()]);
        let cross = (b.0 - a.0) as f64 * (c.1 - b.1) as f64 - (b.1 - a.1) as f64 * (c.0 - b.0) as f64;
        if cross.abs() < 1e-3 {
            p.remove(i);
            i = 0;
        } else {
            i += 1;
        }
    }
    p
}

/// The rows of a controller's picture. `paddles`: it has some.
pub fn ui(device: Device, table: &Table, paddles: bool) -> Vec<Ui> {
    let plan = plan(&Does::new(device, table, paddles));
    let mut ui = Vec::new();
    const T: f64 = 0.7;
    for l in &plan.lines {
        for q in l.points.windows(2) {
            let (a, b) = (q[0], q[1]);
            let r = if (a.1 - b.1).abs() < 0.01 {
                [a.0.min(b.0) - T / 2.0, a.1 - T / 2.0, (a.0 - b.0).abs() + T, T]
            } else {
                [a.0 - T / 2.0, a.1.min(b.1) - T / 2.0, T, (a.1 - b.1).abs() + T]
            };
            ui.push(Ui::Rect(r.map(two), rgba(ACCENT, 0.95)));
        }
        if let Some(e) = l.points.last().filter(|_| l.dot) {
            ui.push(Ui::Circle((two(e.0), two(e.1)), 1.3, rgba(ACCENT_HI, 1.0)));
        }
    }
    for r in &plan.rows {
        let half = if r.glyph.is_empty() { -14.0 } else { glyph_of(&r.glyph).1 };
        if !r.glyph.is_empty() {
            glyph(&mut ui, &r.glyph, r.at);
        }
        let w = width(&r.words);
        let (x, align) = match r.side {
            Left => (r.at.0 - half - 4.0 - w, 2),
            Right => (r.at.0 + half + 4.0, 0),
        };
        ui.push(text(&r.words, (two(x), two(r.at.1)), two(w), 12.0, rgba(WHITE, 1.0), align));
    }
    ui
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bindings::{Set, ACTIONS};
    const DEVICES: [Device; 4] = [Device::Xbox, Device::Ps5, Device::Switch, Device::Deck];

    /// With nothing changed the pictures are the approved ones, to the last
    /// shape: as compared with v1.4.3's tables on 2026-12-27.
    #[test]
    fn defaults_are_the_approved_pictures() {
        let print = |d, drawing| {
            let mut all: Vec<String> = crate::controls::draw(drawing, (0.0, 0.0), 1.0).into_iter().chain(ui(d, &Table::new(Set::Controller), true)).map(|u| format!("{u:?}")).collect();
            all.sort();
            all.concat().bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
        };
        let now = [(Device::Xbox, art::XBOX), (Device::Ps5, art::PS5), (Device::Switch, art::SWITCH), (Device::Deck, art::DECK)].map(|(d, p)| print(d, p));
        assert_eq!(now, [14611724909896644033, 7493239744610486670, 2106661484210160008, 8778287347307010971]);
    }

    /// A row's box: glyph and words, as wide as the game's font draws them.
    fn boxes(r: &Row) -> [[f64; 4]; 2] {
        let half = if r.glyph.is_empty() { -14.0 } else { glyph_of(&r.glyph).1 };
        let w = width(&r.words) * NARROW;
        let x = if r.side == Left { r.at.0 - half - 4.0 - w } else { r.at.0 + half + 4.0 };
        let h = half.min(HALF).max(0.0);
        [[r.at.0 - half.max(0.0), r.at.1 - h + 0.5, 2.0 * half.max(0.0), 2.0 * h - 1.0], [x, r.at.1 - 4.5, w, 9.0]]
    }

    fn cross(a: P, b: P, c: P, d: P) -> bool {
        let (lo, hi) = (|p: f64, q: f64| p.min(q), |p: f64, q: f64| p.max(q));
        // (All of them are straight across or down.)
        lo(a.0, b.0) < hi(c.0, d.0) + 0.1 && lo(c.0, d.0) < hi(a.0, b.0) + 0.1 && lo(a.1, b.1) < hi(c.1, d.1) + 0.1 && lo(c.1, d.1) < hi(a.1, b.1) + 0.1
    }

    fn faults(p: &Plan) -> Vec<String> {
        let mut bad = Vec::new();
        let boxed: Vec<_> = p.rows.iter().map(|r| (r, boxes(r))).collect();
        for (i, (r, b)) in boxed.iter().enumerate() {
            for [x, y, w, h] in b {
                if *x < 41.0 || x + w > 439.0 || *y < 55.0 || y + h > 311.0 {
                    bad.push(format!("outside: {r:?}"));
                }
            }
            for (q, c) in &boxed[i + 1..] {
                if b.iter().any(|a| c.iter().any(|b| a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3])) {
                    bad.push(format!("over each other: {r:?} {q:?}"));
                }
            }
            // A line through words.
            for l in &p.lines {
                for s in l.points.windows(2) {
                    let [x, y, w, h] = b[1];
                    if w > 0.0 && cross(s[0], s[1], (x, y), (x + w, y + h)) {
                        bad.push(format!("line {} through {r:?}", l.group));
                    }
                }
            }
        }
        for (i, a) in p.lines.iter().enumerate() {
            for b in p.lines[i + 1..].iter().filter(|b| b.group != a.group) {
                for q in a.points.windows(2) {
                    for r in b.points.windows(2) {
                        if cross(q[0], q[1], r[0], r[1]) {
                            bad.push(format!("lines cross: {a:?} {b:?}"));
                        }
                    }
                }
            }
        }
        bad
    }

    /// Any set of buttons gives a picture whose words don't touch, whose lines
    /// don't cross, inside the panel, with every action that has a button on it
    /// (or the line that says there is more).
    #[test]
    fn any_bindings_fit() {
        let mut seed = 7u64;
        let mut next = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        use Button::*;
        let mut all: Vec<Bind> = [A, B, X, Y, Back, LeftStick, RightStick, LeftShoulder, RightShoulder, DPadUp, DPadDown, DPadLeft, DPadRight, Paddle1, Paddle2, Paddle3, Paddle4, Touchpad].map(Bind::Button).into();
        all.extend([Bind::LeftTrigger, Bind::RightTrigger]);
        all.extend([Dir::Up, Dir::Down, Dir::Left, Dir::Right].map(Bind::OtherStick));
        let mut found: BTreeMap<String, (usize, String)> = BTreeMap::new();
        for round in 0..20000 {
            let mut t = Table::new(Set::Controller);
            if next(2) == 1 {
                t.choose_stick(Stick::Right);
            }
            if next(2) == 1 {
                t.choose_aim_mode(AimMode::Toggle);
            }
            for _ in 0..next(if round % 2 == 0 { 4 } else { 40 }) {
                let a = ACTIONS[next(ACTIONS.len())];
                if a.group() != Group::Play || !a.is_on(Set::Controller) {
                    continue;
                }
                if next(6) == 0 {
                    t.clear(a, next(2));
                } else {
                    let _ = t.put(a, next(2), all[next(all.len())]);
                }
            }
            for d in DEVICES {
                let p = plan(&Does::new(d, &t, true));
                for f in faults(&p) {
                    let e = found.entry(format!("{d:?} {}", f.split_once(':').map_or("", |f| f.0))).or_insert((0, format!("{f}\n{:?}", p.rows.iter().map(|r| (&r.glyph, &r.words)).collect::<Vec<_>>())));
                    e.0 += 1;
                }
                let full = p.rows.iter().any(|r| r.words.starts_with("More"));
                let does = Does::new(d, &t, true);
                for b in does.all.keys().filter(|_| !full) {
                    let w = does.words(*b).unwrap_or_default();
                    let pair = matches!(b, Place::Up | Place::Down | Place::Left | Place::Right | Place::Stick(_));
                    assert!(pair || p.rows.iter().any(|r| r.words == w && r.glyph == does.glyph(*b)), "{d:?} {b:?} {w}");
                }
            }
        }
        assert!(found.is_empty(), "{}", found.iter().map(|(k, v)| format!("{k} x{}: {}", v.0, v.1)).collect::<Vec<_>>().join("\n\n"));
    }
}
