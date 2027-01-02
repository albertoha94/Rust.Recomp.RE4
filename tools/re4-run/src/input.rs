//! Keyboard and controller input for RE4.
//!
//! The mouse is finger 0 on the game's touch screen (menus, the HUD).
//! Gameplay (only while the player's step runs, player.rs), with the buttons as
//! they are at first; the player changes them on "Customize controls"
//! (customize.rs). Which button does what is bindings.rs, here only the
//! actions' names are used (Start, Esc and the menus' own controls are fixed):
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
//! The aim is Hold (as above) or Toggle, for each of the two sets (`AimButton`,
//! `aim_buttons`): toggled, one press brings the gun up and the next one down.
//! Pressed on the other device, that one has the aim from there. The gun put
//! away by the game (a menu, a hit, an event) ends a toggled aim.
//!
//! Controller buttons go by their printed label (window.rs `Button`). On a
//! Switch controller (Switch 1 / 2 Pro) reload and menu swap: Y (left)
//! reloads, X (top) opens the menu (`pad_role`, by the controller the press
//! came from). B does nothing in gameplay unless the player gives it something
//! (it is Back in menus) except close the controls picture.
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
//! (not drawn, lyt.rs; else a dialog's `BtnNo`; on the main menu they ask
//! "Quit game?", quit.rs), F1 / View the "?" button (`BtnHelp`), Menu the screen's
//! `BtnOK`. A bar at the bottom left lists these for the screen (actions.rs).
//! The inventory's Map page has no box: directions move the map, triggers,
//! + / - and the wheel zoom (`map_input`, map.rs).
//! Pressing a Steam Deck's right trackpad is a click of the pointer, held as
//! long as the trackpad is (`pad_click`); A with the pointer on a slider holds
//! its knob. Not while the controller's pointer is hidden, and not in gameplay.
//! The options pages (options.rs, `page_input`): the box goes over rows, up and
//! down; left and right (held too) and the wheel change a slider, arrows or a
//! switch; a press on a slider's track takes its knob there; Back presses OK.
//! A right click goes back as Esc does, but never skips a cutscene or message
//! and never quits. The title's "Press any key" takes any key or button
//! (`title_key`) and taps the screen. Touchscreen taps press what they touch
//! in menus, without changing the prompts, and do nothing in gameplay. A new
//! The port's own windows over the main menu (`Over`: "Quit game?" and the
//! achievements list, opened by the port's round button) take all the input
//! while they are open; the menu under them gets none. A new
//! screen focuses its first list row, else OK / Start / Select, else its
//! first button. The box always shows; the mouse moves it to the button it
//! goes over. The scheme notice (notice.rs) is on every screen.
//! Keys held when gameplay starts or ends are ignored until released.
//!
//! When the window loses the focus in gameplay, or the last controller is
//! unplugged while in use, the game's own menu opens (`pause_ask`), which
//! pauses it. Not in scripted runs (`RE4_HIDDEN=1`, `--frames`), unless the
//! script asks for it (`Away`, RE4_UNPLUG_PAD).
//!
//! Scripted taps (`--tap`, `--hold`, touch.rs) and scripted keys
//! (`--key=F1-F2:NAME`, SDL key names, or `Pad:a` / `Axis:lefty=-1` /
//! `Axis:lefttrigger=1`, or `MouseRight` (`MouseMiddle`, `MouseSide1`, `MouseSide2`) held / `MouseMove:dx,dy` every
//! frame / `Wheel:n` notches at F1 (0.3: a part of one, as a trackpad's) / `Click:x,y` and `Touch:x,y` the left
//! button or a touchscreen finger down from F1 to F2 at a landscape point
//! (`x,y>x2,y2` drags it there) / `Away` the window without the focus from F1 to F2 /
//! `Trackpad:x,y>x2,y2` a finger on the right trackpad of RE4_PLUG_DECK's controller,
//! 0 to 1 from the top left (`LeftTrackpad:` on the left one), or on the right one behind RE4_PLUG_STEAM's pad,
//! whose stick follows it; `RightStick:x,y` that controller's real stick (-1 to 1, down), `SteamMenu` Steam's
//! menu open over the game, `Back:L4` (L5, R4, R5) its back button / `TrackpadPress` it is pressed / `SteamMouse:dx,dy` as `MouseMove`, but through
//! SDL / `SteamPoint:x,y>x2,y2` Steam's mouse at a landscape point, `SteamClick` its left button) are
//! replayed by presented frame.

use crate::achievements;
use crate::achievements_ui::{self, Screen};
use crate::actions::{self, Act, Scheme};
use crate::glyphs::{self, Glyph};
use crate::aim;
use crate::bindings::{self, Action, AimMode, Bind, Bindings, Dir, Group, Mouse, Set, Stick};
use crate::controls;
use crate::customize::{self, Got};
use crate::lyt;
use crate::map;
use crate::notice;
use crate::options;
use crate::player;
use crate::quit;
use crate::settings::{self, Key};
use crate::settings_ui;
use crate::touch;
use crate::trackpad;
use crate::wheel::Notches;
use crate::window::Input;
use crate::{Cpu, Host};
use crate::window::{Axis, Button};
use crate::window::Scancode as K;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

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
    /// Mouse buttons down.
    mouse: HashSet<Mouse>,
    /// Which button does what (bindings.rs), as of this pass.
    binds: Arc<Bindings>,
    /// The aim's button on the controller and on the keyboard and mouse
    /// (`Set`'s order).
    aims: [AimButton; 2],
    /// A right press in a menu, not yet looked at: back.
    right_back: bool,
    /// A key or button went down (`title_key`), not yet looked at: the
    /// title's "Press any key".
    any_press: bool,
    /// The title was told to go on and is still there.
    title_go: bool,
    /// The window doesn't have the focus.
    away: bool,
    /// The game's menu was asked for (to pause) and hasn't opened yet.
    pause_ask: bool,
    /// The mouse buttons that are firing (pressed while the mouse aims): the left
    /// one doesn't touch the screen then.
    mouse_fire: HashSet<Mouse>,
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
    /// Mouse moves this pass (the mouse's own counts while it is captured):
    /// they turn the aim while the mouse aims (aim.rs).
    mouse_delta: (f32, f32),
    /// The same for a finger on the Deck's right trackpad, in parts of it
    /// (trackpad.rs).
    swipe: (f32, f32),
    /// The Deck's left trackpad was tapped: that flick of the D-pad, once.
    pad_tap: Option<Button>,
    /// When the right stick last turned the aim (`STICK_TURN`).
    stick_turned: f64,
    /// The aim was let go: lower the gun as soon as the game takes it.
    lower: bool,
    /// The game was asked for it: until then the gun seen up may be on its way
    /// down.
    lowering: f64,
    /// That wish came from a toggled aim: it outlasts a menu.
    lower_waits: bool,
    /// Keys / buttons held when the mode (gameplay, menu) changed: ignored
    /// until released, so a press doesn't act twice.
    stale_keys: HashSet<K>,
    stale_pad: HashSet<Button>,
    /// The same for triggers, sticks pushed and mouse buttons. Only menus look
    /// at it: in play a held trigger goes on firing.
    stale_in: HashSet<Bind>,
    /// A trigger, stick or mouse button that used an item in the "Take ...?"
    /// window: nothing in play either, until it is let go.
    used: Option<Bind>,
    /// That window's wait before its Use key counts.
    use_wait: UseWait,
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
    /// The left and the right stick were tilted when "Press a button" ended: they
    /// don't move the box and the pointer until they are let go (when they were
    /// last seen far out).
    stick_spent: [Option<f64>; 2],
    /// Customize controls: a press was used up (when): `quiet_page`.
    quiet: Option<f64>,
    /// When the menu last ran (s): the right stick moves the pointer by time.
    menu_t: f64,
    /// Mouse wheel notches not yet played (positive: away from the user,
    /// the list scrolls up).
    wheel: Notches,
    /// What holds the controller's click at the pointer (`pad_click`).
    click: Option<ClickBy>,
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
    /// The difficulty screen and the options pages: presses waiting for the one being played.
    presses: Vec<lyt::Btn>,
    /// The device of the last input: the prompts are drawn for it.
    scheme: Scheme,
    /// The inventory's Map page.
    map: OnMap,
    /// The options page.
    page: OnPage,
    /// The right stick's zoom direction held while scoped (+1 in, -1 out)
    /// and when it steps again.
    zoom_dir: i32,
    zoom_next: f64,
    /// A window of the port's over the main menu: open, or fading out.
    over: Option<Over>,
    over_open: bool,
    over_fade: Fade,
    /// "Quit game?": the box is on Yes.
    quit_yes: bool,
    /// The achievements list: its box and scroll.
    list: achievements_ui::Place,
    /// Its scroll bar is held.
    bar: Option<achievements_ui::Hold>,
    /// The Recomp settings page.
    set: OnSettings,
    /// "Customize controls" over it: the page, still there while it fades out;
    /// its fade over the settings, and that of its question.
    custom: Option<customize::Page>,
    custom_on: bool,
    custom_fade: Fade,
    ask_fade: Fade,
    /// The window was full screen at the last pass.
    full: Option<bool>,
    /// The frame of the last `move_sound` (+1).
    move_sound: u64,
    /// What the box was on (`part`), and since when the screen is between two
    /// (`settling`).
    box_on: Option<String>,
    settle_since: Option<f64>,
    /// The port's round button on the main menu can be pressed now.
    button_on: bool,
    /// A press (mouse or touchscreen) on one of these, and one that ended and
    /// hasn't been looked at.
    press: Option<Press>,
    released: Option<Press>,
    /// The game's sounds to play for them: (frame, sound).
    sounds: Vec<(u64, u32)>,
    /// The scope's "Zoom" on the actions bar.
    zoom_bar: Fade,
    /// The achievement notice, and whether a mission is going on (the menus
    /// then are the pause menu's).
    note: achievements_ui::Notice,
    in_mission: bool,
    /// The kind of controller each held button was pressed on (gameplay's
    /// reload / menu buttons depend on it: `pad_role`).
    pad_kind: std::collections::HashMap<Button, actions::Device>,
}

/// The aim's button of one set.
#[derive(Clone, Copy, Default)]
struct AimButton {
    /// It was down at the last pass (a toggled trigger until it is nearly let
    /// go).
    down: bool,
    /// Its press doesn't count any more until it is let go: the other device
    /// took the aim over, or it was used for something else.
    spent: bool,
    /// Toggle: the aim is on, since when, and the gun was seen up since.
    on: bool,
    since: f64,
    seen: bool,
}

/// The Map page's own input (map.rs). Keys and buttons held since before it
/// came are `stale_keys` / `stale_pad`; the sticks and triggers are here.
#[derive(Default)]
struct OnMap {
    /// The page is on screen, without its help.
    on: bool,
    stick_stale: bool,
    lt_stale: bool,
    rt_stale: bool,
    /// The right stick or the trackpad has moved the pointer here: A clicks with it.
    points: bool,
    /// A went down with the controller's pointer on "+" (1) or "-" (-1).
    a_on: i32,
    /// A drags the map or the slider's knob with the pointer.
    a_drags: bool,
    /// When "+" or "-" went down.
    since: Option<f64>,
}

/// The options page's own input (options.rs).
#[derive(Default)]
struct OnPage {
    /// The page the box was last on.
    which: Option<options::Which>,
    /// Up or down has been held since before it came: nothing until let go.
    stale: bool,
    /// Left or right held.
    hold: options::Hold,
    /// The slider a mouse button or a finger went down on: it keeps the box, and
    /// the release.
    drag: Option<String>,
    /// The pointer put the box where it is (not a direction).
    by_pointer: bool,
}

/// The Recomp settings page's own input (settings_ui.rs).
#[derive(Default)]
struct OnSettings {
    /// The row with the box (None: not one can be changed).
    sel: Option<usize>,
    /// What Auto sharpness gives on this screen.
    auto: i32,
    /// Up or down has been held since before it came: nothing until let go.
    stale: bool,
    /// Left or right held.
    hold: options::Hold,
    /// The pointer put the box where it is (not a direction).
    by_pointer: bool,
    /// When the volume last sounded.
    sounded: f64,
    /// Its entry in the Options menu looks pressed until then.
    entry_down: f64,
}

/// The controller's click at the pointer is held by the Steam Deck's right
/// trackpad, or by A on a slider.
#[derive(Clone, Copy, PartialEq, Debug)]
enum ClickBy {
    Trackpad,
    A,
}

/// The port's windows: over the main menu, and the settings over both Options
/// menus.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Over {
    Quit,
    Achievements,
    Settings,
}

/// A press that is the port's own (its round button, its windows).
#[derive(Clone, Copy)]
struct Press {
    touch: bool,
    from: (f32, f32),
    at: (f32, f32),
    /// The list's first row when it began (a finger drags the list).
    top: usize,
    /// It began on the list's scroll bar.
    on_bar: bool,
}

/// Something that fades in and out: its opacity, and when it last changed.
#[derive(Clone, Copy, Default)]
struct Fade {
    a: f32,
    t: f64,
}

impl Fade {
    /// On to 1 or 0, in OVER_FADE seconds all the way.
    fn go(&mut self, now: f64, on: bool) -> f32 {
        let step = (now - self.t).clamp(0.0, 0.1) as f32 / OVER_FADE;
        self.t = now;
        self.a = if on { (self.a + step).min(1.0) } else { (self.a - step).max(0.0) };
        self.a
    }
}

const OVER_FADE: f32 = 0.2;

/// The game's own sounds (`Bio4_Sound::PlaySE(id)`): what all its buttons do,
/// "back" too, when pressed and when let go (`LYT_EventSound::OnButtonSound`),
/// a list moving (`OnTableViewSound`), an item or money taken
/// (`GM_CtrlMain_Event::_Frame_ItemGet`).
const SOUND_PRESS: u32 = 0x2d;
const SOUND_RELEASE: u32 = 0x2b;
pub const SOUND_MOVE: u32 = 0x30;
const SOUND_TAKEN: u32 = 0;
/// `Bio4_Sound::GetInstance()` and `PlaySE(unsigned char)`: its volume and
/// mute apply; a sound that isn't loaded is silent.
const SOUND_INSTANCE: u32 = 0xa11c;
const PLAY_SE: u32 = 0x21018;

fn press_sound(s: &mut State, frame: u64) {
    s.sounds.push((frame, SOUND_PRESS));
    s.sounds.push((frame + 3, SOUND_RELEASE));
}

/// A list moved: at most one sound a game step.
fn move_sound(s: &mut State, frame: u64) {
    if s.move_sound != frame + 1 {
        s.move_sound = frame + 1;
        s.sounds.push((frame, SOUND_MOVE));
    }
}

/// Plays the sounds that are due.
fn play_sounds(h: &mut Host, c: &mut Cpu, s: &mut State, frame: u64) {
    let due: Vec<u32> = s.sounds.iter().filter(|e| e.0 <= frame).map(|e| e.1).collect();
    s.sounds.retain(|e| e.0 > frame);
    for id in due {
        if c.halt != 0 || h.gfx.is_none() {
            return;
        }
        play_sound(c, id);
    }
}

pub fn play_sound(c: &mut Cpu, id: u32) {
    let player = crate::guest_call(c, SOUND_INSTANCE, &[]);
    crate::guest_call(c, PLAY_SE, &[player, id]);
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
/// Gaming Mode, when the trackpad's finger can't be read: the right stick Steam
/// makes of it turns the aim at most this fast (degrees a second, at Normal).
const STICK_TURN: f32 = 120.0;
const ZOOM_REPEAT: f64 = 0.35;
/// A trigger that toggles the aim counts again once it is under this (a finger
/// resting half way doesn't switch it on and off).
const TOGGLE_RELEASE: f32 = 0.25;
/// Toggled on, the gun has this long to come up (s).
const TOGGLE_RAISE: f64 = 0.5;
/// The gun is on its way down this soon after it was asked for (s).
const POST_TAKES: f64 = 0.3;

/// Mouse wheel: each notch flicks the list this many rows' worth (it then
/// glides further on its own), over this many frames.
const WHEEL_ROWS: f32 = 0.6;
const WHEEL_FLICK_FRAMES: u64 = 3;

/// The inventory item menu's commands: the action on the bar, its buttons
/// (bindings.rs), the game's button.
/// Equip and Discard have none: the menu's own buttons only (the user,
/// 2026-12-20).
const ITEM_ACTS: [(Act, Action, &str); 2] = [(Act::Use, Action::Use, "BtnUse"), (Act::Combine, Action::Combine, "BtnComb")];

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
/// The words under those, the same way.
const TAKE_WORD: f32 = 13.0;
const TAKE_WORD_GAP: f32 = 16.7;
/// The difficulty screen's keys beside its arrows: height, and the space
/// from the arrow's edge to the key's centre.
const ARROW_KEY: f32 = 19.5;
const ARROW_KEY_GAP: f32 = 19.5;

/// The Map page: the stick's full speed is a little before its end, a trigger
/// counts from here, and "+" / "-" held go on after this long (s).
const MAP_FULL_TILT: f32 = 0.95;
const MAP_TRIGGER: f32 = 0.1;
const MAP_HOLD: f64 = 0.35;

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
/// A direction past a list's edge scrolls one row: where the finger is, in
/// rows, on each frame of the drag. It slows down to a stop: the game lets a
/// list glide on at the speed of the finger's last move, however long it then
/// rests (an even drag glided a second row).
const SCROLL_DRAG: [f32; 4] = [0.55, 0.9, 0.98, 1.0];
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
    MouseButton(Mouse, bool),
    MouseMove(f32, f32),
    /// A finger on a trackpad of the virtual Deck (None: lifted).
    Trackpad(i32, Option<(f32, f32)>),
    /// Behind Steam's pad: the real right stick; Steam's menu opens, closes.
    RightStick(f32, f32),
    SteamMenu(bool),
    /// A back button (`steam_finger::BACKS`) of that controller.
    BackButton(usize, bool),
    TrackpadPress(bool),
    /// The mouse Steam makes of it: by so much, to a landscape point, its button.
    SteamMouse(f32, f32),
    SteamPoint(f32, f32),
    SteamClick(bool),
    Wheel(f32),
    /// The left mouse button (false) or a touchscreen finger (true), phase 0
    /// down / 1 move / 3 up, at a landscape point.
    Press(bool, u32, f32, f32),
    /// The window loses (true) or gets back (false) the focus.
    Away(bool),
}

/// Leaving the window or losing the controller may pause the game (main.rs:
/// off in scripted runs).
static MAY_PAUSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Scripted runs don't pause when the window has no focus, except the ones
/// that script it. After `parse_keys`.
pub fn scripted_run() {
    let asked = crate::window::unplug_frame().is_some() || KEY_SCRIPT.lock().unwrap().iter().any(|e| matches!(e.1, Scripted::Away(_)));
    MAY_PAUSE.store(asked, std::sync::atomic::Ordering::Relaxed);
}

fn may_pause() -> bool {
    MAY_PAUSE.load(std::sync::atomic::Ordering::Relaxed)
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
        // (The left one: `Click`.)
        let button = match bindings::Bind::from_name(Set::Keyboard, name) {
            Some(Bind::Mouse(b)) if b != Mouse::Left => Some(b),
            _ => None,
        };
        if let Some(b) = button {
            v.push((f1, Scripted::MouseButton(b, true)));
            v.push((f2, Scripted::MouseButton(b, false)));
        } else if let Some(n) = name.strip_prefix("Wheel:").and_then(|n| n.parse::<f32>().ok()) {
            v.push((f1, Scripted::Wheel(n)));
        } else if let Some(d) = name.strip_prefix("MouseMove:") {
            // Moves the mouse by dx, dy window units on every frame.
            match d.split_once(',').map(|(x, y)| (x.parse::<f32>(), y.parse::<f32>())) {
                Some((Ok(x), Ok(y))) => v.extend((f1..f2).map(|f| (f, Scripted::MouseMove(x, y)))),
                _ => println!("--key: bad mouse move {d:?}"),
            }
        } else if let Some(d) = name.strip_prefix("SteamMouse:") {
            match d.split_once(',').map(|(x, y)| (x.parse::<f32>(), y.parse::<f32>())) {
                Some((Ok(x), Ok(y))) => v.extend((f1..f2).map(|f| (f, Scripted::SteamMouse(x, y)))),
                _ => println!("--key: bad mouse move {d:?}"),
            }
        } else if name == "TrackpadPress" {
            v.push((f1, Scripted::TrackpadPress(true)));
            v.push((f2, Scripted::TrackpadPress(false)));
        } else if name == "SteamClick" {
            v.push((f1, Scripted::SteamClick(true)));
            v.push((f2, Scripted::SteamClick(false)));
        } else if let Some(d) = name.strip_prefix("SteamPoint:") {
            let point = |p: &str| p.split_once(',').and_then(|(x, y)| Some((x.parse::<f32>().ok()?, y.parse::<f32>().ok()?)));
            let (from, to) = d.split_once('>').unwrap_or((d, d));
            match (point(from), point(to)) {
                (Some(a), Some(b)) => v.extend((f1..=f2).map(|f| {
                    let t = (f - f1) as f32 / (f2 - f1) as f32;
                    (f, Scripted::SteamPoint(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t))
                })),
                _ => println!("--key: bad point {d:?}"),
            }
        } else if name == "SteamMenu" {
            v.push((f1, Scripted::SteamMenu(true)));
            v.push((f2, Scripted::SteamMenu(false)));
        } else if let Some(d) = name.strip_prefix("Back:") {
            match ["R4", "L4", "R5", "L5"].iter().position(|b| *b == d) {
                Some(n) => v.extend([(f1, Scripted::BackButton(n, true)), (f2, Scripted::BackButton(n, false))]),
                None => println!("--key: unknown back button {d:?}"),
            }
        } else if let Some(d) = name.strip_prefix("RightStick:") {
            match d.split_once(',').map(|(x, y)| (x.parse::<f32>(), y.parse::<f32>())) {
                Some((Ok(x), Ok(y))) => v.extend([(f1, Scripted::RightStick(x, y)), (f2, Scripted::RightStick(0.0, 0.0))]),
                _ => println!("--key: bad stick {d:?}"),
            }
        } else if let Some((pad, d)) = name.strip_prefix("Trackpad:").map(|d| (trackpad::RIGHT, d)).or_else(|| name.strip_prefix("LeftTrackpad:").map(|d| (trackpad::LEFT, d))) {
            let point = |p: &str| p.split_once(',').and_then(|(x, y)| Some((x.parse::<f32>().ok()?, y.parse::<f32>().ok()?)));
            let (from, to) = d.split_once('>').unwrap_or((d, d));
            match (point(from), point(to)) {
                (Some(a), Some(b)) => {
                    v.extend((f1..f2).map(|f| {
                        let t = (f - f1) as f32 / (f2 - f1 - 1).max(1) as f32;
                        (f, Scripted::Trackpad(pad, Some((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t))))
                    }));
                    v.push((f2, Scripted::Trackpad(pad, None)));
                }
                _ => println!("--key: bad trackpad move {d:?}"),
            }
        } else if name == "Away" {
            v.push((f1, Scripted::Away(true)));
            v.push((f2, Scripted::Away(false)));
        } else if let Some((touch, at)) = name.strip_prefix("Click:").map(|p| (false, p)).or_else(|| name.strip_prefix("Touch:").map(|p| (true, p))) {
            let point = |p: &str| p.split_once(',').and_then(|(x, y)| Some((x.parse::<f32>().ok()?, y.parse::<f32>().ok()?)));
            let (from, to) = at.split_once('>').unwrap_or((at, at));
            match (point(from), point(to)) {
                (Some((x, y)), Some((x2, y2))) => {
                    v.push((f1, Scripted::Press(touch, 0, x, y)));
                    if from != to {
                        v.extend((f1 + 1..f2).map(|f| {
                            let t = (f - f1) as f32 / (f2 - f1) as f32;
                            (f, Scripted::Press(touch, 1, x + (x2 - x) * t, y + (y2 - y) * t))
                        }));
                    }
                    v.push((f2, Scripted::Press(touch, 3, x2, y2)));
                }
                _ => println!("--key: bad point {at:?}"),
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
            match bindings::key_named(name) {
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

/// Keys the title's "Press any key" doesn't take: the modifiers and the
/// system's own (screenshots, sound, media, power). A key pressed with Alt or
/// the Windows / Cmd key down is the system's too (Alt+Tab, Cmd+Shift+3).
fn title_key(k: K, held: &HashSet<K>) -> bool {
    if [K::LAlt, K::RAlt, K::LGui, K::RGui].iter().any(|m| held.contains(m)) {
        return false;
    }
    !matches!(
        k,
        K::LShift | K::RShift | K::LCtrl | K::RCtrl | K::LAlt | K::RAlt | K::LGui | K::RGui | K::Mode
            | K::PrintScreen | K::SysReq | K::Power | K::Sleep | K::Wake
            | K::Mute | K::VolumeUp | K::VolumeDown
            | K::MediaPlay | K::MediaPause | K::MediaRecord | K::MediaFastForward | K::MediaRewind | K::MediaNextTrack
            | K::MediaPreviousTrack | K::MediaStop | K::MediaEject | K::MediaPlayPause | K::MediaSelect
    )
}

/// Controller buttons the title takes: all but the system's (Guide; `Misc1`
/// is Share / Capture / the microphone, and on a Steam Deck a thumb resting on
/// a stick).
fn title_button(b: Button) -> bool {
    !matches!(b, Button::Guide | Button::Misc1)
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

/// The stick that moves Leon in play. (Swapped, the right one of Steam's pad
/// while the trackpad's finger moves it: that aims, it doesn't walk.)
fn move_stick(s: &State) -> (f32, f32) {
    match s.binds.controller.stick() {
        Stick::Left => s.stick,
        Stick::Right if trackpad::on_stick() => (0.0, 0.0),
        Stick::Right => s.rstick,
    }
}

/// The other stick is pushed that way. Between two ways that both do something
/// the larger one counts. Not when it is the trackpad's finger that moves it
/// (or may be: only the scope's zoom takes the chance).
fn other_stick(s: &State, d: Dir) -> bool {
    let left = s.binds.controller.stick() == Stick::Left;
    if left && (trackpad::on_stick() || trackpad::stick_aims() && !player::scoped()) {
        return false;
    }
    let (x, y) = if left { s.rstick } else { s.stick };
    let sides = if x < 0.0 { Dir::Left } else { Dir::Right };
    let ends = if y < 0.0 { Dir::Up } else { Dir::Down };
    let (tilt, aside, across) = match d {
        Dir::Up => (-y, x, sides),
        Dir::Down => (y, x, sides),
        Dir::Left => (-x, y, ends),
        Dir::Right => (x, y, ends),
    };
    let t = &s.binds.controller;
    let used = || bindings::ACTIONS.into_iter().any(|a| t.has(a, Bind::OtherStick(across)));
    tilt > ZOOM_TILT && (aside.abs() <= tilt || !used())
}

/// The walking / aiming direction: keys first, else the controller stick.
fn direction(s: &State, aiming: bool) -> (f32, f32) {
    // With Shift down W A S D are the flicks (dodges), not moves.
    let sh = dodge_hold(s);
    let on = |a: Action| {
        let [main, second] = s.binds.keyboard.places(a);
        !sh && main.is_some_and(|b| held(s, b, Group::Play)) || second.is_some_and(|b| held(s, b, Group::Play))
    };
    let x = on(Action::MoveRight) as i32 - on(Action::MoveLeft) as i32;
    let y = on(Action::MoveBack) as i32 - on(Action::MoveForward) as i32;
    if x != 0 || y != 0 {
        // Keys: right on the axes at full radius (strong), diagonals too.
        let l = ((x * x + y * y) as f32).sqrt();
        let k = if aiming { 1.0 } else { 1.0 / l };
        return (x as f32 * k, y as f32 * k);
    }
    stick_shape(move_stick(s), aiming)
}

/// The mouse aims: the keyboard's or mouse's aim is on, or the knife is out.
fn mouse_aiming(s: &State) -> bool {
    aim_on(s, Set::Keyboard) || s.knife_up
}

/// The gun's aim is on by the controller.
fn trigger_aim(s: &State) -> bool {
    aim_on(s, Set::Controller)
}

/// The key that makes the main move keys dodge is down (Shift, either one).
fn dodge_hold(s: &State) -> bool {
    s.binds.keyboard.places(Action::DodgeHold).into_iter().flatten().any(|b| held(s, b, Group::Play))
}

/// A set's aim is on: its button is held, or it was switched on.
fn aim_on(s: &State, set: Set) -> bool {
    let a = &s.aims[set as usize];
    match s.binds.of(set).aim_mode() {
        AimMode::Hold => aim_down(s, set) && !a.spent,
        AimMode::Toggle => a.on,
    }
}

/// A set's aim button is down.
fn aim_down(s: &State, set: Set) -> bool {
    let t = s.binds.of(set);
    let half = if t.aim_mode() == AimMode::Toggle && s.aims[set as usize].down { TOGGLE_RELEASE } else { 0.5 };
    t.places(Action::Aim).into_iter().flatten().any(|b| match b {
        Bind::LeftTrigger => s.lt > half,
        Bind::RightTrigger => s.rt > half,
        b => held(s, b, Group::Play),
    })
}

/// The aim's buttons, once a pass: which device has the aim, and Toggle's on
/// and off. True: it was switched on now. `tap`: the Deck's left trackpad was
/// tapped, a press of the D-pad that is over at once.
fn aim_buttons(s: &mut State, tap: Option<Button>, active: bool, aiming: bool, now: f64) -> bool {
    let mut new = false;
    for set in bindings::SETS {
        let (i, o) = (set as usize, 1 - set as usize);
        let down = aim_down(s, set);
        let tapped = tap.is_some_and(|b| set == Set::Controller && s.binds.of(set).has(Action::Aim, Bind::Button(b)));
        let press = down && !s.aims[i].down || tapped && !down && s.binds.of(set).aim_mode() == AimMode::Toggle;
        s.aims[i].down = down;
        s.aims[i].spent &= down;
        // (A press in a menu is used up there.)
        if !press || !active {
            continue;
        }
        match s.binds.of(set).aim_mode() {
            // It takes the aim over: from here letting go lowers the gun.
            AimMode::Hold => s.aims[o].on = false,
            AimMode::Toggle if s.aims[i].on => toggle_off(s, set),
            AimMode::Toggle if aiming || player::has_weapon() => {
                s.aims[i] = AimButton { down, on: true, since: now, seen: aiming && now >= s.lowering, ..Default::default() };
                s.aims[o].on = false;
                s.aims[o].spent = s.aims[o].down;
                new = true;
            }
            AimMode::Toggle => {}
        }
    }
    new
}

/// A toggled aim is on and Leon has no gun in hand: the game put it away (a
/// hit, an event, a menu), or it lowers it now, and it doesn't come up again by
/// itself. Just switched on it may only be late (the gun was still on its way
/// down, by our own asking): true, ask again.
fn toggle_check(s: &mut State, aiming: bool, now: f64) -> bool {
    let mut again = false;
    for a in s.aims.iter_mut().filter(|a| a.on) {
        a.seen |= aiming && now >= s.lowering;
        if player::lowering() && !a.seen {
            a.since = now;
        } else if player::lowering() || player::idle() {
            if a.seen || now - a.since > TOGGLE_RAISE || !player::has_weapon() {
                a.on = false;
                s.aim_held = false;
                log_input(|| format!("gameplay: toggled aim off ({})", if a.seen { "the game put the gun away" } else { "the gun didn't come up" }));
            } else {
                again = true;
            }
        }
    }
    again
}

/// A toggled aim goes off, and the gun down as soon as the game takes it, also
/// after a menu.
fn toggle_off(s: &mut State, set: Set) {
    if std::mem::take(&mut s.aims[set as usize].on) && std::mem::take(&mut s.aim_held) {
        s.lower = true;
        s.lower_waits = true;
    }
}

/// `b` is down, held since before a screen change or not.
fn held(s: &State, b: Bind, group: Group) -> bool {
    match b {
        Bind::Button(b) => s.pad.iter().any(|&p| pad_role(s, p, group) == b),
        Bind::LeftTrigger => s.lt > 0.5,
        Bind::RightTrigger => s.rt > 0.5,
        Bind::OtherStick(d) => other_stick(s, d),
        Bind::Key(k) => s.keys.contains(&k),
        Bind::Mouse(m) => s.mouse.contains(&m),
        Bind::WheelUp | Bind::WheelDown => false,
    }
}

/// `b` is down, and wasn't held when the screen changed.
fn fresh(s: &State, b: Bind, group: Group) -> bool {
    match b {
        // (Behind Steam's pad R3 is the trackpad's click in menus.)
        Bind::Button(Button::RightStick) if group == Group::Menus && trackpad::steams_pad() => false,
        Bind::Button(b) => s.pad.iter().any(|&p| !s.stale_pad.contains(&p) && pad_role(s, p, group) == b),
        Bind::Key(k) => s.keys.contains(&k) && !s.stale_keys.contains(&k),
        b => held(s, b, group) && !s.stale_in.contains(&b),
    }
}

/// An action's buttons, of both sets.
fn places(s: &State, a: Action) -> impl Iterator<Item = Bind> {
    let (pad, keys) = (s.binds.controller.working(a), s.binds.keyboard.working(a));
    pad.into_iter().chain(keys).flatten()
}

/// One of an action's buttons is down (not held since the screen changed; in
/// play a trigger, a stick or a mouse button counts anyway).
fn act_down(s: &State, a: Action) -> bool {
    places(s, a).any(|b| place_down(s, b, a.group()))
}

fn place_down(s: &State, b: Bind, group: Group) -> bool {
    match b {
        Bind::Button(_) | Bind::Key(_) => fresh(s, b, group),
        _ if group == Group::Menus => fresh(s, b, group),
        _ => held(s, b, group) && s.used != Some(b),
    }
}

/// What the wheel turned this pass, as presses.
fn notch(s: &State) -> Option<Bind> {
    match s.wheel.n {
        0 => None,
        n => Some(if n > 0 { Bind::WheelUp } else { Bind::WheelDown }),
    }
}

/// What is held now does nothing in what comes next, until it is let go.
fn spend_held(s: &mut State) {
    s.stale_keys = s.keys.clone();
    s.stale_pad = s.pad.clone();
    let sticks = [Dir::Up, Dir::Down, Dir::Left, Dir::Right].map(Bind::OtherStick);
    let mouse: Vec<Bind> = s.mouse.iter().map(|&m| Bind::Mouse(m)).collect();
    let others = [Bind::LeftTrigger, Bind::RightTrigger].into_iter().chain(sticks).filter(|&b| held(s, b, Group::Play));
    s.stale_in = others.chain(mouse).collect();
}

/// What was let go counts again.
fn note_let_go(s: &mut State, now: f64) {
    s.stale_keys.retain(|k| s.keys.contains(k));
    s.stale_pad.retain(|b| s.pad.contains(b));
    for (i, at) in [s.stick, s.rstick].into_iter().enumerate() {
        stick_let_go(&mut s.stick_spent[i], at, now);
    }
    s.used = s.used.filter(|&b| held(s, b, Group::Play));
    let stale = std::mem::take(&mut s.stale_in);
    s.stale_in = stale.into_iter().filter(|&b| held(s, b, Group::Play)).collect();
}

/// The "Take ...?" window's Use key counts only after the window has stood
/// still, with the key up, this long (s): the right trigger is Fire too, and
/// somebody still shooting when the window opens uses nothing.
const USE_WAIT: f64 = 0.3;
/// One pass counts as at most this much of it (a picture that hung).
const USE_WAIT_PASS: f64 = 0.1;

#[derive(Default)]
struct UseWait {
    /// Where the window's button is.
    at: Option<[f32; 4]>,
    seen: f64,
    still: f64,
}

impl UseWait {
    /// A pass with the button at `at` (None: it isn't there). True: the key
    /// went down and counts.
    fn pass(&mut self, now: f64, at: Option<[f32; 4]>, down: bool) -> bool {
        let passed = (now - std::mem::replace(&mut self.seen, now)).clamp(0.0, USE_WAIT_PASS);
        if at.is_none() || at != std::mem::replace(&mut self.at, at) {
            self.still = 0.0;
            return false;
        }
        self.still += passed;
        let quiet = self.still >= USE_WAIT;
        if down {
            self.still = 0.0;
        }
        down && quiet
    }
}

/// The key or button held that uses the item in the "Take ...?" window, as the
/// controller sends it.
fn use_held(s: &State) -> Option<Bind> {
    let pad = s.pad.iter().copied().find(|&p| {
        let switch = s.pad_kind.get(&p) == Some(&actions::Device::Switch);
        s.binds.controller.uses_now(switch).contains(&Bind::Button(pad_role(s, p, Group::Menus)))
    });
    let rest = || bindings::SETS.into_iter().flat_map(|set| s.binds.of(set).uses_now(false));
    pad.map(Bind::Button).or_else(|| rest().find(|&b| !matches!(b, Bind::Button(_)) && held(s, b, Group::Menus)))
}

/// What used an item does nothing else until it is let go, in play too (there
/// a held trigger goes on firing, or aims).
fn spend_use(s: &mut State, b: Bind) {
    match b {
        Bind::Button(b) => drop(s.stale_pad.insert(b)),
        Bind::Key(k) => drop(s.stale_keys.insert(k)),
        b => s.used = Some(b),
    }
    for set in bindings::SETS {
        let b = match b {
            Bind::Button(b) => Bind::Button(pad_role(s, b, Group::Play)),
            b => b,
        };
        if s.binds.of(set).has(Action::Aim, b) {
            let own = &mut s.aims[set as usize];
            (own.down, own.spent) = (true, true);
        }
    }
}

/// What a held button is in this group: in play X and Y go by their place, on
/// the controller the press came from (`bindings::printed`; the user's choice,
/// 2026-12-10, after playing on a Switch Pro: Y, left, reloads; X, top, opens
/// the menu).
fn pad_role(s: &State, b: Button, group: Group) -> Button {
    bindings::printed(b, group, s.pad_kind.get(&b) == Some(&actions::Device::Switch))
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
    // Mouse aim: the mouse's moves wait for the next player step, which turns
    // the aim by them (aim.rs). Not aiming, they are forgotten.
    // The Deck's right trackpad the same, while L2 is held or the knife is out.
    let (dx, dy) = std::mem::take(&mut s.mouse_delta);
    let swipe = std::mem::take(&mut s.swipe);
    // Esc / Backspace / B close the controls picture, and do only that: the
    // keys are spent until released, so Esc doesn't also open the menu, nor B
    // do what the player gave it. B by its printed label, as Back in menus.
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
        for set in bindings::SETS {
            let own = &mut s.aims[set as usize];
            let by = |b| s.binds.of(set).has(Action::Aim, b);
            if !own.down && [Bind::Key(K::Backspace), Bind::Button(Button::B)].into_iter().any(by) {
                (own.down, own.spent) = (true, true);
            }
        }
        log_input(|| format!("gameplay: controls picture closed (back), frame {frame}"));
    }
    let tap = s.pad_tap.take();
    let toggled = aim_buttons(s, tap, active, aiming, now);
    let raise_again = active && toggle_check(s, aiming, now);
    let mouse = mouse_aiming(s) || trigger_aim(s) && trackpad::steams_pad();
    let finger = trigger_aim(s) || s.knife_up;
    if !active || !(mouse || finger) {
        aim::clear();
    }
    if active && mouse {
        aim::add(dx, dy);
    }
    if active && finger {
        aim::swipe(swipe);
        // Gaming Mode without the finger: the stick Steam makes of it turns
        // the aim, the further off the centre the faster. Not in the scope: the
        // stick zooms it, and which of the two it is can't be told.
        // (With the sticks swapped that stick turns it as the moving one.)
        if trackpad::stick_aims() && !player::scoped() && s.binds.controller.stick() == Stick::Left {
            let (x, y) = dead_zone(s.rstick);
            let k = (x.hypot(y) - DEAD_ZONE).max(0.0) / (1.0 - DEAD_ZONE) * STICK_TURN * (now - s.stick_turned).clamp(0.0, 0.1) as f32;
            if k > 0.0 {
                aim::turn((x * k, y * k));
            }
        }
    }
    s.stick_turned = now;
    // In gameplay the mouse is always captured (hidden, kept in the
    // window), but only while the window has the focus; it aims only while
    // aiming.
    if let Some(g) = h.gfx.as_mut() {
        g.window.set_relative(active && !s.away && g.window.focused());
        if active {
            g.window.set_cursor(s.away);
        }
    }
    // The window was left, or the controller unplugged: the game's menu is
    // asked for at each step until it is open (the game refuses it at
    // moments) or gameplay ends some other way.
    if s.pause_ask && !active {
        s.pause_ask = false;
        log_input(|| format!("gameplay: paused (or over), frame {frame}"));
    }
    player::ask_menu(s.pause_ask);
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
    let aim = aim_on(s, Set::Keyboard) || trigger_aim(s);
    let scoped = player::scoped();
    // What was only tapped: the wheel, and the Deck's left trackpad
    // (trackpad.rs `Tap`), which is the D-pad.
    if tap.is_some() && active {
        notice::used(Scheme::Controller, now);
    }
    let tapped = [tap.map(Bind::Button), notch(s)];
    let tapped = |s: &State, a: Action| active && tapped.into_iter().flatten().any(|b| places(s, a).any(|p| p == b));
    // Nothing equipped (out of grenades): no aim, as the HUD's gun button
    // is off then.
    if (pressed(s, "aim", aim) || toggled) && active && (aiming || player::has_weapon()) {
        if !aiming {
            bits |= player::GUN;
        }
        s.aim_held = true;
        s.lower = false;
    } else if raise_again {
        bits |= player::GUN;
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
        // (A menu puts the gun away by itself; a toggled aim's wish waits for
        // play to go on all the same.)
        if !active && !s.lower_waits || player::idle() {
            s.lower = false;
        } else if player::ready_to_lower() {
            bits |= player::POST;
            s.knife_up = false;
            // This lowering is no sign of the game's.
            s.lowering = now + POST_TAKES;
            s.aims.iter_mut().for_each(|a| a.seen = false);
        }
    }
    s.lower_waits &= s.lower;
    // With the knife out (and no gun aim held) the fire controls slash.
    let knife_out = s.knife_up && !aim;
    // (A mouse button only from its press while the mouse aims, `pump`.)
    let fire = !s.mouse_fire.is_empty() || places(s, Action::Fire).any(|b| !matches!(b, Bind::Mouse(_)) && place_down(s, b, Group::Play));
    let fire_press = pressed(s, "fire", fire) || tapped(s, Action::Fire);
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
    // (With a toggled aim it ends that first: the fire controls slash again.)
    let knife = act_down(s, Action::Knife);
    if (pressed(s, "knife", knife) || tapped(s, Action::Knife)) && active {
        if s.aims.iter().any(|a| a.on) {
            s.aims.iter_mut().for_each(|a| a.on = false);
            s.aim_held = false;
        }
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
    // (A button that zooms too only zooms while a scope is looked through.)
    let flicks = [
        ("flick_f", Action::StepForward, Action::MoveForward, player::FLICK_FORWARD),
        ("flick_b", Action::TurnAround, Action::MoveBack, player::FLICK_BACK),
        ("flick_l", Action::DodgeLeft, Action::MoveLeft, player::FLICK_LEFT),
        ("flick_r", Action::DodgeRight, Action::MoveRight, player::FLICK_RIGHT),
    ];
    let zooms = |s: &State, b: Bind| scoped && [Action::ZoomIn, Action::ZoomOut].into_iter().any(|z| places(s, z).any(|p| p == b));
    for (name, act, key, bit) in flicks {
        let with_key = s.binds.keyboard.places(key)[0].is_some_and(|b| dodge_hold(s) && place_down(s, b, Group::Play));
        let free = with_key || places(s, act).any(|b| place_down(s, b, Group::Play) && !zooms(s, b));
        let d = with_key || act_down(s, act);
        let tap = tapped(s, act) && ![tap.map(Bind::Button), notch(s)].into_iter().flatten().any(|b| zooms(s, b));
        if pressed(s, name, d) && free || tap {
            bits |= bit;
        }
    }
    let actions = [
        ("event", Action::Act, player::EVENT),
        ("reload", Action::Reload, 0),
        ("menu", Action::Menu, player::MENU),
        ("ashley", Action::Ashley, player::ASHLEY),
    ];
    for (name, act, bit) in actions {
        let d = act_down(s, act);
        if pressed(s, name, d) || tapped(s, act) {
            // Not while the picture is still black after the last menu: the
            // press is dropped, not kept for later.
            if name == "menu" && active && !player::menu_ready() {
                log_input(|| format!("gameplay: menu press dropped (the picture isn't back), frame {frame}"));
                continue;
            }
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
    // Looking through a scope: the right stick up / down zooms in / out, step
    // by step while it is held (the mouse wheel by its notches, `pump`).
    // (Not a stick the trackpad's finger moves: that aims.)
    let zoom = if active && scoped { act_down(s, Action::ZoomIn) as i32 - act_down(s, Action::ZoomOut) as i32 } else { 0 };
    let zoom_tap = tap.filter(|_| active && scoped).map_or(0, |b| wheel_way(s, Bind::Button(b), Action::ZoomIn, Action::ZoomOut));
    if zoom_tap != 0 {
        player::zoom(zoom_tap);
        log_input(|| format!("gameplay: zoom {}, frame {frame}", if zoom_tap > 0 { "in" } else { "out" }));
    }
    if zoom == 0 {
        s.zoom_dir = 0;
    } else if zoom != s.zoom_dir || now >= s.zoom_next {
        s.zoom_dir = zoom;
        s.zoom_next = now + ZOOM_REPEAT;
        player::zoom(zoom);
        log_input(|| format!("gameplay: zoom {}, frame {frame}", if zoom > 0 { "in" } else { "out" }));
    }
    // F1 / View: the controls picture.
    let help = act_down(s, Action::Picture);
    if (pressed(s, "controls", help) || tapped(s, Action::Picture)) && active && (controls::shown() || player::menu_ready()) {
        controls::toggle();
        log_input(|| format!("gameplay: controls picture, frame {frame}"));
    }
    if bits != 0 && active {
        player::press(bits);
        log_input(|| format!("gameplay bits {bits:#x}, frame {frame}"));
    }
}

/// `b` pressed once: 1 when it does `more`, -1 when it does `less`.
fn wheel_way(s: &State, b: Bind, more: Action, less: Action) -> i32 {
    let does = |a| places(s, a).any(|p| p == b) as i32;
    does(more) - does(less)
}

/// The D-pad, arrows, W A S D or the left stick as a direction (-1, 0, 1).
fn menu_dir(s: &State) -> (i32, i32) {
    let on = |b: Button, k: K, w: K| down(s, &[k, w], &[b]);
    let (sx, sy) = if s.stick_spent[0].is_some() { (0.0, 0.0) } else { s.stick };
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

/// `focusable`, but the Map page has no box: its "?" has its own key.
fn focus_list<'a>(btns: &'a [lyt::Btn], s: &State) -> Vec<&'a lyt::Btn> {
    if s.map.on { Vec::new() } else { focusable(btns) }
}

/// The button a cutscene / message / take window acts on (E, Enter, A press
/// it; its box starts hidden): Next, the take window's checkmark, or the
/// only button of an item window ("Spinel" taken).
fn is_primary(btns: &[lyt::Btn], b: &lyt::Btn) -> bool {
    let only = || b.name != lyt::TAKE_USE && btns.iter().filter(|x| x.root == lyt::TAKE_WINDOW && x.enabled).count() == 1;
    b.enabled && (b.name == "BtnNext" || (b.root == lyt::TAKE_WINDOW && (b.name == lyt::TAKE_GET || only())))
}

/// The pause menu's Options: its box starts on Sound, the top row (the game
/// lists Retry first).
fn pause_options<'l, 'a>(list: &'l [&'a lyt::Btn]) -> Option<&'l &'a lyt::Btn> {
    let has = |n: &str| list.iter().find(|b| b.name == n);
    has("BtnRetry").and(has("BtnSound"))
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

/// The difficulty screen's arrows (easier, harder), while they can be pressed.
/// (Fading out it takes its back button away first: too late to change.)
fn difficulty_arrows(btns: &[lyt::Btn]) -> Option<[&lyt::Btn; 2]> {
    let button = |n: &str| btns.iter().find(|b| b.name == n && b.root == lyt::DIFFICULTY && b.enabled);
    button(lyt::BACK)?;
    Some([button("Dec")?, button("Inc")?])
}

/// `queue_press`, but on the difficulty screen and the options pages a press that comes while
/// another is being played waits for it: quick ones all count, in order.
fn press_in_turn(s: &mut State, frame: u64, b: &lyt::Btn) {
    // (OK saves the page, which can still be used while it fades: a left or
    // right still held would change a value after that.)
    if options::on_page(b) && b.name == "BtnOK" {
        s.page.hold.spend();
    }
    if (b.root == lyt::DIFFICULTY || options::on_page(b)) && !(s.taps.is_empty() && s.presses.is_empty()) {
        s.presses.push(b.clone());
    } else {
        queue_press(s, frame, b);
    }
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
    for (i, part) in (1..).zip(SCROLL_DRAG) {
        s.taps.push((frame + i, 1, x, y0 + dy * part));
    }
    s.taps.push((frame + SCROLL_DRAG.len() as u64 + 1, 3, x, y0 + dy));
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
    let mut btns = lyt::buttons();
    let main = main_menu(&btns);
    // The port's round button, above the game's wrench and drawn with it
    // (gfx.rs `present`). It is one more button of the screen to the focus box
    // and the mouse, while the wrench can be pressed.
    let wrench = btns.iter().find(|b| b.name == "BtnOption").map(|b| b.enabled);
    s.button_on = main && wrench == Some(true);
    if s.button_on {
        let rect = achievements_ui::BUTTON_RECT;
        btns.push(lyt::Btn { name: achievements_ui::BUTTON.into(), root: "port".into(), kind: lyt::Kind::Button, enabled: true, rect });
    }
    let entry = btns.iter().find(|b| b.name == lyt::SETTINGS).map(|b| b.rect);
    if s.over_open && !(if s.over == Some(Over::Settings) { entry.is_some() } else { main }) {
        close_over(s, now, frame);
    }
    let held = s.press.is_some_and(|p| !s.over_open && entry.is_some_and(|r| inside(r, p.from) && inside(r, p.at)));
    lyt::ENTRY_DOWN.store(held || now < s.set.entry_down, std::sync::atomic::Ordering::Relaxed);
    // An options page: its rows instead of its buttons.
    let page = lyt::options_page();
    if let Some(p) = &page {
        btns = p.rows(&btns);
    }
    let on_map = map::shown(frame);
    if on_map != s.map.on {
        turn_map(h, c, s, on_map);
    }
    // (Looked at once, before the input changes what it compares with.)
    let waits = settling(s, &focus_list(&btns, s), now);
    if s.over_open {
        over_input(h, c, s, frame, now);
    } else {
        menu_input(h, c, s, frame, &btns, page.as_ref(), waits);
        // (A window opened just now: the finger or mouse that ended on it is spent.)
        s.released = None;
    }
    // (What the pointer moved since: the mouse Steam makes, the right stick.)
    if s.click.is_some() && c.halt == 0 {
        click_phase(h, c, s, 1, frame);
    }
    if c.halt != 0 {
        return;
    }
    menu_draw(h, s, frame, &btns, main, waits);
}

/// Opens one of the port's windows: what is held, or touching the game, is
/// spent, so the press that opened it can't answer it.
fn open_over(h: &mut Host, c: &mut Cpu, s: &mut State, frame: u64, which: Over) {
    log_input(|| format!("menu: {which:?} opened, frame {frame}"));
    s.over = Some(which);
    s.over_open = true;
    s.quit_yes = false;
    s.list = Default::default();
    s.bar = None;
    s.nav_dir = menu_dir(s);
    s.nav_next = h.ui.now() + NAV_DELAY;
    spend_held(s);
    (s.press, s.released, s.hover) = (None, None, None);
    s.wheel = Notches::default();
    s.taps.clear();
    s.mouse_blocked = true;
    touch::cancel_all(h, c);
    if s.scheme == Scheme::Controller {
        s.pointer_on = false;
    }
}

/// Closes it (it fades out); the press that did is spent too.
fn close_over(s: &mut State, now: f64, frame: u64) {
    log_input(|| format!("menu: {:?} closed, frame {frame}", s.over));
    if s.over == Some(Over::Settings) {
        settings::write_now();
    }
    s.over_open = false;
    s.custom_on = false;
    s.bar = None;
    spend_held(s);
    (s.press, s.released, s.hover) = (None, None, None);
    s.nav_dir = menu_dir(s);
    s.nav_next = now + NAV_DELAY;
    if s.scheme == Scheme::Controller {
        s.pointer_on = false;
    }
}

/// A held direction that moves now: at its press, then repeated.
fn nav(s: &mut State, now: f64) -> Option<(i32, i32)> {
    let dir = menu_dir(s);
    nav_to(s, dir, now)
}

fn nav_to(s: &mut State, dir: (i32, i32), now: f64) -> Option<(i32, i32)> {
    if dir == (0, 0) {
        s.nav_dir = dir;
        return None;
    }
    if dir == s.nav_dir && now < s.nav_next {
        return None;
    }
    s.nav_next = now + if dir != s.nav_dir { NAV_DELAY } else { NAV_REPEAT };
    s.nav_dir = dir;
    Some(dir)
}

/// The right stick moves the pointer (shown from its first move), the first
/// time from `from`, the focused button. Like the mouse, it only takes the
/// box while it moves: the D-pad's choice stands until then.
fn stick_pointer(s: &mut State, now: f64, from: Option<(f32, f32)>) {
    let dt = (now - s.menu_t).clamp(0.0, 0.1) as f32;
    s.menu_t = now;
    let (rx, ry) = if s.stick_spent[1].is_some() { (0.0, 0.0) } else { dead_zone(s.rstick) };
    if (rx, ry) != (0.0, 0.0) {
        let from = if s.pointer_on { s.mouse_at } else { None }.or(from).unwrap_or(POINTER_START);
        // Kept on screen (its tip is its spot; the arrow is drawn below
        // and right of it).
        let at = ((from.0 + rx * POINTER_SPEED * dt).clamp(0.0, 470.0), (from.1 + ry * POINTER_SPEED * dt).clamp(0.0, 310.0));
        s.mouse_at = Some(at);
        s.hover = Some(at);
        s.pointer_on = true;
    }
}

/// The settings as the page shows them now.
fn settings_view(h: &Host, s: &State) -> settings_ui::View {
    let full = h.gfx.as_ref().is_some_and(|g| g.window.fullscreen());
    settings_ui::View::now(full, actions::gaming_mode(), s.set.auto)
}

/// A setting gets another value, used at once where it can be. False: it has
/// it already.
fn choose(h: &mut Host, key: Key, value: i32, now: f64) -> bool {
    if key == Key::FullScreen {
        // (`note_full_screen` keeps it, as for Alt+Enter.)
        let Some(g) = h.gfx.as_mut().filter(|g| g.window.fullscreen() != (value != 0)) else { return false };
        g.window.set_fullscreen(value != 0);
        return true;
    }
    if !settings::set(key, value, now) {
        return false;
    }
    match key {
        Key::FrameRate => {
            crate::set_fps(value as u32);
            crate::interp::setup(h);
            h.ui.extra_at.clear();
        }
        Key::Laser => crate::laser::choose(value),
        Key::Volume => h.audio.set_volume(value as u32),
        Key::FullScreen | Key::Graphics | Key::Sharpness => {}
    }
    true
}

/// The window went to full screen or back, however it was asked: the settings
/// keep it (not when a start option has it, nor in Gaming Mode).
fn note_full_screen(h: &Host, s: &mut State, now: f64) {
    let Some(full) = h.gfx.as_ref().map(|g| g.window.fullscreen()) else { return };
    if s.full.is_some_and(|was| was != full) && !actions::gaming_mode() {
        settings::set(Key::FullScreen, full as i32, now);
    }
    s.full = Some(full);
}

/// The Recomp settings page.
fn settings_input(h: &mut Host, c: &mut Cpu, s: &mut State, frame: u64, now: f64) {
    use settings_ui::{Part, CUSTOMIZE, RESET, VOLUME};
    let view = settings_view(h, s);
    if !s.set.sel.is_some_and(|r| view.enabled(r)) {
        s.set.sel = view.first();
        s.set.hold.spend();
    }
    let box_at = s.set.sel.map(settings_ui::box_rect).map(|r| (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0));
    stick_pointer(s, now, box_at);
    let hover = s.hover.take();
    let released = s.released.take();
    let (x, held_y) = menu_dir(s);
    let confirm = down(s, &[K::Return, K::KpEnter, K::Space], &[Button::A]);
    let confirm = pressed(s, "over_confirm", confirm);
    let a = down(s, &[], &[Button::A]);
    let a = pressed(s, "slider_a", a);
    let back = down(s, &[K::Escape, K::Backspace], &[Button::B]);
    let back = pressed(s, "over_back", back) | std::mem::take(&mut s.right_back);
    let Notches { n: notches, steps } = std::mem::take(&mut s.wheel);
    // What to do: a row to another value, with the sound of a press or of a
    // slider (which always sounds at a press, not while it is held).
    let mut to: Option<(usize, i32, bool)> = None;
    // The knob, from its press on the track until it is let go.
    let track = |p: &Press| view.enabled(VOLUME) && settings_ui::part_at(p.from) == Some((VOLUME, Part::Track));
    if let Some(p) = s.press.filter(track).or(released.filter(track)) {
        s.set.sel = Some(VOLUME);
        s.set.by_pointer = true;
        s.set.hold.spend();
        to = Some((VOLUME, settings_ui::volume_at(p.at.0), false));
    } else {
        // The pointer over a row that can be changed.
        if let Some(r) = hover.and_then(settings_ui::row_at).filter(|&r| view.enabled(r)) {
            if s.set.sel != Some(r) {
                s.set.sel = Some(r);
                s.set.hold.spend();
            }
            s.set.by_pointer = true;
        }
        // Up and down win over left and right.
        s.set.stale &= held_y != 0;
        if held_y != 0 && x != 0 {
            s.set.hold.spend();
        }
        let y = if s.set.stale { 0 } else { held_y };
        if let Some((_, dy)) = nav_to(s, (0, y), now) {
            s.set.by_pointer = false;
            s.set.hold.spend();
            if let Some(r) = s.set.sel.and_then(|r| view.next(r, dy)) {
                s.set.sel = Some(r);
                move_sound(s, frame);
            }
        }
        let (n, press) = s.set.hold.go(x, now, NAV_DELAY, NAV_REPEAT);
        if let Some(r) = s.set.sel.filter(|_| press).and_then(|r| view.beside(r, n)) {
            s.set.by_pointer = false;
            s.set.sel = Some(r);
            move_sound(s, frame);
        }
        match s.set.sel {
            Some(VOLUME) if n != 0 => to = Some((VOLUME, view.stepped(VOLUME, n), press)),
            Some(r) if r < CUSTOMIZE && press => to = Some((r, view.stepped(r, n), true)),
            _ => {}
        }
        // The wheel: the slider under the mouse, else the row with the box.
        if notches != 0 {
            let on_slider = s.mouse_at.and_then(settings_ui::row_at) == Some(VOLUME) && view.enabled(VOLUME);
            match if on_slider { Some(VOLUME) } else { s.set.sel } {
                Some(VOLUME) => {
                    s.set.sel = Some(VOLUME);
                    to = Some((VOLUME, view.stepped(VOLUME, notches), true));
                }
                Some(r) if r != 0 && r < CUSTOMIZE && steps != 0 => to = Some((r, view.stepped(r, steps), true)),
                _ => {}
            }
        }
        // A click or a tap: let go on what it began on.
        let clicked = released.and_then(|p| settings_ui::part_at(p.at).filter(|&b| settings_ui::part_at(p.from) == Some(b)));
        let (mut reset, mut customize) = (false, false);
        if let Some((r, part)) = clicked.filter(|b| view.enabled(b.0)) {
            s.set.sel = Some(r);
            match part {
                Part::Arrow(n) => to = Some((r, view.stepped(r, n), true)),
                Part::Side(v) => to = Some((r, v, true)),
                Part::Customize => customize = true,
                Part::Reset => reset = true,
                Part::Track => {}
            }
        }
        // A clicks what the controller's pointer is on; Enter and A flip the
        // switch and press Reset.
        let at = pointer(s).filter(|_| s.set.by_pointer && s.scheme == Scheme::Controller);
        let on = at.and_then(settings_ui::part_at).filter(|(r, p)| view.enabled(*r) && matches!(p, Part::Arrow(_) | Part::Track));
        if a && on.is_some() {
            pad_click(h, c, s, ClickBy::A, frame);
        } else if confirm {
            match s.set.sel {
                Some(0) => to = Some((0, view.stepped(0, 1), true)),
                Some(CUSTOMIZE) => customize = true,
                Some(RESET) => reset = true,
                _ => {}
            }
        }
        if customize {
            log_input(|| format!("settings: customize controls, frame {frame}"));
            press_sound(s, frame);
            s.set.sel = Some(CUSTOMIZE);
            s.set.by_pointer = false;
            s.custom = Some(customize::Page::new(s.scheme));
            s.custom_on = true;
            spend_page(s, now);
            play_taps(h, c, s, frame);
            return;
        }
        if reset {
            log_input(|| format!("settings: reset to defaults, frame {frame}"));
            press_sound(s, frame);
            for (r, key) in settings::KEYS.into_iter().enumerate() {
                if view.resets(r) {
                    choose(h, key, key.default(), now);
                }
            }
            s.set.sel = view.first();
            s.set.by_pointer = false;
            to = None;
        }
    }
    if let Some((r, v, press)) = to.filter(|t| t.1 != view.values[t.0]) {
        if choose(h, settings::KEYS[r], v, now) {
            log_input(|| format!("settings: {:?} {v}, frame {frame}", settings::KEYS[r]));
            if r != VOLUME {
                press_sound(s, frame);
            } else if press || now - s.set.sounded >= VOLUME_SOUND {
                s.set.sounded = now;
                move_sound(s, frame);
            }
        }
    }
    let outside = released.is_some_and(|p| !inside(settings_ui::PANEL, p.from) && !inside(settings_ui::PANEL, p.at));
    if back || outside {
        press_sound(s, frame);
        close_over(s, now, frame);
    }
    play_taps(h, c, s, frame);
}

/// The page changed under what is held (another page, "Press a button", a
/// question): it does nothing there until it is let go.
fn spend_page(s: &mut State, now: f64) {
    s.quiet = Some(now);
    drop_presses(s, now);
}

/// For this long after a press was used up, others that come while something is
/// still held belong to it. (Not for ever: a button that is stuck, or a stick
/// that rests off its middle, must not lock the page.)
const QUIET: f64 = 0.5;

/// Buttons pressed together are one press on this page: what comes in the pass in
/// which one was used up, and until all are let go, does nothing until it is let
/// go itself.
fn quiet_page(s: &mut State, now: f64) {
    let Some(since) = s.quiet else { return };
    let tilted = |(x, y): (f32, f32)| x.abs().max(y.abs()) >= STICK_NEAR;
    // (Misc1: on a Deck a thumb resting on a stick.)
    let buttons = !s.keys.is_empty() || !s.mouse.is_empty() || s.pad.iter().any(|b| !matches!(b, Button::Misc1 | Button::Guide));
    let held = buttons || s.lt.max(s.rt) > 0.5 || tilted(s.stick) || tilted(s.rstick) || s.wheel.n != 0;
    drop_presses(s, now);
    if !held || now - since > QUIET {
        s.quiet = None;
    }
}

/// What is held, clicked or turned now does nothing until it is let go.
fn drop_presses(s: &mut State, now: f64) {
    for (i, at) in [s.stick, s.rstick].into_iter().enumerate() {
        if dead_zone(at) != (0.0, 0.0) {
            s.stick_spent[i].get_or_insert(now);
        }
    }
    // (The release of a press that is down now is dropped with it.)
    s.mouse_blocked |= s.press.is_some();
    spend_held(s);
    (s.press, s.released, s.hover, s.right_back) = (None, None, None, false);
    s.wheel = Notches::default();
    s.nav_dir = menu_dir(s);
    s.nav_next = now + NAV_DELAY;
    if s.scheme == Scheme::Controller {
        s.pointer_on = false;
    }
}

const STICK_NEAR: f32 = 0.4;
const STICK_RESTS: f64 = 0.3;

/// "Press a button" is on: the presses are the page's (`custom_event`).
fn capturing(s: &State) -> bool {
    s.over_open && s.custom_on && s.custom.as_ref().is_some_and(|p| p.waits())
}

/// The page takes a press while it waits for one.
fn custom_got(s: &mut State, got: Got, frame: u64, now: f64) {
    let Some(page) = s.custom.as_mut() else { return };
    let did = page.got(got, now);
    if did.pressed {
        log_input(|| format!("customize: {got:?}, frame {frame}"));
        press_sound(s, frame);
    }
    if did.spend {
        s.stick_spent = [None; 2];
        spend_page(s, now);
    }
}

/// A stick that was tilted when "Press a button" ended: let go once it is in the
/// middle, or near it for a moment (one that rests a little off it).
fn stick_let_go(spent: &mut Option<f64>, at: (f32, f32), now: f64) {
    let Some(t) = *spent else { return };
    if dead_zone(at) == (0.0, 0.0) || at.0.abs().max(at.1.abs()) < STICK_NEAR && now - t > STICK_RESTS {
        *spent = None;
    } else if at.0.abs().max(at.1.abs()) >= STICK_NEAR {
        *spent = Some(now);
    }
}

/// An input while the page waits for a press: noted as held, and given to the
/// page. The prompts stay as they are, and nothing else hears of it. False:
/// not one of these.
fn custom_event(s: &mut State, e: &Input, frame: u64, now: f64) -> bool {
    let got = match *e {
        Input::Key(k, down, _) => {
            if down {
                log_input(|| format!("key {} down, frame {frame}", k.name()));
                // (A key held repeats: only its press counts.)
                s.keys.insert(k).then_some(Got::Button(Bind::Key(k)))
            } else {
                s.keys.remove(&k);
                None
            }
        }
        Input::Pad(b, true, d) => {
            log_input(|| format!("controller {b:?} down, frame {frame}"));
            s.pad.insert(b);
            s.pad_kind.insert(b, d);
            // In play X and Y are places: what is printed on a Switch
            // controller's left button is Y.
            let group = s.custom.as_ref().map_or(Group::Play, |p| p.group());
            Some(Got::Button(Bind::Button(pad_role(s, b, group))))
        }
        Input::Pad(b, false, _) => {
            s.pad.remove(&b);
            None
        }
        // The Deck's trackpads.
        Input::PadClick(_) | Input::PadTap(_) | Input::Swipe(..) | Input::MouseDelta(..) | Input::Hover(..) => None,
        Input::Axis(a, v) => {
            axis(s, a, v);
            None
        }
        Input::MouseButton(b, down) => {
            if down {
                s.mouse.insert(b);
            } else {
                s.mouse.remove(&b);
            }
            down.then_some(Got::Button(Bind::Mouse(b)))
        }
        Input::Mouse(p, ..) => {
            match p {
                0 => _ = s.mouse.insert(Mouse::Left),
                3 => _ = s.mouse.remove(&Mouse::Left),
                _ => {}
            }
            (p == 0).then_some(Got::Button(Bind::Mouse(Mouse::Left)))
        }
        Input::Wheel(w) => match w.n {
            0 => None,
            n => Some(Got::Button(if n > 0 { Bind::WheelUp } else { Bind::WheelDown })),
        },
        Input::Tap(p, ..) => {
            // (Its release must not reach the game.)
            s.mouse_blocked = p != 3;
            (p == 0).then_some(Got::Tap)
        }
        _ => return false,
    };
    if let Some(got) = got {
        custom_got(s, got, frame, now);
    }
    true
}

/// "Customize controls" (customize.rs).
fn custom_input(h: &mut Host, c: &mut Cpu, s: &mut State, frame: u64, now: f64) {
    let connected = pads(h) > 0 || actions::forced_device().is_some();
    if custom_step(s, connected, frame, now).close {
        log_input(|| format!("customize: closed, frame {frame}"));
        settings::write_now();
        s.custom_on = false;
        s.set.stale = true;
        s.set.hold.spend();
    }
    play_taps(h, c, s, frame);
}

/// One pass of the page.
fn custom_step(s: &mut State, connected: bool, frame: u64, now: f64) -> customize::Did {
    let Some(mut page) = s.custom.take() else { return customize::Did::default() };
    if page.waits() {
        let (other, moving) = match s.binds.controller.stick() {
            // (Not what a finger on the Deck's trackpad does to the stick.)
            _ if trackpad::on_stick() => ((0.0, 0.0), s.stick),
            Stick::Left => (s.rstick, s.stick),
            Stick::Right => (s.stick, s.rstick),
        };
        let got = page.trigger(s.lt, s.rt).or_else(|| page.stick(other, moving));
        let gone = page.tab() == Set::Controller && !connected;
        let got = got.or((gone || page.late(now)).then_some(Got::Cancel));
        let far = |(x, y): (f32, f32)| x.abs().max(y.abs());
        let buttons = if page.tab() == Set::Controller { s.pad.iter().filter(|b| !matches!(b, Button::Misc1 | Button::Guide)).count() } else { s.keys.len() + s.mouse.len() };
        // (Misc1: on a Deck a thumb resting on a stick.)
        page.held(buttons, s.lt.max(s.rt), far(other).max(far(moving)));
        s.custom = Some(page);
        if let Some(got) = got {
            custom_got(s, got, frame, now);
        }
        return customize::Did::default();
    }
    quiet_page(s, now);
    let r = page.rect();
    stick_pointer(s, now, Some((r[0] + r[2] / 2.0, r[1] + r[3] / 2.0)));
    let (x, y) = menu_dir(s);
    let y = nav_to(s, (0, y), now).map_or(0, |d| d.1);
    let mut press = |name, keys: &[K], pad: &[Button]| {
        let is = down(s, keys, pad);
        pressed(s, name, is)
    };
    let confirm = press("over_confirm", &[K::Return, K::KpEnter, K::Space], &[Button::A]);
    // (On its own: the press that says No in the question must not clear next.)
    let backspace = press("custom_backspace", &[K::Backspace], &[]);
    let backspace_clears = customize::backspace_clears(glyphs::mac_keys(), page.asking());
    let clear = press("custom_clear", &[K::Delete], &[Button::X]) | (backspace && backspace_clears);
    let default = press("custom_default", &[K::R], &[Button::Y]);
    let tab = press("over_next", &[K::E], &[Button::RightShoulder]) as i32 - press("over_prev", &[K::Q], &[Button::LeftShoulder]) as i32;
    let back = press("over_back", &[K::Escape], &[Button::B]) | (backspace && !backspace_clears);
    let own = |p: Press| customize::Press { touch: p.touch, from: p.from, at: p.at, top: p.top, on_bar: p.on_bar };
    let asks = customize::Asks {
        x,
        y,
        confirm,
        clear,
        default,
        tab,
        back: back | std::mem::take(&mut s.right_back),
        wheel: std::mem::take(&mut s.wheel).n,
        hover: s.hover.take(),
        pointer: pointer(s).filter(|_| s.mouse_at.is_some()),
        scheme: s.scheme,
        down: s.press.map(own),
        released: s.released.take().map(own),
        pads: connected,
    };
    let did = page.input(&asks, now);
    s.custom = Some(page);
    if did.pressed {
        press_sound(s, frame);
    } else if did.moved {
        move_sound(s, frame);
    }
    if did.spend || did.close {
        spend_page(s, now);
    }
    did
}

/// The volume sounds at most this often while it is held or dragged (s).
const VOLUME_SOUND: f64 = 0.15;

/// The input of the port's window that is open.
fn over_input(h: &mut Host, c: &mut Cpu, s: &mut State, frame: u64, now: f64) {
    let Some(which) = s.over else { return };
    s.any_press = false;
    let box_at = match which {
        Over::Settings if s.custom_on => return custom_input(h, c, s, frame, now),
        Over::Settings => return settings_input(h, c, s, frame, now),
        Over::Quit => (if s.quit_yes { 285.0 } else { 195.0 }, 176.0),
        Over::Achievements => {
            let r = s.list.rect();
            (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0)
        }
    };
    stick_pointer(s, now, Some(box_at));
    let hover = s.hover.take();
    let dir = nav(s, now);
    let confirm = down(s, &[K::Return, K::KpEnter, K::Space], &[Button::A]);
    let confirm = pressed(s, "over_confirm", confirm);
    let back = down(s, &[K::Escape, K::Backspace], &[Button::B]);
    let back = pressed(s, "over_back", back) | std::mem::take(&mut s.right_back);
    let turned = take_notch(s, &[Action::PrevPage, Action::NextPage]).map_or(0, |b| wheel_way(s, b, Action::NextPage, Action::PrevPage));
    let (prev, next) = (act_down(s, Action::PrevPage), act_down(s, Action::NextPage));
    let page = pressed(s, "over_next", next) as i32 - pressed(s, "over_prev", prev) as i32 + turned;
    let wheel = std::mem::take(&mut s.wheel).n;
    let released = s.released.take();
    match which {
        Over::Settings => {}
        Over::Quit => {
            if let Some(yes) = hover.and_then(quit::button_at) {
                s.quit_yes = yes;
            }
            if let Some((x, _)) = dir.filter(|d| d.0 != 0) {
                if s.quit_yes != (x > 0) {
                    s.quit_yes = x > 0;
                    move_sound(s, frame);
                }
            }
            // A click or a tap: let go on the button it began on.
            let clicked = released.and_then(|p| quit::button_at(p.at).filter(|&b| quit::button_at(p.from) == Some(b)));
            let answer = if back { Some(false) } else { clicked.or(confirm.then_some(s.quit_yes)) };
            if let Some(yes) = answer {
                press_sound(s, frame);
                if yes {
                    log_input(|| format!("menu: quit (Yes), frame {frame}"));
                    if let Some(g) = h.gfx.as_mut() {
                        g.window.quit = true;
                    }
                } else {
                    close_over(s, now, frame);
                }
            }
        }
        Over::Achievements => {
            let rows = achievements::LIST.len();
            let mut moved = false;
            // The scroll bar: a press let go since the last pass, then the
            // one that is down. While it is held nothing else moves the list.
            let was_held = s.bar.is_some();
            for (p, down) in [(released, false), (s.press, true)] {
                match p.filter(|p| p.on_bar) {
                    Some(p) => {
                        let (hold, m) = s.list.hold_bar(s.bar, p.from, p.at, rows);
                        moved |= m;
                        s.bar = down.then_some(hold);
                    }
                    None if down => s.bar = None,
                    None => {}
                }
            }
            let held = was_held || s.bar.is_some();
            let (hover, dir) = (hover.filter(|_| !held), dir.filter(|_| !held));
            let (page, wheel) = if held { (0, 0) } else { (page, wheel) };
            if let Some(r) = hover.and_then(|p| s.list.row_at(p, rows)) {
                s.list.sel = r;
            }
            if let Some((_, y)) = dir.filter(|d| d.1 != 0) {
                moved |= s.list.step(y, rows);
            }
            if page != 0 {
                moved |= s.list.page(page, rows);
            }
            if wheel != 0 {
                moved |= s.list.scroll(-wheel, rows);
                // The box stays under the mouse.
                if let Some(r) = s.mouse_at.and_then(|p| s.list.row_at(p, rows)) {
                    s.list.sel = r;
                }
            }
            // A finger drags the list, a row at a time.
            if let Some(p) = s.press.filter(|p| p.touch && !p.on_bar && inside(achievements_ui::PANEL, p.from)) {
                let top = p.top as i32 + ((p.from.1 - p.at.1) / achievements_ui::ROW_STEP).round() as i32;
                moved |= s.list.scroll(top - s.list.top as i32, rows);
            }
            if moved {
                move_sound(s, frame);
            }
            let outside = released.is_some_and(|p| !p.on_bar && !inside(achievements_ui::PANEL, p.from) && !inside(achievements_ui::PANEL, p.at));
            if back || outside {
                press_sound(s, frame);
                close_over(s, now, frame);
            }
        }
    }
    // Scripted or left-over touches of the game's go on.
    play_taps(h, c, s, frame);
}

/// How long the help icon must be the only button before it gets the box, and
/// how long the box stays away when its button goes and no new one comes.
const HELP_ALONE: f64 = 0.4;
const SETTLE: f64 = 0.2;

/// A button's name in `signature`: a list's rows are one thing.
fn part(b: &lyt::Btn) -> &str {
    if b.kind == lyt::Kind::Item { "#list" } else { &b.name }
}

/// The screen is between two: the box waits, hidden, instead of jumping to
/// whatever is still there. The inventory's item menu enables the help icon
/// two steps before its own options; the main menu's wrench goes a step
/// before the other buttons. (The difficulty screen only loses its Auto-aim
/// switch: the box goes to OK at once.)
fn settling(s: &mut State, list: &[&lyt::Btn], now: f64) -> bool {
    let help = !list.is_empty() && list.iter().all(|b| b.name == "BtnHelp");
    let left = |on: &str| {
        let before: Vec<&str> = s.signature.split(',').collect();
        !list.is_empty() && list.iter().all(|b| part(b) != on && before.contains(&part(b)))
    };
    if list.iter().any(|b| b.root == lyt::DIFFICULTY) || !help && !s.box_on.as_deref().is_some_and(left) {
        s.settle_since = None;
        return false;
    }
    now - *s.settle_since.get_or_insert(now) < if help { HELP_ALONE } else { SETTLE }
}

/// The box goes to a row of an options page. Left or right held is spent: it
/// never changes the row it finds.
fn select_row(s: &mut State, b: &lyt::Btn) {
    if s.focus_name.as_ref() != Some(&b.name) {
        s.page.hold.spend();
    }
    s.focus = Some(b.centre());
    s.focus_name = Some(b.name.clone());
}

/// An options page that can be used: the pointer, the wheel and the directions
/// (the presses are `menu_input`'s). `list` its rows.
fn page_input(s: &mut State, frame: u64, page: &options::Page, list: &[&lyt::Btn], now: f64) {
    use options::{Is, Which};
    let row = |name: &str| list.iter().find(|b| b.name == name).copied();
    // The pointer over a row; a slider that is held keeps the box.
    let hover = s.hover.take();
    let over = |p| page.row_at(p).and_then(|c| row(&c.name)).or_else(|| list.iter().find(|b| inside(b.rect, p)).copied());
    let held = s.page.drag.clone();
    if let Some(b) = held.as_deref().and_then(row).or_else(|| hover.and_then(over)) {
        select_row(s, b);
        s.page.by_pointer = true;
    }
    // Up and down, and left and right where the rows are in two columns.
    let (x, held_y) = menu_dir(s);
    s.page.stale &= held_y != 0;
    let y = if s.page.stale { 0 } else { held_y };
    if held_y != 0 && x != 0 {
        s.page.hold.spend();
    }
    let columns = page.which == Which::Language;
    let to = (if columns { s.page.hold.fresh(x) } else { 0 }, y);
    if let Some((dx, dy)) = nav_to(s, to, now) {
        let cur = s.focus_name.clone().unwrap_or_default();
        let next = if page.which.in_order() { options::next_row(list, &cur, dy) } else { row(&cur).and_then(|b| step(list, b.centre(), dx, dy)) };
        s.page.by_pointer = false;
        if let Some(b) = next {
            // (A direction that moved the box goes on moving it.)
            s.focus = Some(b.centre());
            s.focus_name = Some(b.name.clone());
            if !columns {
                s.page.hold.spend();
            }
        }
    }
    // Left and right on a slider, arrows or a switch.
    let (n, press) = s.page.hold.go(if columns { 0 } else { x }, now, NAV_DELAY, NAV_REPEAT);
    if let Some(control) = s.focus_name.as_deref().filter(|_| n != 0).and_then(|f| page.control(f)) {
        if press {
            log_input(|| format!("menu: {} {}, frame {frame}", control.name, if n > 0 { "right" } else { "left" }));
        }
        match &control.is {
            Is::Slider { .. } => options::step(&control.name, n, press),
            Is::Arrows(arrows) if press => press_in_turn(s, frame, &arrows[(n > 0) as usize]),
            Is::Switch if press => row(&control.name).into_iter().for_each(|b| press_in_turn(s, frame, b)),
            _ => {}
        }
    }
    // The wheel: the slider under the mouse, else the row with the box.
    let Notches { n: notches, steps } = std::mem::take(&mut s.wheel);
    if notches != 0 && held.is_none() {
        let under = s.mouse_at.and_then(|p| page.row_at(p)).filter(|c| matches!(c.is, Is::Slider { .. }));
        if let Some(control) = under.or_else(|| page.control(s.focus_name.as_deref()?)) {
            log_input(|| format!("menu: wheel {notches} on {}, frame {frame}", control.name));
            match &control.is {
                Is::Slider { .. } => {
                    row(&control.name).into_iter().for_each(|b| select_row(s, b));
                    options::step(&control.name, notches, true);
                }
                Is::Arrows(arrows) => (0..steps.abs()).for_each(|_| press_in_turn(s, frame, &arrows[(steps > 0) as usize])),
                Is::Switch => {}
            }
        }
    }
}

/// A mouse button or a finger on an options page's slider: down on its track, the
/// knob comes under it (and the game drags it on); let go anywhere, it ends where
/// the game keeps the value (outside the slider it put the old one back).
/// Returns where the game gets the touch, in window points.
fn slider_touch(h: &Host, s: &mut State, phase: u32, at: Option<(f32, f32)>, window: (f32, f32)) -> (f32, f32) {
    let Some(at) = at.filter(|_| phase == 0 || phase == 3) else { return window };
    let held = s.page.drag.take().filter(|_| phase == 3);
    let Some(page) = lyt::options_page() else { return window };
    if phase == 0 {
        let control = page.row_at(at).filter(|_| options::ok(&lyt::buttons()).is_some());
        if let Some(options::Control { name, is: options::Is::Slider { knob, .. }, .. }) = control {
            s.page.drag = Some(name.clone());
            if !inside(*knob, at) {
                options::place(name, at.0);
            }
        }
        return window;
    }
    match held.and_then(|name| page.control(&name).map(|c| c.is.clone())) {
        Some(options::Is::Slider { area, .. }) => {
            let x = at.0.clamp(area[0] + 1.0, area[0] + area[2] - 1.0);
            let y = at.1.clamp(area[1] + 1.0, area[1] + area[3] - 1.0);
            touch::landscape_to_window(h, x, y).unwrap_or(window)
        }
        _ => window,
    }
}

/// Where the pointer is, while it is drawn.
fn pointer(s: &State) -> Option<(f32, f32)> {
    let shown = !s.away && !capturing(s) && (s.pointer_on || s.scheme != Scheme::Controller);
    shown.then(|| s.mouse_at.unwrap_or(POINTER_START))
}

/// The controller's click at the pointer goes down: as the left mouse button,
/// but the prompts stay the controller's. Nothing while the pointer is hidden.
fn pad_click(h: &mut Host, c: &mut Cpu, s: &mut State, by: ClickBy, frame: u64) {
    let Some(at) = pointer(s).filter(|_| s.click.is_none() && !player::in_gameplay(frame)) else { return };
    log_input(|| format!("click at ({:.0}, {:.0}) by the controller ({by:?}), menu, frame {frame}", at.0, at.1));
    s.click = Some(by);
    s.pointer_on = true;
    s.mouse_at = Some(at);
    s.hover = Some(at);
    click_phase(h, c, s, 0, frame);
}

/// It is let go, if `by` holds it.
fn pad_let_go(h: &mut Host, c: &mut Cpu, s: &mut State, by: ClickBy, frame: u64) {
    if s.click == Some(by) {
        s.click = None;
        click_phase(h, c, s, 3, frame);
    }
}

/// Down (0), moved to where the pointer is now (1), up (3).
fn click_phase(h: &mut Host, c: &mut Cpu, s: &mut State, phase: u32, frame: u64) {
    let at = s.mouse_at.unwrap_or(POINTER_START);
    if own_press(s, false, phase, Some(at)) || blocked(s, phase, Some(at), frame) {
        return;
    }
    let Some(window) = touch::landscape_to_window(h, at.0, at.1) else { return };
    let (x, y) = slider_touch(h, s, phase, Some(at), window);
    touch::mouse(h, c, phase, x, y);
}

/// A went down with the controller's pointer on the slider that has the box:
/// it takes the knob, as on the Map page. (Not when a direction put the box
/// there.)
fn a_on_slider(s: &State, page: &options::Page) -> bool {
    let at = pointer(s).filter(|_| s.page.by_pointer && s.scheme == Scheme::Controller);
    at.and_then(|p| page.row_at(p)).is_some_and(|c| matches!(c.is, options::Is::Slider { .. }) && s.focus_name.as_ref() == Some(&c.name))
}

/// The menu's own input: the game's buttons, and the port's round one.
fn menu_input(h: &mut Host, c: &mut Cpu, s: &mut State, frame: u64, btns: &[lyt::Btn], page: Option<&options::Page>, waits: bool) {
    let now = h.ui.now();
    let mut list = focus_list(btns, s);
    if waits {
        list.clear();
    }
    // The screen's buttons, a list counted once: its rows are recycled cells
    // that grow and shrink while it scrolls (that isn't a new screen or a
    // popup).
    let mut names: Vec<&str> = list.iter().filter(|b| b.kind != lyt::Kind::Item).map(|b| b.name.as_str()).collect();
    if list.iter().any(|b| b.kind == lyt::Kind::Item) {
        names.push("#list");
    }
    let sig = names.join(",");
    // An options page that opened (it can be used once it has rows).
    let opened = page.filter(|p| !list.is_empty() && s.page.which != Some(p.which));
    if page.is_none() || opened.is_some() {
        options::forget();
        s.page = OnPage { which: page.map(|p| p.which), stale: true, ..OnPage::default() };
        s.page.hold.spend();
    }
    if sig != s.signature || opened.is_some() {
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
            .or_else(|| pause_options(&list))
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
        let primary = list.iter().find(|b| is_primary(btns, b)).copied();
        // The difficulty screen's Auto-aim switch comes and goes with the
        // difficulty: no popup, the box stays.
        let popup = popup.filter(|b| b.root != lyt::DIFFICULTY || keep.is_none());
        let chosen = opened.and_then(|p| p.first(&list)).or(primary).or(popup).or(back_to_row).or(keep).or(first);
        s.focus = chosen.map(|b| b.centre());
        s.focus_name = chosen.filter(|b| b.kind != lyt::Kind::Item).map(|b| b.name.clone());
        s.box_hidden = chosen.is_some_and(|b| is_primary(btns, b));
        // Controller: the pointer is hidden on each new screen until the
        // right stick moves it (the user's controller rules).
        if s.scheme == Scheme::Controller {
            s.pointer_on = false;
        }
    }
    if let Some(b) = s.focus_name.as_ref().and_then(|n| list.iter().find(|b| &b.name == n)) {
        s.focus = Some(b.centre());
    }
    stick_pointer(s, now, s.focus);
    // The wheel, when the player gave it something to press here, does only that.
    let window = btns.iter().any(|b| is_primary(btns, b));
    // (In a window the action first; on the map the zoom may share it with an
    // item's Use and Combine, which aren't there.)
    let acted = window && notch(s).is_some_and(|b| s.binds.keyboard.takes().any(|t| t == b));
    if acted {
        s.wheel = Notches::default();
    }
    let acts = [Action::PrevPage, Action::NextPage, Action::Help, Action::Use, Action::Combine];
    let turned = take_notch(s, &acts[..if s.map.on { 3 } else { 5 }]);
    if s.map.on {
        map_input(s, frame, btns, now);
    }
    let on_page = page.filter(|_| !list.is_empty());
    if let Some(p) = on_page {
        page_input(s, frame, p, &list, now);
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
    if let Some(dir) = if on_page.is_some() { None } else { nav(s, now) } {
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
    if s.wheel.n != 0 {
        let rows: Vec<&lyt::Btn> = list.iter().filter(|b| b.kind == lyt::Kind::Item).copied().collect();
        let under = s.mouse_at.and_then(|p| rows.iter().find(|b| inside(b.rect, p)).copied());
        let focused = s.focus.and_then(|f| resolve(&list, f)).filter(|b| b.kind == lyt::Kind::Item);
        match under.or(focused).or(rows.first().copied()) {
            None => s.wheel = Notches::default(),
            Some(b) if s.taps.is_empty() => {
                let dir = if s.wheel.n > 0 { -1.0 } else { 1.0 };
                // All the notches turned since the last flick: a longer, faster flick.
                let notches = s.wheel.n.abs() as f32;
                s.wheel = Notches::default();
                let tall = rows.iter().filter(|r| r.root == b.root).max_by(|a, c| a.rect[3].total_cmp(&c.rect[3])).copied().unwrap_or(b).clone();
                log_input(|| format!("menu: wheel scroll {} ({}), frame {frame}", if dir < 0.0 { "up" } else { "down" }, tall.root));
                queue_flick(s, frame, &tall, dir, WHEEL_ROWS * notches);
            }
            // A scroll still playing: this notch waits for it.
            Some(_) => {}
        }
    }
    let cur = s.focus.and_then(|f| resolve(&list, f));
    // The title: "Press any key" does what it says. The press is spent: held,
    // it does nothing on the menu that follows.
    let any = std::mem::take(&mut s.any_press);
    if list.is_empty() && lyt::title_tap(frame).is_some() {
        spend_held(s);
        if any && !s.title_go {
            log_input(|| format!("menu: title, any key, frame {frame}"));
            s.title_go = true;
        }
        // Tapped again until the game takes it: while the title fades in it
        // ignores touches.
        if s.title_go && s.taps.is_empty() {
            s.taps.push((frame, 0, 240.0, 200.0));
            s.taps.push((frame + 3, 3, 240.0, 200.0));
        }
    } else {
        s.title_go = false;
    }
    // The difficulty screen, the options pages: the next press waiting.
    if difficulty_arrows(btns).is_none() && options::ok(btns).is_none() {
        s.presses.clear();
    } else if s.taps.is_empty() && !s.presses.is_empty() {
        let b = s.presses.remove(0);
        queue_press(s, frame, &b);
    }
    let confirm = down(s, &[K::Return, K::KpEnter, K::Space], &[Button::A]);
    let clicked_at = s.released.take();
    let clicked = clicked_at.is_some_and(|p| inside(achievements_ui::BUTTON_RECT, p.from) && inside(achievements_ui::BUTTON_RECT, p.at));
    let confirm = pressed(s, "confirm", confirm);
    if s.button_on && (clicked || confirm && cur.is_some_and(|b| b.name == achievements_ui::BUTTON)) {
        press_sound(s, frame);
        // The box is on the button when the list closes.
        s.focus = list.iter().find(|b| b.name == achievements_ui::BUTTON).map(|b| b.centre());
        s.focus_name = None;
        open_over(h, c, s, frame, Over::Achievements);
        return;
    }
    // The entry of the Recomp settings, in both Options menus.
    let entry = list.iter().find(|b| b.name == lyt::SETTINGS).map(|b| b.rect);
    let clicked = clicked_at.zip(entry).is_some_and(|(p, r)| inside(r, p.from) && inside(r, p.at));
    if entry.is_some() && (clicked || confirm && cur.is_some_and(|b| b.name == lyt::SETTINGS)) {
        press_sound(s, frame);
        // The box is on it when the page closes.
        s.focus = entry.map(|r| (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0));
        s.focus_name = Some(lyt::SETTINGS.into());
        let auto = h.gfx.as_ref().map_or(1, |g| {
            let (w, h) = g.window.desktop_size();
            crate::gfx::auto_scale(w, h)
        });
        s.set = OnSettings { auto, stale: true, entry_down: now + ENTRY_DOWN, ..OnSettings::default() };
        s.set.hold.spend();
        s.set.sel = settings_view(h, s).first();
        open_over(h, c, s, frame, Over::Settings);
        return;
    }
    let a = down(s, &[], &[Button::A]);
    if pressed(s, "slider_a", a) && on_page.is_some_and(|p| a_on_slider(s, p)) {
        pad_click(h, c, s, ClickBy::A, frame);
    }
    if confirm && !s.map.on {
        match cur {
            // (A slider and arrows have left and right; an options page that is
            // coming or going has nothing.)
            Some(b) if matches!(b.kind, lyt::Kind::Level | lyt::Kind::Arrows) => {}
            None if page.is_some() => {}
            Some(b) => {
                log_input(|| format!("menu: press {} ({}), frame {frame}", b.name, b.root));
                let b = b.clone();
                press_in_turn(s, frame, &b);
            }
            // No buttons: touch anywhere.
            None => {
                log_input(|| format!("menu: tap the screen, frame {frame}"));
                s.taps.push((frame, 0, 240.0, 200.0));
                s.taps.push((frame + 3, 3, 240.0, 200.0));
            }
        }
    }
    // The take / message windows: E (the gameplay action key) presses the
    // checkmark / arrow, as A and Enter do.
    // (The player's action button, on a controller too, unless it is one the
    // menus need: B stays No.)
    let action = bindings::SETS.into_iter().any(|set| s.binds.of(set).takes_now().any(|b| fresh(s, b, Group::Play)));
    if pressed(s, "window_action", action) || acted {
        if let Some(b) = btns.iter().find(|b| is_primary(btns, b)) {
            log_input(|| format!("menu: action {} ({}), frame {frame}", b.name, b.root));
            let b = b.clone();
            queue_press(s, frame, &b);
        }
    }
    let back = down(s, &[K::Escape, K::Backspace], &[Button::B]);
    let back = pressed(s, "back", back);
    // A right click does the same, but nothing on the main menu, and never skips a
    // cutscene or message: the button is often still held, or pressed again,
    // from aiming when one starts.
    let right = std::mem::take(&mut s.right_back);
    if back || right {
        if main_menu(btns) {
            if back {
                press_sound(s, frame);
                open_over(h, c, s, frame, Over::Quit);
                return;
            }
        } else if let Some(b) = back_button(btns).filter(|b| back || b.name != lyt::MESSAGE_SKIP) {
            // With what could block it: presses still queued, fingers down.
            let held: Vec<usize> = h.touch.fingers.iter().enumerate().filter(|(_, f)| f.down).map(|(i, _)| i).collect();
            let game = if b.name == lyt::MESSAGE_SKIP { format!(", {}", player::skip_state(h)) } else { String::new() };
            log_input(|| format!("menu: back {} ({}), frame {frame}, {} queued, fingers down {held:?}{game}", b.name, b.root, s.taps.len()));
            let b = b.clone();
            if options::on_page(&b) {
                press_in_turn(s, frame, &b);
            } else {
                queue_press(s, frame, &b);
            }
        }
    }
    // OK: Menu presses the screen's OK.
    let ok = down(s, &[], &[Button::Start]);
    if pressed(s, "ok", ok) {
        if let Some(b) = btns.iter().find(|b| b.name == "BtnOK" && b.enabled) {
            log_input(|| format!("menu: OK ({}), frame {frame}", b.root));
            let b = b.clone();
            press_in_turn(s, frame, &b);
        }
    }
    // Help: the screen's "?" button.
    let did = |s: &State, a: Action| turned.is_some_and(|b| places(s, a).any(|p| p == b));
    let help = act_down(s, Action::Help);
    if pressed(s, "help", help) || did(s, Action::Help) {
        if let Some(b) = btns.iter().find(|b| b.name == "BtnHelp" && b.enabled) {
            log_input(|| format!("menu: help ({}), frame {frame}", b.root));
            let b = b.clone();
            queue_press(s, frame, &b);
        }
    }
    // The inventory's item menu: its commands' own keys / buttons.
    for (act, action, name) in ITEM_ACTS {
        let d = act_down(s, action);
        if pressed(s, name, d) || did(s, action) {
            if let Some(b) = btns.iter().find(|b| b.name == name && b.enabled) {
                log_input(|| format!("menu: {act:?} ({}), frame {frame}", b.root));
                let b = b.clone();
                queue_press(s, frame, &b);
            }
        }
    }
    // The "Take ...?" window: Use's own key. Last: pressed together with
    // another one (or a click), that one counts.
    let using = btns.iter().find(|b| b.root == lyt::TAKE_WINDOW && b.name == lyt::TAKE_USE && b.enabled && !s.away);
    let key = using.and_then(|_| use_held(s));
    let notch = turned.is_some_and(|b| s.binds.keyboard.uses_now(false).contains(&b));
    if s.use_wait.pass(now, using.map(|b| b.rect), key.is_some() || notch) {
        if let Some(b) = using.filter(|_| s.taps.is_empty() && !h.touch.fingers.iter().any(|f| f.down)) {
            log_input(|| format!("menu: use {} ({}), frame {frame}", b.name, b.root));
            queue_press(s, frame, b);
            if let Some(key) = key {
                spend_use(s, key);
            }
        }
    }
    // Pages (the inventory's categories): a sideways swipe across the list.
    let (prev, next) = (act_down(s, Action::PrevPage), act_down(s, Action::NextPage));
    let p_prev = pressed(s, "page_prev", prev) || did(s, Action::PrevPage);
    let p_next = pressed(s, "page_next", next) || did(s, Action::NextPage);
    if p_prev || p_next {
        if let Some(b) = btns.iter().find(|b| b.kind == lyt::Kind::Page && b.enabled) {
            log_input(|| format!("menu: {} page ({}), frame {frame}", if p_next { "next" } else { "previous" }, b.root));
            queue_swipe(s, frame, if p_next { -1.0 } else { 1.0 });
        } else if let Some(b) = btns.iter().find(|b| b.name == lyt::MODE && b.enabled) {
            // The chapter lists: Story / Mercenaries (one button, both keys).
            log_input(|| format!("menu: mode ({}), frame {frame}", b.root));
            let b = b.clone();
            queue_press(s, frame, &b);
        } else if let Some([dec, inc]) = difficulty_arrows(btns) {
            for (b, _) in [(dec, p_prev), (inc, p_next)].into_iter().filter(|e| e.1) {
                log_input(|| format!("menu: difficulty {}, frame {frame}", b.name));
                press_in_turn(s, frame, b);
            }
            // The Auto-aim switch is only there on the easiest: one harder
            // takes it away, so the box leaves it now, not a step after it.
            if p_next && cur.is_some_and(|b| b.kind == lyt::Kind::Toggle) {
                s.focus = list.iter().find(|b| b.name == "BtnOK").map(|b| b.centre());
            }
        }
    }
    map_drag(h, c, s);
    play_taps(h, c, s, frame);
}

/// The entry looks pressed this long when a key or button presses it (s).
const ENTRY_DOWN: f64 = 0.12;

/// The wheel's notch, taken from the lists if it is a press of one of `acts`.
fn take_notch(s: &mut State, acts: &[Action]) -> Option<Bind> {
    let b = notch(s).filter(|&b| acts.iter().any(|&a| places(s, a).any(|p| p == b)))?;
    s.wheel = Notches::default();
    Some(b)
}

/// The Map page comes or goes (its help over it too): what is held then does
/// nothing until it is let go.
fn turn_map(h: &mut Host, c: &mut Cpu, s: &mut State, on: bool) {
    if s.map.a_drags {
        hold(h, c, PRESS, false, (0.0, 0.0));
    }
    s.map = OnMap { on, stick_stale: true, lt_stale: true, rt_stale: true, ..OnMap::default() };
    map::forget();
    spend_held(s);
    (s.press, s.released) = (None, None);
    s.wheel = Notches::default();
    s.focus = None;
}

/// The zoom keys held: "+" (or "=", its key without Shift) 1, "-" -1, by what
/// the key prints, wherever the layout has it, and the number pad's.
fn zoom_keys(s: &State) -> f32 {
    let held = s.keys.iter().filter(|k| !s.stale_keys.contains(k));
    let (mut more, mut less) = (false, false);
    for &k in held {
        match (k, crate::window::prints(k)) {
            (K::KpPlus, _) | (_, Some('+' | '=')) => more = true,
            (K::KpMinus, _) | (_, Some('-')) => less = true,
            _ => {}
        }
    }
    more as i32 as f32 - less as i32 as f32
}

/// The map's direction (right, down; length up to 1): W A S D, arrows, D-pad
/// and the left stick, whose tilt is the speed.
fn map_dir(s: &State) -> (f32, f32) {
    let on = |b: Button, k: K, w: K| down(s, &[k, w], &[b]) as i32 as f32;
    let (sx, sy) = if s.map.stick_stale { (0.0, 0.0) } else { dead_zone(s.stick) };
    let tilt = sx.hypot(sy);
    let k = if tilt > 0.0 { ((tilt - DEAD_ZONE) / (MAP_FULL_TILT - DEAD_ZONE)).min(1.0) / tilt } else { 0.0 };
    let x = on(Button::DPadRight, K::Right, K::D) - on(Button::DPadLeft, K::Left, K::A) + sx * k;
    let y = on(Button::DPadDown, K::Down, K::S) - on(Button::DPadUp, K::Up, K::W) + sy * k;
    let l = x.hypot(y).max(1.0);
    (x / l, y / l)
}

/// The Map page: what is held goes to map.rs, which moves the map and zooms.
fn map_input(s: &mut State, frame: u64, btns: &[lyt::Btn], now: f64) {
    s.map.stick_stale &= dead_zone(s.stick) != (0.0, 0.0);
    s.map.lt_stale &= s.lt > MAP_TRIGGER;
    s.map.rt_stale &= s.rt > MAP_TRIGGER;
    let trigger = |v: f32, stale: bool| if stale { 0.0 } else { ((v - MAP_TRIGGER) / (1.0 - MAP_TRIGGER)).max(0.0) };
    // (A trigger by how far it is pressed, anything else at full speed.)
    let speed = |s: &State, a: Action| {
        let of = places(s, a).map(|b| match b {
            Bind::LeftTrigger => trigger(s.lt, s.map.lt_stale),
            Bind::RightTrigger => trigger(s.rt, s.map.rt_stale),
            b => fresh(s, b, Group::Menus) as i32 as f32,
        });
        of.fold(0.0, f32::max)
    };
    let mut zoom = speed(s, Action::MapIn) - speed(s, Action::MapOut) + zoom_keys(s);
    let way = notch(s).map_or(0, |b| wheel_way(s, b, Action::MapIn, Action::MapOut));
    let mut notches = std::mem::take(&mut s.wheel).n.abs() * way;
    // A clicks where the controller's pointer is, once the right stick has
    // shown it: "?", "+" and "-", or it drags the map or the knob.
    let a = down(s, &[], &[Button::A]);
    s.map.points |= dead_zone(s.rstick) != (0.0, 0.0) || s.hover.is_some();
    let at = s.mouse_at.filter(|_| s.map.points && s.pointer_on && s.scheme == Scheme::Controller);
    if let (true, Some(p)) = (pressed(s, "map_click", a), at) {
        s.map.a_on = map::button_at(p);
        if let Some(b) = btns.iter().find(|b| b.name == "BtnHelp" && b.enabled && inside(b.rect, p)) {
            log_input(|| format!("menu: help (pointer), frame {frame}"));
            queue_press(s, frame, b);
        } else if s.map.a_on == 0 && s.taps.is_empty() {
            s.map.a_drags = map::in_use(frame) && map::drags_at(p);
        }
    }
    if !a {
        s.map.a_on = 0;
    }
    // "+" and "-", with the mouse, a finger or A: a notch, then on and on
    // while it is held there.
    let press = s.press.map(|p| (map::button_at(p.from), map::button_at(p.at)));
    let press = press.or((s.map.a_on != 0).then(|| (s.map.a_on, at.map_or(0, map::button_at))));
    match (press, s.map.since) {
        (Some((from, _)), None) => {
            notches += from;
            s.map.since = Some(now);
        }
        (Some((from, on)), Some(t)) if from == on && now - t >= MAP_HOLD => zoom += from as f32,
        (Some(_), _) => {}
        (None, since) => {
            // (Down and up since the last pass.)
            if let (None, Some(p)) = (since, s.released) {
                notches += map::button_at(p.from);
            }
            s.map.since = None;
        }
    }
    map::ask(map_dir(s), zoom.clamp(-1.0, 1.0), notches as f32 * map::NOTCH);
}

/// A held with the pointer on the map or the knob: a finger there. Lifted
/// before any press of the port's own, which uses the same finger.
fn map_drag(h: &mut Host, c: &mut Cpu, s: &mut State) {
    if !s.map.a_drags {
        return;
    }
    let on = s.map.on && down(s, &[], &[Button::A]) && s.taps.is_empty();
    hold(h, c, PRESS, on, s.mouse_at.unwrap_or(POINTER_START));
    s.map.a_drags = on;
}

/// The menu's drawing: the actions bar, the keys of the message windows, the
/// title's line, the port's round button and window, the pointer.
fn menu_draw(h: &mut Host, s: &mut State, frame: u64, btns: &[lyt::Btn], quit: bool, waits: bool) {
    let now = h.ui.now();
    let mut list = focus_list(btns, s);
    if waits {
        list.clear();
    }
    let cur = s.focus.and_then(|f| resolve(&list, f));
    if !waits {
        s.box_on = cur.map(|b| part(b).to_string());
    }
    // The actions bar: what this screen really has (actions.rs puts it in order).
    let has = |n: &str| btns.iter().any(|b| b.name == n && b.enabled);
    let mut acts = Vec::new();
    let arrows = difficulty_arrows(btns);
    if arrows.is_some() {
        acts.push(Act::Difficulty);
    }
    // (With its "?": not while the help is still closing.)
    if s.map.on && has("BtnHelp") {
        acts.push(Act::MoveMap);
    }
    if !list.is_empty() {
        acts.push(match cur {
            Some(b) if b.name == "BtnNext" => Act::Next,
            Some(b) if b.kind == lyt::Kind::Level => Act::Adjust,
            Some(b) if b.kind == lyt::Kind::Arrows || b.name == "SwtFlip" => Act::Change,
            _ => Act::Select,
        });
    }
    if quit {
        acts.push(Act::Quit);
    } else if let Some(b) = back_button(btns) {
        acts.push(if b.name == "BtnSkip" { Act::Skip } else { Act::Back });
    }
    if has("BtnHelp") {
        acts.push(Act::Help);
    }
    // (On the options pages it is what Back does.)
    if has("BtnOK") && options::ok(btns).is_none() {
        acts.push(Act::Ok);
    }
    for (act, _, name) in ITEM_ACTS {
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
    lyt::keep_clear(actions::rect(s.scheme, &acts), actions::whole(&acts));
    // The port's window: the menu's own bar and box give way to its.
    let over = s.over_fade.go(now, s.over_open);
    if over <= 0.0 && !s.over_open {
        s.over = None;
        s.custom = None;
    }
    // (The pause menu's case, count and money would show under the page.)
    lyt::hide_strip(if s.over == Some(Over::Settings) { over } else { 0.0 });
    let under = 1.0 - over;
    let mut ui: Vec<crate::gfx::Ui> = actions::frame(s.scheme, &acts).into_iter().map(|u| u.faded(under)).collect();
    let mut focus = cur.filter(|_| !s.box_hidden).map(|b| b.rect);
    // "Take ...?": the keys are in front of the box's line.
    if take.iter().any(|b| b.name == lyt::TAKE_CANCEL) {
        ui.extend(focus.take().map(|r| crate::gfx::Ui::Select(r, 1.0)));
    }
    let with_use = take.iter().any(|b| b.name == lyt::TAKE_USE);
    for b in take {
        let back = || match s.scheme {
            Scheme::Controller => Glyph::Face("B"),
            Scheme::Keyboard => Glyph::key("Esc"),
        };
        let key = match b.name.as_str() {
            _ if is_primary(btns, b) => Some(glyphs::take(s.scheme)),
            lyt::TAKE_USE => glyphs::use_item(s.scheme),
            lyt::TAKE_CANCEL | lyt::MESSAGE_SKIP => Some(back()),
            _ => None,
        };
        let (cx, cy) = b.centre();
        ui.extend(key.into_iter().flat_map(|k| k.at((cx, cy + b.rect[3] / 2.0 + TAKE_KEY_GAP), TAKE_KEY)));
        // With three of them a word says what each does.
        let [using, taking, leaving] = lyt::take_words(lyt::language(h));
        let word = match b.name.as_str() {
            lyt::TAKE_USE => using,
            lyt::TAKE_GET => taking,
            lyt::TAKE_CANCEL => leaving,
            _ => continue,
        };
        if with_use {
            ui.extend(actions::tag(word, (cx, cy + b.rect[3] / 2.0 + TAKE_WORD_GAP), TAKE_WORD));
        }
    }
    // The difficulty screen: each arrow's key beside it.
    if let Some([dec, inc]) = arrows {
        let cy = dec.centre().1;
        for (a, x, side) in [(Action::PrevPage, dec.rect[0], -1.0), (Action::NextPage, inc.rect[0] + inc.rect[2], 1.0)] {
            if let Some(g) = glyphs::action(s.scheme, a) {
                ui.extend(actions::beside(&g, x, cy, ARROW_KEY_GAP, side, ARROW_KEY));
            }
        }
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
    if let Some(which) = s.over.filter(|_| over > 0.0) {
        use crate::gfx::Ui;
        ui.extend(focus.take().map(|r| Ui::Select(r, under)));
        ui.push(Ui::Rect([0.0, 0.0, 480.0, 320.0], crate::palette::rgba(crate::palette::INK, 0.6 * over)));
        let bar = |acts: &[Act]| actions::frame(s.scheme, acts);
        let window: Vec<Ui> = match which {
            Over::Quit => quit::ui(quit::QUIT, s.quit_yes).into_iter().chain(bar(&[Act::Select, Act::Back])).collect(),
            Over::Achievements => {
                achievements_ui::list(&achievements::rows(), s.list, s.bar).into_iter().chain(bar(&[Act::Move, Act::Page, Act::Back])).collect()
            }
            Over::Settings => settings_draw(h, s, now),
        };
        ui.extend(window.into_iter().map(|u| u.faded(over)));
    }
    ui.extend(header(h));
    if let Some(g) = h.gfx.as_mut() {
        s.last_row = cur.filter(|b| b.kind == lyt::Kind::Item).map(|b| b.centre());
        g.focus = focus;
        g.ui = ui;
        // The port's pointer where the mouse (or the right stick) last put it
        // (the system cursor is hidden: one pointer on screen). Keyboard and
        // mouse: always; controller: once the right stick has moved it.
        // Without the focus the system's own cursor shows instead.
        g.pointer = pointer(s);
        g.window.set_cursor(s.away);
    }
}

/// The Recomp settings page and "Customize controls", from one to the other over
/// the same panel, each with its actions bar.
fn settings_draw(h: &Host, s: &mut State, now: f64) -> Vec<crate::gfx::Ui> {
    use crate::gfx::Ui;
    let shown = s.custom_fade.go(now, s.custom_on);
    if shown <= 0.0 && !s.custom_on {
        s.custom = None;
    }
    let mut ui = settings_ui::plate();
    let mut add = |a: f32, part: Vec<Ui>| ui.extend(part.into_iter().map(|u| u.faded(a)));
    if shown < 1.0 {
        let view = settings_view(h, s);
        let page = settings_ui::ui(&view, s.set.sel, s.scheme);
        add(1.0 - shown, page.into_iter().chain(actions::frame(s.scheme, &settings_ui::acts(&view, s.set.sel))).collect());
    }
    let Some(page) = s.custom.as_ref() else { return ui };
    // The question over it: its box and bar give way.
    let ask = s.ask_fade.go(now, page.asks());
    add(shown, page.ui(now, 1.0 - ask));
    if !page.asks() {
        add(shown * (1.0 - ask), actions::frame(s.scheme, &page.acts()));
    }
    if ask > 0.0 {
        add(shown * ask, vec![Ui::Rect([0.0, 0.0, 480.0, 320.0], crate::palette::rgba(crate::palette::INK, 0.6))]);
        add(shown * ask, page.question_ui());
        if page.asks() {
            add(shown * ask, actions::frame(s.scheme, &page.acts()));
        }
    }
    ui
}

/// What B / Esc presses: the back button, else a dialog's No, else a
/// cutscene's Skip, else the "Take ...?" window's return (by its name: never
/// its Use) or the one button of "... taken", else an options page's OK.
fn back_button(btns: &[lyt::Btn]) -> Option<&lyt::Btn> {
    ["BtnBack", "BtnNo", "BtnSkip"]
        .iter()
        .find_map(|n| btns.iter().find(|b| b.name == *n && b.enabled))
        .or_else(|| {
            let named = |n: &str| btns.iter().find(|b| b.root == lyt::TAKE_WINDOW && b.enabled && b.name == n);
            named(lyt::TAKE_CANCEL).or_else(|| named(lyt::TAKE_NEXT))
        })
        .or_else(|| options::ok(btns))
}

/// Controllers connected.
fn pads(h: &Host) -> usize {
    h.gfx.as_ref().map_or(0, |g| g.window.pad_count())
}

/// The scheme notice (notice.rs), on every screen.
fn header(h: &Host) -> Vec<crate::gfx::Ui> {
    notice::frame(h.ui.now(), pads(h))
}

/// Gameplay's own drawing: the controls picture (F1 / View) and the scheme
/// notice. (The interact prompt's key: gfx.rs `present`.)
fn gameplay_ui(h: &mut Host, s: &mut State) {
    lyt::keep_clear(None, false);
    if let Some(g) = h.gfx.as_mut() {
        g.pointer = None;
    }
    let mut ui = Vec::new();
    // Top left: the game's "?" with F1 / View under it (the controls
    // picture). Neither when the player gave it no button.
    let (c, r) = (HELP_AT, HELP_SIZE / 2.0);
    if let Some(g) = glyphs::action(s.scheme, Action::Picture) {
        ui.push(crate::gfx::Ui::Icon([c.0 - r, c.1 - r, HELP_SIZE, HELP_SIZE], crate::textures::ICON_HELP, HELP_TINT));
        // (A wide key stays on the screen.)
        let x = c.0.max(g.w() / 2.0 * HELP_KEY / glyphs::PROMPT + 2.0);
        ui.extend(g.at((x, c.1 + r + HELP_KEY_GAP), HELP_KEY));
    }
    // Looking through a scope: it zooms (the controls are on the picture).
    let zoom = s.zoom_bar.go(h.ui.now(), player::scoped());
    if zoom > 0.0 {
        ui.extend(actions::frame(s.scheme, &[Act::Zoom]).into_iter().map(|u| u.faded(zoom)));
    }
    ui.extend(controls::frame(h.ui.now(), s.scheme));
    ui.extend(header(h));
    if let Some(g) = h.gfx.as_mut() {
        g.ui = ui;
    }
}

/// Scripted keys / buttons / axes (`--key`) due at presented frame `frame`, as
/// window events (the run loop adds them to the real ones, so a scripted press
/// does exactly what a real one does, a movie skip included).
pub fn due_script(frame: u64, window: &crate::window::Window) -> Vec<Input> {
    crate::window::unplug_test_pad(frame);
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
            Scripted::MouseButton(b, d) => Input::MouseButton(b, d),
            Scripted::MouseMove(x, y) => Input::MouseDelta(x, y),
            // These go through SDL's queue: the window reads them at the
            // next pass, as real ones.
            Scripted::Wheel(y) => {
                crate::window::fake::wheel(y);
                continue;
            }
            Scripted::Press(touch, phase, x, y) => {
                let (px, py, w, h) = window.picture();
                crate::window::fake::press(touch, phase, px + x / 480.0 * w, py + y / 320.0 * h);
                continue;
            }
            Scripted::SteamMouse(x, y) => {
                crate::window::fake::moved(x, y);
                continue;
            }
            Scripted::SteamPoint(x, y) => {
                let (px, py, w, h) = window.picture();
                crate::window::fake::steam_point(px + x / 480.0 * w, py + y / 320.0 * h);
                continue;
            }
            Scripted::SteamClick(down) => {
                crate::window::fake::steam_click(down);
                continue;
            }
            Scripted::TrackpadPress(down) => {
                crate::window::fake::trackpad_press(down);
                continue;
            }
            Scripted::Trackpad(pad, at) => {
                crate::window::fake::trackpad(pad, at);
                continue;
            }
            Scripted::RightStick(x, y) => {
                crate::window::fake::right_stick(x, y);
                continue;
            }
            Scripted::BackButton(n, down) => {
                crate::window::fake::back_button(n, down);
                continue;
            }
            Scripted::SteamMenu(open) => {
                crate::window::fake::steam_menu(open);
                continue;
            }
            Scripted::Away(away) => {
                crate::window::fake::focus(!away);
                continue;
            }
        });
    }
    out
}

/// The hidden back and store buttons can't be clicked by accident: a press on
/// one is dropped, with its moves and its release.
fn blocked(s: &mut State, phase: u32, at: Option<(f32, f32)>, frame: u64) -> bool {
    if phase == 0 {
        // (A new press: what an earlier one left, a window that opened, is over.)
        let on_back = |b: &lyt::Btn| (b.name == lyt::BACK || b.name == lyt::STORE) && b.enabled && at.is_some_and(|q| inside(b.rect, q));
        s.mouse_blocked = !player::in_gameplay(frame) && lyt::buttons().iter().any(on_back);
    }
    let b = s.mouse_blocked;
    if phase == 3 {
        s.mouse_blocked = false;
    }
    b
}

/// A press that is the port's own: on its round button, its entry in the
/// Options menus, the Map page's painted "+" and "-", or anywhere while one of
/// its windows is open. The game doesn't get it (nor its moves and release).
fn own_press(s: &mut State, touch: bool, phase: u32, at: Option<(f32, f32)>) -> bool {
    let at = at.unwrap_or((-1.0, -1.0));
    if phase == 0 {
        let entry = || lyt::buttons().iter().any(|b| b.name == lyt::SETTINGS && b.enabled && inside(b.rect, at));
        let own = s.over_open || s.button_on && inside(achievements_ui::BUTTON_RECT, at) || s.map.on && map::button_at(at) != 0 || entry();
        let custom = s.custom.as_ref().filter(|_| s.over_open && s.custom_on);
        let (on_bar, top) = match custom {
            Some(page) => (customize::on_bar(page.tab(), at), page.top()),
            None => (s.over_open && s.over == Some(Over::Achievements) && achievements_ui::on_bar(at, achievements::LIST.len()), s.list.top),
        };
        s.press = own.then_some(Press { touch, from: at, at, top, on_bar });
        return s.press.is_some();
    }
    let Some(p) = s.press.as_mut() else { return false };
    p.at = at;
    if phase == 3 {
        s.released = s.press.take();
    }
    true
}

/// What the screen allows the achievement notice now.
fn notice_screen(h: &Host, s: &mut State, frame: u64) -> Screen {
    let btns = lyt::buttons();
    let has = |n: &str| btns.iter().any(|b| b.name == n && b.enabled);
    // A cutscene or a message of the game's: its Next / Skip.
    let said = btns.iter().any(|b| b.enabled && (b.root == lyt::TAKE_WINDOW || b.root == lyt::MESSAGE_WINDOW || b.root == lyt::EVENT || b.name == lyt::MESSAGE_SKIP));
    let gameplay = player::in_gameplay(frame);
    let main_menu = main_menu(&btns);
    // The menus during a mission are the pause menu's, until its results (a
    // page with Next, or Retry) or another menu.
    if gameplay {
        s.in_mission = true;
    } else if main_menu || !said && has("BtnNext") || has("BtnRetry") || has("BtnStart") || has(lyt::MODE) {
        s.in_mission = false;
    }
    if h.ui.movie.is_some() || s.over.is_some() || said || s.pause_ask {
        return Screen::Busy;
    }
    if gameplay {
        if controls::shown() {
            return Screen::Busy;
        }
        if !s.away && (s.knife_up || player::weapon_up()) {
            return Screen::Aiming;
        }
    } else if s.in_mission || !btns.iter().any(|b| b.enabled) || main_menu && !s.button_on {
        return Screen::Busy;
    }
    // (After the others: leaving the window in gameplay opens the pause menu,
    // and a notice must not stay over it.)
    if s.away {
        return Screen::Away;
    }
    Screen::Free { main_menu, gameplay, taken: lyt::taken() }
}

/// The achievement notice, over everything but the pointer.
fn achievement_notice(h: &mut Host, s: &mut State, frame: u64) {
    let screen = notice_screen(h, s, frame);
    let mut new = achievements::take_new();
    // RecompLauncher shows them: hidden here, written down as shown. Checked
    // when they would show (found at start, they wait for the main menu, long
    // after the launcher's answer), so a launcher that never answers loses none.
    if crate::launcher::quiet() {
        let gone = s.note.hand_over(&mut new);
        if !gone.is_empty() {
            println!("achievements: shown by the launcher, not here: {gone:?}");
            achievements::notified(&gone);
        }
    }
    let did = s.note.frame(h.ui.now(), new, &screen);
    if did.shown {
        s.sounds.push((frame, SOUND_TAKEN));
        log_input(|| format!("achievement notice up, frame {frame}"));
    }
    if !did.finished.is_empty() {
        achievements::notified(&did.finished);
    }
    if let Some(g) = h.gfx.as_mut() {
        g.ui.extend(s.note.ui());
    }
}

/// Nothing is held on the controller any more (the focus was lost, or it was
/// unplugged: its releases won't come).
fn let_go_pad(s: &mut State) {
    s.pad.clear();
    s.stick = (0.0, 0.0);
    s.rstick = (0.0, 0.0);
    s.lt = 0.0;
    s.rt = 0.0;
    toggle_off(s, Set::Controller);
}

/// A mouse button went down: whether it fires (or slashes): it is one of the
/// fire buttons and the mouse aims, or its aim button went down just before.
fn mouse_fires(s: &mut State, b: Mouse, in_game: bool) -> bool {
    let set = Set::Keyboard;
    let fires = in_game && s.binds.of(set).has(Action::Fire, Bind::Mouse(b));
    if fires && (mouse_aiming(s) || !s.aims[set as usize].down && aim_down(s, set)) {
        s.mouse_fire.insert(b);
        return true;
    }
    false
}

/// The buttons were changed: the aim is off, and what is held does nothing
/// until it is let go.
fn take_bindings(s: &mut State) {
    let new = bindings::now();
    if *new == *s.binds {
        return;
    }
    for set in bindings::SETS {
        let (old, new) = (s.binds.of(set), new.of(set));
        if old.places(Action::Aim) != new.places(Action::Aim) || old.aim_mode() != new.aim_mode() {
            toggle_off(s, set);
            let a = &mut s.aims[set as usize];
            (a.down, a.spent) = (true, true);
        }
    }
    s.binds = new;
    spend_held(s);
}

/// Window events and scripted input: called by the run loop on every pass.
pub fn pump(h: &mut Host, c: &mut Cpu, events: Vec<Input>) {
    let mut guard = STATE.lock().unwrap();
    let s = guard.get_or_insert_with(State::default);
    let frame = h.gfx.as_ref().map_or(0, |g| g.frames);
    let now = h.ui.now();
    bindings::test_change(frame, now);
    take_bindings(s);
    for e in events {
        if capturing(s) && custom_event(s, &e, frame, now) {
            continue;
        }
        match e {
            Input::Key(k, true, _) => {
                INPUT_LOG.lock().unwrap().keys += 1;
                log_input(|| format!("key {} down, frame {frame}", k.name()));
                s.any_press |= title_key(k, &s.keys);
                s.keys.insert(k);
                notice::used(Scheme::Keyboard, now);
            }
            Input::Key(k, false, _) => {
                s.keys.remove(&k);
            }
            Input::Pad(b, true, d) => {
                INPUT_LOG.lock().unwrap().buttons += 1;
                log_input(|| format!("controller {b:?} down, frame {frame}"));
                s.any_press |= title_button(b);
                s.pad.insert(b);
                s.pad_kind.insert(b, d);
                notice::used(Scheme::Controller, now);
                // With Steam's pad in the Deck's place, the trackpad's press
                // is the right stick's (Steam's gamepad layouts).
                if b == Button::RightStick && trackpad::steams_pad() {
                    pad_click(h, c, s, ClickBy::Trackpad, frame);
                }
            }
            Input::Pad(b, false, _) => {
                s.pad.remove(&b);
                if b == Button::RightStick {
                    pad_let_go(h, c, s, ClickBy::Trackpad, frame);
                }
            }
            Input::PadClick(true) => {
                INPUT_LOG.lock().unwrap().buttons += 1;
                log_input(|| format!("controller right trackpad pressed, frame {frame}"));
                s.any_press = true;
                notice::used(Scheme::Controller, now);
                pad_click(h, c, s, ClickBy::Trackpad, frame);
            }
            Input::PadClick(false) => pad_let_go(h, c, s, ClickBy::Trackpad, frame),
            Input::Axis(a, v) => {
                // A stick past the dead zone, a trigger past half way.
                let trigger = matches!(a, Axis::TriggerLeft | Axis::TriggerRight);
                if v.unsigned_abs() as f32 > 32767.0 * if trigger { 0.5 } else { DEAD_ZONE } {
                    notice::used(Scheme::Controller, now);
                }
                // A trigger is a button to the title's "Press any key".
                let before = s.lt.max(s.rt);
                axis(s, a, v);
                s.any_press |= trigger && before <= 0.5 && s.lt.max(s.rt) > 0.5;
            }
            Input::MouseButton(b, d) => {
                let in_game = player::in_gameplay(frame);
                if d {
                    s.mouse.insert(b);
                    mouse_fires(s, b, in_game);
                } else {
                    s.mouse.remove(&b);
                    s.mouse_fire.remove(&b);
                }
                if b == Mouse::Right {
                    // A new press in a menu: back (one held from gameplay isn't).
                    s.right_back = d && !in_game;
                }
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
            Input::Swipe(x, y) => {
                s.swipe.0 += x;
                s.swipe.1 += y;
            }
            Input::PadTap(b) => s.pad_tap = Some(b),
            Input::Wheel(w) => {
                notice::used(Scheme::Keyboard, now);
                s.wheel.n = (s.wheel.n + w.n).clamp(-6, 6);
                s.wheel.steps = (s.wheel.steps + w.steps).clamp(-6, 6);
            }
            Input::Mouse(p, x, y) => {
                // (The Deck's trackpad, when Steam has the controller: the
                // prompts stay the controller's.)
                if !(trackpad::steams_pad() && s.scheme == Scheme::Controller) {
                    notice::used(Scheme::Keyboard, now);
                }
                if p == 0 {
                    let g = player::in_gameplay(frame);
                    log_input(|| format!("click at ({x:.0}, {y:.0}), {}, frame {frame}", if g { "gameplay (not passed on)" } else { "menu" }));
                }
                s.any_press |= p == 0;
                match p {
                    0 => {
                        s.mouse.insert(Mouse::Left);
                    }
                    3 => {
                        s.mouse.remove(&Mouse::Left);
                    }
                    _ => {}
                }
                let at = touch::window_to_landscape(h, x, y);
                s.hover = at;
                s.mouse_at = at;
                s.pointer_on = true;
                if own_press(s, false, p, at) || blocked(s, p, at, frame) {
                    continue;
                }
                // Left click while the mouse aims (or with the knife out):
                // fire / slash, if it is still a fire button.
                if p == 0 && mouse_fires(s, Mouse::Left, player::in_gameplay(frame)) {
                } else if s.mouse_fire.contains(&Mouse::Left) {
                    if p == 3 {
                        s.mouse_fire.remove(&Mouse::Left);
                    }
                } else if p != 3 && player::in_gameplay(frame) {
                    // Captured (no cursor): a click doesn't touch the HUD. (A
                    // release always goes on: its press may have been in the
                    // menu before; the finger would stay down.)
                } else {
                    let (x, y) = slider_touch(h, s, p, at, (x, y));
                    touch::mouse(h, c, p, x, y);
                }
            }
            // A touchscreen tap: presses what it touches in menus; the
            // prompts, the scheme and the pointer stay as they are. In
            // gameplay nothing (but a finger down from a menu is lifted).
            Input::Tap(p, x, y) => {
                let in_game = player::in_gameplay(frame);
                if p == 0 {
                    log_input(|| format!("touchscreen tap at ({x:.0}, {y:.0}), {}, frame {frame}", if in_game { "gameplay (not passed on)" } else { "menu" }));
                }
                let at = touch::window_to_landscape(h, x, y);
                if own_press(s, true, p, at) || blocked(s, p, at, frame) || (in_game && p != 3) {
                    continue;
                }
                s.any_press |= p == 0;
                if p != 3 {
                    s.hover = at;
                }
                let (x, y) = slider_touch(h, s, p, at, (x, y));
                touch::mouse(h, c, p, x, y);
            }
            Input::Focus(on) => {
                log_input(|| format!("window {} the keyboard focus, frame {frame}", if on { "got" } else { "lost" }));
                s.away = !on;
                if capturing(s) {
                    custom_got(s, Got::Cancel, frame, now);
                }
                s.pause_ask = !on && may_pause() && player::in_gameplay(frame);
                if !on {
                    // Nothing stays held while another window has the keys.
                    s.keys.clear();
                    s.mouse.clear();
                    s.mouse_fire.clear();
                    toggle_off(s, Set::Keyboard);
                    s.mouse_blocked = false;
                    s.right_back = false;
                    s.any_press = false;
                    (s.press, s.released) = (None, None);
                    let_go_pad(s);
                    s.wheel = Notches::default();
                    // A touch down now (a mouse button, a queued menu tap)
                    // would never be lifted: the game would ignore every
                    // other touch, so no button could be pressed any more.
                    s.taps.clear();
                    s.page.drag = None;
                    s.click = None;
                    touch::lift_all(h, c);
                    if let Some(g) = h.gfx.as_mut() {
                        g.window.set_relative(false);
                    }
                }
            }
            Input::PadPlugged(false) => {
                // The last one, and the player was using it: pause.
                if pads(h) == 0 && notice::scheme(1) == Scheme::Controller && may_pause() && player::in_gameplay(frame) {
                    log_input(|| format!("gameplay: controller unplugged, frame {frame}"));
                    s.pause_ask = true;
                }
                if capturing(s) {
                    custom_got(s, Got::Cancel, frame, now);
                }
                notice::disconnected(pads(h), now);
                let_go_pad(s);
                s.use_wait = UseWait::default();
                pad_let_go(h, c, s, ClickBy::Trackpad, frame);
            }
            _ => {}
        }
        if c.halt != 0 {
            return;
        }
    }
    s.scheme = notice::scheme(pads(h));
    note_full_screen(h, s, now);
    settings::tick(now);
    touch::pump_script(h, c);
    player::test_clear(h, c, frame);
    crate::font::poll(h);
    if c.halt != 0 || h.gfx.is_none() {
        return;
    }
    note_let_go(s, now);
    if !down(s, &[], &[Button::A]) {
        pad_let_go(h, c, s, ClickBy::A, frame);
    }
    let in_game = player::in_gameplay(frame);
    if in_game != s.in_game {
        s.in_game = in_game;
        if !in_game {
            player::forget();
        }
        if s.map.on {
            turn_map(h, c, s, false);
        }
        controls::hide();
        spend_held(s);
        s.use_wait = UseWait::default();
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
        if in_game {
            s.button_on = false;
            s.over_open = false;
            s.over = None;
            s.over_fade = Default::default();
            (s.custom, s.custom_on) = (None, false);
            lyt::hide_strip(0.0);
        }
        s.zoom_bar = Fade::default();
    }
    gameplay(h, c, s, frame);
    if c.halt != 0 {
        return;
    }
    if !in_game {
        menu(h, c, s, frame);
    } else {
        s.any_press = false;
        // The wheel steps a scope's zoom: away from the user in, towards
        // the user out (player.rs `zoom`).
        let way = notch(s).map_or(0, |b| wheel_way(s, b, Action::ZoomIn, Action::ZoomOut));
        if way != 0 && player::scoped() {
            player::zoom(way);
            log_input(|| format!("gameplay: wheel zoom {}, frame {frame}", if way > 0 { "in" } else { "out" }));
        }
        s.wheel = Notches::default();
        if !s.taps.is_empty() {
            play_taps(h, c, s, frame);
        }
        gameplay_ui(h, s);
    }
    if c.halt == 0 {
        achievement_notice(h, s, frame);
        // The mission is over, or a cutscene is on: a toggled aim ends.
        if !in_game && (!s.in_mission || lyt::cutscene_up()) {
            bindings::SETS.into_iter().for_each(|set| toggle_off(s, set));
        }
        play_sounds(h, c, s, frame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_takes_any_key() {
        let none = HashSet::new();
        for k in [K::E, K::Escape, K::F1, K::Return, K::Space, K::Up, K::Tab, K::_5, K::Kp0] {
            assert!(title_key(k, &none), "{k:?}");
        }
        for k in [K::LShift, K::RCtrl, K::RAlt, K::LGui, K::PrintScreen, K::VolumeUp, K::Mute, K::MediaPlayPause] {
            assert!(!title_key(k, &none), "{k:?}");
        }
        // Alt+Tab, Cmd+Shift+3: the system's. Shift + a key counts.
        assert!(!title_key(K::Tab, &HashSet::from([K::LAlt])));
        assert!(!title_key(K::_3, &HashSet::from([K::LGui, K::LShift])));
        assert!(title_key(K::A, &HashSet::from([K::LShift])));
        for b in [Button::Start, Button::B, Button::Back, Button::DPadUp, Button::LeftShoulder] {
            assert!(title_button(b), "{b:?}");
        }
        assert!(!title_button(Button::Guide) && !title_button(Button::Misc1));
    }

    #[test]
    fn box_waits_between_two_screens() {
        let btn = |name: &str| lyt::Btn { name: name.into(), root: String::new(), kind: lyt::Kind::Button, enabled: true, rect: [10.0, 10.0, 40.0, 40.0] };
        let (help, equip, start, wrench) = (btn("BtnHelp"), btn("BtnEquip"), btn("BtnStart"), btn("BtnOption"));
        let mut s = State::default();
        // An item's menu: nothing, the help icon, then the options.
        assert!(!settling(&mut s, &[], 1.0));
        assert!(settling(&mut s, &[&help], 1.1));
        assert!(!settling(&mut s, &[&equip], 1.2));
        // A page with nothing else: after a moment it can be chosen.
        assert!(settling(&mut s, &[&help], 2.0));
        assert!(!settling(&mut s, &[&help], 2.5));
        // The wrench (with the box) goes first; a new button doesn't wait.
        s.signature = "BtnStart,BtnOption".into();
        s.box_on = Some("BtnOption".into());
        assert!(!settling(&mut s, &[&start, &wrench], 3.0));
        assert!(settling(&mut s, &[&start], 3.1));
        assert!(!settling(&mut s, &[&start, &equip], 3.15));
        assert!(settling(&mut s, &[&start], 3.2));
        assert!(!settling(&mut s, &[&start], 3.45));
        // The box on another button: that one stays.
        s.box_on = Some("BtnStart".into());
        assert!(!settling(&mut s, &[&start], 4.0));
    }

    #[test]
    fn difficulty_presses_wait_their_turn() {
        let btn = |name: &str, root: &str, enabled| lyt::Btn { name: name.into(), root: root.into(), kind: lyt::Kind::Button, enabled, rect: [10.0, 10.0, 40.0, 40.0] };
        let (dec, inc, ok) = (btn("Dec", lyt::DIFFICULTY, true), btn("Inc", lyt::DIFFICULTY, true), btn("BtnOK", lyt::DIFFICULTY, true));
        let back = btn(lyt::BACK, lyt::DIFFICULTY, true);
        assert!(difficulty_arrows(&[dec.clone(), inc.clone(), ok.clone(), back.clone()]).is_some());
        assert!(difficulty_arrows(&[dec, inc.clone(), ok.clone()]).is_none());
        // Other screens' arrows, and arrows under a dialog.
        assert!(difficulty_arrows(&[btn("Dec", "", true), btn("Inc", "", true), btn(lyt::BACK, "", true)]).is_none());
        assert!(difficulty_arrows(&[btn("Dec", lyt::DIFFICULTY, true), btn("Inc", lyt::DIFFICULTY, false), back]).is_none());
        let mut s = State::default();
        for b in [&inc, &inc, &ok] {
            press_in_turn(&mut s, 10, b);
        }
        assert_eq!(s.taps.len(), 2);
        assert_eq!(s.presses.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Inc", "BtnOK"]);
        // The Auto-aim switch had the box and went: no waiting.
        s.signature = "Inc,SwtAimNavi,BtnOK".into();
        s.box_on = Some("SwtAimNavi".into());
        assert!(!settling(&mut s, &[&inc, &ok], 1.0));
    }

    #[test]
    fn take_window_keys() {
        let btn = |name: &str, x: f32, enabled| lyt::Btn { name: name.into(), root: lyt::TAKE_WINDOW.into(), kind: lyt::Kind::Action, enabled, rect: [x, 200.0, 64.0, 64.0] };
        let name = |v: &[lyt::Btn]| back_button(v).map(|b| b.name.clone());
        let (next, using) = (btn(lyt::TAKE_NEXT, 317.0, false), btn(lyt::TAKE_USE, 189.0, true));
        let (get, cancel) = (btn(lyt::TAKE_GET, 253.0, true), btn(lyt::TAKE_CANCEL, 317.0, true));
        // Back is return, in whatever order they come, and never Use.
        let three = [next.clone(), using.clone(), get.clone(), cancel.clone()];
        assert_eq!(name(&three).as_deref(), Some(lyt::TAKE_CANCEL));
        assert_eq!(name(&[using.clone(), get.clone()]), None);
        assert_eq!(name(&[btn(lyt::TAKE_NEXT, 317.0, true)]).as_deref(), Some(lyt::TAKE_NEXT));
        assert!(!is_primary(&[using.clone()], &using) && is_primary(&three, &get) && !is_primary(&three, &using));
        // The box: Use, the checkmark, return, and no further.
        let list = focusable(&three);
        let go = |from: &lyt::Btn, dx| step(&list, from.centre(), dx, 0).map(|b| b.name.as_str());
        assert_eq!((go(&get, -1), go(&get, 1)), (Some(lyt::TAKE_USE), Some(lyt::TAKE_CANCEL)));
        assert_eq!((go(&using, -1), go(&cancel, 1)), (None, None));
    }

    #[test]
    fn use_waits_for_a_quiet_moment() {
        let at = Some([189.0, 200.0, 64.0, 64.0]);
        for step in [1.0 / 60.0, 1.0 / 40.0, 1.0 / 20.0] {
            // The window slides in, then stands; down at `t` after that.
            let run = |down: &dyn Fn(f64) -> bool| {
                let (mut q, mut used) = (UseWait::default(), Vec::new());
                for i in -20..40 {
                    let t = i as f64 * step;
                    let at = if t < 0.0 { Some([189.0, 200.0 + t as f32, 64.0, 64.0]) } else { at };
                    if q.pass(10.0 + t, at, down(t)) {
                        used.push(t);
                    }
                }
                used
            };
            assert!(run(&|_| true).is_empty());
            assert!(run(&|t| t > 0.1).is_empty());
            // Once for a press that stays down.
            assert_eq!(run(&|t| t > 0.4).len(), 1);
            // Tapped five times a second from before: never.
            assert!(run(&|t| (t + 10.0) % 0.2 < 0.1).is_empty());
            // Too early, then again after a moment.
            assert_eq!(run(&|t| (0.1..0.16).contains(&t) || t > 0.55).len(), 1);
        }
        // One long pass isn't a quiet moment.
        let mut q = UseWait::default();
        q.pass(1.0, at, false);
        assert!(!q.pass(3.0, at, true));
    }

    #[test]
    fn the_trigger_that_used_an_item_does_not_fire() {
        let mut s = State { rt: 1.0, lt: 1.0, ..Default::default() };
        assert_eq!(use_held(&s), Some(Bind::RightTrigger));
        spend_use(&mut s, Bind::RightTrigger);
        spend_held(&mut s);
        assert!(!act_down(&s, Action::Fire) && aim_down(&s, Set::Controller));
        note_let_go(&mut s, 1.0);
        assert!(!act_down(&s, Action::Fire));
        s.rt = 0.0;
        note_let_go(&mut s, 2.0);
        s.rt = 1.0;
        assert!(act_down(&s, Action::Fire));
    }

    #[test]
    fn hidden_button_press_is_dropped_to_its_release() {
        let mut s = State { mouse_blocked: true, ..Default::default() };
        // The moves and the release of a blocked press, then the next one.
        assert!(blocked(&mut s, 1, None, 0));
        assert!(blocked(&mut s, 3, None, 0));
        assert!(!blocked(&mut s, 0, None, 0));
        assert!(!blocked(&mut s, 3, None, 0));
        // A window that opened by key left it: the next press counts.
        s.mouse_blocked = true;
        assert!(!blocked(&mut s, 0, None, 0) && !blocked(&mut s, 3, None, 0));
    }

    #[test]
    fn stick_tilted_for_a_button_does_nothing_until_let_go() {
        let mut s = State { stick: (0.0, 1.0), rstick: (0.0, -1.0), stick_spent: [Some(1.0); 2], menu_t: 1.0, ..Default::default() };
        stick_pointer(&mut s, 1.1, None);
        assert_eq!((menu_dir(&s), s.pointer_on, s.hover), ((0, 0), false, None));
        // The D-pad does.
        s.pad.insert(Button::DPadUp);
        assert_eq!(menu_dir(&s), (0, -1));
        // On its way back it is still spent, in the middle not.
        stick_let_go(&mut s.stick_spent[0], (0.0, 0.7), 2.0);
        stick_let_go(&mut s.stick_spent[0], (0.0, 0.35), 2.1);
        assert_eq!(s.stick_spent[0], Some(2.0));
        stick_let_go(&mut s.stick_spent[0], (0.0, 0.0), 2.2);
        assert_eq!(s.stick_spent, [None, Some(1.0)]);
        // One that rests off the middle, after a moment.
        stick_let_go(&mut s.stick_spent[1], (0.3, 0.0), 1.2);
        assert!(s.stick_spent[1].is_some());
        stick_let_go(&mut s.stick_spent[1], (0.3, 0.0), 1.4);
        assert!(s.stick_spent[1].is_none());
        stick_pointer(&mut s, 1.5, None);
        assert!(s.pointer_on);
    }

    /// Customize controls with the box on an action's first button.
    fn customizing(set: Set, on: Action, waits: bool) -> State {
        let scheme = if set == Set::Controller { Scheme::Controller } else { Scheme::Keyboard };
        let mut s = State { scheme, custom_on: true, over_open: true, menu_t: 1.0, custom: Some(customize::Page::at_action(set, on)), ..Default::default() };
        if waits {
            let k = if set == Set::Controller { Some(Button::A) } else { None };
            s.pad.extend(k);
            s.keys.extend(k.is_none().then_some(K::Return));
            assert!(custom_step(&mut s, true, 0, 1.0).spend && capturing(&s));
            (s.pad, s.keys) = Default::default();
            custom_step(&mut s, true, 0, 2.0);
        }
        s
    }

    /// Something happens to the input, then a pass of the page.
    fn pass(s: &mut State, now: f64, what: &[Input]) -> customize::Did {
        for e in what {
            if capturing(s) && custom_event(s, e, 0, now) {
                continue;
            }
            // (As `pump` does.)
            match *e {
                Input::Key(k, true, _) => _ = s.keys.insert(k),
                Input::Key(k, false, _) => _ = s.keys.remove(&k),
                Input::Pad(b, true, d) => {
                    s.pad.insert(b);
                    s.pad_kind.insert(b, d);
                }
                Input::Pad(b, false, _) => _ = s.pad.remove(&b),
                Input::MouseButton(b, true) => {
                    s.mouse.insert(b);
                    s.right_back = b == Mouse::Right;
                }
                Input::MouseButton(b, false) => _ = s.mouse.remove(&b),
                Input::Wheel(w) => s.wheel = w,
                Input::Axis(a, v) => axis(s, a, v),
                Input::Mouse(p, x, y) => {
                    if p == 0 { s.mouse.insert(Mouse::Left); }
                    if p == 3 { s.mouse.remove(&Mouse::Left); }
                    own_press(s, false, p, Some((x, y)));
                }
                Input::Tap(p, x, y) => _ = own_press(s, true, p, Some((x, y))),
                _ => unreachable!(),
            }
        }
        note_let_go(s, now);
        custom_step(s, true, 0, now)
    }

    fn pad(b: Button) -> Input {
        Input::Pad(b, true, actions::Device::Xbox)
    }

    fn key(k: K) -> Input {
        Input::Key(k, true, false)
    }

    /// "Press a button": a second press with the one it took, before or after it,
    /// in the same pass or the next, does nothing until it is let go.
    #[test]
    fn one_press_at_a_time_on_the_customize_page() {
        let notch = || Input::Wheel(Notches { n: -1, ..Default::default() });
        let stick = |a| Input::Axis(a, 32767);
        let by_pad = || vec![pad(Button::X), pad(Button::Y), pad(Button::B), pad(Button::LeftShoulder), pad(Button::DPadDown), stick(Axis::LeftY), stick(Axis::RightX), stick(Axis::TriggerRight), key(K::Delete), Input::MouseButton(Mouse::Right, true)];
        let by_keys = || vec![key(K::Delete), key(K::Backspace), key(K::R), key(K::Q), key(K::Down), key(K::Return), notch(), Input::MouseButton(Mouse::Right, true), pad(Button::X), pad(Button::B)];
        // What the action has now, so nothing is changed; the others.
        let sets = [
            (Set::Controller, Action::Act, pad(Button::A), by_pad()),
            (Set::Controller, Action::Aim, stick(Axis::TriggerLeft), by_pad()),
            (Set::Controller, Action::ZoomIn, Input::Axis(Axis::RightY, -32767), by_pad()),
            (Set::Keyboard, Action::Act, key(K::E), by_keys()),
            (Set::Keyboard, Action::Aim, Input::MouseButton(Mouse::Right, true), by_keys()),
            (Set::Keyboard, Action::ZoomIn, Input::Wheel(Notches { n: 1, ..Default::default() }), by_keys()),
        ];
        for (set, on, taken, others) in sets {
            for other in others {
                for gap in [0, 1] {
                    // (A trigger or a stick is looked at after the pass's
                    // buttons: the button would be the one it takes. After a
                    // notch nothing is held: what comes later is a new press.)
                    if gap == 0 && matches!(taken, Input::Axis(..)) || gap == 1 && matches!(taken, Input::Wheel(..)) {
                        continue;
                    }
                    let mut s = customizing(set, on, true);
                    let was = s.custom.as_ref().unwrap().rect();
                    let mut dids = Vec::new();
                    if gap == 0 {
                        dids.push(pass(&mut s, 2.1, &[taken.clone(), other.clone()]));
                    } else {
                        dids.push(pass(&mut s, 2.1, &[taken.clone()]));
                        dids.push(pass(&mut s, 2.116, &[other.clone()]));
                    }
                    assert!(!capturing(&s), "{taken:?}");
                    // Held on, long after.
                    for i in 0..60 {
                        dids.push(pass(&mut s, 2.13 + i as f64 / 60.0, &[]));
                    }
                    let page = s.custom.as_ref().unwrap();
                    assert!(dids.iter().all(|d| *d == customize::Did::default()) && page.rect() == was && !s.pointer_on, "{taken:?} and {other:?}, {gap}: {dids:?}");
                }
            }
        }
        // A press that was let go counts again, and so does a new one beside a
        // button that is stuck.
        let mut s = customizing(Set::Controller, Action::Act, true);
        pass(&mut s, 2.1, &[pad(Button::A), pad(Button::LeftShoulder)]);
        let up = |b| Input::Pad(b, false, actions::Device::Xbox);
        pass(&mut s, 2.2, &[up(Button::LeftShoulder), up(Button::A)]);
        assert_eq!(pass(&mut s, 2.22, &[pad(Button::RightShoulder)]).moved, true);
        let mut s = customizing(Set::Controller, Action::Act, true);
        pass(&mut s, 2.1, &[pad(Button::A)]);
        pass(&mut s, 2.7, &[]);
        assert!(pass(&mut s, 2.8, &[pad(Button::RightShoulder)]).moved);
    }

    /// The other order: a press it doesn't take, then the one it takes; a refused
    /// one with another; and the press that begins the wait.
    #[test]
    fn the_press_before_and_the_refused_one() {
        // (On the controllers' page a key isn't taken.)
        let mut s = customizing(Set::Controller, Action::Act, true);
        pass(&mut s, 2.1, &[key(K::Delete), pad(Button::A)]);
        assert!(!capturing(&s) && pass(&mut s, 2.12, &[]) == customize::Did::default());
        // Refused, with another in the same pass or the next, even a cancel.
        for second in [K::E, K::Escape] {
            let mut s = customizing(Set::Keyboard, Action::Act, true);
            pass(&mut s, 2.1, &[key(K::LAlt), key(second)]);
            pass(&mut s, 2.12, &[]);
            assert!(capturing(&s), "{second:?}");
            // Let go and pressed again: it counts.
            pass(&mut s, 2.2, &[Input::Key(K::LAlt, false, false), Input::Key(second, false, false)]);
            pass(&mut s, 2.3, &[key(second)]);
            assert!(!capturing(&s), "{second:?}");
        }
        // A cancel, and what comes with it.
        let mut s = customizing(Set::Controller, Action::Act, true);
        assert_eq!(pass(&mut s, 2.1, &[pad(Button::Start), pad(Button::X)]), customize::Did::default());
        assert_eq!((capturing(&s), pass(&mut s, 2.12, &[pad(Button::B)])), (false, customize::Did::default()));
        // The instant it begins: B, X, right click, a step or a tab with A; Start after it.
        for other in [pad(Button::B), pad(Button::X), pad(Button::Y), pad(Button::RightShoulder), pad(Button::DPadDown), Input::MouseButton(Mouse::Right, true)] {
            let mut s = customizing(Set::Controller, Action::Act, false);
            let was = s.custom.as_ref().unwrap().rect();
            let did = pass(&mut s, 2.0, &[other.clone(), pad(Button::A)]);
            assert!(did.spend && !did.close && capturing(&s) && s.custom.as_ref().unwrap().rect() == was, "{other:?} {did:?}");
            pass(&mut s, 2.02, &[pad(Button::Start)]);
            assert!(capturing(&s), "{other:?}");
        }
        // Held longer, a stuck button doesn't keep the way out shut.
        let mut s = customizing(Set::Controller, Action::Act, false);
        pass(&mut s, 2.0, &[pad(Button::A)]);
        pass(&mut s, 2.8, &[pad(Button::Start)]);
        assert!(!capturing(&s));
    }

    /// Clicks and taps with a press that is taken; a click with the right button.
    #[test]
    fn a_click_with_another_press() {
        let up = |b| Input::Pad(b, false, actions::Device::Xbox);
        for click in [Input::Mouse, Input::Tap] {
            // Outside the panel: that would close the page.
            let mut s = customizing(Set::Controller, Action::Act, true);
            assert_eq!(pass(&mut s, 2.1, &[pad(Button::A), click(0, 2.0, 2.0)]), customize::Did::default());
            assert_eq!(pass(&mut s, 2.12, &[up(Button::A)]), customize::Did::default());
            assert_eq!(pass(&mut s, 2.14, &[click(3, 2.0, 2.0)]), customize::Did::default());
            let mut s = customizing(Set::Controller, Action::Act, true);
            pass(&mut s, 2.1, &[pad(Button::A)]);
            assert_eq!(pass(&mut s, 2.12, &[click(0, 2.0, 2.0), click(3, 2.0, 2.0)]), customize::Did::default());
            // On its own it does.
            pass(&mut s, 2.2, &[up(Button::A)]);
            assert!(pass(&mut s, 2.3, &[click(0, 2.0, 2.0), click(3, 2.0, 2.0)]).close);
        }
        let mut s = customizing(Set::Keyboard, Action::Act, false);
        let r = s.custom.as_ref().unwrap().rect();
        let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        let did = pass(&mut s, 2.0, &[Input::Mouse(0, x, y), Input::Mouse(3, x, y), Input::MouseButton(Mouse::Right, true)]);
        assert!(did.spend && !did.close && capturing(&s), "{did:?}");
    }

    /// The press that answers the reset question isn't the page's behind it.
    #[test]
    fn an_answer_is_not_for_the_page_behind() {
        for (answer, scheme) in [(pad(Button::B), Scheme::Controller), (pad(Button::A), Scheme::Controller), (key(K::Backspace), Scheme::Keyboard), (key(K::Escape), Scheme::Keyboard)] {
            for other in [pad(Button::B), pad(Button::DPadUp), pad(Button::LeftShoulder), key(K::Escape), key(K::Up), key(K::Q), Input::MouseButton(Mouse::Right, true)] {
                for gap in [0, 1] {
                    let mut s = State { scheme, custom_on: true, over_open: true, menu_t: 1.0, custom: Some(customize::Page::with_question(scheme)), ..Default::default() };
                    let mut v = vec![answer.clone()];
                    v.extend((gap == 0).then(|| other.clone()));
                    let first = pass(&mut s, 2.0, &v);
                    assert!(first.spend && !first.close, "{answer:?} {other:?} {first:?}");
                    let was = s.custom.as_ref().unwrap().rect();
                    let v: Vec<Input> = (gap == 1).then(|| other.clone()).into_iter().collect();
                    for i in 1..60 {
                        assert_eq!(pass(&mut s, 2.0 + i as f64 / 60.0, if i == 1 { &v } else { &[] }), customize::Did::default(), "{answer:?} {other:?}, {gap}");
                    }
                    let page = s.custom.as_ref().unwrap();
                    assert!(!page.asking() && page.rect() == was);
                }
            }
        }
    }

    #[test]
    fn second_fire_button_let_go_keeps_firing() {
        let mut s = State::default();
        let mut b = Bindings::default();
        b.keyboard.put(Action::Fire, 1, Bind::Mouse(Mouse::Side1)).unwrap();
        s.binds = std::sync::Arc::new(b);
        s.mouse.insert(Mouse::Right);
        for m in [Mouse::Left, Mouse::Side1] {
            s.mouse.insert(m);
            assert!(mouse_fires(&mut s, m, true));
        }
        s.mouse_fire.remove(&Mouse::Side1);
        assert!(!s.mouse_fire.is_empty());
        s.mouse_fire.remove(&Mouse::Left);
        assert!(s.mouse_fire.is_empty());
    }

    /// The Deck's left trackpad tapped where the aim is, and what lowers a
    /// toggled aim's gun: the game (it stays off) or the port, just before it was
    /// switched on again (it comes up again). One test: the player's state is
    /// one for all.
    #[test]
    fn toggled_aim() {
        let mut s = State::default();
        let mut b = Bindings::default();
        b.controller.put(Action::Aim, 0, Bind::Button(Button::DPadUp)).unwrap();
        s.binds = std::sync::Arc::new(b.clone());
        let tap = Some(Button::DPadUp);
        player::set_state(0);
        // Held, a tap is no aim.
        assert!(!aim_buttons(&mut s, tap, true, false, 1.0));
        b.controller.choose_aim_mode(AimMode::Toggle);
        s.binds = std::sync::Arc::new(b);
        assert!(!aim_buttons(&mut s, Some(Button::DPadDown), true, false, 1.0));
        assert!(aim_buttons(&mut s, tap, true, false, 1.0) && s.aims[0].on);
        player::set_state(2);
        assert!(!toggle_check(&mut s, true, 1.2) && s.aims[0].seen);
        // The game lowers it: off, and no asking again.
        player::set_state(3);
        assert!(!toggle_check(&mut s, false, 1.3) && !s.aims[0].on);
        player::set_state(0);
        assert!(!toggle_check(&mut s, false, 1.4));
        // Off and on again while the gun is still up: it was asked to go down.
        player::set_state(2);
        s.lowering = 2.3;
        assert!(aim_buttons(&mut s, tap, true, true, 2.05) && !s.aims[0].seen);
        assert!(!toggle_check(&mut s, true, 2.1));
        player::set_state(3);
        assert!(!toggle_check(&mut s, false, 2.15) && s.aims[0].on);
        player::set_state(0);
        assert!(toggle_check(&mut s, false, 2.4) && s.aims[0].on);
        // Switched off with a tap.
        s.aim_held = true;
        assert!(!aim_buttons(&mut s, tap, true, true, 3.0) && !s.aims[0].on && s.lower);
        player::set_state(u32::MAX);
    }
}
