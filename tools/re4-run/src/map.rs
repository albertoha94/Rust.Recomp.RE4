//! The inventory's Map page for keys and controllers (`Bio4_CTTask_StatusMap`):
//! moving the map and its zoom, which the game only does by dragging.
//!
//! input.rs says what is held (`ask`); each game step (20 a second, whatever
//! `--fps` is) `step` uses it through the game's own functions: the map's scroll
//! (`GM_CtrlMain::Set_MapScrX` / `Y`, which keep to its limits) and, for the
//! zoom, its slider (`LYT_Cmp_Slider::SetVal`) and `Set_MapZoom`, as its
//! handler of the slider does. The middle of the view stays in place.
//!
//! The zoom's keys beside the painted "+" and "-" are part of the page: they
//! slide and darken with it, so `overlay` places them when the picture is shown.
//!
//! The zoom ticks with the lists' sound (`ticks`). Dragging the knob doesn't:
//! the game has its own sound for that (`LYT_EventSound::OnSliderSound`, 0x32).
//!
//! RE4_MAPLOG=1 prints the place and zoom at each step that changes them.

use crate::actions::{self, Scheme};
use crate::gfx::Ui;
use crate::{input, lyt, Cpu, Host};
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;

/// `Bio4_CTTask_StatusMap::_Frame_GMCtrl`: the start of the page's step, before
/// the map's own (which takes the camera from the place and the zoom).
const STEP: u32 = 0x52ed4;
/// `Bio4_DispCtrl::Draw()`: the black over the whole screen, +0x30 its opacity.
const SCREEN_FADE: u32 = 0x17550;
/// The return address of the page's `LYT_CmpProduct::Draw` (in its `Render`).
pub const DRAW_LR: u32 = 0x532b4;

pub fn hooks() -> [u32; 2] {
    [STEP, SCREEN_FADE]
}

/// The task: `GM_CtrlMain`, what the page does (0 coming in, 1 in use, 2 to
/// another page, 3 closing, 4 its help, 5 the help closing), the slider.
const MAIN: u32 = 0x8;
const DOES: u32 = 0x10;
const SLIDER: u32 = 0x24;
const IN_USE: u32 = 1;
const HELP: u32 = 4;
/// `GM_CtrlMain`: the status task; of it, the map's zoom and place (floats).
const STATUS: u32 = 0x10;
const ZOOM: u32 = 0xc;
const PLACE_X: u32 = 0x10;
const PLACE_Y: u32 = 0x18;
/// The slider's ends (its smallest value, at the top, is the closest), and the
/// touch that holds its knob.
const SLIDER_MAX: u32 = 0x9c;
const SLIDER_MIN: u32 = 0xa0;
const SLIDER_VALUE: u32 = 0xa8;
const SLIDER_TOUCH: u32 = 0xb0;

const SET_SLIDER: u32 = 0x37728;
const SET_ZOOM: u32 = 0x7438c;
const SET_X: u32 = 0x743cc;
const SET_Y: u32 = 0x743ac;

/// What the map window shows from side to side: the place's units for one of
/// the zoom's.
const WIDTH: f32 = 15.2;
/// Full tilt crosses the window's width in this long, at any zoom, and a zoom
/// held goes from end to end in this long (seconds).
const CROSS: f32 = 1.25;
const ZOOM_TIME: f32 = 1.25;
const STEP_TIME: f32 = 0.05;
/// One notch of the wheel, one press of "+" or "-": this part of the zoom.
pub const NOTCH: f32 = 0.1;

/// The painted "+" and "-" (landscape points).
const PLUS: [f32; 4] = [380.0, 63.0, 39.0, 27.0];
const MINUS: [f32; 4] = [380.0, 243.0, 39.0, 27.0];
/// Their keys: the centre of each, their size on the bar's.
const KEY_X: f32 = 465.5;
const KEY_PLUS: f32 = 76.5;
const KEY_MINUS: f32 = 256.5;
const KEY_SIZE: f32 = 1.25;

/// What is asked of the next step.
#[derive(Clone, Copy, Default)]
struct Ask {
    /// Right, down (length up to 1) and zoom (in is more), as held.
    dir: (f32, f32),
    zoom: f32,
    /// Zoom to do at once, in parts of the whole.
    notch: f32,
    /// A step has used what is held.
    used: bool,
}

static ASK: Mutex<Ask> = Mutex::new(Ask { dir: (0.0, 0.0), zoom: 0.0, notch: 0.0, used: true });
/// Presented frame of the page's last step (+1; 0: never), and what it did.
static LAST_STEP: AtomicU64 = AtomicU64::new(0);
static DOING: AtomicU32 = AtomicU32::new(0);
/// The page as drawn in this picture: how far right of its place, how bright.
static DRAWN: Mutex<Option<(f32, f32)>> = Mutex::new(None);
static BLACK: AtomicU32 = AtomicU32::new(0);
/// The slider's value when the zoom last sounded.
static TICKED: AtomicU32 = AtomicU32::new(0);
/// The zoom held at the last step: in (1), out (-1) or none.
static HELD: AtomicI32 = AtomicI32::new(0);

/// The page is on screen: coming, in use or going, without its help.
pub fn shown(frame: u64) -> bool {
    there(frame) && DOING.load(Ordering::Relaxed) != HELP
}

/// The page can be used.
pub fn in_use(frame: u64) -> bool {
    there(frame) && DOING.load(Ordering::Relaxed) == IN_USE
}

fn there(frame: u64) -> bool {
    let last = LAST_STEP.load(Ordering::Relaxed);
    last != 0 && frame < last + 5
}

/// The painted button at `p`: 1 "+", -1 "-", 0 neither.
pub fn button_at(p: (f32, f32)) -> i32 {
    let on = |r: [f32; 4]| p.0 >= r[0] && p.1 >= r[1] && p.0 < r[0] + r[2] && p.1 < r[1] + r[3];
    on(PLUS) as i32 - on(MINUS) as i32
}

/// Something a finger can drag on the page is at `p`: the map, the slider.
pub fn drags_at(p: (f32, f32)) -> bool {
    let on = |r: [f32; 4]| p.0 >= r[0] && p.1 >= r[1] && p.0 < r[0] + r[2] && p.1 < r[1] + r[3];
    on([129.0, 67.0, 228.0, 171.0]) || on([363.0, 90.0, 74.0, 153.0])
}

/// What is held now, every pass, and the notches since the last one. A press
/// let go before a step saw it still counts.
pub fn ask(dir: (f32, f32), zoom: f32, notch: f32) {
    let mut a = ASK.lock().unwrap();
    merge(&mut a, dir, zoom, notch);
}

fn merge(a: &mut Ask, dir: (f32, f32), zoom: f32, notch: f32) {
    if a.used || dir != (0.0, 0.0) {
        a.dir = dir;
    }
    if a.used || zoom != 0.0 {
        a.zoom = zoom;
    }
    a.used = false;
    a.notch += notch;
}

/// Nothing is held, and nothing waits.
pub fn forget() {
    *ASK.lock().unwrap() = Ask { used: true, ..Ask::default() };
}

/// Called at the entry of a hooked function (`this` its object).
pub fn on_enter(h: &Host, c: &mut Cpu, frame: u64, addr: u32, this: u32) {
    if addr == SCREEN_FADE {
        BLACK.store(h.rd8(this + 0x30) as u32, Ordering::Relaxed);
        return;
    }
    LAST_STEP.store(frame + 1, Ordering::Relaxed);
    let doing = h.rd32(this + DOES);
    DOING.store(doing, Ordering::Relaxed);
    // The zoom's next sound counts from where the page came with it, or where
    // the knob was dragged to.
    let slider = h.rd32(this + SLIDER);
    if slider != 0 && (doing != IN_USE || held(h, slider)) {
        TICKED.store(h.rd32(slider + SLIDER_VALUE), Ordering::Relaxed);
    }
    if doing != IN_USE {
        return;
    }
    let a = {
        let mut a = ASK.lock().unwrap();
        a.used = true;
        let now = *a;
        a.notch = 0.0;
        now
    };
    let sign = (a.zoom > 0.0) as i32 - (a.zoom < 0.0) as i32;
    let pressed = HELD.swap(sign, Ordering::Relaxed) != sign && sign != 0;
    if a.dir != (0.0, 0.0) || a.zoom != 0.0 || a.notch != 0.0 {
        step(h, c, frame, this, a, pressed);
    }
}

/// A finger or the mouse holds the slider's knob.
fn held(h: &Host, slider: u32) -> bool {
    crate::touch::held_by(h, h.rd32(slider + SLIDER_TOUCH))
}

/// `pressed`: the zoom held began at this step.
fn step(h: &Host, c: &mut Cpu, frame: u64, this: u32, a: Ask, pressed: bool) {
    let (main, slider) = (h.rd32(this + MAIN), h.rd32(this + SLIDER));
    if main == 0 || slider == 0 {
        return;
    }
    let status = h.rd32(main + STATUS);
    let (min, max) = (h.rd32(slider + SLIDER_MIN) as i32, h.rd32(slider + SLIDER_MAX) as i32);
    let zoom = a.zoom * STEP_TIME / ZOOM_TIME + a.notch;
    // (Not while a finger or the mouse holds the knob.)
    if zoom != 0.0 && max > min && !held(h, slider) {
        let was = h.rd32(slider + SLIDER_VALUE) as i32;
        let to = zoomed(was, min, max, zoom);
        crate::guest_call(c, SET_SLIDER, &[slider, to as u32]);
        crate::guest_call(c, SET_ZOOM, &[main, to as u32]);
        if ticks(was, to, TICKED.load(Ordering::Relaxed) as i32, max - min, pressed || a.notch != 0.0) {
            TICKED.store(to as u32, Ordering::Relaxed);
            input::play_sound(c, input::SOUND_MOVE);
        }
    }
    let far = f32::from_bits(h.rd32(status + ZOOM)) * WIDTH * STEP_TIME / CROSS;
    for (f, d) in [(SET_X, a.dir.0), (SET_Y, a.dir.1)] {
        let by = (d * far).round() as i32;
        if by != 0 {
            crate::guest_call(c, f, &[main, by as u32]);
        }
    }
    if std::env::var_os("RE4_MAPLOG").is_some() {
        let v = [PLACE_X, PLACE_Y, ZOOM].map(|k| f32::from_bits(h.rd32(status + k)));
        // The stage's limits: x from, to, y from, to.
        let stage = h.rd32(main + 0x4c);
        let ends = [0x1ad4, 0x1ac8, 0x1ad8, 0x1acc].map(|k| h.rd32(stage + k) as i32);
        println!("map f{frame}: place {:.0}, {:.0} of {ends:?}, zoom {:.0} of {min}..{max}", v[0], v[1], v[2]);
    }
}

/// Whether the zoom sounds as it goes from `was` to `to`: at each notch and each
/// new press (`now`) that changes it, and held, each time it is a notch or more from `last`, where it
/// last sounded (every third step at full speed, evenly).
fn ticks(was: i32, to: i32, last: i32, range: i32, now: bool) -> bool {
    to != was && (now || (to - last).abs() >= (NOTCH * range as f32).round() as i32)
}

/// The slider's value after zooming in by `part` of the whole.
fn zoomed(v: i32, min: i32, max: i32, part: f32) -> i32 {
    (v - (part * (max - min) as f32).round() as i32).clamp(min, max)
}

/// The page's layout is drawn (lyt.rs; in-between frames too).
pub fn drawn(h: &Host, root: u32) {
    let find = |n: &str| lyt::find(h, root, n, 0).filter(|&o| h.rd8(o + 0x51) != 0);
    let Some(board) = find("Grp_MapBoard") else { return };
    // The help's dark sheet over everything: 0xb2 of 255 when it is all there.
    let help = find("Grp_WinHelpMap").map_or(0.0, |o| h.rd32(o + 0x4c).min(255) as f32 / 255.0);
    let x = h.rd32(board + 0x3c) as i32 as f32;
    *DRAWN.lock().unwrap() = Some((x, 1.0 - help * 178.0 / 255.0));
}

/// The zoom's keys, for the picture about to be shown (gfx.rs `present`).
pub fn overlay(scheme: Scheme) -> Vec<Ui> {
    let Some((x, bright)) = DRAWN.lock().unwrap().take() else { return Vec::new() };
    let a = bright * (1.0 - BLACK.load(Ordering::Relaxed) as f32 / 255.0);
    if a <= 0.0 {
        return Vec::new();
    }
    let keys = [(true, KEY_PLUS), (false, KEY_MINUS)].into_iter().flat_map(|(up, y)| actions::zoom_key(scheme, up, (KEY_X + x, y), KEY_SIZE));
    keys.map(|u| u.faded(a)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_between_two_steps_counts() {
        let mut a = Ask { used: true, ..Ask::default() };
        merge(&mut a, (1.0, 0.0), 0.5, 0.1);
        merge(&mut a, (0.0, 0.0), 0.0, 0.1);
        assert_eq!((a.dir, a.zoom, a.notch), ((1.0, 0.0), 0.5, 0.2));
        // Seen by a step, and not held any more.
        a.used = true;
        merge(&mut a, (0.0, 0.0), 0.0, 0.0);
        assert_eq!((a.dir, a.zoom), ((0.0, 0.0), 0.0));
    }

    #[test]
    fn zoom_keeps_to_the_slider() {
        assert_eq!(zoomed(500, 100, 1100, 0.1), 400);
        assert_eq!(zoomed(150, 100, 1100, 0.1), 100);
        assert_eq!(zoomed(1050, 100, 1100, -0.1), 1100);
    }

    /// The steps that sound as the zoom goes `by` a step from `v`, held.
    fn held(mut v: i32, by: f32, steps: usize) -> Vec<usize> {
        let mut last = v;
        let sounds = (0..steps).filter(|&i| {
            let to = zoomed(v, 4000, 9800, by);
            let t = ticks(v, to, last, 5800, i == 0);
            v = to;
            if t {
                last = to;
            }
            t
        });
        sounds.collect()
    }

    #[test]
    fn zoom_ticks() {
        // A notch: once, a short last one too, and not at the end.
        assert!(ticks(6900, 6320, 6900, 5800, true));
        assert!(ticks(4100, 4000, 4100, 5800, true));
        assert!(!ticks(4000, 4000, 6900, 5800, true));
        // Held from end to end: at once, evenly, then silent.
        assert_eq!(held(9800, 0.04, 40), [0, 3, 6, 9, 12, 15, 18, 21, 24]);
        assert_eq!(held(4000, -0.04, 40), [0, 3, 6, 9, 12, 15, 18, 21, 24]);
        assert!(held(4000, 0.04, 40).is_empty());
        // Half as fast, half as often.
        assert_eq!(held(9800, 0.02, 12), [0, 5, 10]);
    }

    #[test]
    fn painted_buttons() {
        assert_eq!((button_at((399.0, 76.0)), button_at((399.0, 256.0)), button_at((399.0, 160.0))), (1, -1, 0));
    }
}
