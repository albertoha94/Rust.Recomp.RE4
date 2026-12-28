//! The achievements on screen (docs/DESIGN-ACHIEVEMENTS-UI.md, approved by the
//! user 2026-12-15): the notice when one unlocks, the round button on the main
//! menu, and the list it opens. What there is to show comes from
//! achievements.rs; input.rs says what is on the screen and gives the list its
//! input; everything is drawn in the port's palette with the game's font.
//!
//! The notice never covers health, a message or a result: lyt.rs `occupied`
//! gives what the game draws at the top of the screen, read from its own
//! layouts. On every results page (story, Coin Shoot) the title is right there
//! ("MISSION CLEARED!", "RESULT"), so it waits for the page after it.

use crate::achievements::{self, New, Progress, Row, LIST};
use crate::gfx::{label_width, Ui};
use crate::palette::{rgba, ACCENT, ACCENT_HI, CORNER, FACE, INK, WHITE};

pub type Colour = [f32; 3];

pub fn mul(c: Colour, k: f32) -> Colour {
    c.map(|v| v * k)
}

pub fn mix(a: Colour, b: Colour, t: f32) -> Colour {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// How a medal is drawn.
#[derive(Clone, Copy, PartialEq)]
enum Medal {
    /// Unlocked.
    Lit,
    Locked,
    /// Flat, in the round button's colours.
    Flat,
}

/// The game's round buttons (its wrench): ring and face colours.
const RING: Colour = [0.80, 0.51, 0.30];
const BUTTON_EDGE: Colour = [0.29, 0.192, 0.122];
const BUTTON_FACE: Colour = [0.42, 0.287, 0.176];
const BUTTON_HOLE: Colour = [0.40, 0.265, 0.16];

/// A medal: two ribbons, a disc and a star. `(x, y)` is the disc's centre, `r`
/// its radius; it reaches 1.35 r down.
fn medal(ui: &mut Vec<Ui>, (x, y): (f32, f32), r: f32, kind: Medal) {
    const RIBBON: [(f32, f32); 5] = [(-0.62, 0.45), (-0.80, 1.35), (-0.42, 1.14), (-0.12, 1.35), (-0.02, 0.6)];
    let ribbon = |s: f32| -> Vec<(f32, f32)> { RIBBON.iter().map(|&(a, b)| (x + s * a * r, y + b * r)).collect() };
    let star = |dy: f32, size: f32| -> Vec<(f32, f32)> {
        (0..10)
            .map(|i| {
                let a = (i as f32 * 36.0 - 90.0).to_radians();
                let q = if i % 2 == 1 { size * 0.45 } else { size };
                (x + q * a.cos(), y + dy + q * a.sin())
            })
            .collect()
    };
    let disc = |k: f32, top: Colour, bottom: Colour| {
        Ui::RoundRect([x - r * k, y - r * k, 2.0 * r * k, 2.0 * r * k], r * k, rgba(top, 1.0), rgba(bottom, 1.0))
    };
    if kind == Medal::Flat {
        for s in [1.0, -1.0] {
            ui.push(Ui::Poly(ribbon(s), rgba(RING, 1.0), rgba(RING, 1.0)));
        }
        for (k, c) in [(1.12, BUTTON_HOLE), (1.0, RING), (0.76, BUTTON_HOLE)] {
            ui.push(Ui::Circle((x, y), r * k, rgba(c, 1.0)));
        }
        ui.push(Ui::Poly(star(0.02 * r, 0.6 * r), rgba(RING, 1.0), rgba(RING, 1.0)));
        return;
    }
    let lit = kind == Medal::Lit;
    let of = |on: Colour, off: f32| rgba(if lit { on } else { mul(ACCENT, off) }, 1.0);
    for s in [1.0, -1.0] {
        ui.push(Ui::Poly(ribbon(s), of(ACCENT, 0.42), of(mul(ACCENT, 0.6), 0.28)));
    }
    ui.push(Ui::Circle((x, y), r * 1.1, rgba(INK, 1.0)));
    ui.push(if lit { disc(1.0, ACCENT_HI, ACCENT) } else { disc(1.0, mul(ACCENT, 0.55), mul(ACCENT, 0.4)) });
    ui.push(disc(0.8, if lit { FACE } else { INK }, INK));
    ui.push(Ui::Poly(star(0.03 * r, 0.62 * r), of(ACCENT_HI, 0.42), of(ACCENT, 0.34)));
}

// ---- The round button on the main menu.

/// Its name among the screen's buttons (input.rs adds it to the game's).
pub const BUTTON: &str = "PortAchievements";
/// Its centre, above the game's wrench, and the rectangle the box goes around.
const BUTTON_AT: (f32, f32) = (428.0, 196.0);
pub const BUTTON_RECT: [f32; 4] = [402.8, 170.8, 50.4, 50.4];

/// The button.
pub fn button() -> Vec<Ui> {
    let (x, y) = BUTTON_AT;
    let mut ui = vec![
        Ui::Circle((x, y), 25.6, rgba(RING, 0.25)),
        Ui::Circle((x, y), 25.2, rgba(RING, 0.5)),
        Ui::Circle((x, y), 24.7, rgba(RING, 1.0)),
        Ui::Circle((x, y), 20.8, rgba(mix(RING, [0.29, 0.19, 0.12], 0.5), 1.0)),
    ];
    for i in 0..12 {
        let t = i as f32;
        ui.push(Ui::Circle((x, y), 20.3 * (1.0 - t / 12.0), rgba(mix(BUTTON_EDGE, BUTTON_FACE, t / 11.0), 1.0)));
    }
    medal(&mut ui, (x, y - 2.2), 12.6, Medal::Flat);
    ui
}

// ---- The list.

/// The panel, and its rows: the first one, and from one to the next.
pub const PANEL: [f32; 4] = [40.0, 20.0, 400.0, 274.0];
const ROW: [f32; 4] = [56.0, 57.0, 368.0, 42.0];
pub const ROW_STEP: f32 = 45.5;
/// Rows on the panel at a time.
pub const PAGE: usize = 5;

/// Where the list is: the row the box is on, and the first one shown.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Place {
    pub sel: usize,
    pub top: usize,
}

impl Place {
    /// The box moves by `by` rows, and the list with it when the box passes an
    /// edge. False: already at the end.
    pub fn step(&mut self, by: i32, rows: usize) -> bool {
        let was = *self;
        self.sel = (self.sel as i32 + by).clamp(0, rows as i32 - 1) as usize;
        self.top = self.top.clamp((self.sel + 1).saturating_sub(PAGE), self.sel);
        *self != was
    }

    /// Five rows: the box keeps its place on the panel, except at the ends.
    pub fn page(&mut self, by: i32, rows: usize) -> bool {
        let was = *self;
        self.scroll(by * PAGE as i32, rows);
        self.step(by * PAGE as i32 + was.sel as i32 - self.sel as i32, rows);
        *self != was
    }

    /// The list moves by `by` rows; the box stays on the panel.
    pub fn scroll(&mut self, by: i32, rows: usize) -> bool {
        let was = *self;
        self.top = (self.top as i32 + by).clamp(0, rows.saturating_sub(PAGE) as i32) as usize;
        self.sel = self.sel.clamp(self.top, self.top + PAGE - 1);
        *self != was
    }

    /// The row at a point of the screen.
    pub fn row_at(&self, p: (f32, f32), rows: usize) -> Option<usize> {
        let i = ((p.1 - ROW[1]) / ROW_STEP).floor();
        let on = p.0 >= ROW[0] && p.0 < ROW[0] + ROW[2] && (0.0..PAGE as f32).contains(&i) && p.1 - ROW[1] - i * ROW_STEP < ROW[3];
        on.then(|| self.top + i as usize).filter(|&r| r < rows)
    }

    /// The box's rectangle.
    pub fn rect(&self) -> [f32; 4] {
        [ROW[0], ROW[1] + (self.sel - self.top) as f32 * ROW_STEP, ROW[2], ROW[3]]
    }
}

/// A list's scroll bar: its track, what a press on it may touch, the rows on the
/// panel at a time.
pub struct Bar {
    pub track: [f32; 4],
    pub touch: [f32; 4],
    pub page: usize,
}

const BAR: Bar = Bar { track: [431.0, 57.0, 5.0, 224.0], touch: [427.0, 52.0, 25.0, 234.0], page: PAGE };
const THUMB_MIN: f32 = 24.0;

/// A press on the scroll bar, until it is let go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// On the thumb, this far below its top; where the thumb's top is now.
    Thumb { grab: f32, y: f32 },
    /// On the track: the list went a page, once.
    Track,
}

/// The press at `p` is the scroll bar's (there is none when all rows fit).
pub fn on_bar(p: (f32, f32), rows: usize) -> bool {
    BAR.on(p, rows)
}

impl Bar {
    pub fn on(&self, p: (f32, f32), rows: usize) -> bool {
        let [x, y, w, h] = self.touch;
        rows > self.page && p.0 >= x && p.0 < x + w && p.1 >= y && p.1 < y + h
    }

    /// The thumb's height, and how far its top moves for one row.
    fn thumb(&self, rows: usize) -> (f32, f32) {
        let h = (self.track[3] * self.page as f32 / rows as f32).max(THUMB_MIN);
        (h, (self.track[3] - h) / (rows - self.page) as f32)
    }

    /// The bar pressed at `from`, the pointer now at `at`, the list's first row
    /// `top`; `hold` is what it was the last time (None: a new press). The list
    /// goes a page towards a press on the track, and with the thumb to the
    /// nearest row: by how many rows.
    pub fn hold(&self, hold: Option<Hold>, top: usize, from: (f32, f32), at: (f32, f32), rows: usize) -> (Hold, i32) {
        let (h, row) = self.thumb(rows);
        let [_, y0, _, len] = self.track;
        let y = y0 + top as f32 * row;
        let grab = match hold {
            Some(Hold::Track) => return (Hold::Track, 0),
            Some(Hold::Thumb { grab, .. }) => grab,
            None if from.1 < y => return (Hold::Track, -(self.page as i32)),
            None if from.1 >= y + h => return (Hold::Track, self.page as i32),
            None => from.1 - y,
        };
        let y = (at.1 - grab).clamp(y0, y0 + len - h);
        (Hold::Thumb { grab, y }, ((y - y0) / row).round() as i32 - top as i32)
    }

    /// Its thumb is brighter and where the pointer has it while it is dragged.
    pub fn draw(&self, ui: &mut Vec<Ui>, top: usize, rows: usize, hold: Option<Hold>) {
        if rows <= self.page {
            return;
        }
        let (h, row) = self.thumb(rows);
        let [x, y0, w, _] = self.track;
        let (y, c) = match hold {
            Some(Hold::Thumb { y, .. }) => (y, (CORNER, ACCENT_HI)),
            _ => (y0 + top as f32 * row, (ACCENT_HI, ACCENT)),
        };
        let (r, back) = (w / 2.0, rgba(mul(ACCENT, 0.30), 1.0));
        ui.push(Ui::RoundRect(self.track, r, back, back));
        ui.push(Ui::RoundRect([x, y, w, h], r, rgba(c.0, 1.0), rgba(c.1, 1.0)));
    }
}

impl Place {
    /// The list's scroll bar held (`Bar::hold`). True: the list moved.
    pub fn hold_bar(&mut self, hold: Option<Hold>, from: (f32, f32), at: (f32, f32), rows: usize) -> (Hold, bool) {
        let (hold, by) = BAR.hold(hold, self.top, from, at, rows);
        (hold, self.scroll(by, rows))
    }
}

/// A thin progress bar.
fn progress_bar(ui: &mut Vec<Ui>, [x, y, w, h]: [f32; 4], value: u32, max: u32) {
    let back = rgba(mul(ACCENT, 0.30), 1.0);
    ui.push(Ui::RoundRect([x, y, w, h], h / 2.0, back, back));
    if value > 0 && max > 0 {
        let w = (w * value.min(max) as f32 / max as f32).max(h);
        ui.push(Ui::RoundRect([x, y, w, h], h / 2.0, rgba(ACCENT_HI, 1.0), rgba(ACCENT, 1.0)));
    }
}

pub fn right_label(ui: &mut Vec<Ui>, right: f32, cy: f32, text: &str, size: f32, c: [f32; 4]) {
    ui.push(Ui::Label((right - label_width(text, size), cy), text.into(), size, c));
}

/// "12,400".
fn thousands(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// A small triangle pointing up or down, its box's corner at (x, y).
pub fn arrow(ui: &mut Vec<Ui>, x: f32, y: f32, w: f32, h: f32, up: bool) {
    let p = if up { vec![(x, y + h), (x + w / 2.0, y), (x + w, y + h)] } else { vec![(x, y), (x + w, y), (x + w / 2.0, y + h)] };
    ui.push(Ui::Poly(p, rgba(ACCENT_HI, 1.0), rgba(ACCENT_HI, 1.0)));
}

/// The list's panel with the box on its row; `hold`: the scroll bar is held.
pub fn list(rows: &[Row], at: Place, hold: Option<Hold>) -> Vec<Ui> {
    let [x, y, w, h] = PANEL;
    let line = rgba(ACCENT_HI, 1.0);
    let mut ui = vec![
        Ui::Rect(PANEL, rgba(INK, 0.95)),
        Ui::Rect([x, y, w, 1.0], line),
        Ui::Rect([x, y + h - 1.0, w, 1.0], line),
        Ui::Label((ROW[0], 34.0), "Achievements".into(), 17.0, rgba(WHITE, 1.0)),
        Ui::Rect([ROW[0], 46.0, ROW[2], 1.0], rgba(ACCENT_HI, 0.5)),
    ];
    let (done, all) = (rows.iter().filter(|r| r.date.is_some()).count() as u32, rows.len() as u32);
    let right = ROW[0] + ROW[2];
    let total = format!("{done} / {all}");
    right_label(&mut ui, right, 34.0, &total, 14.0, rgba(ACCENT_HI, 1.0));
    progress_bar(&mut ui, [right - label_width(&total, 14.0) - 8.0 - 70.0, 32.5, 70.0, 3.0], done, all);
    BAR.draw(&mut ui, at.top, rows.len(), hold);
    for (i, row) in rows.iter().skip(at.top).take(PAGE).enumerate() {
        let r = [ROW[0], ROW[1] + i as f32 * ROW_STEP, ROW[2], ROW[3]];
        let lit = row.date.is_some();
        let a = if lit { 0.95 } else { 0.6 };
        ui.push(Ui::RoundRect(r, 2.0, rgba(if lit { mix(FACE, ACCENT, 0.10) } else { FACE }, a), rgba(if lit { FACE } else { INK }, a)));
        ui.push(Ui::Rect([r[0], r[1] + r[3] - 1.0, r[2], 1.0], rgba(ACCENT, if lit { 0.8 } else { 0.3 })));
        medal(&mut ui, (77.0, r[1] + 18.2), 11.5, if lit { Medal::Lit } else { Medal::Locked });
        ui.push(Ui::Label((99.0, r[1] + 13.5), row.name.into(), 15.5, rgba(WHITE, if lit { 1.0 } else { 0.78 })));
        ui.push(Ui::Label((99.0, r[1] + 29.5), row.text.into(), 12.5, rgba(WHITE, if lit { 0.85 } else { 0.66 })));
        let right = right - 8.0;
        match (&row.date, row.progress) {
            (Some(date), _) => right_label(&mut ui, right, r[1] + 20.5, date, 12.5, rgba(ACCENT_HI, 1.0)),
            (None, Progress::Count(v, max)) => {
                right_label(&mut ui, right, r[1] + 15.5, &format!("{v} / {max}"), 13.0, rgba(WHITE, 0.85));
                progress_bar(&mut ui, [right - 60.0, r[1] + 26.0, 60.0, 3.0], v, max);
            }
            (None, Progress::Best(n)) => right_label(&mut ui, right, r[1] + 20.5, &format!("Best {}", thousands(n)), 13.0, rgba(WHITE, 0.85)),
            (None, Progress::Locked) => right_label(&mut ui, right, r[1] + 20.5, "Locked", 13.0, rgba(WHITE, 0.7)),
        }
    }
    if !rows.is_empty() {
        ui.push(Ui::Select(at.rect(), 1.0));
    }
    ui
}

// ---- The notice.

/// Its place, the same on every screen.
pub const NOTICE: [f32; 4] = [166.0, 4.0, 148.0, 34.0];
/// In gameplay it may go this far down to stay clear of something at the top
/// (its bottom edge), GAP points under it; else it waits.
const LOWEST: f32 = 80.0;
const GAP: f32 = 4.0;
/// Seconds: fade in, shown, fade out; the quick fade when something else needs
/// the screen; between two notices; after the something else has gone.
const FADE_IN: f32 = 0.3;
const SHOW: f32 = 4.0;
const FADE_OUT: f32 = 0.5;
const CUT: f32 = 0.2;
const BETWEEN: f64 = 0.3;
const AFTER: f64 = 0.5;
/// This many waiting: one notice with their number instead.
const TOGETHER: usize = 4;

/// What the screen allows now (input.rs).
#[derive(Clone, Debug, PartialEq)]
pub enum Screen {
    /// The window doesn't have the focus: the notice's time stands still.
    Away,
    /// Cutscene, movie, message, pause menu, loading...: nothing is shown.
    Busy,
    /// Aiming or knife out: no new notice; one already up stays.
    Aiming,
    /// Free but for these rectangles.
    Free { main_menu: bool, gameplay: bool, taken: Vec<[f32; 4]> },
}

/// The notice on the screen.
struct Up {
    items: Vec<New>,
    lines: Vec<String>,
    y: f32,
    /// How long it has been up, and the opacity it has.
    t: f32,
    alpha: f32,
    /// Something needs the screen: fading out, then it waits again.
    cut: bool,
}

#[derive(Default)]
pub struct Notice {
    waiting: Vec<New>,
    up: Option<Up>,
    /// When the last call was, and from when the next notice may come.
    last: Option<f64>,
    from: f64,
}

/// What happened this time, for the caller to do.
#[derive(Default, Debug, PartialEq)]
pub struct Did {
    /// A notice appeared: its sound.
    pub shown: bool,
    /// These were shown to the end: written down (`achievements::notified`).
    pub finished: Vec<&'static str>,
}

fn overlap(a: &[f32; 4], b: &[f32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

/// The notice's rectangle with its top at `y`.
fn at(y: f32) -> [f32; 4] {
    [NOTICE[0], y, NOTICE[2], NOTICE[3]]
}

/// Where it goes: its own place; in gameplay, if something is there, under it.
fn place(gameplay: bool, taken: &[[f32; 4]]) -> Option<f32> {
    let mut y = NOTICE[1];
    loop {
        let Some(under) = taken.iter().filter(|t| overlap(&at(y), t)).map(|t| t[1] + t[3]).reduce(f32::max) else {
            return (y + NOTICE[3] <= LOWEST).then_some(y);
        };
        y = under + GAP;
        if !gameplay || y + NOTICE[3] > LOWEST {
            return None;
        }
    }
}

impl Notice {
    /// Once a pass: takes what is new, moves on by the time since the last
    /// call. The notice to draw is `ui`.
    pub fn frame(&mut self, now: f64, new: Vec<New>, screen: &Screen) -> Did {
        let dt = (now - self.last.unwrap_or(now)).clamp(0.0, 0.1) as f32;
        self.last = Some(now);
        self.waiting.extend(new);
        let mut did = Did::default();
        if *screen == Screen::Away {
            // (`from` stands still too.)
            self.from += dt as f64;
            return did;
        }
        if *screen == Screen::Busy {
            self.from = self.from.max(now + AFTER);
        }
        if let Some(up) = self.up.as_mut() {
            let leaving = FADE_IN + SHOW;
            let in_way = match screen {
                Screen::Busy => true,
                Screen::Free { taken, .. } => taken.iter().any(|t| overlap(&at(up.y), t)),
                _ => false,
            };
            if in_way || up.cut {
                up.cut = true;
                up.alpha -= dt / CUT;
            } else {
                up.t += dt;
                up.alpha = (up.t / FADE_IN).min(1.0 - (up.t - leaving) / FADE_OUT).min(1.0);
            }
            if if up.cut { up.alpha <= 0.0 } else { up.t >= leaving + FADE_OUT } {
                // Cut off before its time was up: it comes again in full.
                let up = self.up.take().unwrap();
                if up.cut && up.t < leaving {
                    self.waiting.splice(0..0, up.items);
                } else {
                    did.finished = up.items.iter().filter(|n| !n.test).map(|n| n.id).collect();
                }
                self.from = self.from.max(now + BETWEEN);
            }
            return did;
        }
        let Screen::Free { main_menu, gameplay, taken } = screen else { return did };
        if now < self.from {
            return did;
        }
        // Found at start: together, on the main menu only. The others one by
        // one in the list's order, or together when they are many.
        let of = |start: bool| self.waiting.iter().filter(|n| n.at_start == start).copied().collect::<Vec<_>>();
        let mut items = if *main_menu { of(true) } else { Vec::new() };
        let mut together = items.len() > 1;
        if items.is_empty() {
            items = of(false);
            together = items.len() >= TOGETHER;
        }
        items.sort_by_key(|n| LIST.iter().position(|a| a.0 == n.id));
        if !together {
            items.truncate(1);
        }
        if items.is_empty() {
            return did;
        }
        let Some(y) = place(*gameplay, taken) else { return did };
        self.waiting.retain(|n| !items.contains(n));
        let lines = if together { vec![format!("{} achievements unlocked", items.len())] } else { vec!["Achievement unlocked".into(), achievements::name_of(items[0].id).into()] };
        println!("achievement notice: {} at y {y}", lines.join(": "));
        self.up = Some(Up { items, lines, y, t: 0.0, alpha: 0.0, cut: false });
        did.shown = true;
        did
    }

    /// The launcher shows them (`quiet`): takes the unlocks out of `new` and
    /// out of the waiting ones, for the caller to write down as shown. Test
    /// notices (RE4_ACH_TEST) and one already up stay.
    pub fn hand_over(&mut self, new: &mut Vec<New>) -> Vec<&'static str> {
        let mut ids = Vec::new();
        for list in [&mut self.waiting, new] {
            list.retain(|n| n.test || {
                ids.push(n.id);
                false
            });
        }
        ids
    }

    /// The notice to draw, if one is up.
    pub fn ui(&self) -> Vec<Ui> {
        let Some(up) = self.up.as_ref().filter(|u| u.alpha > 0.0) else { return Vec::new() };
        let [x, y, w, h] = at(up.y);
        let mut ui = vec![Ui::Rect([x, y, w, h], rgba(INK, 0.5)), Ui::Rect([x, y + h - 1.0, w, 1.0], rgba(ACCENT_HI, 1.0))];
        medal(&mut ui, (x + 19.0, y + 14.2), 9.2, Medal::Lit);
        let mut line = |cy: f32, text: &String, size: f32, c: Colour| ui.push(Ui::Label((x + 36.0, y + cy), text.clone(), size, rgba(c, 1.0)));
        match &up.lines[..] {
            [small, name] => {
                line(9.8, small, 13.0, ACCENT_HI);
                line(23.0, name, 17.0, WHITE);
            }
            lines => line(16.5, &lines[0], 17.0, WHITE),
        }
        ui.into_iter().map(|u| u.faded(up.alpha)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROWS: usize = LIST.len();

    #[test]
    fn list_moves() {
        let mut p = Place::default();
        assert!(!p.step(-1, ROWS));
        for _ in 0..4 {
            assert!(p.step(1, ROWS));
        }
        assert_eq!(p, Place { sel: 4, top: 0 });
        p.step(1, ROWS);
        assert_eq!(p, Place { sel: 5, top: 1 });
        assert_eq!(p.rect()[1], 57.0 + 4.0 * ROW_STEP);
        p.step(-1, ROWS);
        assert_eq!(p, Place { sel: 4, top: 1 });
        // Pages: to both ends, then nothing.
        p = Place::default();
        assert!(p.page(1, ROWS) && p == Place { sel: 5, top: 5 });
        assert!(p.page(1, ROWS) && p == Place { sel: 10, top: 10 });
        assert!(p.page(1, ROWS) && p == Place { sel: 14, top: 10 });
        assert!(!p.page(1, ROWS));
        assert!(p.page(-1, ROWS) && p == Place { sel: 9, top: 5 });
        // Scrolled: the box stays on the panel.
        p = Place { sel: 0, top: 0 };
        assert!(p.scroll(3, ROWS) && p == Place { sel: 3, top: 3 });
        assert!(p.scroll(100, ROWS) && p.top == 10);
        assert_eq!(p.row_at((200.0, 60.0), ROWS), Some(10));
        assert_eq!(p.row_at((200.0, 57.0 + 4.0 * ROW_STEP + 1.0), ROWS), Some(14));
        assert_eq!(p.row_at((200.0, 57.0 + 43.0), ROWS), None);
        assert_eq!(p.row_at((20.0, 60.0), ROWS), None);
        assert_eq!(thousands(12400), "12,400");
        assert_eq!(thousands(1234567), "1,234,567");
        assert_eq!(thousands(950), "950");
    }

    #[test]
    fn scroll_bar_is_held() {
        // 15 rows: the thumb is 74.67 high and goes 14.93 a row.
        let (h, row) = BAR.thumb(15);
        assert!((h - 74.667).abs() < 0.01 && (row - 14.933).abs() < 0.01);
        assert_eq!(BAR.thumb(100).0, THUMB_MIN);
        assert!(on_bar((427.0, 60.0), 15) && on_bar((451.0, 280.0), 15));
        assert!(!on_bar((426.0, 60.0), 15) && !on_bar((433.0, 60.0), PAGE));
        // Taken 20 below its top, it stays 20 above the pointer.
        let (mut p, from) = (Place::default(), (433.0, 77.0));
        let (hold, moved) = p.hold_bar(None, from, from, 15);
        assert!(!moved && hold == Hold::Thumb { grab: 20.0, y: 57.0 });
        let (hold, moved) = p.hold_bar(Some(hold), from, (300.0, 77.0 + 2.6 * row), 15);
        assert!(moved && p == Place { sel: 3, top: 3 });
        assert!(matches!(hold, Hold::Thumb { y, .. } if (y - 57.0 - 2.6 * row).abs() < 0.01));
        // Past the ends it stops there.
        let (hold, _) = p.hold_bar(Some(hold), from, (433.0, 900.0), 15);
        assert!(p.top == 10 && matches!(hold, Hold::Thumb { y, .. } if (y + h - 281.0).abs() < 0.01));
        assert!(!p.hold_bar(Some(hold), from, (433.0, 950.0), 15).1);
        p.hold_bar(Some(hold), from, (433.0, -50.0), 15);
        assert_eq!(p.top, 0);
        // The track: a page towards the press, once.
        let low = (433.0, 270.0);
        assert_eq!(p.hold_bar(None, low, low, 15), (Hold::Track, true));
        assert_eq!(p.top, 5);
        assert_eq!(p.hold_bar(Some(Hold::Track), low, low, 15), (Hold::Track, false));
        let high = (433.0, 58.0);
        assert_eq!((p.hold_bar(None, high, high, 15).1, p.top), (true, 0));
    }

    fn new(id: &'static str) -> New {
        New { id, at_start: false, test: false }
    }

    fn free(main_menu: bool, gameplay: bool) -> Screen {
        Screen::Free { main_menu, gameplay, taken: Vec::new() }
    }

    /// Runs for `secs` at 60 a second; the notices started (time, text) and
    /// what finished.
    fn run(n: &mut Notice, now: &mut f64, secs: f64, screen: &Screen) -> (Vec<(f64, String)>, Vec<&'static str>) {
        let (mut shown, mut done) = (Vec::new(), Vec::new());
        for _ in 0..(secs * 60.0).round() as u32 {
            *now += 1.0 / 60.0;
            let d = n.frame(*now, Vec::new(), screen);
            if d.shown {
                shown.push((*now, n.up.as_ref().unwrap().lines.join(": ")));
            }
            done.extend(d.finished);
        }
        (shown, done)
    }

    #[test]
    fn one_after_the_other_then_together() {
        let (mut n, mut now) = (Notice::default(), 10.0);
        // Three, out of order: in the list's order, about 0.3 s apart.
        n.frame(now, vec![new("max_tmp"), new("difficulty_normal"), new("coin_shoot_complete")], &Screen::Busy);
        let (shown, done) = run(&mut n, &mut now, 16.0, &free(false, true));
        assert_eq!(done, vec!["difficulty_normal", "max_tmp", "coin_shoot_complete"]);
        assert_eq!(shown[0].1, "Achievement unlocked: Normal Cleared");
        let apart = shown[1].0 - shown[0].0;
        assert!((apart - 5.1).abs() < 0.1, "{apart}");
        // 0.5 s after the busy screen.
        assert!((shown[0].0 - 10.5).abs() < 0.05, "{}", shown[0].0);
        // Four: one notice.
        n.frame(now, vec![new("max_tmp"), new("max_rifle"), new("max_magnum"), new("max_shotgun")], &free(false, true));
        let (shown, done) = run(&mut n, &mut now, 10.0, &free(false, true));
        assert!(shown.is_empty() && done.len() == 4, "shown at once, in the call above");
        assert!(n.up.is_none() && n.waiting.is_empty());
    }

    #[test]
    fn the_launcher_takes_the_unlocks_but_not_the_tests() {
        let start = |id| New { id, at_start: true, test: false };
        let test = New { id: "max_rifle", at_start: false, test: true };
        let mut n = Notice::default();
        n.frame(0.0, vec![start("max_tmp")], &Screen::Busy);
        let mut more = vec![new("max_magnum"), test];
        assert_eq!(n.hand_over(&mut more), vec!["max_tmp", "max_magnum"]);
        assert_eq!(more, vec![test]);
        assert!(n.waiting.is_empty());
    }

    #[test]
    fn found_at_start_waits_for_the_main_menu() {
        let start = |id| New { id, at_start: true, test: false };
        let (mut n, mut now) = (Notice::default(), 0.0);
        n.frame(now, vec![start("max_tmp"), start("max_rifle")], &Screen::Busy);
        assert!(run(&mut n, &mut now, 3.0, &free(false, true)).0.is_empty());
        let (shown, done) = run(&mut n, &mut now, 6.0, &free(true, false));
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].1, "2 achievements unlocked");
        assert_eq!(done.len(), 2);
        n.frame(now, vec![start("max_tmp")], &free(true, false));
        assert_eq!(n.up.as_ref().unwrap().lines[1], "TMP Maxed");
    }

    #[test]
    fn interrupted_it_comes_again_in_full() {
        let (mut n, mut now) = (Notice::default(), 0.0);
        n.frame(now, vec![new("max_tmp")], &free(false, true));
        run(&mut n, &mut now, 2.0, &free(false, true));
        let (_, done) = run(&mut n, &mut now, 0.25, &Screen::Busy);
        assert!(n.up.is_none() && done.is_empty());
        let (shown, done) = run(&mut n, &mut now, 6.0, &free(false, true));
        assert_eq!((shown.len(), done), (1, vec!["max_tmp"]));
        // In its last fade it was seen: not again.
        n.frame(now, vec![new("max_rifle")], &free(false, true));
        run(&mut n, &mut now, 4.5, &free(false, true));
        let (_, done) = run(&mut n, &mut now, 0.3, &Screen::Busy);
        assert_eq!(done, vec!["max_rifle"]);
    }

    #[test]
    fn aiming_holds_a_new_one_back_but_not_one_that_is_up() {
        let (mut n, mut now) = (Notice::default(), 0.0);
        n.frame(now, vec![new("max_tmp")], &Screen::Aiming);
        assert!(run(&mut n, &mut now, 3.0, &Screen::Aiming).0.is_empty());
        assert_eq!(run(&mut n, &mut now, 1.0, &free(false, true)).0.len(), 1);
        assert_eq!(run(&mut n, &mut now, 5.0, &Screen::Aiming).1, vec!["max_tmp"]);
    }

    #[test]
    fn away_its_time_stands_still() {
        let (mut n, mut now) = (Notice::default(), 0.0);
        n.frame(now, vec![new("max_tmp")], &free(false, true));
        run(&mut n, &mut now, 1.0, &free(false, true));
        assert!(run(&mut n, &mut now, 60.0, &Screen::Away).1.is_empty());
        assert!(!n.ui().is_empty());
        assert!(run(&mut n, &mut now, 3.0, &free(false, true)).1.is_empty());
        assert_eq!(run(&mut n, &mut now, 1.0, &free(false, true)).1, vec!["max_tmp"]);
    }

    #[test]
    fn places() {
        // Free; something in its place: under it in gameplay, else not.
        assert_eq!(place(true, &[]), Some(4.0));
        assert_eq!(place(true, &[[320.0, 5.0, 157.0, 68.0]]), Some(4.0));
        let bar = [140.0, 2.0, 200.0, 12.0];
        assert_eq!(place(true, &[bar]), Some(18.0));
        assert_eq!(place(false, &[bar]), None);
        // Under two, one below the other; too low: it waits.
        assert_eq!(place(true, &[bar, [200.0, 20.0, 50.0, 10.0]]), Some(34.0));
        assert_eq!(place(true, &[[200.0, 2.0, 50.0, 50.0]]), None);
    }
}
