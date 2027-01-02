//! "Customize controls" (docs/DESIGN-REMAPPING.md, mocks approved by the user
//! 2026-12-27): the page behind the Recomp settings where every action gets
//! another button or key. A tab for the controllers and one for keyboard and
//! mouse; each row has a main and a second place. What a change does to the
//! others is bindings.rs's; this file has the page's places, what a press on it
//! is for, and its drawing. input.rs opens it and gives it its input.
//!
//! The page's own controls are fixed (Q / E and LB / RB for the tabs too), and
//! Start and Esc always open the menu in play, so any set of buttons can be
//! undone from here.

use crate::achievements_ui::{mix, mul, Bar, Hold};
use crate::actions::{self, device, Act, Device, Scheme};
use crate::bindings::{self, Action, AimMode, Bind, Dir, Group, Moved, Refused, Row, Set, Stick};
use crate::gfx::{label_width, Ui};
use crate::glyphs::{self, Glyph};
use crate::options;
use crate::palette::{rgba, ACCENT, ACCENT_HI, FACE, INK, WHITE};
use crate::settings_ui;
use crate::window::{Button, Scancode as K};

/// The list: rows on the page at a time, the first one's top, from one to the
/// next, a row's height.
const PAGE: usize = 6;
const X: f32 = 56.0;
const W: f32 = 368.0;
const Y0: f32 = 58.0;
pub const STEP: f32 = 28.0;
const ROW_H: f32 = 26.0;
/// The two columns' places: x; their size.
const CELL_X: [f32; 2] = [280.0, 352.0];
const CELL: (f32, f32) = (68.0, 20.0);
/// The choice rows' value box (x, width); each arrow's touch area (x, width).
const CHOICE: (f32, f32) = (300.0, 100.0);
const CHOICE_ARROWS: [(f32, f32); 2] = [(272.0, 28.0), (400.0, 28.0)];
/// The row's "back to default" arrow, and what may be clearable for it.
const RESTORE_X: f32 = 262.0;
const RESTORE_TOUCH: (f32, f32) = (247.0, 30.0);
/// The small "x" in the place with the box: its touch area at the right end.
const CLEAR_W: f32 = 28.0;
const RESET_AT: [f32; 4] = [165.0, 236.5, 150.0, 23.5];
const RESET_TOUCH: [f32; 4] = [165.0, 234.0, 150.0, 29.0];
const TABS_CY: f32 = 19.5;
const BAR: Bar = Bar { track: [431.0, 58.0, 5.0, 166.0], touch: [427.0, 53.0, 25.0, 176.0], page: PAGE };

/// How long "Press a button" waits, and how far a trigger and a stick must be
/// let go before it and pushed for it. (A stick that rests a little off its
/// middle is not held.)
const WAIT: f64 = 5.0;
const TRIGGER_LET_GO: f32 = 0.25;
const TRIGGER_PRESSED: f32 = 0.5;
const STICK_LET_GO: f32 = 0.4;
const STICK_PRESSED: f32 = 0.6;

/// The longest actions bar (points).
const BAR_MAX: f32 = 472.0;

const TABS: [(Set, &str); 2] = [(Set::Controller, "Controller"), (Set::Keyboard, "Keyboard and mouse")];

/// A line of the list.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Entry {
    /// "In menus": the box passes it.
    Heading,
    Row(Row),
}

fn entries(set: Set) -> Vec<Entry> {
    let mut v: Vec<Entry> = bindings::rows(set).into_iter().map(Entry::Row).collect();
    if let Some(i) = v.iter().position(|e| matches!(e, Entry::Row(Row::Places(a)) if a.group() == Group::Menus)) {
        v.insert(i, Entry::Heading);
    }
    v
}

/// Where the box is.
#[derive(Clone, Copy, PartialEq, Debug)]
enum At {
    /// A line of the list.
    Line(usize),
    Reset,
}

/// What there is to press at a point.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    /// A place: line, column.
    Cell(usize, usize),
    /// Its "x".
    Clear(usize, usize),
    /// A choice row: an arrow (-1, 1) or the value (0).
    Choice(usize, i32),
    Restore(usize),
    Tab(Set),
    Reset,
}

/// "Press a button" is on.
#[derive(Clone, Copy, Debug)]
pub struct Wait {
    action: Action,
    place: usize,
    until: f64,
    /// Everything was let go since: the next press counts.
    ready: bool,
    /// A stick is pushed (until it is let go again).
    pushed: bool,
    since: f64,
    /// Before this a press that cancels came with the one that began the wait, or
    /// with one that was refused, unless everything was let go.
    deaf: f64,
}

/// (As long as input.rs `QUIET`.)
const DEAF: f64 = 0.5;

/// What was pressed while it waits.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Got {
    Button(Bind),
    /// The stick that moves Leon.
    MovingStick,
    /// A tap outside: it cancels.
    Tap,
    /// It ends whatever is pressed: the time is over, the controller is gone.
    Cancel,
}

/// The line at the bottom after something was done.
#[derive(Clone, Debug, PartialEq)]
enum Said {
    Words(Vec<Glyph>),
    /// A change that couldn't be made.
    Refused(&'static str),
}

/// The page.
pub struct Page {
    /// The device in use: the prompts are its.
    scheme: Scheme,
    tab: Set,
    at: At,
    /// The column the box is in, or goes back to after a row with one place.
    col: usize,
    top: usize,
    /// The scroll bar is held.
    bar: Option<Hold>,
    said: Option<Said>,
    wait: Option<Wait>,
    /// The reset question is up, with the box on Yes.
    ask: Option<bool>,
    /// The question as it was last (it fades out).
    asked: bool,
    /// Left or right held.
    hold: options::Hold,
    /// The "x" shows in the place with the box.
    clearable: bool,
    /// The pointer put the box where it is.
    pub by_pointer: bool,
}

/// A press on the page: where it began, where it is or ended, the list's first
/// line when it began, on the scroll bar.
#[derive(Clone, Copy, Debug)]
pub struct Press {
    pub touch: bool,
    pub from: (f32, f32),
    pub at: (f32, f32),
    pub top: usize,
    pub on_bar: bool,
}

/// The input of one pass.
#[derive(Clone, Copy, Debug, Default)]
pub struct Asks {
    /// Left or right held (-1, 1); a step up or down (-1, 1) due now.
    pub x: i32,
    pub y: i32,
    pub confirm: bool,
    pub clear: bool,
    pub default: bool,
    pub tab: i32,
    pub back: bool,
    /// The wheel's notches (away from the user: positive).
    pub wheel: i32,
    pub hover: Option<(f32, f32)>,
    /// Where the pointer is; the device in use.
    pub pointer: Option<(f32, f32)>,
    pub scheme: Scheme,
    pub down: Option<Press>,
    pub released: Option<Press>,
    /// A controller is connected.
    pub pads: bool,
}

impl Asks {
    /// Several presses in one pass: only the first of these counts, for what the
    /// box was on before it.
    fn one_press(mut self) -> Asks {
        let mut used = false;
        for b in [&mut self.confirm, &mut self.back, &mut self.clear, &mut self.default] {
            *b &= !used;
            used |= *b;
        }
        if used {
            (self.tab, self.x, self.y, self.wheel) = (0, 0, 0, 0);
        }
        self
    }
}

/// What came of it.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Did {
    /// The box moved, or the list; something was pressed.
    pub moved: bool,
    pub pressed: bool,
    /// Back to the settings.
    pub close: bool,
    /// What is held must be let go first ("Press a button" began or ended, the
    /// question came or went).
    pub spend: bool,
}

fn inside(r: [f32; 4], p: (f32, f32)) -> bool {
    p.0 >= r[0] && p.1 >= r[1] && p.0 < r[0] + r[2] && p.1 < r[1] + r[3]
}

fn line_y(i: usize, top: usize) -> f32 {
    Y0 + STEP * (i - top) as f32
}

/// The press at `p` is the scroll bar's.
pub fn on_bar(tab: Set, p: (f32, f32)) -> bool {
    BAR.on(p, entries(tab).len())
}

impl Page {
    /// On the tab of the device in use.
    pub fn new(scheme: Scheme) -> Page {
        let mut hold = options::Hold::default();
        hold.spend();
        Page {
            scheme,
            tab: glyphs::set(scheme),
            at: At::Line(0),
            col: 0,
            top: 0,
            bar: None,
            said: None,
            wait: None,
            ask: None,
            asked: false,
            hold,
            clearable: false,
            by_pointer: false,
        }
    }

    pub fn tab(&self) -> Set {
        self.tab
    }

    pub fn top(&self) -> usize {
        self.top
    }

    pub fn waits(&self) -> bool {
        self.wait.is_some()
    }

    /// The group of the action that waits for its button.
    pub fn group(&self) -> Group {
        self.wait.map_or(Group::Play, |w| w.action.group())
    }

    pub fn asks(&self) -> bool {
        self.ask.is_some()
    }

    fn entry(&self) -> Option<Entry> {
        match self.at {
            At::Line(i) => entries(self.tab).get(i).copied(),
            At::Reset => None,
        }
    }

    fn row(&self) -> Option<Row> {
        match self.entry()? {
            Entry::Row(r) => Some(r),
            Entry::Heading => None,
        }
    }

    /// The place with the box: the action, main (0) or second (1).
    fn place(&self) -> Option<(Action, usize)> {
        match self.row()? {
            Row::Places(a) => Some((a, if a.locked(self.col) { 0 } else { self.col })),
            _ => None,
        }
    }

    /// The box's rectangle.
    pub fn rect(&self) -> [f32; 4] {
        match (self.at, self.place()) {
            (At::Reset, _) => RESET_AT,
            (At::Line(i), Some((_, c))) => cell_rect(line_y(i.max(self.top), self.top), c),
            (At::Line(i), None) => [X + 1.5, line_y(i.max(self.top), self.top) + 1.5, W - 3.0, ROW_H - 3.0],
        }
    }

    fn part_at(&self, p: (f32, f32)) -> Option<Part> {
        let t = bindings::now();
        let t = t.of(self.tab);
        if inside(RESET_TOUCH, p) {
            return (!t.is_default()).then_some(Part::Reset);
        }
        if let Some(i) = tabs(self.scheme).into_iter().position(|(x, w)| inside([x - 2.0, 7.0, w + 4.0, 25.0], p)) {
            return Some(Part::Tab(TABS[i].0));
        }
        let i = ((p.1 - Y0) / STEP).floor();
        if !(X..X + W).contains(&p.0) || !(0.0..PAGE as f32).contains(&i) || p.1 - Y0 - i * STEP >= ROW_H {
            return None;
        }
        let i = self.top + i as usize;
        let Some(Entry::Row(row)) = entries(self.tab).get(i).copied() else { return None };
        let on = |(x, w): (f32, f32)| p.0 >= x && p.0 < x + w;
        if on(RESTORE_TOUCH) && t.changed(row) {
            return Some(Part::Restore(i));
        }
        let Row::Places(a) = row else {
            return Some(match () {
                _ if on(CHOICE_ARROWS[0]) => Part::Choice(i, -1),
                _ if on(CHOICE_ARROWS[1]) => Part::Choice(i, 1),
                _ if on(CHOICE) => Part::Choice(i, 0),
                _ => return None,
            });
        };
        let c = (0..2).find(|&c| on((CELL_X[c], CELL.0)) && !a.locked(c))?;
        let boxed = self.at == At::Line(i) && self.place() == Some((a, c));
        if boxed && self.clearable && t.places(a)[c].is_some() && p.0 >= CELL_X[c] + CELL.0 - CLEAR_W {
            return Some(Part::Clear(i, c));
        }
        Some(Part::Cell(i, c))
    }

    /// The box over a part. False: it was there.
    fn go_to(&mut self, part: Part) -> bool {
        let was = (self.at, self.place());
        match part {
            Part::Cell(i, c) | Part::Clear(i, c) => (self.at, self.col) = (At::Line(i), c),
            Part::Choice(i, _) | Part::Restore(i) => self.at = At::Line(i),
            Part::Reset => self.at = At::Reset,
            Part::Tab(_) => {}
        }
        let moved = was != (self.at, self.place());
        if moved {
            self.said = None;
            self.hold.spend();
        }
        moved
    }

    /// The box a line up or down.
    fn step(&mut self, by: i32) -> bool {
        let list = entries(self.tab);
        let can = |i: usize| matches!(list[i], Entry::Row(_));
        let to = match self.at {
            At::Reset if by < 0 => (0..list.len()).rev().find(|&i| can(i)).map(At::Line),
            At::Reset => None,
            At::Line(i) if by < 0 => (0..i).rev().find(|&i| can(i)).map(At::Line),
            At::Line(i) => {
                let next = (i + 1..list.len()).find(|&i| can(i)).map(At::Line);
                next.or((!bindings::now().of(self.tab).is_default()).then_some(At::Reset))
            }
        };
        let Some(to) = to else { return false };
        self.at = to;
        self.said = None;
        self.show_box();
        true
    }

    /// The list follows the box.
    fn show_box(&mut self) {
        let last = entries(self.tab).len() - PAGE;
        match self.at {
            At::Line(i) => self.top = self.top.clamp((i + 1).saturating_sub(PAGE), i).min(last),
            At::Reset => self.top = last,
        }
    }

    /// The list by `by` lines; the box stays on the page.
    fn scroll(&mut self, by: i32) -> bool {
        let list = entries(self.tab);
        let was = self.top;
        self.top = (self.top as i32 + by).clamp(0, (list.len() - PAGE) as i32) as usize;
        if let At::Line(i) = self.at {
            let mut to = i.clamp(self.top, self.top + PAGE - 1);
            if list[to] == Entry::Heading {
                to = if to == self.top { to + 1 } else { to - 1 };
            }
            if to != i {
                self.at = At::Line(to);
                self.said = None;
            }
        }
        self.top != was
    }

    fn choose_tab(&mut self, tab: Set) -> bool {
        if tab == self.tab {
            return false;
        }
        (self.tab, self.at, self.col, self.top) = (tab, At::Line(0), 0, 0);
        (self.said, self.bar) = (None, None);
        self.hold.spend();
        true
    }

    /// One pass of the page's input. `now`: the time.
    pub fn input(&mut self, a: &Asks, now: f64) -> Did {
        let a = &a.one_press();
        let mut did = Did::default();
        let by_controller = a.scheme == Scheme::Controller;
        self.scheme = a.scheme;
        if self.ask.is_some() {
            self.question(a, now, &mut did);
            return did;
        }
        // The scroll bar: a press let go since the last pass, then the one that
        // is down. While it is held nothing else moves the list.
        let was_held = self.bar.is_some();
        for (p, down) in [(a.released, false), (a.down, true)] {
            match p.filter(|p| p.on_bar) {
                Some(p) => {
                    let (hold, by) = BAR.hold(self.bar, self.top, p.from, p.at, entries(self.tab).len());
                    did.moved |= self.scroll(by);
                    self.bar = down.then_some(hold);
                }
                None if down => self.bar = None,
                None => {}
            }
        }
        if was_held || self.bar.is_some() {
            return did;
        }
        // (With the mouse the "x" always shows, on a controller after a tap.)
        if a.down.or(a.released).is_some_and(|p| p.touch) || !by_controller {
            self.clearable = true;
        } else if (a.x, a.y) != (0, 0) || a.hover.is_some() {
            self.clearable = false;
        }
        // The pointer over something.
        if let Some(part) = a.hover.and_then(|p| self.part_at(p)) {
            self.go_to(part);
            self.by_pointer = true;
        }
        if a.y != 0 {
            self.by_pointer = false;
            did.moved |= self.step(a.y);
        }
        // Up and down win over left and right.
        let (_, right) = self.hold.go(if a.y != 0 { 0 } else { a.x }, now, 1e9, 1e9);
        if right && a.x != 0 {
            self.by_pointer = false;
            did.moved |= self.sideways(a.x, now);
        }
        if a.tab != 0 {
            did.moved |= self.choose_tab(if a.tab < 0 { Set::Controller } else { Set::Keyboard });
        }
        if a.wheel != 0 {
            did.moved |= self.scroll(-a.wheel);
            if let Some(part) = a.pointer.filter(|_| !by_controller).and_then(|p| self.part_at(p)) {
                self.go_to(part);
            }
        }
        // A finger drags the list, a line at a time.
        if let Some(p) = a.down.filter(|p| p.touch && inside([X, Y0, W, STEP * PAGE as f32], p.from)) {
            let top = p.top as i32 + ((p.from.1 - p.at.1) / STEP).round() as i32;
            did.moved |= self.scroll(top - self.top as i32);
        }
        // A click or a tap: let go on what it began on. (The first tap on a
        // place puts the box there; its "x" comes with it.)
        let clicked = a.released.filter(|p| p.top == self.top).and_then(|p| self.part_at(p.at).filter(|&b| self.part_at(p.from) == Some(b)));
        // A clicks what the controller's pointer is on.
        let on = a.pointer.filter(|_| a.confirm && by_controller && self.by_pointer).and_then(|p| self.part_at(p));
        if let Some(part) = clicked.or(on) {
            self.go_to(part);
            self.press(part, a, now, &mut did);
        } else if a.confirm {
            match (self.at, self.place(), self.row()) {
                (At::Reset, ..) => self.press(Part::Reset, a, now, &mut did),
                (At::Line(i), Some((_, c)), _) => self.press(Part::Cell(i, c), a, now, &mut did),
                (At::Line(i), None, _) => self.press(Part::Choice(i, 0), a, now, &mut did),
            }
        } else if a.clear {
            did.pressed |= self.clear(now);
        } else if a.default {
            did.pressed |= self.restore(now);
        }
        let outside = a.released.is_some_and(|p| !p.on_bar && !inside(settings_ui::PANEL, p.from) && !inside(settings_ui::PANEL, p.at));
        // (A click that did something, with the right button in the same pass: the
        // first counts.)
        if !did.spend && (a.back || outside) {
            (did.pressed, did.close) = (true, true);
        }
        did
    }

    /// Left or right on the box's row.
    fn sideways(&mut self, x: i32, now: f64) -> bool {
        match self.row() {
            Some(Row::Places(a)) => {
                let c = (self.col as i32 + x).clamp(0, 1) as usize;
                let from = self.place();
                if a.locked(c) {
                    return false;
                }
                self.col = c;
                let moved = self.place() != from;
                if moved {
                    self.said = None;
                }
                moved
            }
            Some(row) => self.choose(row, x, now),
            None => false,
        }
    }

    /// A choice's value: to its left (-1), its right (1), the other one (0).
    fn choose(&mut self, row: Row, by: i32, now: f64) -> bool {
        self.said = None;
        bindings::change(now, |b| {
            let t = b.of_mut(self.tab);
            let last = match row {
                Row::Stick => t.stick() == Stick::Right,
                _ => t.aim_mode() == AimMode::Toggle,
            };
            let to = if by == 0 { !last } else { by > 0 };
            match row {
                Row::Stick => t.choose_stick(if to { Stick::Right } else { Stick::Left }),
                _ => t.choose_aim_mode(if to { AimMode::Toggle } else { AimMode::Hold }),
            }
            to != last
        })
    }

    fn press(&mut self, part: Part, a: &Asks, now: f64, did: &mut Did) {
        match part {
            Part::Cell(..) => {
                did.pressed = true;
                if self.tab == Set::Controller && !a.pads {
                    self.said = Some(Said::Refused("No controller connected."));
                } else if let Some((action, place)) = self.place() {
                    self.said = None;
                    self.wait = Some(Wait { action, place, until: now + WAIT, ready: false, pushed: true, since: now, deaf: now + DEAF });
                    did.spend = true;
                }
            }
            Part::Clear(..) => did.pressed |= self.clear(now),
            Part::Choice(_, by) => {
                if let Some(row) = self.row() {
                    did.pressed |= self.choose(row, by, now);
                }
            }
            Part::Restore(_) => did.pressed |= self.restore(now),
            Part::Tab(set) => did.moved |= self.choose_tab(set),
            Part::Reset => {
                self.ask = Some(false);
                self.asked = false;
                self.said = None;
                (did.pressed, did.spend) = (true, true);
            }
        }
    }

    fn clear(&mut self, now: f64) -> bool {
        let Some((a, place)) = self.place() else { return false };
        let lost = bindings::change(now, |b| {
            let t = b.of_mut(self.tab);
            t.clear(a, place).then(|| t.shown(a).is_none())
        });
        self.said = lost.filter(|&l| l).map(|_| Said::Words(vec![words(self.none_now(a))]));
        lost.is_some()
    }

    fn restore(&mut self, now: f64) -> bool {
        let Some(row) = self.row() else { return false };
        if !bindings::now().of(self.tab).changed(row) {
            return false;
        }
        let moved = bindings::change(now, |b| b.of_mut(self.tab).reset_row(row));
        self.said = self.moved(&moved);
        true
    }

    fn none_now(&self, a: Action) -> String {
        format!("{} has no {} now.", short(a), if self.tab == Set::Controller { "button" } else { "key" })
    }

    /// What a change did to the others: as much of it as the line takes, those
    /// that lost their last button first.
    fn moved(&self, moved: &[Moved]) -> Option<Said> {
        let mut parts: Vec<Glyph> = Vec::new();
        let (lost, kept): (Vec<&Moved>, Vec<&Moved>) = moved.iter().partition(|m| m.lost);
        for m in lost.into_iter().chain(kept) {
            let mut more: Vec<Glyph> = Vec::new();
            if !parts.is_empty() {
                more.push(words("   "));
            }
            match m.got {
                _ if m.lost => more.push(words(self.none_now(m.action))),
                Some(b) => more.extend([words(format!("{} is now on ", short(m.action))), glyphs::of(b, m.action.group())]),
                // It lost one of its two.
                None => more.extend([words(format!("{} is now only on ", short(m.action))), glyphs::of(m.left?, m.action.group())]),
            }
            if parts.iter().chain(&more).map(Glyph::w).sum::<f32>() <= W {
                parts.extend(more);
            }
        }
        (!parts.is_empty()).then_some(Said::Words(parts))
    }

    fn question(&mut self, a: &Asks, now: f64, did: &mut Did) {
        let Some(mut yes) = self.ask else { return };
        if let Some(b) = a.hover.and_then(crate::quit::button_at) {
            yes = b;
        }
        let (_, side) = self.hold.go(a.x, now, 1e9, 1e9);
        if side && a.x != 0 && yes != (a.x > 0) {
            yes = a.x > 0;
            did.moved = true;
        }
        self.ask = Some(yes);
        self.asked = yes;
        let clicked = a.released.and_then(|p| crate::quit::button_at(p.at).filter(|&b| crate::quit::button_at(p.from) == Some(b)));
        let answer = if a.back { Some(false) } else { clicked.or(a.confirm.then_some(yes)) };
        let Some(yes) = answer else { return };
        (did.pressed, did.spend) = (true, true);
        self.ask = None;
        self.asked = yes;
        self.hold.spend();
        if yes {
            bindings::change(now, |b| b.of_mut(self.tab).reset());
            // (The button is dimmed now.)
            (self.at, self.col, self.top) = (At::Line(0), 0, 0);
        }
    }

    // ---- "Press a button".

    /// What is held on the page's device now: nothing counts until it is all let
    /// go. `buttons`: how many are down.
    pub fn held(&mut self, buttons: usize, triggers: f32, sticks: f32) {
        let Some(w) = &mut self.wait else { return };
        if self.tab == Set::Keyboard {
            w.ready |= buttons == 0;
            return;
        }
        w.ready |= buttons == 0 && triggers < TRIGGER_LET_GO && sticks < STICK_LET_GO;
        w.pushed &= sticks >= STICK_LET_GO;
    }

    /// The triggers as they are now: one was pulled.
    pub fn trigger(&self, left: f32, right: f32) -> Option<Got> {
        self.wait.filter(|w| w.ready && self.tab == Set::Controller)?;
        let one = |v: f32, b| (v > TRIGGER_PRESSED).then_some(Got::Button(b));
        one(left, Bind::LeftTrigger).or(one(right, Bind::RightTrigger))
    }

    /// The sticks as they are now (`moving`: Leon's): the way one was just pushed.
    pub fn stick(&mut self, other: (f32, f32), moving: (f32, f32)) -> Option<Got> {
        let w = self.wait.as_mut().filter(|_| self.tab == Set::Controller)?;
        let far = |(x, y): (f32, f32)| x.abs().max(y.abs());
        if !w.ready || w.pushed || far(other).max(far(moving)) <= STICK_PRESSED {
            return None;
        }
        w.pushed = true;
        if far(moving) > far(other) {
            return Some(if w.action.group() == Group::Menus { Got::Button(Bind::OtherStick(Dir::Up)) } else { Got::MovingStick });
        }
        let (x, y) = other;
        Some(Got::Button(Bind::OtherStick(match () {
            _ if y.abs() >= x.abs() && y < 0.0 => Dir::Up,
            _ if y.abs() >= x.abs() => Dir::Down,
            _ if x < 0.0 => Dir::Left,
            _ => Dir::Right,
        })))
    }

    /// Something was pressed while it waits.
    pub fn got(&mut self, got: Got, now: f64) -> Did {
        let Some(w) = self.wait else { return Did::default() };
        let refuse = |page: &mut Page, why| {
            page.said = Some(Said::Refused(why));
            // (What was pressed with it doesn't count either.)
            page.wait = Some(Wait { until: now + WAIT, ready: false, deaf: now + DEAF, ..w });
            Did::default()
        };
        let b = match got {
            Got::Tap | Got::Button(Bind::Button(Button::Start) | Bind::Key(K::Escape)) if !w.ready && now < w.deaf => return Did::default(),
            Got::Cancel | Got::Tap | Got::Button(Bind::Button(Button::Start) | Bind::Key(K::Escape)) => {
                self.wait = None;
                self.said = None;
                self.hold.spend();
                return Did { pressed: true, spend: true, ..Did::default() };
            }
            _ if !w.ready => return Did::default(),
            Got::MovingStick => return refuse(self, "That stick moves Leon."),
            Got::Button(b) => b,
        };
        // (On a Deck this is a thumb resting on a stick.)
        if b == Bind::Button(Button::Misc1) && device() == Device::Deck {
            return Did::default();
        }
        let refused = match bindings::now().of(self.tab).check(w.action, b) {
            // Only the page's own device counts.
            Err(Refused::WrongDevice) => return Did::default(),
            Err(r) => Some(r),
            Ok(()) if device() == Device::Deck => bindings::refused_on_deck(w.action, b),
            Ok(()) => None,
        };
        if let Some(r) = refused {
            return refuse(self, match r {
                Refused::Menus => "Menus need that one.",
                Refused::Wheel => "The wheel can't be held.",
                _ => "That one belongs to the system.",
            });
        }
        let moved = bindings::change(now, |all| all.of_mut(self.tab).put(w.action, w.place, b)).unwrap_or_default();
        println!("controls: {} {} is {}", w.action.name(), if w.place == 0 { "main" } else { "second" }, b.name());
        self.wait = None;
        self.hold.spend();
        self.said = self.moved(&moved).or_else(|| (!only_some(b)).then(|| Said::Words(vec![words(format!("{} is now on ", short(w.action))), glyphs::of(b, w.action.group())])));
        Did { pressed: true, spend: true, ..Did::default() }
    }

    /// (Tests) The box is on an action's first place; the reset question is up.
    #[cfg(test)]
    pub fn at_action(tab: Set, a: Action) -> Page {
        let mut p = Page::new(if tab == Set::Controller { Scheme::Controller } else { Scheme::Keyboard });
        p.tab = tab;
        let i = entries(tab).iter().position(|e| *e == Entry::Row(Row::Places(a))).unwrap();
        (p.at, p.top) = (At::Line(i), i.min(entries(tab).len() - PAGE));
        p
    }

    #[cfg(test)]
    pub fn with_question(scheme: Scheme) -> Page {
        let mut p = Page::new(scheme);
        (p.at, p.ask) = (At::Reset, Some(false));
        p
    }

    /// The reset question is up.
    pub fn asking(&self) -> bool {
        self.ask.is_some()
    }

    /// Nothing was pressed for too long.
    pub fn late(&self, now: f64) -> bool {
        self.wait.is_some_and(|w| now >= w.until)
    }

    // ---- The bar.

    pub fn acts(&self) -> Vec<Act> {
        if self.wait.is_some() {
            return vec![Act::Cancel];
        }
        if self.ask.is_some() {
            return vec![Act::Select, Act::Back];
        }
        let now = bindings::now();
        let t = now.of(self.tab);
        let mut acts = match self.place() {
            Some((a, c)) if t.places(a)[c].is_some() => vec![Act::MoveAll, Act::Tab, Act::Alter, Act::Clear],
            Some(_) => vec![Act::MoveAll, Act::Tab, Act::Set],
            None if self.at == At::Reset => vec![Act::Move, Act::Tab, Act::Select],
            None => vec![Act::Move, Act::Tab, Act::Alter],
        };
        if self.row().is_some_and(|r| t.changed(r)) {
            acts.push(Act::Default);
        }
        acts.push(Act::Back);
        // (The tabs show their buttons too.)
        if actions::rect(self.scheme, &acts).is_some_and(|r| r[2] > BAR_MAX) {
            acts.retain(|&a| a != Act::Tab);
        }
        acts
    }

    // ---- The drawing.

    /// What the question asks, while it is up or fading out.
    pub fn question_ui(&self) -> Vec<Ui> {
        let text = if self.tab == Set::Controller { "Reset the controller's buttons?" } else { "Reset the keyboard and mouse?" };
        crate::quit::ui(text, self.ask.unwrap_or(self.asked))
    }

    /// The page without its panel (settings_ui.rs `plate`). `box_a`: the box's
    /// opacity.
    pub fn ui(&self, now: f64, box_a: f32) -> Vec<Ui> {
        let binds = bindings::now();
        let t = binds.of(self.tab);
        let list = entries(self.tab);
        let mut ui = vec![label(X, 20.5, "Customize controls", 17.0, WHITE, 1.0)];
        draw_tabs(&mut ui, self.tab, self.scheme);
        // The heading that stays: the group of the first line, and the columns.
        let menus = list.iter().position(|&e| e == Entry::Heading).is_some_and(|h| self.top > h);
        {
            let ui = &mut ui;
            ui.push(label(X + 10.0, 44.0, if menus { "In menus" } else { "In play" }, 14.0, ACCENT_HI, 1.0));
            for (x, text) in CELL_X.into_iter().zip(["Main", "Second"]) {
                centred(ui, x + CELL.0 / 2.0, 44.0, text, 12.5, ACCENT_HI, 0.9);
            }
            ui.push(Ui::Rect([X, 54.0, W, 1.0], rgba(ACCENT_HI, 0.35)));
        }
        for (i, &e) in list.iter().enumerate().skip(self.top).take(PAGE) {
            let y = line_y(i, self.top);
            let own = self.at == At::Line(i);
            let waits = self.wait.filter(|_| own);
            let Entry::Row(row) = e else {
                ui.push(label(X + 10.0, y + ROW_H / 2.0 + 1.0, "In menus", 14.0, ACCENT_HI, 1.0));
                ui.push(Ui::Rect([X, y + ROW_H - 1.0, W, 1.0], rgba(ACCENT_HI, 0.35)));
                continue;
            };
            let clear = self.place().filter(|_| own && self.wait.is_none() && self.clearable).map(|p| p.1);
            draw_row(&mut ui, t, row, y, clear, waits.map(|w| w.place));
        }
        BAR.draw(&mut ui, self.top, list.len(), self.bar);
        let text = if self.tab == Set::Controller { "Reset controller" } else { "Reset keyboard" };
        settings_ui::button(&mut ui, RESET_AT, text, !t.is_default());
        // "Press a button": all the rest is dimmed, its own row less.
        if let (Some(w), At::Line(i)) = (self.wait, self.at) {
            let y = line_y(i, self.top);
            let (x0, x1) = (settings_ui::PANEL[0], settings_ui::PANEL[2]);
            let mut veil = |x: f32, y0: f32, w: f32, y1: f32, a: f32| ui.push(Ui::Rect([x, y0, w, y1 - y0], rgba(INK, a)));
            let tab = tabs(self.scheme)[0].0 - 30.0;
            veil(tab, 8.0, X + W + 4.0 - tab, 31.0, 0.62);
            veil(x0, 34.0, x1, y - 1.0, 0.62);
            veil(x0, y - 1.0, X + W + 2.0 - x0, y + ROW_H, 0.25);
            veil(X + W + 2.0, y - 1.0, x0 + x1 - X - W - 2.0, y + ROW_H, 0.62);
            veil(x0, y + ROW_H, x1, 265.0, 0.62);
            waiting(&mut ui, cell_rect(y, w.place), self.tab, w, now);
        }
        let mut x = X;
        for part in self.line(t) {
            match part {
                Glyph::Text(text, size) => {
                    ui.push(label(x, 280.0, &text, size, WHITE, 0.9));
                    x += label_width(&text, size);
                }
                g => {
                    g.draw(&mut ui, x, 280.0);
                    x += g.w();
                }
            }
        }
        if box_a > 0.0 {
            ui.push(Ui::Select(self.rect(), box_a));
        }
        ui
    }

    /// The line at the bottom.
    fn line(&self, t: &bindings::Table) -> Vec<Glyph> {
        if crate::settings::failed() {
            return vec![words("Couldn't save. These settings last until you close the game.")];
        }
        match &self.said {
            Some(Said::Words(w)) => return w.clone(),
            Some(Said::Refused(why)) => return vec![words(*why)],
            None => {}
        }
        if self.wait.is_some() {
            let g = if self.scheme == Scheme::Controller { Glyph::Menu } else { Glyph::key("Esc") };
            return vec![g, words("  cancels.")];
        }
        let pad = self.tab == Set::Controller;
        let line = match self.row() {
            None => "Puts this tab back. The other tab stays.",
            Some(Row::Stick) => "In menus the left stick always moves the box.",
            Some(Row::AimMode) => match t.aim_mode() {
                AimMode::Toggle => "Press once to aim, again to lower the gun.",
                AimMode::Hold if pad => "Hold the button to aim. Let go to lower the gun.",
                AimMode::Hold => "Hold the button or key to aim. Let go to lower the gun.",
            },
            Some(Row::Places(a)) => {
                // The pages' own button isn't on this controller.
                if let Some(b) = t.stands_in(a).filter(|_| t.shown(a).is_some()) {
                    return vec![words("Not on this controller: "), glyphs::of(b, Group::Menus), words("  does it too.")];
                }
                if self.place().is_some_and(|(a, c)| t.places(a)[c].is_some_and(only_some)) {
                    return vec![words("Only on controllers with this button.")];
                }
                match a {
                    Action::PrevPage | Action::NextPage if t.shown(a).is_none() => {
                        let Some(b) = t.stands_in(a) else { return Vec::new() };
                        return vec![words("While it has none, "), glyphs::of(b, Group::Menus), words("  does it: the way here must stay.")];
                    }
                    Action::Aim if !pad => "The mouse turns the aim.",
                    Action::Aim if t.stick() == Stick::Right => "The right stick turns the aim.",
                    Action::Aim => "The left stick turns the aim.",
                    Action::Knife => "Tap: it stays out. Hold: it goes away when you let go.",
                    Action::Menu if pad => "Start always opens it too.",
                    Action::Menu => "Esc always opens it too.",
                    Action::DodgeHold => "Hold it and press a move key: dodge, step or turn.",
                    Action::TurnAround | Action::StepForward | Action::DodgeLeft | Action::DodgeRight if !pad => return dodge_line(t, a),
                    Action::ZoomIn | Action::ZoomOut => "Only while you look through a scope.",
                    Action::MapIn | Action::MapOut => "+ and - always work too.",
                    Action::Use => "In the inventory, and for an item you find.",
                    _ if pad => "Choose a place, then press the button you want.",
                    _ => "Choose a place, then press the key you want.",
                }
            }
        };
        // Start and Esc are drawn.
        match line.split_once(' ') {
            Some(("Start", rest)) => vec![Glyph::Menu, words(format!("  {rest}"))],
            Some(("Esc", rest)) => vec![Glyph::key("Esc"), words(format!("  {rest}"))],
            _ => vec![words(line)],
        }
    }
}

/// "[Shift] + [A] does this too": the keys a one-press dodge doubles.
fn dodge_line(t: &bindings::Table, a: Action) -> Vec<Glyph> {
    const ONE: &str = "A key here does it with one press.";
    let way = match a {
        Action::TurnAround => Action::MoveBack,
        Action::StepForward => Action::MoveForward,
        Action::DodgeLeft => Action::MoveLeft,
        _ => Action::MoveRight,
    };
    let hold = glyphs::both(t.places(Action::DodgeHold)).into_iter().next();
    let (Some(hold), Some(way)) = (hold, t.places(way)[0]) else { return vec![words(ONE)] };
    let keys = Glyph::Row(3.0, vec![hold, Glyph::text("+", 11.0), glyphs::of(way, Group::Play)]);
    let full = vec![keys.clone(), words(format!("  does this too. {ONE}"))];
    if full.iter().map(Glyph::w).sum::<f32>() <= W { full } else { vec![keys, words("  does this too.")] }
}

/// Text of the bottom line.
fn words(t: impl Into<String>) -> Glyph {
    Glyph::Text(t.into(), 12.5)
}

/// Backspace clears the place instead of going back: on a Mac, whose "delete" key
/// it is, unless the reset question is up (there it is No).
pub fn backspace_clears(mac: bool, asking: bool) -> bool {
    mac && !asking
}

/// Not every controller has this button.
fn only_some(b: Bind) -> bool {
    matches!(b, Bind::Button(Button::Paddle1 | Button::Paddle2 | Button::Paddle3 | Button::Paddle4 | Button::Touchpad))
}

/// An action's name in its row (as on the controls picture).
fn name(row: Row) -> &'static str {
    use Action::*;
    match row {
        Row::Stick => "Move / aim",
        Row::AimMode => "Aim mode",
        Row::Places(a) => match a {
            MoveForward => "Move forward",
            MoveBack => "Move back",
            MoveLeft => "Move left",
            MoveRight => "Move right",
            Aim => "Aim",
            DodgeHold => "Dodge / step (hold)",
            Picture => "Controls picture",
            PrevPage => "Previous page",
            NextPage => "Next page",
            Help => "Help",
            Use => "Item - Use",
            Combine => "Item - Combine",
            MapIn => "Map - Zoom in",
            MapOut => "Map - Zoom out",
            a => crate::controls::words(a, AimMode::Hold),
        },
    }
}

/// Its name in a sentence.
fn short(a: Action) -> &'static str {
    use Action::*;
    match a {
        Fire => "Fire",
        Act => "Action",
        Knife => "Knife",
        Ashley => "Ashley",
        Menu => "Inventory",
        DodgeHold => "Dodge / step",
        TurnAround => "Turn around",
        StepForward => "Step forward",
        DodgeLeft => "Dodge left",
        DodgeRight => "Dodge right",
        ZoomIn => "Zoom in",
        ZoomOut => "Zoom out",
        Use => "Use",
        Combine => "Combine",
        MapIn => "Map zoom in",
        MapOut => "Map zoom out",
        a => name(Row::Places(a)),
    }
}

fn label(x: f32, cy: f32, text: &str, size: f32, c: [f32; 3], a: f32) -> Ui {
    Ui::Label((x, cy), text.into(), size, rgba(c, a))
}

fn centred(ui: &mut Vec<Ui>, cx: f32, cy: f32, text: &str, size: f32, c: [f32; 3], a: f32) {
    ui.push(label(cx - label_width(text, size) / 2.0, cy, text, size, c, a));
}

fn cell_rect(y: f32, c: usize) -> [f32; 4] {
    [CELL_X[c], y + 3.0, CELL.0, CELL.1]
}

/// A dark box with a thin edge.
fn well(ui: &mut Vec<Ui>, [x, y, w, h]: [f32; 4], a: f32) {
    ui.push(Ui::RoundRect([x, y, w, h], 2.0, rgba(mul(ACCENT, 0.55), a), rgba(mul(ACCENT, 0.35), a)));
    ui.push(Ui::RoundRect([x + 0.8, y + 0.8, w - 1.6, h - 1.6], 1.4, rgba([0.03, 0.02, 0.012], 1.0), rgba(INK, 1.0)));
}

/// The tabs' places: x and width. The page buttons are around them, the last
/// one ends where the rows do.
fn tabs(scheme: Scheme) -> [(f32, f32); 2] {
    let w = TABS.map(|t| label_width(t.1, 13.0) + 18.0);
    let [_, next] = page_buttons(scheme);
    let x1 = X + W - next.w() - 4.0 - w[1];
    [(x1 - 4.0 - w[0], w[0]), (x1, w[1])]
}

fn page_buttons(scheme: Scheme) -> [Glyph; 2] {
    match scheme {
        Scheme::Controller => ["LB", "RB"].map(|n| Glyph::Pill(device().pill(n))),
        Scheme::Keyboard => [K::Q, K::E].map(glyphs::key),
    }
}

fn draw_tabs(ui: &mut Vec<Ui>, on: Set, scheme: Scheme) {
    let [prev, next] = page_buttons(scheme);
    let at = tabs(scheme);
    prev.draw(ui, at[0].0 - 4.0 - prev.w(), TABS_CY);
    for ((set, text), (x, w)) in TABS.into_iter().zip(at) {
        let r = [x, TABS_CY - 9.0, w, 18.0];
        if set == on {
            ui.push(Ui::RoundRect(r, 2.0, rgba(ACCENT_HI, 1.0), rgba(ACCENT, 1.0)));
            let face = [x + 0.8, r[1] + 0.8, w - 1.6, 16.4];
            ui.push(Ui::RoundRect(face, 1.4, rgba(mix(FACE, ACCENT, 0.55), 1.0), rgba(mix(FACE, ACCENT, 0.2), 1.0)));
        } else {
            well(ui, r, 1.0);
        }
        centred(ui, x + w / 2.0, TABS_CY, text, 13.0, WHITE, if set == on { 1.0 } else { 0.6 });
    }
    next.draw(ui, X + W - next.w(), TABS_CY);
}

/// A row. `clear`: the place that shows its "x"; `skip`: the one that waits.
fn draw_row(ui: &mut Vec<Ui>, t: &bindings::Table, row: Row, y: f32, clear: Option<usize>, skip: Option<usize>) {
    let cy = y + ROW_H / 2.0;
    ui.push(Ui::RoundRect([X, y, W, ROW_H], 2.0, rgba(FACE, 0.6), rgba(INK, 0.6)));
    ui.push(Ui::Rect([X, y + ROW_H - 1.0, W, 1.0], rgba(ACCENT, 0.3)));
    ui.push(label(X + 10.0, cy, name(row), 15.0, WHITE, 1.0));
    if t.changed(row) {
        restore(ui, RESTORE_X, cy);
    }
    let Row::Places(a) = row else {
        let (glyph, text, last) = match row {
            Row::Stick if t.stick() == Stick::Right => (Some(Glyph::Stick("R")), "Right stick", true),
            Row::Stick => (Some(Glyph::Stick("L")), "Left stick", false),
            _ => (None, if t.aim_mode() == AimMode::Toggle { "Toggle" } else { "Hold" }, t.aim_mode() == AimMode::Toggle),
        };
        choice(ui, cy, glyph, text, last);
        return;
    };
    let places = t.places(a);
    // The keyboard's one-press dodges: the held key does them.
    let doubled = t.set() == Set::Keyboard && matches!(a, Action::TurnAround | Action::StepForward | Action::DodgeLeft | Action::DodgeRight);
    for c in (0..2).filter(|&c| skip != Some(c)) {
        cell(ui, y, c, places[c], a, clear == Some(c), c == 0 && t.shown(a).is_none() && !doubled);
    }
}

fn cell(ui: &mut Vec<Ui>, y: f32, c: usize, b: Option<Bind>, a: Action, clear: bool, none: bool) {
    let r = cell_rect(y, c);
    let ([x, y, w, h], locked) = (r, a.locked(c));
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    well(ui, r, if locked { 0.45 } else { 1.0 });
    let Some(b) = b else {
        if none {
            centred(ui, cx, cy, "Not set", 13.0, ACCENT_HI, 1.0);
        } else {
            ui.push(Ui::Rect([cx - 3.5, cy - 0.5, 7.0, 1.0], rgba(WHITE, 0.35)));
        }
        return;
    };
    let g = glyphs::of(b, a.group());
    let mut v = Vec::new();
    let at = if clear { (cx - 9.0).max(x + 2.0 + g.w() / 2.0) } else { cx };
    g.draw(&mut v, at - g.w() / 2.0, cy);
    ui.extend(v);
    if locked {
        // (A veil: the button's shapes lie on each other and would show
        // through if they were faded.)
        ui.push(Ui::Rect([x + 2.0, y + 2.0, w - 4.0, h - 4.0], rgba(INK, 0.58)));
    }
    if clear {
        let q = x + w - 11.0;
        ui.push(Ui::Rect([x + w - 21.5, y + 3.0, 0.8, h - 6.0], rgba(ACCENT, 0.45)));
        for s in [1.0, -1.0] {
            stroke(ui, &[(q - 3.0, cy - 3.0 * s), (q + 3.0, cy + 3.0 * s)], 1.5);
        }
    }
}

/// "Press a button... 4", pulsing.
fn waiting(ui: &mut Vec<Ui>, r: [f32; 4], tab: Set, w: Wait, now: f64) {
    let [x, y, wd, h] = r;
    let pulse = 0.09 * (((now - w.since) * std::f64::consts::TAU / 1.2).sin() as f32);
    ui.push(Ui::RoundRect(r, 2.0, rgba(mul(ACCENT, 1.15), 1.0), rgba(mul(ACCENT, 0.9), 1.0)));
    let face = |t: f32| rgba(mix(FACE, ACCENT, t + pulse), 1.0);
    ui.push(Ui::RoundRect([x + 0.8, y + 0.8, wd - 1.6, h - 1.6], 1.4, face(0.45), face(0.15)));
    let left = (w.until - now).ceil().clamp(1.0, WAIT) as i32;
    let what = if tab == Set::Controller { "button" } else { "key" };
    centred(ui, x + wd / 2.0, y + h / 2.0, &format!("Press a {what}... {left}"), 12.0, WHITE, 1.0);
}

fn choice(ui: &mut Vec<Ui>, cy: f32, g: Option<Glyph>, text: &str, last: bool) {
    let (x, w) = CHOICE;
    well(ui, [x, cy - 10.0, w, 20.0], 1.0);
    let size = if g.is_some() { 13.0 } else { 14.0 };
    let l = label_width(text, size);
    let whole = g.as_ref().map_or(0.0, |g| g.w() + 4.0) + l;
    if let Some(g) = g {
        g.draw(ui, x + w / 2.0 - whole / 2.0, cy);
    }
    ui.push(label(x + w / 2.0 + whole / 2.0 - l, cy, text, size, WHITE, 1.0));
    for (tip, back, on) in [(282.0, 290.0, last), (418.0, 410.0, !last)] {
        let p = vec![(back, cy - 5.5), (back, cy + 5.5), (tip, cy)];
        let grey = [0.40, 0.31, 0.24];
        let (top, bottom) = if on { (rgba(ACCENT_HI, 1.0), rgba(ACCENT, 1.0)) } else { (rgba(grey, 0.45), rgba(grey, 0.45)) };
        ui.push(Ui::Poly(p, top, bottom));
    }
}

/// A line of straight pieces, `w` wide.
fn stroke(ui: &mut Vec<Ui>, p: &[(f32, f32)], w: f32) {
    let hi = rgba(ACCENT_HI, 1.0);
    for q in p.windows(2) {
        let (a, b) = (q[0], q[1]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = (dx * dx + dy * dy).sqrt().max(1e-3);
        let (nx, ny) = (-dy / l * w / 2.0, dx / l * w / 2.0);
        ui.push(Ui::Poly(vec![(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)], hi, hi));
    }
    for c in p {
        ui.push(Ui::Circle(*c, w / 2.0, hi));
    }
}

/// The small arrow back to the default: most of a circle, and a point.
fn restore(ui: &mut Vec<Ui>, cx: f32, cy: f32) {
    const R: f32 = 4.3;
    const FROM: f32 = -2.2;
    const TO: f32 = 2.9;
    let on = |a: f32| (cx + R * a.cos(), cy + 0.4 + R * a.sin());
    // One outline, so that nothing overlaps: out along the outside, back inside.
    let edge = |r: f32, i: i32| {
        let a = FROM + (TO - FROM) * i as f32 / 20.0;
        (cx + r * a.cos(), cy + 0.4 + r * a.sin())
    };
    let hi = rgba(ACCENT_HI, 1.0);
    for i in 0..20 {
        ui.push(Ui::Poly(vec![edge(R + 0.65, i), edge(R + 0.65, i + 1), edge(R - 0.65, i + 1), edge(R - 0.65, i)], hi, hi));
    }
    let (ex, ey) = on(FROM);
    ui.push(Ui::Poly(vec![(ex - 2.9, ey + 2.6), (ex - 2.2, ey - 2.4), (ex + 2.4, ey + 1.0)], hi, hi));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(tab: Set) -> Page {
        let mut p = Page::new(Scheme::Controller);
        p.tab = tab;
        p
    }

    /// The box goes through every line and passes the heading; the list follows
    /// it. (Nothing is changed: "Reset" is dimmed.)
    #[test]
    fn box_goes_through_the_list() {
        for (tab, lines, heading) in [(Set::Controller, 24, 16), (Set::Keyboard, 28, 20)] {
            let list = entries(tab);
            assert_eq!((list.len(), list.iter().position(|e| *e == Entry::Heading)), (lines, Some(heading)));
            let mut p = page(tab);
            let mut seen = 1;
            while p.step(1) {
                let At::Line(i) = p.at else { panic!("the dimmed button") };
                assert!(i != heading && i >= p.top && i < p.top + PAGE);
                let [_, y, _, h] = p.rect();
                assert!(y >= Y0 && y + h <= Y0 + STEP * PAGE as f32);
                seen += 1;
            }
            assert_eq!(seen, lines - 1);
            while p.step(-1) {}
            assert_eq!((p.at, p.top), (At::Line(0), 0));
        }
    }

    /// The wheel, a finger and the bar move the list: the box stays on it.
    #[test]
    fn scrolling_keeps_the_box() {
        let mut p = page(Set::Keyboard);
        for _ in 0..40 {
            p.scroll(1);
            assert!(matches!(p.at, At::Line(i) if i >= p.top && i < p.top + PAGE && entries(p.tab)[i] != Entry::Heading));
        }
        assert_eq!(p.top, 28 - PAGE);
        for _ in 0..40 {
            p.scroll(-1);
            assert!(matches!(p.at, At::Line(i) if i >= p.top && i < p.top + PAGE && entries(p.tab)[i] != Entry::Heading));
        }
    }

    /// A Mac's delete key clears and never goes back, except in the question.
    #[test]
    fn a_macs_delete_key() {
        assert_eq!([(true, false), (true, true), (false, false), (false, true)].map(|(mac, asking)| backspace_clears(mac, asking)), [true, false, false, false]);
        // Clearing where there is nothing to clear: nothing happens.
        let mut p = page(Set::Keyboard);
        let clear = Asks { clear: true, ..Asks::default() };
        let choice = entries(Set::Keyboard).iter().position(|e| matches!(e, Entry::Row(Row::AimMode))).unwrap();
        for at in [At::Line(choice), At::Reset] {
            p.at = at;
            assert_eq!(p.input(&clear, 1.0), Did::default());
        }
        // An empty place.
        (p.at, p.col) = (At::Line(entries(Set::Keyboard).iter().position(|e| matches!(e, Entry::Row(Row::Places(Action::Aim)))).unwrap()), 1);
        assert_eq!(p.input(&clear, 1.0), Did::default());
        assert!(!p.asking());
    }

    #[test]
    fn what_is_at_a_point() {
        let mut p = page(Set::Controller);
        // Row 2 is Aim, row 3 its mode.
        let (y1, y2) = (Y0 + STEP + 10.0, Y0 + 2.0 * STEP + 10.0);
        assert_eq!((p.part_at((300.0, y1)), p.part_at((390.0, y1))), (Some(Part::Cell(1, 0)), Some(Part::Cell(1, 1))));
        assert_eq!((p.part_at((280.0, y2)), p.part_at((350.0, y2)), p.part_at((410.0, y2))), (Some(Part::Choice(2, -1)), Some(Part::Choice(2, 0)), Some(Part::Choice(2, 1))));
        assert_eq!((p.part_at((100.0, y1)), p.part_at((262.0, y1)), p.part_at((240.0, 248.0))), (None, None, None));
        // The "x" is there with the box only, and once the pointer is used.
        p.go_to(Part::Cell(1, 0));
        assert_eq!(p.part_at((340.0, y1)), Some(Part::Cell(1, 0)));
        p.clearable = true;
        assert_eq!((p.part_at((340.0, y1)), p.part_at((290.0, y1))), (Some(Part::Clear(1, 0)), Some(Part::Cell(1, 0))));
    }

    /// Nothing counts before what was held is let go; Start, Esc, a tap and the
    /// time end it.
    /// Every action that lost a button is in the line: put back by Default, or
    /// taken by a press, with a second button left or not.
    #[test]
    fn the_line_says_who_lost_a_button() {
        let p = page(Set::Keyboard);
        let said = |moved: &[Moved]| match p.moved(moved) {
            Some(Said::Words(v)) => v,
            _ => Vec::new(),
        };
        let of = |b, a: Action| glyphs::of(b, a.group());
        let (left, right, space) = (Bind::Mouse(crate::bindings::Mouse::Left), Bind::Mouse(crate::bindings::Mouse::Right), Bind::Key(K::Space));
        // Fire has Aim's right button, and Space still when Aim takes it back.
        let mut t = bindings::Table::new(Set::Keyboard);
        t.clear(Action::Aim, 0);
        t.put(Action::Fire, 0, right).unwrap();
        assert_eq!(said(&t.reset_row(Row::Places(Action::Aim))), [words("Fire is now only on "), of(space, Action::Fire)]);
        // Its second one is taken.
        let mut t = bindings::Table::new(Set::Keyboard);
        assert_eq!(said(&t.put(Action::DodgeLeft, 0, space).unwrap()), [words("Fire is now only on "), of(left, Action::Fire)]);
        // The last one.
        t.clear(Action::Aim, 0);
        assert_eq!(said(&t.put(Action::Aim, 0, left).unwrap()), [words(p.none_now(Action::Fire))]);
        // Default takes both of Fire's from Aim: said once.
        let mut t = bindings::Table::new(Set::Keyboard);
        t.clear(Action::Fire, 0);
        t.clear(Action::Fire, 1);
        t.put(Action::Aim, 0, left).unwrap();
        t.put(Action::Aim, 1, space).unwrap();
        assert_eq!(said(&t.reset_row(Row::Places(Action::Fire))), [words(p.none_now(Action::Aim))]);
    }

    #[test]
    fn waiting_for_a_press() {
        let mut p = page(Set::Controller);
        p.go_to(Part::Cell(1, 0));
        let asks = Asks { confirm: true, pads: true, ..Asks::default() };
        assert!(p.input(&asks, 10.0).spend && p.waits());
        p.held(1, 0.0, 0.0);
        assert_eq!((p.got(Got::Button(Bind::Button(Button::B)), 10.1), p.waits()), (Did::default(), true));
        assert_eq!(p.trigger(1.0, 0.0), None);
        p.held(0, 0.0, 0.3);
        // A stick that rests off its middle, then the one that moves Leon.
        assert_eq!(p.stick((0.3, 0.0), (0.0, 0.0)), None);
        assert_eq!(p.stick((0.0, 0.0), (0.0, -0.9)), Some(Got::MovingStick));
        p.got(Got::MovingStick, 11.0);
        assert!(p.waits() && p.said == Some(Said::Refused("That stick moves Leon.")));
        assert!(!p.late(15.9) && p.late(16.0));
        // Pushed once: again only after it was let go.
        assert_eq!(p.stick((0.0, 0.9), (0.0, 0.0)), None);
        p.held(0, 0.0, 0.0);
        assert_eq!(p.stick((0.2, 0.9), (0.0, 0.0)), Some(Got::Button(Bind::OtherStick(Dir::Down))));
        assert!(p.got(Got::Button(Bind::Button(Button::Start)), 12.0).pressed && !p.waits());
        // Without a controller there is nothing to wait for.
        p.input(&Asks { confirm: true, ..Asks::default() }, 13.0);
        assert!(!p.waits() && p.said == Some(Said::Refused("No controller connected.")));
    }
}
