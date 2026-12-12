//! Keyboard and controller input for RE4.
//!
//! The mouse is finger 0 on the game's touch screen (menus, the HUD).
//! Gameplay (only while the player's step runs, player.rs):
//!
//! | Action | Keyboard / mouse | Controller |
//! |---|---|---|
//! | Move / aim | W A S D, arrows | left stick |
//! | Aim (hold) | right mouse (the mouse aims) | LT |
//! | Fire | left mouse while aiming, Space | RT |
//! | Action (doors, ladders, pick up...) | E | A |
//! | Knife (held: out until released; tapped: stays out) | F | LB |
//! | Slash (knife out) | left mouse, Space | RT |
//! | Put the knife away | F again | LB again |
//! | Reload | R | X (Switch: Y) |
//! | Menu (map, inventory) | Tab, Esc | Y (Switch: X), Start |
//! | Call / wait for Ashley | Q | RB |
//! | Turn around | Shift + S | D-pad down |
//! | Dodge left / right while aiming | Shift + A / D | D-pad left / right |
//! | Step forward / back while aiming | Shift + W / S | D-pad up / down |
//! | Scope zoom in / out | wheel up / down | right stick up / down |
//! | Controls picture (controls.rs; Esc / B also close it) | F1 | View |
//!
//! Controller buttons go by their printed label (window.rs `Button`). On a
//! Switch controller (Switch 1 / 2 Pro) reload and menu swap: Y (left)
//! reloads, X (top) opens the menu (`pad_role`, by the controller the press
//! came from). B does nothing in gameplay (it is Back in menus) except close
//! the controls picture.
//!
//! The game's own flicks (a quick tap on the virtual stick) are dropped
//! (player.rs): only these keys dodge or turn. The HUD's touch controls
//! aren't drawn (lyt.rs `hide_hud`).
//!
//! Movement is the game's virtual stick, touched by finger 2 at its centre
//! (landscape 73, 247) and pushed up to 45 points (the game's clamp in
//! `LYT_Cmp_VirtualPad::_Set_InputPoint`). Buttons are the HUD's own input
//! bits (player.rs), so they work wherever the game shows the button.
//!
//! Menus (everything else, the inventory included): a focus box on the
//! game's own buttons (lyt.rs). Arrows / W A S D / D-pad / left stick move it
//! (to the nearest button that way), Enter / Space / A press it (finger 3;
//! the slide-to-confirm bar is dragged), Esc / Backspace / B press `BtnBack`
//! (not drawn, lyt.rs; else a dialog's `BtnNo`; on the main menu they close
//! the game), F1 / View the "?" button (`BtnHelp`), Menu the screen's
//! `BtnOK`. A bar at the bottom left lists these for the screen (actions.rs).
//! With no buttons on screen (the title), the press taps the screen. A new
//! screen focuses its first list row, else OK / Start / Select, else its
//! first button. The box always shows; the mouse moves it to the button it
//! goes over. The scheme notice (notice.rs) is on every screen.
//! Keys held when gameplay starts or ends are ignored until released.
//!
//! Scripted taps (`--tap`, `--hold`, touch.rs) and scripted keys
//! (`--key=F1-F2:NAME`, SDL key names, or `Pad:a` / `Axis:lefty=-1` /
//! `Axis:lefttrigger=1`, or `MouseRight` held / `MouseMove:dx,dy` every
//! frame / `Wheel:n` notches at F1) are replayed by presented frame.

use crate::actions::{self, Act, Scheme};
use crate::controls;
use crate::lyt;
use crate::notice;
use crate::player;
use crate::touch;
use crate::window::Input;
use crate::{Cpu, Host};
use crate::window::{Axis, Button};
use crate::window::Scancode as K;
use std::collections::HashSet;
use std::sync::Mutex;

/// Finger of the virtual stick.
const STICK: usize = 2;
/// Virtual stick centre (landscape points) and the game's clamp radius.
const STICK_CENTRE: (f32, f32) = (73.0, 247.0);
const STICK_RADIUS: f32 = 45.0;
/// Below this the controller stick counts as centred.
const DEAD_ZONE: f32 = 0.25;
/// Stick tilt from which the virtual stick is at full tilt.
const FULL_TILT: f32 = 0.75;
/// While aiming, an axis under this much tilt counts as 0.
const AXIAL_DEAD: f32 = 0.3;
/// While aiming, the most a partly tilted axis gives (under the game's
/// "strong" threshold of 44 points: a slow turn).
const AIM_WEAK_MAX: f32 = 0.85;

#[derive(Default)]
struct State {
    keys: HashSet<K>,
    pad: HashSet<Button>,
    /// Left stick (-1..1, y down) and triggers (0..1).
    stick: (f32, f32),
    /// Right stick (-1..1, y down): moves the menu pointer.
    rstick: (f32, f32),
    lt: f32,
    rt: f32,
    right_mouse: bool,
    /// The left mouse button is firing (pressed while aiming with the right
    /// one): it doesn't touch the screen.
    mouse_fire: bool,
    /// Last pass's state of each action, for presses.
    was: HashSet<&'static str>,
    /// Aim was pressed by the port (released: lower the gun).
    aim_held: bool,
    /// The port raised the knife (F / LB) and it is still out: the fire
    /// controls (left mouse, Space, RT) slash, the mouse aims.
    knife_up: bool,
    /// When the knife was raised, and (while the key is held since) the
    /// same time: a hold lowers it on release, a tap leaves it up.
    knife_raised: f64,
    knife_hold: Option<f64>,
    /// Mouse moves this pass (window units), their decaying sum (landscape
    /// points; / MOUSE_TAU is the speed) and when it was last updated: the
    /// speed tilts the virtual stick while aiming with the mouse.
    mouse_delta: (f32, f32),
    mouse_aim: (f32, f32),
    mouse_t: f64,
    /// The aim was let go: lower the gun as soon as the game takes it.
    lower: bool,
    /// Keys / buttons held when the mode (gameplay, menu) changed: ignored
    /// until released, so a press doesn't act twice.
    stale_keys: HashSet<K>,
    stale_pad: HashSet<Button>,
    in_game: bool,
    /// Menus: centre of the focused button (landscape points). The box is
    /// always drawn on it (UI handoff: one target for A / Enter, always seen).
    focus: Option<(f32, f32)>,
    /// The button a new screen focused, followed by name until the player
    /// moves the box: a window that slides in (the "Take ...?" window) would
    /// otherwise leave the box on the spot, over its neighbour.
    focus_name: Option<String>,
    /// The take / message windows: the box isn't drawn until the player
    /// moves it (keys, mouse); Enter / E / A still press the focused button.
    box_hidden: bool,
    /// The list row the box was on last frame, and the one it was on when
    /// a popup opened over the list (the inventory's item menu): it goes
    /// back there when the popup closes.
    last_row: Option<(f32, f32)>,
    row_before_popup: Option<(f32, f32)>,
    /// Where the mouse moved to (landscape points), not yet looked at: the
    /// box goes to the button under it.
    hover: Option<(f32, f32)>,
    /// Where the mouse last was (landscape points): the wheel scrolls the
    /// list under it.
    mouse_at: Option<(f32, f32)>,
    /// The menu pointer is drawn: the mouse moved, or the right stick (with
    /// the controller it is hidden on each new screen until the stick moves).
    pointer_on: bool,
    /// When the menu last ran (s): the right stick moves the pointer by time.
    menu_t: f64,
    /// Mouse wheel notches not yet played (positive: away from the user,
    /// the list scrolls up).
    wheel: i32,
    /// A left press that landed on the hidden back button: it and its moves
    /// and release are dropped.
    mouse_blocked: bool,
    /// The screen's buttons last pass, to see a new screen.
    signature: String,
    /// Direction held (D-pad / keys / stick) and when it moves next.
    nav_dir: (i32, i32),
    nav_next: f64,
    /// Finger 3's queued events: (frame, phase, landscape x, y).
    taps: Vec<(u64, u32, f32, f32)>,
    /// Game step (onTick) count when finger 3 last went down: a release
    /// straight after it waits until TAP_STEPS steps have run.
    tap_down_step: Option<u64>,
    /// The device of the last input: the prompts are drawn for it.
    scheme: Scheme,
    /// The right stick's zoom direction held while scoped (+1 in, -1 out)
    /// and when it steps again.
    zoom_dir: i32,
    zoom_next: f64,
    /// The kind of controller each held button was pressed on (gameplay's
    /// reload / menu buttons depend on it: `pad_role`).
    pad_kind: std::collections::HashMap<Button, actions::Device>,
}

/// The title screen's line (instead of the game's "Tap").
const PRESS_ANY_KEY: &str = "Press any key";
/// Its cell size: the letters come out as tall as the game's "Tap" (about
/// 28 points from the top of the capital to the bottom of the descender).
const PRESS_ANY_KEY_SIZE: f32 = 54.0;
/// The port's credit on the title, centred a line above the game's "©
/// CAPCOM 2009" (part of the title picture: capitals at y 304-312, centred
/// on x 240), in its style: white Arial, capitals 8 points high.
const CREDIT: &str = "Recomp by albertoha94";
const CREDIT_AT: (f32, f32) = (240.0, 295.75);
const CREDIT_CAP: f32 = 8.0;
/// The credit's outline: its width (points) and the directions of the dark
/// copies drawn under it.
const CREDIT_EDGE: f32 = 0.6;
const CREDIT_OUTLINE: [(f32, f32); 8] = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (-0.7, -0.7), (0.7, -0.7), (-0.7, 0.7), (0.7, 0.7)];

/// The knife key held this long (s) lowers the knife on release; a shorter
/// tap leaves it up.
const KNIFE_HOLD: f64 = 0.3;
/// Scope zoom with the right stick: a push past ZOOM_TILT steps once, held
/// it steps again every ZOOM_REPEAT s.
const ZOOM_TILT: f32 = 0.6;
const ZOOM_REPEAT: f64 = 0.35;
/// Mouse aim: the mouse's speed (landscape points a second, averaged over
/// about MOUSE_TAU s) that tilts the virtual stick fully (the game's fast
/// turn); slower moves tilt it less (its slow turn), under 5 % nothing.
const MOUSE_FULL_SPEED: f32 = 120.0;
const MOUSE_TAU: f32 = 0.06;

/// Mouse wheel: each notch flicks the list this many rows' worth (it then
/// glides further on its own), over this many frames.
const WHEEL_ROWS: f32 = 0.6;
const WHEEL_FLICK_FRAMES: u64 = 3;

/// The inventory item menu's commands: the action on the bar, its key, its
/// controller button (None: RT, an axis), the game's button.
const ITEM_ACTS: [(Act, K, Option<Button>, &str); 4] = [
    (Act::Equip, K::_1, None, "BtnEquip"),
    (Act::Use, K::_1, None, "BtnUse"),
    (Act::Combine, K::_2, Some(Button::X), "BtnComb"),
    (Act::Discard, K::_3, Some(Button::LeftShoulder), "BtnThrow"),
];

/// The menu pointer before the mouse has moved: the screen's centre.
const POINTER_START: (f32, f32) = (240.0, 160.0);

/// Gameplay's help icon (top left): centre, size, tint (the sheet is pale:
/// the game tints it), and its key under it.
const HELP_AT: (f32, f32) = (20.0, 20.0);
const HELP_SIZE: f32 = 28.0;
const HELP_TINT: [f32; 4] = [0.96, 0.66, 0.42, 1.0];
const HELP_KEY: f32 = 12.0;
const HELP_KEY_GAP: f32 = 7.0;

/// The "Take ...?" window's keys under its buttons: height, and the space
/// from the button's bottom to the key's centre.
const TAKE_KEY: f32 = 13.0;
const TAKE_KEY_GAP: f32 = 1.0;

/// Finger of menu presses.
const PRESS: usize = 3;
/// A press stays down for at least this many game steps. Three presented
/// frames are about one step at 60 fps, and a step can be late (loading,
/// a cutscene starting): a press and release in the same step's gap never
/// reached the button (2026-12-08: nine Esc presses on a chapter's opening
/// cutscene, all ignored).
const TAP_STEPS: u64 = 2;
/// D-pad / stick focus: first repeat after this long held, then every
/// NAV_REPEAT s (the user's controller rule: menus move fast when held).
const NAV_DELAY: f64 = 0.22;
const NAV_REPEAT: f64 = 0.055;
/// A held direction past a list's edge scrolls one row in this many frames
/// (the finger drags, rests SCROLL_REST frames so the list doesn't fling,
/// then lifts).
const SCROLL_DRAG: u64 = 4;
const SCROLL_REST: u64 = 3;
/// The right stick moves the menu pointer this fast at full tilt
/// (landscape points a second).
const POINTER_SPEED: f32 = 420.0;

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Input seen, for the end-of-run report.
#[derive(Default)]
struct InputLog {
    keys: u64,
    buttons: u64,
    lines: Vec<String>,
}

static INPUT_LOG: Mutex<InputLog> = Mutex::new(InputLog { keys: 0, buttons: 0, lines: Vec::new() });
const INPUT_LOG_LINES: usize = 600;

fn log_input(line: impl FnOnce() -> String) {
    // The last lines are kept (a problem late in a long session).
    let mut l = INPUT_LOG.lock().unwrap();
    if l.lines.len() >= INPUT_LOG_LINES {
        l.lines.remove(0);
    }
    let line = line();
    l.lines.push(line);
}

/// The input part of the end-of-run report.
pub fn report() {
    let l = INPUT_LOG.lock().unwrap();
    println!("input: {} key presses, {} controller button presses", l.keys, l.buttons);
    for line in &l.lines {
        println!("  {line}");
    }
}

/// One scripted input change.
#[derive(Clone, Copy)]
enum Scripted {
    Key(K, bool),
    Pad(Button, bool),
    Axis(Axis, i16),
    RightMouse(bool),
    MouseMove(f32, f32),
    Wheel(i32),
}

/// Scripted input (`--key=F1-F2:NAME`), in frame order.
static KEY_SCRIPT: Mutex<Vec<(u64, Scripted)>> = Mutex::new(Vec::new());

/// Parses `--key=F1-F2:NAME`: the key (SDL name), controller button
/// (`Pad:a`) or axis (`Axis:leftx=0.8`) is held from presented frame F1 to F2.
pub fn parse_keys(args: &[String]) {
    let mut v = Vec::new();
    for a in args {
        let Some(r) = a.strip_prefix("--key=") else { continue };
        let Some((frames, name)) = r.split_once(':') else { continue };
        let Some((f1, f2)) = frames.split_once('-') else { continue };
        let (Ok(f1), Ok(f2)) = (f1.parse::<u64>(), f2.parse::<u64>()) else { continue };
        let f2 = f2.max(f1 + 1);
        if name == "MouseRight" {
            v.push((f1, Scripted::RightMouse(true)));
            v.push((f2, Scripted::RightMouse(false)));
        } else if let Some(n) = name.strip_prefix("Wheel:").and_then(|n| n.parse::<i32>().ok()) {
            v.push((f1, Scripted::Wheel(n)));
        } else if let Some(d) = name.strip_prefix("MouseMove:") {
            // Moves the mouse by dx, dy window units on every frame.
            match d.split_once(',').map(|(x, y)| (x.parse::<f32>(), y.parse::<f32>())) {
                Some((Ok(x), Ok(y))) => v.extend((f1..f2).map(|f| (f, Scripted::MouseMove(x, y)))),
                _ => println!("--key: bad mouse move {d:?}"),
            }
        } else if let Some(b) = name.strip_prefix("Pad:") {
            match Button::from_string(b) {
                Some(b) => {
                    v.push((f1, Scripted::Pad(b, true)));
                    v.push((f2, Scripted::Pad(b, false)));
                }
                None => println!("--key: unknown controller button {b:?}"),
            }
        } else if let Some(ax) = name.strip_prefix("Axis:") {
            let (n, val) = ax.split_once('=').unwrap_or((ax, "1"));
            match (Axis::from_string(n), val.parse::<f32>()) {
                (Some(axis), Ok(val)) => {
                    v.push((f1, Scripted::Axis(axis, (val.clamp(-1.0, 1.0) * 32767.0) as i16)));
                    v.push((f2, Scripted::Axis(axis, 0)));
                }
                _ => println!("--key: bad axis {ax:?}"),
            }
        } else {
            match K::from_name(name) {
                Some(k) => {
                    v.push((f1, Scripted::Key(k, true)));
                    v.push((f2, Scripted::Key(k, false)));
                }
                None => println!("--key: unknown key name {name:?}"),
            }
        }
    }
    v.sort_by_key(|e| e.0);
    *KEY_SCRIPT.lock().unwrap() = v;
}

fn axis(s: &mut State, a: Axis, v: i16) {
    let f = (v as f32 / 32767.0).clamp(-1.0, 1.0);
    match a {
        Axis::LeftX => s.stick.0 = f,
        Axis::LeftY => s.stick.1 = f,
        Axis::RightX => s.rstick.0 = f,
        Axis::RightY => s.rstick.1 = f,
        Axis::TriggerLeft => s.lt = f,
        Axis::TriggerRight => s.rt = f,
    }
}

/// A stick position past the dead zone, else (0, 0).
fn dead_zone((sx, sy): (f32, f32)) -> (f32, f32) {
    let l = (sx * sx + sy * sy).sqrt();
    if l < DEAD_ZONE {
        (0.0, 0.0)
    } else {
        let k = l.min(1.0) / l;
        (sx * k, sy * k)
    }
}

/// The controller stick as a virtual stick position (-1..1 per axis; 1 = the
/// stick's radius). Moving: scaled so FULL_TILT is the full radius. Aiming:
/// each axis on its own (the game turns fast only when an axis is "strong"):
/// under AXIAL_DEAD nothing, from FULL_TILT full, in between a slow turn.
fn stick_shape(raw: (f32, f32), aiming: bool) -> (f32, f32) {
    let (x, y) = dead_zone(raw);
    if x == 0.0 && y == 0.0 {
        return (0.0, 0.0);
    }
    if aiming {
        let axis = |a: f32| {
            let m = a.abs();
            let v = if m < AXIAL_DEAD {
                0.0
            } else if m >= FULL_TILT {
                1.0
            } else {
                AIM_WEAK_MAX * (m - AXIAL_DEAD) / (FULL_TILT - AXIAL_DEAD)
            };
            v.copysign(a)
        };
        return (axis(x), axis(y));
    }
    let m = (x * x + y * y).sqrt();
    let k = ((m - DEAD_ZONE) / (FULL_TILT - DEAD_ZONE)).clamp(0.0, 1.0) / m;
    (x * k, y * k)
}

/// The walking / aiming direction: keys first, else the controller stick.
fn direction(s: &State, aiming: bool) -> (f32, f32) {
    let k = 1.0 / (MOUSE_TAU * MOUSE_FULL_SPEED);
    let mouse = (s.mouse_aim.0 * k, s.mouse_aim.1 * k);
    // With Shift down W A S D are the flicks (dodges), not moves.
    let sh = shift(s);
    let on = |a: K, b: K| (!sh && s.keys.contains(&a)) || s.keys.contains(&b);
    let x = on(K::D, K::Right) as i32 - on(K::A, K::Left) as i32;
    let y = on(K::S, K::Down) as i32 - on(K::W, K::Up) as i32;
    if x != 0 || y != 0 {
        // Keys: right on the axes at full radius (strong), diagonals too.
        let l = ((x * x + y * y) as f32).sqrt();
        let k = if aiming { 1.0 } else { 1.0 / l };
        return (x as f32 * k, y as f32 * k);
    }
    // Aiming with the mouse: its movement tilts the stick (faster moves turn
    // faster; full tilt is the game's fast turn).
    if aiming && mouse_aiming(s) && (mouse.0.abs() > 0.05 || mouse.1.abs() > 0.05) {
        return (mouse.0.clamp(-1.0, 1.0), mouse.1.clamp(-1.0, 1.0));
    }
    stick_shape(s.stick, aiming)
}

/// The mouse aims: the right button holds the aim, or the knife is out.
fn mouse_aiming(s: &State) -> bool {
    s.right_mouse || s.knife_up
}

/// Shift is down (either one).
fn shift(s: &State) -> bool {
    s.keys.contains(&K::LShift) || s.keys.contains(&K::RShift)
}

/// Gameplay's reload and menu buttons, by their Xbox / PS5 letters: on a
/// Nintendo controller they swap (the user's choice, 2026-12-10, after
/// playing on a Switch Pro: Y, left, reloads; X, top, opens the menu).
const RELOAD: Button = Button::X;
const MENU: Button = Button::Y;

/// What a held button does in gameplay: X and Y swap on a Switch
/// controller (the one the press came from), the rest are themselves.
fn pad_role(s: &State, b: Button) -> Button {
    match (b, s.pad_kind.get(&b)) {
        (Button::X, Some(actions::Device::Switch)) => Button::Y,
        (Button::Y, Some(actions::Device::Switch)) => Button::X,
        _ => b,
    }
}

/// A button in the `role` of `want` is down (not held since the mode
/// changed).
fn pad_role_down(s: &State, want: Button) -> bool {
    s.pad.iter().any(|&b| !s.stale_pad.contains(&b) && pad_role(s, b) == want)
}

/// Whether an action's keys / buttons are down (not held since the mode
/// changed).
fn down(s: &State, keys: &[K], pad: &[Button]) -> bool {
    keys.iter().any(|k| s.keys.contains(k) && !s.stale_keys.contains(k))
        || pad.iter().any(|b| s.pad.contains(b) && !s.stale_pad.contains(b))
}

/// True on the pass an action goes down.
fn pressed(s: &mut State, name: &'static str, is_down: bool) -> bool {
    let was = s.was.contains(name);
    if is_down {
        s.was.insert(name);
    } else {
        s.was.remove(name);
    }
    is_down && !was
}

/// Holds, moves or lifts finger `id` at landscape point `at`.
fn hold(h: &mut Host, c: &mut Cpu, id: usize, is_down: bool, at: (f32, f32)) {
    match (is_down, touch::is_down(h, id)) {
        (true, false) => touch::finger_at(h, c, id, 0, at.0, at.1),
        (true, true) => touch::finger_at(h, c, id, 1, at.0, at.1),
        (false, true) => {
            let pt = h.touch.fingers.get(id).map_or((0.0, 0.0), |f| f.loc);
            touch::finger(h, c, id, 3, pt);
        }
        (false, false) => {}
    }
}

/// Gameplay: the stick and the HUD bits.
fn gameplay(h: &mut Host, c: &mut Cpu, s: &mut State, frame: u64) {
    let active = player::in_gameplay(frame);
    let aiming = player::aiming();
    let now = h.ui.now();
    // The knife went away (the game put it back, a hit, a cutscene).
    if s.knife_up && player::idle() && now - s.knife_raised > 0.5 {
        s.knife_up = false;
    }
    // Mouse aim: while aiming, the mouse's moves (smoothed) tilt the stick.
    let mouse_aim = active && mouse_aiming(s);
    let scale = h.gfx.as_ref().map_or(1.0, |g| 320.0 / g.window.picture().3.max(1.0));
    let (dx, dy) = std::mem::take(&mut s.mouse_delta);
    let keep = (-((now - s.mouse_t) as f32).max(0.0) / MOUSE_TAU).exp();
    s.mouse_t = now;
    s.mouse_aim = if mouse_aim {
        (s.mouse_aim.0 * keep + dx * scale, s.mouse_aim.1 * keep + dy * scale)
    } else {
        (0.0, 0.0)
    };
    // In gameplay the mouse is always captured (hidden, kept in the
    // window); it aims only while aiming.
    if let Some(g) = h.gfx.as_mut() {
        g.window.set_relative(active);
    }
    let (dx, dy) = if active { direction(s, aiming) } else { (0.0, 0.0) };
    let moving = dx != 0.0 || dy != 0.0;
    let at = (STICK_CENTRE.0 + dx * STICK_RADIUS, STICK_CENTRE.1 + dy * STICK_RADIUS);
    // The finger goes down at the centre first (the game takes the first
    // point as the press), then moves.
    if moving && !touch::is_down(h, STICK) {
        hold(h, c, STICK, true, STICK_CENTRE);
    }
    hold(h, c, STICK, moving, at);
    if c.halt != 0 {
        return;
    }

    let mut bits = 0;
    let aim = s.right_mouse || s.lt > 0.5;
    // Nothing equipped (out of grenades): no aim, as the HUD's gun button
    // is off then.
    if pressed(s, "aim", aim) && active && (aiming || player::has_weapon()) {
        if !aiming {
            bits |= player::GUN;
        }
        s.aim_held = true;
        s.lower = false;
    }
    if !aim && s.aim_held {
        s.aim_held = false;
        s.lower = true;
    }
    // Lowering: the game only takes "Post" while aiming (state 2); a release
    // during a shot's recoil (state 6) was ignored and left the gun up for
    // good. Asked again at each step until the gun is down.
    if s.lower {
        // Kept through a reload (the gun is up again after it): given up
        // only once the gun is down.
        if !active || player::idle() {
            s.lower = false;
        } else if player::ready_to_lower() {
            bits |= player::POST;
            s.knife_up = false;
        }
    }
    // With the knife out (and no gun aim held) the fire controls slash.
    let knife_out = s.knife_up && !aim;
    let fire = s.mouse_fire || s.rt > 0.5 || down(s, &[K::Space], &[]);
    let fire_press = pressed(s, "fire", fire);
    if fire_press && active {
        if knife_out {
            bits |= player::KNIFE;
        } else if player::can_fire() {
            bits |= player::GUN;
        }
    }
    // The knife (F / the left shoulder): a press raises it, a press with it
    // out puts it away (the user's choice, 2026-12-10: the fire controls
    // slash). Held, it stays out until released; a quick tap leaves it out.
    let knife = down(s, &[K::F], &[Button::LeftShoulder]);
    if pressed(s, "knife", knife) && active {
        if s.knife_up {
            s.lower = true;
            s.knife_hold = None;
            log_input(|| format!("gameplay: knife put away, frame {frame}"));
        } else {
            bits |= player::KNIFE;
            s.knife_up = true;
            s.knife_raised = now;
            s.knife_hold = Some(now);
            s.lower = false;
        }
    }
    if !knife {
        if let Some(t) = s.knife_hold.take() {
            if now - t >= KNIFE_HOLD && s.knife_up {
                s.lower = true;
            }
        }
    }
    // Held: automatic weapons keep firing, the knife slashes.
    let mut held = 0;
    if fire && !knife_out && player::can_fire() {
        held |= player::GUN;
    }
    if fire && knife_out {
        held |= player::KNIFE;
    }
    player::hold(if active { held } else { 0 });
    // The stick's double flicks, as in RE:VS: D-pad or Shift + W A S D.
    // Aiming: left / right dodge, back turns, forward steps; standing, back
    // turns around (C too).
    let flicks: [(&'static str, Button, K, u32); 4] = [
        ("flick_f", Button::DPadUp, K::W, player::FLICK_FORWARD),
        ("flick_b", Button::DPadDown, K::S, player::FLICK_BACK),
        ("flick_l", Button::DPadLeft, K::A, player::FLICK_LEFT),
        ("flick_r", Button::DPadRight, K::D, player::FLICK_RIGHT),
    ];
    for (name, pad, key, bit) in flicks {
        let d = down(s, &[], &[pad]) || (shift(s) && down(s, &[key], &[]));
        if pressed(s, name, d) {
            bits |= bit;
        }
    }
    // Esc / Backspace / B close the controls picture, and do only that: the
    // keys are spent until released, so Esc doesn't also open the menu (B
    // does nothing in gameplay). B by its printed label, as Back in menus.
    if active && controls::shown() && down(s, &[K::Escape, K::Backspace], &[Button::B]) {
        controls::hide();
        for k in [K::Escape, K::Backspace] {
            if s.keys.contains(&k) {
                s.stale_keys.insert(k);
            }
        }
        if s.pad.contains(&Button::B) {
            s.stale_pad.insert(Button::B);
        }
        log_input(|| format!("gameplay: controls picture closed (back), frame {frame}"));
    }
    let actions: [(&'static str, &[K], &[Button], u32); 4] = [
        ("event", &[K::E], &[Button::A], player::EVENT),
        ("reload", &[K::R], &[RELOAD], 0),
        ("menu", &[K::Tab, K::Escape], &[MENU, Button::Start], player::MENU),
        ("ashley", &[K::Q], &[Button::RightShoulder], player::ASHLEY),
    ];
    for (name, keys, pad, bit) in actions {
        let d = down(s, keys, &[]) || pad.iter().any(|&b| pad_role_down(s, b));
        if pressed(s, name, d) {
            // The action and Ashley buttons are tapped on screen when shown:
            // the game checks them before the player's step, so the bit set
            // there (player.rs) comes too late (a door's "Open" ignored it).
            let hud = match name {
                "event" => Some("ActBtn_Event"),
                "ashley" => Some("ActBtn_Ash"),
                _ => None,
            };
            // Reload: the game reloads when the device is shaken.
            if name == "reload" {
                if active && crate::shake(h, c) {
                    log_input(|| format!("gameplay: shake (reload), frame {frame}"));
                }
                continue;
            }
            let shown = hud.and_then(|n| lyt::buttons().into_iter().find(|b| b.name == n && b.enabled));
            match shown {
                Some(mut b) if active => {
                    // The action button takes touches on its picture, which
                    // the interact prompt moved under the message window
                    // (lyt.rs `event_prompt`): tap it there.
                    if let (true, Some(r)) = (name == "event", lyt::event_icon()) {
                        b.rect = r;
                    }
                    log_input(|| format!("gameplay: tap {} at {:?}, frame {frame}", b.name, b.centre()));
                    queue_press(s, frame, &b);
                }
                _ => bits |= bit,
            }
        }
    }
    // Looking through a scope: the right stick up / down zooms in / out
    // (the mouse wheel too, `pump`).
    let zoom = if active && player::scoped() {
        (s.rstick.1 < -ZOOM_TILT) as i32 - (s.rstick.1 > ZOOM_TILT) as i32
    } else {
        0
    };
    if zoom == 0 {
        s.zoom_dir = 0;
    } else if zoom != s.zoom_dir || now >= s.zoom_next {
        s.zoom_dir = zoom;
        s.zoom_next = now + ZOOM_REPEAT;
        player::zoom(zoom);
        log_input(|| format!("gameplay: zoom {}, frame {frame}", if zoom > 0 { "in" } else { "out" }));
    }
    // F1 / View: the controls picture.
    let help = down(s, &[K::F1], &[Button::Back]);
    if pressed(s, "controls", help) && active {
        controls::toggle();
        log_input(|| format!("gameplay: controls picture, frame {frame}"));
    }
    if bits != 0 && active {
        player::press(bits);
        log_input(|| format!("gameplay bits {bits:#x}, frame {frame}"));
    }
}

/// The D-pad, arrows, W A S D or the left stick as a direction (-1, 0, 1).
fn menu_dir(s: &State) -> (i32, i32) {
    let on = |b: Button, k: K, w: K| down(s, &[k, w], &[b]);
    let (sx, sy) = s.stick;
    let x = (on(Button::DPadRight, K::Right, K::D) || sx > 0.6) as i32 - (on(Button::DPadLeft, K::Left, K::A) || sx < -0.6) as i32;
    let y = (on(Button::DPadDown, K::Down, K::S) || sy > 0.6) as i32 - (on(Button::DPadUp, K::Up, K::W) || sy < -0.6) as i32;
    (x, y)
}

/// Buttons the focus moves between: enabled, of a real size, not the back
/// button (B / Esc press it; it isn't drawn), not the chapter lists' mode
/// button (Q / E / bumpers press it) or the hidden add-on store button, and
/// not the "?" button (F1 / View press it) unless it is the only one. With
/// the side buttons out, up / down past a list's edge scrolls it.
fn focusable(btns: &[lyt::Btn]) -> Vec<&lyt::Btn> {
    let mut v: Vec<&lyt::Btn> = btns
        .iter()
        .filter(|b| b.enabled && b.rect[2] >= 8.0 && b.rect[3] >= 8.0 && b.name != lyt::BACK && !lyt::OFF_FOCUS.contains(&b.name.as_str()) && b.kind != lyt::Kind::Page)
        .collect();
    if v.iter().any(|b| b.name != "BtnHelp") {
        v.retain(|b| b.name != "BtnHelp");
    }
    // A cutscene's Skip has its own key (Esc / B): the box stays on Next.
    // The message window's Skip sits beside Next, like the take window's
    // return button: the box can go there.
    if v.iter().any(|b| b.name == "BtnNext") {
        v.retain(|b| b.name != "BtnSkip" || b.root == lyt::MESSAGE_WINDOW);
    }
    v
}

/// The button a cutscene / message / take window acts on (E, Enter, A press
/// it; its box starts hidden): Next, the take window's checkmark, or the
/// only button of an item window ("Spinel" taken).
fn is_primary(btns: &[lyt::Btn], b: &lyt::Btn) -> bool {
    let only = || btns.iter().filter(|x| x.root == lyt::TAKE_WINDOW && x.enabled).count() == 1;
    b.enabled && (b.name == "BtnNext" || (b.root == lyt::TAKE_WINDOW && (b.name == lyt::TAKE_GET || only())))
}

/// The button a new screen's box starts on, when there is one: OK, Start,
/// Yes, a chapter's Select, a cutscene's Next (Skip has its own key, B /
/// Esc), "Take ...?"'s checkmark.
fn preferred(b: &lyt::Btn) -> bool {
    matches!(b.name.as_str(), "BtnOK" | "BtnStart" | "BtnContinue" | "BtnYes" | "BtnSelect" | "BtnNext" | lyt::TAKE_GET)
}

fn inside(r: [f32; 4], p: (f32, f32)) -> bool {
    p.0 >= r[0] && p.1 >= r[1] && p.0 < r[0] + r[2] && p.1 < r[1] + r[3]
}

/// The main menu (Start, or Continue with a save, then Coin Shoot,
/// History, Options; no dialog over it): B / Esc close the game there
/// instead of going back to the title. Visible is enough (the buttons may
/// still be sliding in, disabled).
fn main_menu(btns: &[lyt::Btn]) -> bool {
    let has = |n: &str| btns.iter().any(|b| b.name == n);
    (has("BtnStart") || has("BtnContinue")) && has("BtnOption") && has("BtnCoinShoot") && !btns.iter().any(|b| b.name == "BtnNo" && b.enabled)
}

fn dist2(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)
}

/// The button the focus is on: the one holding its centre, else the nearest.
fn resolve<'a>(list: &[&'a lyt::Btn], focus: (f32, f32)) -> Option<&'a lyt::Btn> {
    let inside = |b: &&&lyt::Btn| focus.0 >= b.rect[0] && focus.1 >= b.rect[1] && focus.0 < b.rect[0] + b.rect[2] && focus.1 < b.rect[1] + b.rect[3];
    list.iter().find(inside).or_else(|| list.iter().min_by(|a, b| dist2(a.centre(), focus).total_cmp(&dist2(b.centre(), focus)))).copied()
}

/// The next button from `cur` in direction (dx, dy): ahead of it, scored by
/// the distance ahead plus twice the distance aside.
fn step<'a>(list: &[&'a lyt::Btn], cur: (f32, f32), dx: i32, dy: i32) -> Option<&'a lyt::Btn> {
    let (dx, dy) = (dx as f32, dy as f32);
    list.iter()
        .filter_map(|b| {
            let (vx, vy) = (b.centre().0 - cur.0, b.centre().1 - cur.1);
            let ahead = vx * dx + vy * dy;
            let aside = (vx * dy - vy * dx).abs();
            (ahead > 1.0).then_some((ahead + 2.0 * aside, *b))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|e| e.1)
}

/// Queues a tap (or, for the slide-to-confirm bar, a drag) on finger PRESS.
fn queue_press(s: &mut State, frame: u64, b: &lyt::Btn) {
    if !s.taps.is_empty() {
        return;
    }
    let (cx, cy) = b.centre();
    if b.kind == lyt::Kind::Slider {
        let (x0, x1) = (b.rect[0] + 12.0, b.rect[0] + b.rect[2] - 4.0);
        s.taps.push((frame, 0, x0, cy));
        for i in 1..=10 {
            s.taps.push((frame + i, 1, x0 + (x1 - x0) * i as f32 / 10.0, cy));
        }
        s.taps.push((frame + 14, 3, x1, cy));
    } else {
        s.taps.push((frame, 0, cx, cy));
        s.taps.push((frame + 3, 3, cx, cy));
    }
}

/// Queues a slow vertical drag on finger PRESS that scrolls the list row
/// `b` is in by one row: `dir` -1 shows the row above (the finger moves down).
fn queue_scroll(s: &mut State, frame: u64, b: &lyt::Btn, dir: f32) {
    if !s.taps.is_empty() {
        return;
    }
    let (x, y0) = b.centre();
    let dy = -dir * b.rect[3];
    s.taps.push((frame, 0, x, y0));
    for i in 1..=SCROLL_DRAG {
        s.taps.push((frame + i, 1, x, y0 + dy * i as f32 / SCROLL_DRAG as f32));
    }
    // Held still for a moment before lifting, so the list doesn't fling.
    s.taps.push((frame + SCROLL_DRAG + SCROLL_REST, 1, x, y0 + dy));
    s.taps.push((frame + SCROLL_DRAG + SCROLL_REST + 1, 3, x, y0 + dy));
}

/// Queues a quick flick on finger PRESS over the list row `b` is in: the
/// finger moves `rows` rows' height in a few frames and lifts while still
/// moving, so the list keeps gliding on its own (as a mouse drag does).
/// `dir` -1 shows the rows above.
fn queue_flick(s: &mut State, frame: u64, b: &lyt::Btn, dir: f32, rows: f32) {
    if !s.taps.is_empty() {
        return;
    }
    let (x, y0) = b.centre();
    let dy = -dir * b.rect[3] * rows;
    s.taps.push((frame, 0, x, y0));
    for i in 1..=WHEEL_FLICK_FRAMES {
        s.taps.push((frame + i, 1, x, y0 + dy * i as f32 / WHEEL_FLICK_FRAMES as f32));
    }
    s.taps.push((frame + WHEEL_FLICK_FRAMES, 3, x, y0 + dy));
}

/// Queues a sideways swipe on finger PRESS across the middle of the screen:
/// `dir` -1 moves the finger left (the next page comes in from the right).
fn queue_swipe(s: &mut State, frame: u64, dir: f32) {
    if !s.taps.is_empty() {
        return;
    }
    let (x0, y) = (240.0 - dir * 100.0, 20.0);
    s.taps.push((frame, 0, x0, y));
    for i in 1..=8 {
        s.taps.push((frame + i, 1, x0 + dir * 200.0 * i as f32 / 8.0, y));
    }
    s.taps.push((frame + 10, 3, x0 + dir * 200.0, y));
}

/// Plays finger PRESS's queued events that are due.
fn play_taps(h: &mut Host, c: &mut Cpu, s: &mut State, frame: u64) {
    while let Some(&(f, phase, x, y)) = s.taps.first() {
        if frame < f {
            break;
        }
        if phase == 3 && s.tap_down_step.is_some_and(|d| h.ui.steps < d + TAP_STEPS) {
            break;
        }
        s.taps.remove(0);
        s.tap_down_step = (phase == 0).then_some(h.ui.steps);
        touch::finger_at(h, c, PRESS, phase, x, y);
        if c.halt != 0 {
            return;
        }
    }
}

/// Menus: focus on the game's buttons (lyt.rs), moved by direction keys,
/// pressed by A / Enter / Space, B / Esc / Backspace presses the back button.
fn menu(h: &mut Host, c: &mut Cpu, s: &mut State, frame: u64) {
    let now = h.ui.now();
    let btns = lyt::buttons();
    let list = focusable(&btns);
    // The screen's buttons, a list counted once: its rows are recycled cells
    // that grow and shrink while it scrolls (that isn't a new screen or a
    // popup).
    let mut names: Vec<&str> = list.iter().filter(|b| b.kind != lyt::Kind::Item).map(|b| b.name.as_str()).collect();
    if list.iter().any(|b| b.kind == lyt::Kind::Item) {
        names.push("#list");
    }
    let sig = names.join(",");
    if sig != s.signature {
        // A cutscene or message window (Skip / Next) came up: every touch
        // still pending is let go first (cancelled, and the queued presses
        // dropped), so none of its buttons is left holding an old touch and
        // ignoring the new ones (touch.rs `cancel_all`).
        if list.iter().any(|b| b.name == lyt::MESSAGE_SKIP || b.name == lyt::MESSAGE_NEXT) {
            log_input(|| format!("menu: cutscene screen ({}), touches released, frame {frame}", names.join(",")));
            s.taps.clear();
            touch::cancel_all(h, c);
            if c.halt != 0 {
                return;
            }
        }
        let before: std::collections::HashSet<&str> = s.signature.split(',').collect();
        // Buttons that weren't there: if only some are new, a popup opened
        // over the screen (the inventory's item menu): its top one gets the
        // focus.
        let was = |b: &lyt::Btn| before.contains(if b.kind == lyt::Kind::Item { "#list" } else { b.name.as_str() });
        let mut fresh: Vec<&lyt::Btn> = list.iter().filter(|b| !was(b)).copied().collect();
        fresh.sort_by(|a, b| (a.rect[1], a.rect[0]).partial_cmp(&(b.rect[1], b.rect[0])).unwrap_or(std::cmp::Ordering::Equal));
        let popup = (!fresh.is_empty() && fresh.len() < list.len() && !s.signature.is_empty())
            .then(|| fresh.iter().find(|b| preferred(b)).copied().unwrap_or(fresh[0]));
        s.signature = sig;
        // Else the old spot if it's still on a button (a list that scrolled, a
        // popup closing), else the screen's first button.
        let keep = s.focus.and_then(|f| resolve(&list, f)).filter(|b| s.focus.is_some_and(|f| dist2(b.centre(), f) < 4.0));
        // First choice: a list's first row, else an OK / start button.
        let first = list
            .iter()
            .find(|b| b.kind == lyt::Kind::Item)
            .or_else(|| list.iter().find(|b| preferred(b)))
            .or(list.first())
            .copied();
        // A menu over a list (the inventory's item menu: the game disables
        // the list under it) remembers the row the box was on; when the
        // rows are back the box goes back to it (the item, not the top).
        // (They come back a frame or two after the menu goes: the row is
        // kept until one is there.)
        let has_rows = list.iter().any(|b| b.kind == lyt::Kind::Item);
        let back_to_row = if !has_rows {
            if s.last_row.is_some() {
                s.row_before_popup = s.last_row;
            }
            None
        } else {
            let row = s.row_before_popup.and_then(|p| resolve(&list, p)).filter(|b| b.kind == lyt::Kind::Item);
            s.row_before_popup = None;
            row
        };
        // A window's own button (Next, the checkmark) first: the message
        // window's Skip, beside Next, was a popup's first new button.
        let primary = list.iter().find(|b| is_primary(&btns, b)).copied();
        let chosen = primary.or(popup).or(back_to_row).or(keep).or(first);
        s.focus = chosen.map(|b| b.centre());
        s.focus_name = chosen.filter(|b| b.kind != lyt::Kind::Item).map(|b| b.name.clone());
        s.box_hidden = chosen.is_some_and(|b| is_primary(&btns, b));
        // Controller: the pointer is hidden on each new screen until the
        // right stick moves it (the user's controller rules).
        if s.scheme == Scheme::Controller {
            s.pointer_on = false;
        }
    }
    if let Some(b) = s.focus_name.as_ref().and_then(|n| list.iter().find(|b| &b.name == n)) {
        s.focus = Some(b.centre());
    }
    // The right stick moves the pointer (shown from its first move), from
    // the focused button the first time. Like the mouse, it only takes the
    // box while it moves: the D-pad's choice stands until then.
    let dt = (now - s.menu_t).clamp(0.0, 0.1) as f32;
    s.menu_t = now;
    let (rx, ry) = dead_zone(s.rstick);
    if (rx, ry) != (0.0, 0.0) {
        let from = if s.pointer_on { s.mouse_at } else { None }.or(s.focus).unwrap_or(POINTER_START);
        // Kept on screen (its tip is its spot; the arrow is drawn below
        // and right of it).
        let at = ((from.0 + rx * POINTER_SPEED * dt).clamp(0.0, 470.0), (from.1 + ry * POINTER_SPEED * dt).clamp(0.0, 310.0));
        s.mouse_at = Some(at);
        s.hover = Some(at);
        s.pointer_on = true;
    }
    // The pointer moved over a button: the box goes there.
    if let Some(p) = s.hover.take() {
        if let Some(b) = list.iter().find(|b| inside(b.rect, p)) {
            s.focus = Some(b.centre());
            s.focus_name = None;
            s.box_hidden = false;
        }
    }
    let cur = s.focus.and_then(|f| resolve(&list, f));
    // Direction: a press moves once, holding repeats.
    let dir = menu_dir(s);
    if dir == (0, 0) {
        s.nav_dir = dir;
    } else if dir != s.nav_dir || now >= s.nav_next {
        s.nav_next = now + if dir != s.nav_dir { NAV_DELAY } else { NAV_REPEAT };
        s.nav_dir = dir;
        s.focus_name = None;
        // With the box hidden the first press only shows it where it is.
        let reveal = std::mem::take(&mut s.box_hidden);
        let from = if reveal { None } else { cur.map(|b| b.centre()).or(s.focus) };
        let found = from.and_then(|p| step(&list, p, dir.0, dir.1));
        // Up / down past a list's first or last visible row: scroll the list
        // one row (a quick drag), the focus stays on the same spot.
        match (found, cur) {
            (None, Some(b)) if b.kind == lyt::Kind::Item && dir.1 != 0 && dir.0 == 0 => {
                // From the list's tallest visible row (the edge ones may be
                // cut off), by a whole row.
                let rows = list.iter().filter(|r| r.kind == lyt::Kind::Item && r.root == b.root);
                let tall = rows.max_by(|a, c| a.rect[3].total_cmp(&c.rect[3])).copied().unwrap_or(b).clone();
                log_input(|| format!("menu: scroll {} ({} at the edge), frame {frame}", if dir.1 < 0 { "up" } else { "down" }, b.name));
                queue_scroll(s, frame, &tall, dir.1 as f32);
            }
            _ if reveal => {}
            _ => {
                let next = match from {
                    Some(_) => found.or(cur),
                    None => list.first().copied(),
                };
                if let Some(b) = next {
                    s.focus = Some(b.centre());
                }
            }
        }
    }
    // The mouse wheel: the list under the mouse (else the focused one, else
    // the screen's list) flicks (a quick drag the list glides on from).
    if s.wheel != 0 {
        let rows: Vec<&lyt::Btn> = list.iter().filter(|b| b.kind == lyt::Kind::Item).copied().collect();
        let under = s.mouse_at.and_then(|p| rows.iter().find(|b| inside(b.rect, p)).copied());
        let focused = s.focus.and_then(|f| resolve(&list, f)).filter(|b| b.kind == lyt::Kind::Item);
        match under.or(focused).or(rows.first().copied()) {
            None => s.wheel = 0,
            Some(b) if s.taps.is_empty() => {
                let dir = if s.wheel > 0 { -1.0 } else { 1.0 };
                // All the notches turned since the last flick: a longer, faster flick.
                let notches = s.wheel.abs() as f32;
                s.wheel = 0;
                let tall = rows.iter().filter(|r| r.root == b.root).max_by(|a, c| a.rect[3].total_cmp(&c.rect[3])).copied().unwrap_or(b).clone();
                log_input(|| format!("menu: wheel scroll {} ({}), frame {frame}", if dir < 0.0 { "up" } else { "down" }, tall.root));
                queue_flick(s, frame, &tall, dir, WHEEL_ROWS * notches);
            }
            // A scroll still playing: this notch waits for it.
            Some(_) => {}
        }
    }
    let cur = s.focus.and_then(|f| resolve(&list, f));
    let confirm = down(s, &[K::Return, K::KpEnter, K::Space], &[Button::A]);
    if pressed(s, "confirm", confirm) {
        match cur {
            Some(b) => {
                log_input(|| format!("menu: press {} ({}), frame {frame}", b.name, b.root));
                let b = b.clone();
                queue_press(s, frame, &b);
            }
            // No buttons (the title screen: touch anywhere).
            None => {
                log_input(|| format!("menu: tap the screen, frame {frame}"));
                s.taps.push((frame, 0, 240.0, 200.0));
                s.taps.push((frame + 3, 3, 240.0, 200.0));
            }
        }
    }
    // The take / message windows: E (the gameplay action key) presses the
    // checkmark / arrow, as A and Enter do.
    let action = down(s, &[K::E], &[]);
    if pressed(s, "window_action", action) {
        if let Some(b) = btns.iter().find(|b| is_primary(&btns, b)) {
            log_input(|| format!("menu: action {} ({}), frame {frame}", b.name, b.root));
            let b = b.clone();
            queue_press(s, frame, &b);
        }
    }
    let back = down(s, &[K::Escape, K::Backspace], &[Button::B]);
    let quit = main_menu(&btns);
    if pressed(s, "back", back) {
        if quit {
            log_input(|| format!("menu: quit (main menu), frame {frame}"));
            if let Some(g) = h.gfx.as_mut() {
                g.window.quit = true;
            }
        } else if let Some(b) = back_button(&btns) {
            // With what could block it: presses still queued, fingers down.
            let held: Vec<usize> = h.touch.fingers.iter().enumerate().filter(|(_, f)| f.down).map(|(i, _)| i).collect();
            let game = if b.name == lyt::MESSAGE_SKIP { format!(", {}", player::skip_state(h)) } else { String::new() };
            log_input(|| format!("menu: back {} ({}), frame {frame}, {} queued, fingers down {held:?}{game}", b.name, b.root, s.taps.len()));
            let b = b.clone();
            queue_press(s, frame, &b);
        }
    }
    // OK: Menu presses the screen's OK.
    let ok = down(s, &[], &[Button::Start]);
    if pressed(s, "ok", ok) {
        if let Some(b) = btns.iter().find(|b| b.name == "BtnOK" && b.enabled) {
            log_input(|| format!("menu: OK ({}), frame {frame}", b.root));
            let b = b.clone();
            queue_press(s, frame, &b);
        }
    }
    // Help: the screen's "?" button.
    let help = down(s, &[K::F1], &[Button::Back]);
    if pressed(s, "help", help) {
        if let Some(b) = btns.iter().find(|b| b.name == "BtnHelp" && b.enabled) {
            log_input(|| format!("menu: help ({}), frame {frame}", b.root));
            let b = b.clone();
            queue_press(s, frame, &b);
        }
    }
    // The inventory's item menu: its commands' own keys / buttons.
    for (act, key, pad, name) in ITEM_ACTS {
        let d = down(s, &[key], &[]) || pad.map_or(s.rt > 0.5, |p| down(s, &[], &[p]));
        if pressed(s, name, d) {
            if let Some(b) = btns.iter().find(|b| b.name == name && b.enabled) {
                log_input(|| format!("menu: {act:?} ({}), frame {frame}", b.root));
                let b = b.clone();
                queue_press(s, frame, &b);
            }
        }
    }
    // Pages (the inventory's categories): a sideways swipe across the list.
    let prev = down(s, &[K::Q, K::PageUp], &[Button::LeftShoulder]);
    let next = down(s, &[K::E, K::PageDown], &[Button::RightShoulder]);
    let (p_prev, p_next) = (pressed(s, "page_prev", prev), pressed(s, "page_next", next));
    if p_prev || p_next {
        if let Some(b) = btns.iter().find(|b| b.kind == lyt::Kind::Page && b.enabled) {
            log_input(|| format!("menu: {} page ({}), frame {frame}", if p_next { "next" } else { "previous" }, b.root));
            queue_swipe(s, frame, if p_next { -1.0 } else { 1.0 });
        } else if let Some(b) = btns.iter().find(|b| b.name == lyt::MODE && b.enabled) {
            // The chapter lists: Story / Mercenaries (one button, both keys).
            log_input(|| format!("menu: mode ({}), frame {frame}", b.root));
            let b = b.clone();
            queue_press(s, frame, &b);
        }
    }
    play_taps(h, c, s, frame);
    // The actions bar: what this screen really has.
    let has = |n: &str| btns.iter().any(|b| b.name == n && b.enabled);
    let mut acts = Vec::new();
    if !list.is_empty() {
        acts.push(if cur.is_some_and(|b| b.name == "BtnNext") { Act::Next } else { Act::Select });
    }
    if quit {
        acts.push(Act::Quit);
    } else if let Some(b) = back_button(&btns) {
        acts.push(if b.name == "BtnSkip" { Act::Skip } else { Act::Back });
    }
    if has("BtnHelp") {
        acts.push(Act::Help);
    }
    if has("BtnOK") {
        acts.push(Act::Ok);
    }
    for (act, _, _, name) in ITEM_ACTS {
        if has(name) {
            acts.push(act);
        }
    }
    if btns.iter().any(|b| b.kind == lyt::Kind::Page && b.enabled) {
        acts.push(Act::Page);
    } else if has(lyt::MODE) {
        acts.push(Act::Mode);
    }
    // The take / message windows: each moved button shows its key under it
    // (the user's design), and the bar isn't drawn.
    let take: Vec<&lyt::Btn> = btns
        .iter()
        .filter(|b| {
            b.enabled && (b.root == lyt::TAKE_WINDOW || (b.root == lyt::MESSAGE_WINDOW && (b.name == lyt::MESSAGE_NEXT || b.name == lyt::MESSAGE_SKIP)))
        })
        .collect();
    if !take.is_empty() {
        acts.clear();
    }
    lyt::keep_clear(actions::rect(s.scheme, &acts));
    let mut ui = actions::frame(s.scheme, &acts);
    for b in take {
        let (key, face) = if is_primary(&btns, b) { ("E", "A") } else { ("Esc", "B") };
        let (cx, cy) = b.centre();
        ui.extend(actions::prompt(s.scheme, key, face, (cx, cy + b.rect[3] / 2.0 + TAKE_KEY_GAP), TAKE_KEY));
    }
    // The title: "Press any key" where the game's "Tap" was (lyt.rs).
    if let Some((r, fade)) = lyt::title_tap(frame) {
        ui.extend(actions::centred_label(PRESS_ANY_KEY, (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0), PRESS_ANY_KEY_SIZE, fade));
        // A dark outline: copies around it, then the text.
        for (dx, dy) in CREDIT_OUTLINE {
            let at = (CREDIT_AT.0 + dx * CREDIT_EDGE, CREDIT_AT.1 + dy * CREDIT_EDGE);
            ui.push(crate::gfx::Ui::SysText(at, CREDIT.into(), CREDIT_CAP, false, 0.5, [0.0, 0.0, 0.0, 1.0]));
        }
        ui.push(crate::gfx::Ui::SysText(CREDIT_AT, CREDIT.into(), CREDIT_CAP, false, 0.5, [0.97, 0.97, 0.97, 1.0]));
    }
    ui.extend(header(h));
    if let Some(g) = h.gfx.as_mut() {
        s.last_row = cur.filter(|b| b.kind == lyt::Kind::Item).map(|b| b.centre());
        g.focus = cur.filter(|_| !s.box_hidden).map(|b| b.rect);
        g.ui = ui;
        // The port's pointer where the mouse (or the right stick) last put it
        // (the system cursor is hidden: one pointer on screen). Keyboard and
        // mouse: always; controller: once the right stick has moved it.
        let shown = s.pointer_on || s.scheme != Scheme::Controller;
        g.pointer = shown.then(|| s.mouse_at.unwrap_or(POINTER_START));
        g.window.set_cursor(false);
    }
}

/// What B / Esc presses: the back button, else a dialog's No, else a
/// cutscene's Skip, else the "Take ...?" window's cancel (its button that
/// isn't the checkmark `ActBtn_Get`).
fn back_button(btns: &[lyt::Btn]) -> Option<&lyt::Btn> {
    ["BtnBack", "BtnNo", "BtnSkip"]
        .iter()
        .find_map(|n| btns.iter().find(|b| b.name == *n && b.enabled))
        .or_else(|| btns.iter().find(|b| b.root == lyt::TAKE_WINDOW && b.enabled && b.name != lyt::TAKE_GET))
}

/// Controllers connected.
fn pads(h: &Host) -> usize {
    h.gfx.as_ref().map_or(0, |g| g.window.pad_count())
}

/// The scheme notice (notice.rs), on every screen.
fn header(h: &Host) -> Vec<crate::gfx::Ui> {
    notice::frame(h.ui.now(), pads(h))
}

/// Gameplay's own drawing: the interact prompt (the key next to the game's
/// action icon under its message window, lyt.rs `event_prompt`), the
/// controls picture (F1 / View) and the scheme notice.
fn gameplay_ui(h: &mut Host, s: &State) {
    lyt::keep_clear(None);
    if let Some(g) = h.gfx.as_mut() {
        g.pointer = None;
    }
    let mut ui = match lyt::event_icon() {
        Some(r) => {
            let c = (r[0] + r[2] + lyt::ICON_KEY_GAP + lyt::ICON_KEY / 2.0, r[1] + r[3] / 2.0);
            actions::prompt(s.scheme, "E", "A", c, lyt::ICON_KEY)
        }
        None => Vec::new(),
    };
    // Top left: the game's "?" with F1 / View under it (the controls
    // picture).
    let (c, r) = (HELP_AT, HELP_SIZE / 2.0);
    ui.push(crate::gfx::Ui::Icon([c.0 - r, c.1 - r, HELP_SIZE, HELP_SIZE], crate::textures::ICON_HELP, HELP_TINT));
    ui.extend(actions::prompt_pad(s.scheme, "F1", actions::Pad::View, (c.0, c.1 + r + HELP_KEY_GAP), HELP_KEY));
    ui.extend(controls::frame(h.ui.now(), s.scheme));
    ui.extend(header(h));
    if let Some(g) = h.gfx.as_mut() {
        g.ui = ui;
    }
}

/// Scripted keys / buttons / axes (`--key`) due at presented frame `frame`, as
/// window events (the run loop adds them to the real ones, so a scripted press
/// does exactly what a real one does, a movie skip included).
pub fn due_script(frame: u64) -> Vec<Input> {
    let mut ks = KEY_SCRIPT.lock().unwrap();
    let mut out = Vec::new();
    while let Some(&(f, e)) = ks.first() {
        if frame < f {
            break;
        }
        ks.remove(0);
        out.push(match e {
            Scripted::Key(k, down) => Input::Key(k, down, false),
            // Scripted: the controller in use (RE4_DEVICE in tests).
            Scripted::Pad(b, down) => Input::Pad(b, down, actions::device()),
            Scripted::Axis(a, v) => Input::Axis(a, v),
            Scripted::RightMouse(d) => Input::RightMouse(d),
            Scripted::MouseMove(x, y) => Input::MouseDelta(x, y),
            Scripted::Wheel(n) => Input::Wheel(n),
        });
    }
    out
}

/// Window events and scripted input: called by the run loop on every pass.
pub fn pump(h: &mut Host, c: &mut Cpu, events: Vec<Input>) {
    let mut guard = STATE.lock().unwrap();
    let s = guard.get_or_insert_with(State::default);
    let frame = h.gfx.as_ref().map_or(0, |g| g.frames);
    let now = h.ui.now();
    for e in events {
        match e {
            Input::Key(k, true, _) => {
                INPUT_LOG.lock().unwrap().keys += 1;
                log_input(|| format!("key {} down, frame {frame}", k.name()));
                s.keys.insert(k);
                notice::used(Scheme::Keyboard, now);
            }
            Input::Key(k, false, _) => {
                s.keys.remove(&k);
            }
            Input::Pad(b, true, d) => {
                INPUT_LOG.lock().unwrap().buttons += 1;
                log_input(|| format!("controller {b:?} down, frame {frame}"));
                s.pad.insert(b);
                s.pad_kind.insert(b, d);
                notice::used(Scheme::Controller, now);
            }
            Input::Pad(b, false, _) => {
                s.pad.remove(&b);
            }
            Input::Axis(a, v) => {
                // A stick past the dead zone, a trigger past half way.
                let trigger = matches!(a, Axis::TriggerLeft | Axis::TriggerRight);
                if v.unsigned_abs() as f32 > 32767.0 * if trigger { 0.5 } else { DEAD_ZONE } {
                    notice::used(Scheme::Controller, now);
                }
                axis(s, a, v)
            }
            Input::RightMouse(d) => {
                s.right_mouse = d;
                notice::used(Scheme::Keyboard, now);
            }
            Input::Hover(x, y) => {
                s.hover = touch::window_to_landscape(h, x, y);
                s.mouse_at = s.hover;
                s.pointer_on = true;
            }
            Input::MouseDelta(x, y) => {
                s.mouse_delta.0 += x;
                s.mouse_delta.1 += y;
            }
            Input::Wheel(n) => {
                notice::used(Scheme::Keyboard, now);
                s.wheel = (s.wheel + n).clamp(-6, 6);
            }
            Input::Mouse(p, x, y) => {
                notice::used(Scheme::Keyboard, now);
                if p == 0 {
                    let g = player::in_gameplay(frame);
                    log_input(|| format!("click at ({x:.0}, {y:.0}), {}, frame {frame}", if g { "gameplay (not passed on)" } else { "menu" }));
                }
                let at = touch::window_to_landscape(h, x, y);
                s.hover = at;
                s.mouse_at = at;
                s.pointer_on = true;
                // The hidden back and store buttons can't be clicked by accident.
                if p == 0 && !player::in_gameplay(frame) {
                    let on_back = |b: &lyt::Btn| (b.name == lyt::BACK || b.name == lyt::STORE) && b.enabled && at.is_some_and(|q| inside(b.rect, q));
                    s.mouse_blocked = lyt::buttons().iter().any(on_back);
                }
                if s.mouse_blocked {
                    if p == 3 {
                        s.mouse_blocked = false;
                    }
                    continue;
                }
                // Left click while aiming with the right button (or with the
                // knife out): fire / slash.
                if p == 0 && mouse_aiming(s) && player::in_gameplay(frame) {
                    s.mouse_fire = true;
                } else if s.mouse_fire {
                    if p == 3 {
                        s.mouse_fire = false;
                    }
                } else if player::in_gameplay(frame) {
                    // Captured (no cursor): a click doesn't touch the HUD.
                } else {
                    touch::mouse(h, c, p, x, y);
                }
            }
            Input::Focus(on) => {
                log_input(|| format!("window {} the keyboard focus, frame {frame}", if on { "got" } else { "lost" }));
                if !on {
                    // Nothing stays held while another window has the keys.
                    s.keys.clear();
                    s.right_mouse = false;
                    s.mouse_fire = false;
                    s.mouse_blocked = false;
                    s.pad.clear();
                    s.stick = (0.0, 0.0);
                    s.lt = 0.0;
                    s.rt = 0.0;
                    s.wheel = 0;
                    // A touch down now (a mouse button, a queued menu tap)
                    // would never be lifted: the game would ignore every
                    // other touch, so no button could be pressed any more.
                    s.taps.clear();
                    touch::lift_all(h, c);
                    if let Some(g) = h.gfx.as_mut() {
                        g.window.set_relative(false);
                    }
                }
            }
            Input::PadPlugged(false) => {
                notice::disconnected(pads(h), now);
                s.pad.clear();
                s.stick = (0.0, 0.0);
                s.lt = 0.0;
                s.rt = 0.0;
            }
            _ => {}
        }
        if c.halt != 0 {
            return;
        }
    }
    s.scheme = notice::scheme(pads(h));
    touch::pump_script(h, c);
    crate::font::poll(h);
    if c.halt != 0 || h.gfx.is_none() {
        return;
    }
    s.stale_keys.retain(|k| s.keys.contains(k));
    s.stale_pad.retain(|b| s.pad.contains(b));
    let in_game = player::in_gameplay(frame);
    if in_game != s.in_game {
        s.in_game = in_game;
        controls::hide();
        s.stale_keys = s.keys.clone();
        s.stale_pad = s.pad.clone();
        s.signature.clear();
        s.row_before_popup = None;
        // Out of gameplay the captured mouse comes back at the window's
        // centre (window.rs `set_relative`): so does the pointer.
        if !in_game {
            s.mouse_at = None;
        }
        if let Some(g) = h.gfx.as_mut() {
            g.focus = None;
        }
    }
    gameplay(h, c, s, frame);
    if c.halt != 0 {
        return;
    }
    if !in_game {
        menu(h, c, s, frame);
    } else {
        // The wheel steps a scope's zoom: away from the user in, towards
        // the user out (player.rs `zoom`).
        if s.wheel != 0 && player::scoped() {
            player::zoom(s.wheel);
            log_input(|| format!("gameplay: wheel zoom {}, frame {frame}", if s.wheel > 0 { "in" } else { "out" }));
        }
        s.wheel = 0;
        if !s.taps.is_empty() {
            play_taps(h, c, s, frame);
        }
        gameplay_ui(h, s);
    }
}
