//! The game's options pages for keys, controllers and the mouse: Sound,
//! Controls, Control settings, Other settings, Language and the icons' Test.
//! The game made them for a finger: sliders dragged by their knob, arrows
//! tapped, and only an OK button to leave.
//!
//! The layouts have no names, so a page is told by who draws it: the return
//! address of the Draw call in its `Render` (`PAGES`). lyt.rs reads the page
//! as it is drawn (`read`); input.rs moves the box over its rows (`Row`: a
//! slider, an arrow row and a switch are one each) and asks for slider changes
//! (`step`, `place`). They are done at the start of the page's next step
//! (`on_enter`, 20 a second whatever `--fps` is), before it looks at its
//! touches: `LYT_Cmp_Slider::SetVal`, then the page's own handler, which puts
//! the value to use. Sound must not skip the handler: its OK saves the copies
//! the handler keeps.
//!
//! RE4_OPTLOG=1 prints each change.

use crate::lyt::{self, Btn, Kind};
use crate::{input, Cpu, Host};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Which {
    Sound,
    Controls,
    /// Control settings: the aim speeds.
    Settings,
    Other,
    Language,
    /// Other settings' Test: the gameplay icons.
    Test,
}

/// The return address of each page's `LYT_CmpProduct::Draw` (Test draws two).
const PAGES: [(u32, Which); 7] = [
    (0x511e0, Which::Sound),
    (0xd558, Which::Controls),
    (0xc1d8, Which::Settings),
    (0xc740, Which::Other),
    (0x45010, Which::Language),
    (0x5f430, Which::Test),
    (0x5f454, Which::Test),
];

/// The page whose layout is drawn by the Draw call that returns to `lr`.
pub fn page_of(lr: u32) -> Option<Which> {
    PAGES.iter().find(|p| p.0 == lr).map(|p| p.1)
}

impl Which {
    /// The root of its buttons (lyt.rs).
    pub fn root(self) -> &'static str {
        match self {
            Which::Sound => "OptSound",
            Which::Controls => "OptControls",
            Which::Settings => "OptSettings",
            Which::Other => "OptOther",
            Which::Language => "OptLanguage",
            Which::Test => "OptTest",
        }
    }

    /// Up and down go through the rows in `rows`' order.
    pub fn in_order(self) -> bool {
        self != Which::Language
    }
}

/// `b` is on one of these pages.
pub fn on_page(b: &Btn) -> bool {
    PAGES.iter().any(|p| p.1.root() == b.root)
}

/// The page's OK, while it can be pressed: what Back presses. (Gone as soon as
/// the page starts to leave.)
pub fn ok(btns: &[Btn]) -> Option<&Btn> {
    btns.iter().find(|b| b.name == OK && b.enabled && on_page(b))
}

const OK: &str = "BtnOK";

/// `Bio4_CTTask_SoundSetting::Frame` and `Bio4_CTTask_ControllerSettingB::Frame`.
const SOUND_STEP: u32 = 0x511e8;
const OTHER_STEP: u32 = 0xc748;

pub fn hooks() -> [u32; 2] {
    [SOUND_STEP, OTHER_STEP]
}

/// The sliders: name, the step of their page, its handler for them (`task,
/// slider, MOVED`).
const SLIDERS: [(&str, u32, u32); 4] = [
    ("SldBGM", SOUND_STEP, 0x51148),
    ("SldSE", SOUND_STEP, 0x51114),
    ("SldTP", OTHER_STEP, 0xc5d0),
    ("SldSH", OTHER_STEP, 0xc5a0),
];
const MOVED: u32 = 2;
const SET_VALUE: u32 = 0x37728;

/// `LYT_Cmp_Slider`, `LYT_Cmp_Counter` (the arrow rows) and `LYT_Cmp_Switch`.
const SLIDER_VT: u32 = 0x1c28e8;
const COUNTER_VT: u32 = 0x1c27d0;
const SWITCH_VT: u32 = 0x1c286c;
/// A slider's parts, ends, value, and the touch that holds its knob.
const KNOB: u32 = 0x90;
const BAR: u32 = 0x94;
const AREA: u32 = 0x98;
const MAX: u32 = 0x9c;
const MIN: u32 = 0xa0;
const VALUE: u32 = 0xa8;
const TOUCH: u32 = 0xb0;

/// One press, one notch of the wheel: this part of the range.
const PARTS: i64 = 20;
/// Held, it sounds every this many steps (20 a second).
const SOUND_STEPS: u32 = 3;
/// The game's sound as a knob is dragged (`LYT_EventSound::OnSliderSound`).
const SOUND_DRAG: u32 = 0x32;

/// A slider, arrow row or switch of the page: its name, the selection box, and
/// the rest by kind.
#[derive(Clone, Debug)]
pub struct Control {
    pub name: String,
    pub rect: [f32; 4],
    pub is: Is,
}

#[derive(Clone, Debug)]
pub enum Is {
    /// The object, the knob's rectangle, where its drag may end.
    Slider { at: u32, knob: [f32; 4], area: [f32; 4] },
    /// Its two buttons, less and more.
    Arrows([Btn; 2]),
    Switch,
}

/// An options page as drawn.
#[derive(Clone, Debug)]
pub struct Page {
    pub which: Which,
    pub controls: Vec<Control>,
}

/// Reads the page under `root`.
pub fn read(h: &Host, root: u32, which: Which) -> Page {
    let mut controls = Vec::new();
    find(h, root, which, &mut controls, 0);
    Page { which, controls }
}

fn find(h: &Host, o: u32, which: Which, out: &mut Vec<Control>, depth: u32) {
    if o == 0 || depth > 16 || h.rd8(o + 0x51) == 0 {
        return;
    }
    let name = lyt::name_of(h, o);
    let rect = |part: u32| lyt::rect_of(h, part);
    match h.rd32(o) {
        SLIDER_VT => {
            let [knob, bar, area] = [KNOB, BAR, AREA].map(|k| h.rd32(o + k));
            if knob != 0 && bar != 0 && area != 0 {
                let b = rect(bar);
                out.push(Control { name, rect: [b[0] + 8.0, b[1] - 2.0, 176.0, 38.0], is: Is::Slider { at: o, knob: rect(knob), area: rect(area) } });
            }
        }
        COUNTER_VT => {
            let arrow = |n: &str| {
                let a = lyt::find(h, o, n, 0)?;
                Some(Btn { name: n.into(), root: which.root().into(), kind: Kind::Button, enabled: h.rd8(a + 0x50) != 0, rect: rect(a) })
            };
            if let (Some(dec), Some(inc)) = (arrow("Dec"), arrow("Inc")) {
                // (A page can have two of these, with the same name.)
                let name = format!("Counter{}", out.len());
                out.push(Control { name, rect: arrows_box(dec.rect, inc.rect), is: Is::Arrows([dec, inc]) });
            }
        }
        SWITCH_VT => {
            if let Some(b) = lyt::find(h, o, "Bar", 0).map(rect) {
                out.push(Control { name, rect: [b[0] - 2.0, b[1] - 2.0, 176.0, 38.0], is: Is::Switch });
            }
        }
        _ => {
            for k in lyt::children(h, o) {
                find(h, k, which, out, depth + 1);
            }
        }
    }
}

/// The box of an arrow row: round both arrows' pictures (10 points inside
/// their touch areas, 37 wide and high).
fn arrows_box(dec: [f32; 4], inc: [f32; 4]) -> [f32; 4] {
    [dec[0] + 10.0, dec[1] + 10.0, inc[0] + 47.0 - (dec[0] + 10.0), 37.0]
}

fn inside(r: [f32; 4], p: (f32, f32)) -> bool {
    p.0 >= r[0] && p.1 >= r[1] && p.0 < r[0] + r[2] && p.1 < r[1] + r[3]
}

impl Page {
    /// The page's buttons as the box goes over them: one for each control, in
    /// the order of up and down. All of them off once OK is, and until the
    /// languages are on (OK comes on two steps before them: the box was on it).
    pub fn rows(&self, btns: &[Btn]) -> Vec<Btn> {
        let root = self.which.root();
        let coming = self.which == Which::Language && !btns.iter().any(|b| b.root == root && b.kind == Kind::Toggle && b.enabled);
        let on = ok(btns).is_some() && !coming;
        let mut v: Vec<Btn> = btns
            .iter()
            .filter(|b| b.root == root && b.name != "Dec" && b.name != "Inc" && b.kind != Kind::Toggle || b.root == root && self.which == Which::Language)
            .filter(|b| self.which != Which::Test || b.name == OK)
            .cloned()
            .collect();
        v.extend(self.controls.iter().map(|c| {
            let kind = match c.is {
                Is::Slider { .. } => Kind::Level,
                Is::Arrows(_) => Kind::Arrows,
                Is::Switch => Kind::Toggle,
            };
            Btn { name: c.name.clone(), root: root.into(), kind, enabled: true, rect: c.rect }
        }));
        for b in &mut v {
            b.enabled &= on;
        }
        // From the top, the left one first.
        v.sort_by(|a, b| {
            let row = |b: &Btn| (b.centre().1 / 20.0).round() as i32;
            row(a).cmp(&row(b)).then(a.rect[0].total_cmp(&b.rect[0]))
        });
        v
    }

    /// The row a page that opens puts the box on: its first, but Other settings
    /// has a button, Test, over its first slider.
    pub fn first<'a>(&self, list: &[&'a Btn]) -> Option<&'a Btn> {
        let slider = list.iter().find(|b| b.kind == Kind::Level);
        slider.or(list.first()).copied()
    }

    /// The row at `p`: its box, and what stands out of it (knob, arrows).
    pub fn row_at(&self, p: (f32, f32)) -> Option<&Control> {
        self.controls.iter().find(|c| {
            inside(c.rect, p)
                || match &c.is {
                    Is::Slider { knob, .. } => inside(*knob, p),
                    Is::Arrows(a) => a.iter().any(|b| inside(b.rect, p)),
                    Is::Switch => false,
                }
        })
    }

    pub fn control(&self, name: &str) -> Option<&Control> {
        self.controls.iter().find(|c| c.name == name)
    }
}

/// The row `by` further down from the one called `cur`, if there is one.
pub fn next_row<'a>(list: &[&'a Btn], cur: &str, by: i32) -> Option<&'a Btn> {
    let i = list.iter().position(|b| b.name == cur)? as i32 + by;
    list.get(usize::try_from(i).ok()?).copied()
}

/// Left and right on a row: a press, then, held, again and again.
#[derive(Default)]
pub struct Hold {
    dir: i32,
    next: f64,
    /// Held since before the page or the row came: nothing until let go.
    stale: bool,
}

impl Hold {
    /// What is held now is spent.
    pub fn spend(&mut self) {
        self.stale = true;
        self.dir = 0;
    }

    /// `dir`, or 0 while what is held is spent.
    pub fn fresh(&mut self, dir: i32) -> i32 {
        self.stale &= dir != 0;
        if self.stale { 0 } else { dir }
    }

    /// How many steps to take now, and whether this is the press. (Late, it
    /// catches up, but not more than a few.)
    pub fn go(&mut self, dir: i32, now: f64, delay: f64, repeat: f64) -> (i32, bool) {
        let dir = self.fresh(dir);
        if dir == 0 {
            self.dir = 0;
            return (0, false);
        }
        if dir != self.dir {
            self.dir = dir;
            self.next = now + delay;
            return (dir, true);
        }
        let mut n = 0;
        while now >= self.next && n < 3 {
            n += 1;
            self.next += repeat;
        }
        if now >= self.next {
            self.next = now + repeat;
        }
        (n * dir, false)
    }
}

/// What is asked of the next step of a page.
#[derive(Clone, Debug, PartialEq)]
enum Ask {
    /// Steps of 5 %; a new press or a notch (it always sounds).
    Steps(i32, bool),
    /// The knob's middle to this x.
    Place(f32),
}

static ASKS: Mutex<Vec<(String, Ask)>> = Mutex::new(Vec::new());
/// Steps since a slider last sounded.
static QUIET: AtomicU32 = AtomicU32::new(0);

/// Moves the slider `name` by `n` steps of 5 %.
pub fn step(name: &str, n: i32, press: bool) {
    let mut asks = ASKS.lock().unwrap();
    for (of, ask) in asks.iter_mut() {
        if let (true, Ask::Steps(m, p)) = (of == name, ask) {
            *m += n;
            *p |= press;
            return;
        }
    }
    asks.push((name.into(), Ask::Steps(n, press)));
}

/// Puts the knob of `name` under a press at `x`: the press, which the page
/// sees after this, then holds it.
pub fn place(name: &str, x: f32) {
    ASKS.lock().unwrap().push((name.into(), Ask::Place(x)));
}

/// Nothing waits.
pub fn forget() {
    ASKS.lock().unwrap().clear();
}

/// The value `n` steps of 5 % from `v`: each goes to the next multiple of 5 %.
fn stepped(v: i32, min: i32, max: i32, n: i32) -> i32 {
    let at = |k: i64| min + ((k * (max as i64 - min as i64)) as f64 / PARTS as f64).round() as i32;
    let mut v = v;
    for _ in 0..n.unsigned_abs() {
        let next = if n > 0 { (0..=PARTS).map(at).find(|&x| x > v) } else { (0..=PARTS).rev().map(at).find(|&x| x < v) };
        match next {
            Some(x) => v = x,
            None => break,
        }
    }
    v
}

/// The value with the knob's middle at `x`.
fn placed(x: f32, bar: [f32; 4], knob_w: f32, min: i32, max: i32) -> i32 {
    let part = (x - knob_w / 2.0 - bar[0]) / (bar[2] - knob_w).max(1.0);
    min + (part.clamp(0.0, 1.0) * (max - min) as f32).round() as i32
}

/// A finger or the mouse holds the knob of slider `o`. (The game never clears
/// the field before the first touch: until then it is whatever was in memory.)
fn held(h: &Host, o: u32) -> bool {
    let by = h.rd32(o + TOUCH);
    h.touch.fingers.iter().any(|f| f.down && f.obj == by)
}

/// The start of a step of the Sound or the Other settings page (`task`).
pub fn on_enter(h: &Host, c: &mut Cpu, frame: u64, addr: u32, task: u32) {
    let asks = std::mem::take(&mut *ASKS.lock().unwrap());
    let quiet = QUIET.load(Ordering::Relaxed).saturating_add(1);
    QUIET.store(quiet, Ordering::Relaxed);
    for (name, ask) in asks {
        let Some(&(_, _, handler)) = SLIDERS.iter().find(|s| s.0 == name && s.1 == addr) else { continue };
        let Some(o) = lyt::options_page().and_then(|p| match p.control(&name)?.is {
            Is::Slider { at, .. } => Some(at),
            _ => None,
        }) else {
            continue;
        };
        // (Still that slider, and no finger or mouse on its knob.)
        if h.rd32(o) != SLIDER_VT || lyt::name_of(h, o) != name || held(h, o) {
            continue;
        }
        let [min, max, was] = [MIN, MAX, VALUE].map(|k| h.rd32(o + k) as i32);
        if max <= min {
            continue;
        }
        let to = match ask {
            Ask::Steps(n, _) => stepped(was, min, max, n),
            Ask::Place(x) => placed(x, lyt::rect_of(h, h.rd32(o + BAR)), lyt::rect_of(h, h.rd32(o + KNOB))[2], min, max),
        };
        if to == was {
            continue;
        }
        crate::guest_call(c, SET_VALUE, &[o, to as u32]);
        crate::guest_call(c, handler, &[task, o, MOVED]);
        let sound = match ask {
            Ask::Steps(_, press) => (press || quiet >= SOUND_STEPS).then_some(input::SOUND_MOVE),
            Ask::Place(_) => Some(SOUND_DRAG),
        };
        if let Some(id) = sound {
            QUIET.store(0, Ordering::Relaxed);
            input::play_sound(c, id);
        }
        if std::env::var_os("RE4_OPTLOG").is_some() {
            println!("options f{frame}: {name} {was} -> {to} of {min}..{max} ({ask:?}), sound {sound:x?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn btn(name: &str, kind: Kind, root: &str, rect: [f32; 4]) -> Btn {
        Btn { name: name.into(), root: root.into(), kind, enabled: true, rect }
    }

    #[test]
    fn pages_by_their_draw_call() {
        assert_eq!(page_of(0x511e0), Some(Which::Sound));
        assert_eq!(page_of(0x5f430), Some(Which::Test));
        assert_eq!(page_of(0x5f454), Some(Which::Test));
        // The difficulty and Map pages are not among them.
        assert_eq!(page_of(0xe020), None);
        assert_eq!(page_of(crate::map::DRAW_LR), None);
        assert!(ok(&[btn("BtnOK", Kind::Button, lyt::DIFFICULTY, [0.0; 4])]).is_none());
        assert!(ok(&[btn("BtnOK", Kind::Button, "OptSound", [0.0; 4])]).is_some());
    }

    #[test]
    fn five_percent_steps() {
        // To the next multiple, from between two.
        assert_eq!(stepped(50, 0, 100, 1), 55);
        assert_eq!(stepped(52, 0, 100, 1), 55);
        assert_eq!(stepped(52, 0, 100, -1), 50);
        assert_eq!(stepped(52, 0, 100, -3), 40);
        // The ends.
        assert_eq!(stepped(98, 0, 100, 1), 100);
        assert_eq!(stepped(100, 0, 100, 2), 100);
        assert_eq!(stepped(3, 0, 100, -2), 0);
        // Every range goes from end to end in 20, both ways, by the same values.
        for max in [100, 255, 1224] {
            let walk = |mut v: i32, n: i32| {
                let mut all = vec![v];
                while stepped(v, 0, max, n) != v {
                    v = stepped(v, 0, max, n);
                    all.push(v);
                }
                all
            };
            let (up, mut down) = (walk(0, 1), walk(max, -1));
            down.reverse();
            assert_eq!(up.len(), 21, "{max}");
            assert_eq!(up, down);
        }
    }

    #[test]
    fn knob_under_the_press() {
        let bar = [144.0, 99.0, 192.0, 36.0];
        assert_eq!(placed(240.0, bar, 50.0, 0, 100), 50);
        assert_eq!(placed(152.0, bar, 50.0, 0, 100), 0);
        assert_eq!(placed(327.0, bar, 50.0, 0, 255), 255);
    }

    #[test]
    fn held_goes_on() {
        let mut h = Hold::default();
        let go = |h: &mut Hold, d, t| h.go(d, t, 0.22, 0.055);
        assert_eq!(go(&mut h, 1, 1.0), (1, true));
        assert_eq!(go(&mut h, 1, 1.2), (0, false));
        assert_eq!(go(&mut h, 1, 1.221), (1, false));
        // At 20 pictures a second it keeps its pace: 18 in the next second.
        let n: i32 = (1..=20).map(|i| go(&mut h, 1, 1.221 + i as f64 * 0.05).0).sum();
        assert_eq!(n, 18);
        // The other way is a new press; a long stop doesn't pile up.
        assert_eq!(go(&mut h, -1, 3.0), (-1, true));
        assert_eq!(go(&mut h, -1, 9.0), (-3, false));
        assert_eq!(go(&mut h, -1, 9.01), (0, false));
        // Held since before the row came.
        h.spend();
        assert_eq!(go(&mut h, -1, 9.5), (0, false));
        assert_eq!(go(&mut h, 0, 9.6), (0, false));
        assert_eq!(go(&mut h, -1, 9.7), (-1, true));
    }

    #[test]
    fn rows_in_order() {
        let root = Which::Other.root();
        let slider = |name: &str, x: f32| Control {
            name: name.into(),
            rect: [x, 117.0, 176.0, 38.0],
            is: Is::Slider { at: 1, knob: [x + 60.0, 109.0, 50.0, 56.0], area: [x - 43.0, 109.0, 262.0, 76.0] },
        };
        let (dec, inc) = (btn("Dec", Kind::Button, root, [246.0, 189.0, 57.0, 57.0]), btn("Inc", Kind::Button, root, [395.0, 189.0, 57.0, 57.0]));
        let layout = Control { name: "Counter3".into(), rect: arrows_box(dec.rect, inc.rect), is: Is::Arrows([dec.clone(), inc.clone()]) };
        assert_eq!(layout.rect, [256.0, 199.0, 186.0, 37.0]);
        let flip = Control { name: "SwtFlip".into(), rect: [40.0, 198.0, 176.0, 38.0], is: Is::Switch };
        let page = Page { which: Which::Other, controls: vec![slider("SldTP", 43.0), slider("SldSH", 261.0), flip, layout] };
        let mut btns = vec![
            btn("BtnTest", Kind::Button, root, [162.0, 43.0, 156.0, 38.0]),
            btn("SwtFlip", Kind::Toggle, root, [40.0, 172.0, 184.0, 74.0]),
            dec,
            inc,
            btn("BtnOK", Kind::Button, root, [102.0, 259.0, 276.0, 38.0]),
        ];
        let rows = page.rows(&btns);
        let names: Vec<&str> = rows.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["BtnTest", "SldTP", "SldSH", "SwtFlip", "Counter3", "BtnOK"]);
        let list: Vec<&Btn> = rows.iter().collect();
        assert_eq!(page.first(&list).unwrap().name, "SldTP");
        assert_eq!(next_row(&list, "SldTP", -1).unwrap().name, "BtnTest");
        assert_eq!(next_row(&list, "SwtFlip", 1).unwrap().name, "Counter3");
        // No wrap.
        assert!(next_row(&list, "BtnTest", -1).is_none() && next_row(&list, "BtnOK", 1).is_none());
        // An arrow and a knob stand out of their boxes.
        assert_eq!(page.row_at((248.0, 215.0)).unwrap().name, "Counter3");
        assert_eq!(page.row_at((120.0, 112.0)).unwrap().name, "SldTP");
        // Leaving: nothing to choose.
        btns[4].enabled = false;
        assert!(page.rows(&btns).iter().all(|b| !b.enabled));
    }

    #[test]
    fn test_page_has_only_ok() {
        let root = Which::Test.root();
        let page = Page { which: Which::Test, controls: Vec::new() };
        let rows = page.rows(&[btn("ActBtn_Gun", Kind::Action, root, [400.0, 170.0, 64.0, 64.0]), btn("BtnOK", Kind::Button, root, [102.0, 259.0, 276.0, 38.0])]);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].name, "BtnOK");
    }

    #[test]
    fn language_waits_for_its_languages() {
        let root = Which::Language.root();
        let page = Page { which: Which::Language, controls: Vec::new() };
        let mut btns = [btn("BtnEng", Kind::Toggle, root, [19.0, 65.0, 224.0, 44.0]), btn(OK, Kind::Button, root, [102.0, 259.0, 276.0, 38.0])];
        btns[0].enabled = false;
        assert!(page.rows(&btns).iter().all(|b| !b.enabled));
        btns[0].enabled = true;
        assert!(page.rows(&btns).iter().all(|b| b.enabled));
    }

    #[test]
    fn asks_add_up() {
        forget();
        step("a", 1, true);
        step("a", 1, false);
        step("b", -1, false);
        place("b", 10.0);
        let asks = std::mem::take(&mut *ASKS.lock().unwrap());
        assert_eq!(asks, [("a".into(), Ask::Steps(2, true)), ("b".into(), Ask::Steps(-1, false)), ("b".into(), Ask::Place(10.0))]);
    }
}
