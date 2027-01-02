//! The game's window (SDL3), with the small API the GLES layer expects
//! (the same shape as touchHLE's window, see gles/gles1_on_gl2.rs).

use crate::bindings::Mouse;
use crate::no_window::{forced, Cause, Failed};
use crate::wheel::{Notches, Wheel};

#[allow(dead_code)]
pub enum GLVersion {
    GLES11,
    GL21Compat,
}

pub struct GLContext(sdl3::video::GLContext);

impl GLContext {
    pub fn is_current(&self) -> bool {
        self.0.is_current()
    }
}

/// One input event from the window, keyboard or a game controller.
#[cfg_attr(test, derive(Clone, Debug))]
pub enum Input {
    /// Left mouse button: (phase 0 down / 1 move / 3 up, window x, y).
    Mouse(u32, f32, f32),
    /// A finger on a touchscreen (the Steam Deck's), as `Mouse`.
    Tap(u32, f32, f32),
    /// Another mouse button than the left one down / up.
    MouseButton(Mouse, bool),
    /// The mouse wheel turned, or fingers swiped a trackpad.
    Wheel(Notches),
    /// A key went down or up (key repeats are dropped); shift held.
    Key(Scancode, bool, bool),
    /// A controller button went down or up, and the kind of controller it
    /// is on (input.rs maps some buttons per kind).
    Pad(Button, bool, crate::actions::Device),
    /// The left trackpad of a Steam Deck was tapped, towards this side of the
    /// D-pad.
    PadTap(Button),
    /// The right trackpad of a Steam Deck was pressed (true) or let go: the
    /// pointer's click in menus.
    PadClick(bool),
    /// A controller axis moved (-32768..32767; triggers 0..32767).
    Axis(Axis, i16),
    /// The mouse moved with no button held (window x, y).
    Hover(f32, f32),
    /// The mouse moved by (x, y) window units (any buttons; also while the
    /// cursor is captured for mouse aim).
    MouseDelta(f32, f32),
    /// A finger moved on the right trackpad of a Steam Deck, by parts of the
    /// pad (right, down).
    Swipe(f32, f32),
    /// A controller was connected (true) or disconnected (false).
    PadPlugged(bool),
    /// The window got (true) or lost (false) the keyboard focus.
    Focus(bool),
}

/// Player number of this window (`--player=N`, default 1): its own save folder.
pub static PLAYER: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
/// The only controller (index in connection order) that drives this window.
pub static ONLY_PAD: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
/// Start in a window instead of full screen (`--windowed`, test runs,
/// `--player=N`). Alt+Enter switches between the two at any time.
pub static WINDOWED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// SDL's id for the mouse it makes from touchscreen fingers
/// (`SDL_TOUCH_MOUSEID`).
const TOUCH_MOUSE: u32 = u32::MAX;

/// A display mode's size in real pixels (`density` of them per unit: 2 on a
/// Retina Mac), the longer side as the width: the game is always landscape,
/// and a Steam Deck's panel can report itself as portrait.
fn real_pixels(w: i32, h: i32, density: f32) -> (u32, u32) {
    let d = if density > 0.0 { density } else { 1.0 };
    let px = |v: i32| (v.max(1) as f32 * d).round() as u32;
    (px(w.max(h)), px(w.min(h)))
}

/// The picture's aspect ratio (landscape 480 x 320).
const ASPECT: f32 = 480.0 / 320.0;

/// The largest 3:2 rectangle centred in a `w` x `h` area (x, y, width,
/// height): the rest is black bars.
pub fn fit(w: u32, h: u32) -> (f32, f32, f32, f32) {
    let (w, h) = (w as f32, h as f32);
    let (vw, vh) = if w / h > ASPECT { (h * ASPECT, h) } else { (w, w / ASPECT) };
    ((w - vw) / 2.0, (h - vh) / 2.0, vw, vh)
}

pub struct Window {
    _sdl: sdl3::Sdl,
    video_ctx: sdl3::VideoSubsystem,
    window: sdl3::video::Window,
    events: sdl3::EventPump,
    /// None if SDL's gamepad subsystem didn't start.
    controllers: Option<sdl3::GamepadSubsystem>,
    /// Open controllers (kept open so their events arrive), with their ids.
    pads: Vec<(u32, sdl3::gamepad::Gamepad)>,
    pub quit: bool,
    /// The Return key of an Alt+Enter: its key-up is not passed on either.
    alt_enter: Option<Scancode>,
    /// The mouse is captured for mouse aim (`set_relative`).
    relative: bool,
    /// The system cursor is shown (`set_cursor`).
    cursor: bool,
    /// Full screen, or on the way there.
    full: bool,
    /// Full screen: the window's place and size before (restored by
    /// Alt+Enter; elsewhere SDL remembers them).
    #[cfg(windows)]
    windowed_rect: Option<(i32, i32, u32, u32)>,
    /// Event polls so far (RE4_PLUG_PAD counts them).
    polls: u64,
    /// Keys and clicks Steam makes from a Valve controller that is also open
    /// as a gamepad (Steam Deck desktop): dropped (steam_kbm.rs).
    steam_kbm: crate::steam_kbm::SteamKbm,
    /// A Steam Deck's trackpads (trackpad.rs).
    trackpad: crate::trackpad::Trackpad,
    left_pad: crate::trackpad::Tap,
    /// The right one while Steam has the controller (steam_finger.rs).
    finger: crate::steam_finger::Finger,
    reports: crate::steam_finger::Reports,
    /// The back buttons there, and whether the reports can be read.
    backs: crate::steam_finger::Backs,
    has_backs: bool,
    /// The window lost the focus.
    away: bool,
    wheel: Wheel,
    /// When the window opened (steam_kbm's clock).
    opened: std::time::Instant,
}

impl Window {
    /// A window of `w` x `h` pixels.
    /// A push-style 16-bit audio output (the run loop feeds it).
    pub fn open_audio(&self, rate: i32, channels: u8, fill: Fill) -> Result<AudioOut, String> {
        AudioOut::open(&self._sdl, rate, channels, fill)
    }

    pub fn new(title: &str, w: u32, h: u32) -> Result<Window, Failed> {
        // Without the keyboard focus SDL drops the controllers' presses (its
        // default; releases still come). RE:VS let them through, for two
        // windows of its Local Match on one computer: RE4 has no multiplayer.
        let no_display = |e| Failed::new(Cause::Display, e);
        let sdl = sdl3::init().map_err(|e| no_display(e.to_string()))?;
        if let Some(e) = forced("video") {
            return Err(no_display(e));
        }
        let video_ctx = sdl.video().map_err(|e| no_display(e.to_string()))?;
        let player = PLAYER.get().copied().unwrap_or(1);
        let title = if player > 1 { format!("{title} - PLAYER {player}") } else { title.to_string() };
        // A split-screen child (split.rs) draws off screen for player 1's
        // window: its own window stays hidden and small, and it opens no
        // controllers (player 1 sends it its controller's events).
        let child = false;
        // RE4_WINDOW=WxH: the window's size (scripted screenshots).
        let (w, h) = std::env::var("RE4_WINDOW")
            .ok()
            .and_then(|v| {
                let (a, b) = v.split_once('x')?;
                Some((a.parse().ok()?, b.parse().ok()?))
            })
            .unwrap_or((w, h));
        let mut builder = video_ctx.window(&title, if child { 64 } else { w }, if child { 64 } else { h });
        builder.position_centered().opengl().high_pixel_density();
        // RE4_HIDDEN=1: no window on screen (scripted test runs in the
        // background: nothing pops up or takes the keyboard).
        let hidden = std::env::var_os("RE4_HIDDEN").is_some_and(|v| v == "1");
        if child || hidden {
            builder.hidden();
        } else {
            builder.resizable();
        }
        if let Some(e) = forced("window") {
            return Err(Failed::window(e));
        }
        let window = builder.build().map_err(Failed::window)?;
        let events = sdl.event_pump().map_err(Failed::window)?;
        let controllers = if child { None } else { sdl.gamepad().ok() };
        let mut w = Window { _sdl: sdl, video_ctx, window, events, controllers, pads: Vec::new(), quit: false, alt_enter: None, #[cfg(windows)] windowed_rect: None, full: false, relative: false, cursor: true, polls: 0, steam_kbm: crate::steam_kbm::SteamKbm::new(), trackpad: Default::default(), left_pad: Default::default(), finger: Default::default(), reports: Default::default(), backs: Default::default(), has_backs: false, away: false, wheel: Wheel::default(), opened: std::time::Instant::now() };
        if !child && !WINDOWED.get().copied().unwrap_or(false) {
            w.toggle_fullscreen();
        }
        Ok(w)
    }

    pub fn create_gl_context(&self, version: GLVersion) -> Result<GLContext, String> {
        if let Some(e) = forced("gl") {
            return Err(e);
        }
        let attr = self.video_ctx.gl_attr();
        match version {
            GLVersion::GLES11 => {
                attr.set_context_version(1, 1);
                attr.set_context_profile(sdl3::video::GLProfile::GLES);
            }
            GLVersion::GL21Compat => {
                attr.set_context_version(2, 1);
                attr.set_context_profile(sdl3::video::GLProfile::Compatibility);
            }
        }
        self.window.gl_create_context().map(GLContext).map_err(|e| e.to_string())
    }

    pub fn gl_get_proc_address(&self, procname: &str) -> *const std::ffi::c_void {
        self.video_ctx.gl_get_proc_address(procname).map_or(std::ptr::null(), |f| f as *const _)
    }

    /// # Safety
    /// The context must belong to this window.
    pub unsafe fn make_gl_context_current(&self, gl_ctx: &GLContext) {
        self.window.gl_make_current(&gl_ctx.0).unwrap();
    }

    pub fn swap_window(&self) {
        self.window.gl_swap_window();
    }

    /// Size of the drawable area in pixels.
    pub fn drawable_size(&self) -> (u32, u32) {
        self.window.size_in_pixels()
    }

    /// Handles window events: returns mouse, keyboard and controller input.
    /// Controllers are opened as they are found (also when plugged in later).
    pub fn poll_events(&mut self) -> Vec<Input> {
        use sdl3::event::{Event, WindowEvent};
        use sdl3::keyboard::Mod;
        use sdl3::mouse::MouseButton;
        let mut out = Vec::new();
        let mut added = Vec::new();
        let mut toggle = false;
        self.polls += 1;
        plug_test_pad(self.polls);
        let pad_ids: Vec<u32> = self.pads.iter().map(|p| p.0).collect();
        let wanted = |which: u32| match ONLY_PAD.get().copied().flatten() {
            None => true,
            Some(n) => pad_ids.iter().position(|&i| i == which) == Some(n),
        };
        // Split-screen: each controller's events go to the player it belongs
        // to (split.rs); the others' are sent to their copy of the game.
        // The join screen takes the presses (releases still reach the game,
        // so nothing held when it opened stays held).
        let attached: Vec<u32> = self.pads.iter().filter(|p| p.1.connected()).map(|p| p.0).collect();
        // The prompts follow the kind of controller that sent the input.
        let kinds: Vec<(u32, crate::actions::Device)> = self.pads.iter().map(|p| (p.0, pad_device(&p.1))).collect();
        // (Steam's pad has the Deck's back buttons while the controller's own
        // reports can be read.)
        let backs = |p: &(u32, sdl3::gamepad::Gamepad), has: bool| if has && is_steams(p.0, &p.1) { 15 } else { 0 };
        let extras: Vec<u8> = self.pads.iter().map(|p| pad_extras(&p.1) | backs(p, self.has_backs)).collect();
        // SDL3 names face buttons by place; the game's are by printed label.

        let kind = |which: u32| kinds.iter().find(|k| k.0 == which).map_or_else(crate::actions::device, |k| k.1);
        // The controllers whose trackpads SDL reads (a Steam Deck's own; not
        // the one Steam puts in its place).
        let trackpads: Vec<u32> = self.pads.iter().filter(|p| p.1.vendor_id() == Some(crate::steam_kbm::VALVE) && p.1.touchpads_count() > 0).map(|p| p.0).collect();
        // Steam's pad in the controller's place: a click Steam makes is then no
        // copy of a button (steam_kbm.rs).
        let steams: Vec<u32> = self.pads.iter().filter(|p| p.1.connected() && is_steams(p.0, &p.1)).map(|p| p.0).collect();
        let steams_pad = trackpads.is_empty() && !steams.is_empty();
        // The left stick of a Deck is pushed or has the thumb on it.
        let on_left_stick = |which: u32| {
            use sdl3::gamepad::{Axis as A, Button as B};
            let off = |p: &sdl3::gamepad::Gamepad, a| p.axis(a).unsigned_abs() > 6554;
            self.pads.iter().any(|p| p.0 == which && (p.1.button(B::Misc3) || p.1.button(B::LeftStick) || off(&p.1, A::LeftX) || off(&p.1, A::LeftY)))
        };
        let pad = |which: u32, e: Input, out: &mut Vec<Input>| {
            let _ = &attached;
            crate::trackpad::set_direct(trackpads.contains(&which));
            if let Some(i) = kinds.iter().position(|k| k.0 == which) {
                crate::actions::set_device(kinds[i].1);
                crate::actions::set_extras(extras[i]);
            }
            out.push(e);
        };
        // All of this pass's events first, then what the Valve controller's
        // keyboard / mouse devices sent up to now (it reached them before
        // the window got it), so a key from the controller can be matched.
        let events: Vec<Event> = self.events.poll_iter().collect();
        let valve: Vec<u32> = self.pads.iter().filter(|p| p.1.connected() && p.1.vendor_id() == Some(crate::steam_kbm::VALVE)).map(|p| p.0).collect();
        let now = self.opened.elapsed().as_secs_f64();
        let steam = &mut self.steam_kbm;
        steam.update(!valve.is_empty(), now);
        let trackpad = &mut self.trackpad;
        let left_pad = &mut self.left_pad;
        if trackpads.is_empty() {
            *trackpad = Default::default();
            *left_pad = Default::default();
        }
        if !steams_pad {
            self.finger = Default::default();
            self.reports = Default::default();
            self.backs = Default::default();
            self.has_backs = false;
        }
        let finger = &mut self.finger;
        // Moves of this pass: the finger's, the mouse's.
        let (mut swipe, mut mouse) = ((0.0, 0.0), (0.0, 0.0));
        // The Valve controller's presses first (a key Steam made from one may
        // come before it in this pass).
        for e in &events {
            match e {
                Event::GamepadButtonDown { which, button, .. } if valve.contains(&which.raw()) => {
                    crate::steam_kbm::trace(|| format!("{now:.3} controller {}: {button:?}", which.raw()));
                    steam.pad_button(*button as i32, true, now);
                }
                Event::GamepadButtonUp { which, button, .. } if valve.contains(&which.raw()) => steam.pad_button(*button as i32, false, now),
                Event::GamepadTouchpadDown { which, touchpad, finger, .. } if valve.contains(&which.raw()) => steam.pad_touch(*touchpad, *finger, Some(true), now),
                Event::GamepadTouchpadMotion { which, touchpad, finger, .. } if valve.contains(&which.raw()) => steam.pad_touch(*touchpad, *finger, None, now),
                Event::GamepadTouchpadUp { which, touchpad, finger, .. } if valve.contains(&which.raw()) => steam.pad_touch(*touchpad, *finger, Some(false), now),
                Event::GamepadAxisMotion { which, axis, value, .. } if valve.contains(&which.raw()) => {
                    steam.pad_axis(Axis::from(*axis) as usize, *value, now);
                }
                _ => {}
            }
            match e {
                Event::GamepadButtonDown { which, .. } if steams.contains(&which.raw()) => finger.pressed(now),
                Event::GamepadAxisMotion { which, axis, value, .. } if steams.contains(&which.raw()) => finger.axis(Axis::from(*axis) as usize, *value, now),
                Event::Window { win_event: WindowEvent::FocusLost, .. } => {
                    self.away = true;
                    finger.focus_lost();
                    left_pad.focus_lost();
                }
                Event::Window { win_event: WindowEvent::FocusGained, .. } => self.away = false,
                // A tap on the left trackpad.
                Event::GamepadTouchpadDown { which, touchpad: crate::trackpad::LEFT, x, y, .. }
                | Event::GamepadTouchpadMotion { which, touchpad: crate::trackpad::LEFT, x, y, .. }
                    if trackpads.contains(&which.raw()) && wanted(which.raw()) =>
                {
                    left_pad.moved((*x, *y), on_left_stick(which.raw()), now);
                }
                Event::GamepadTouchpadUp { which, touchpad: crate::trackpad::LEFT, .. } if trackpads.contains(&which.raw()) && wanted(which.raw()) => {
                    if let Some((x, y)) = left_pad.lifted(on_left_stick(which.raw()), now) {
                        crate::steam_kbm::trace(|| format!("{now:.3} left trackpad tapped {x},{y}"));
                        out.push(Input::PadTap(match (x, y) {
                            (-1, _) => Button::DPadLeft,
                            (1, _) => Button::DPadRight,
                            (_, -1) => Button::DPadUp,
                            _ => Button::DPadDown,
                        }));
                    }
                }
                _ => {}
            }
            // The trackpads again, for the aim.
            match e {
                Event::GamepadTouchpadDown { which, touchpad, x, y, .. } | Event::GamepadTouchpadMotion { which, touchpad, x, y, .. }
                    if trackpads.contains(&which.raw()) && wanted(which.raw()) =>
                {
                    crate::trackpad::set_direct(true);
                    let d = trackpad.moved(*touchpad, (*x, *y), now);
                    swipe = (swipe.0 + d.0, swipe.1 + d.1);
                }
                Event::GamepadTouchpadUp { which, touchpad, .. } if trackpads.contains(&which.raw()) => trackpad.lifted(*touchpad, now),
                Event::Window { win_event: WindowEvent::FocusLost, .. } => trackpad.focus_lost(),
                _ => {}
            }
            crate::steam_kbm::trace_event(e, now);
            pad_trace(e, now);
        }
        // Steam has the controller: the finger from the controller's reports.
        // (Read without the focus too, so that none are left over.)
        let reports = if steams_pad { self.reports.read(now) } else { None };
        if let Some(r) = &reports {
            let mouse = events.iter().any(|e| matches!(e, Event::MouseMotion { which, .. } if *which != TOUCH_MOUSE));
            let d = finger.moved(r, mouse, now);
            if !self.away && crate::trackpad::steams_pad() {
                swipe = d;
            }
        }
        if let Some(&which) = steams.first().filter(|&&w| steams_pad && wanted(w)) {
            if reports.is_some() && !std::mem::replace(&mut self.has_backs, reports.is_some()) {
                crate::actions::set_extras(extras[kinds.iter().position(|k| k.0 == which).unwrap_or(0)] | 15);
                crate::actions::has_paddles();
            }
            self.has_backs = reports.is_some();
            for (b, down) in self.backs.changed(reports.as_deref(), !self.away && finger.games()) {
                crate::steam_kbm::trace(|| format!("{now:.3} back button {b:?} {}", if down { "down" } else { "up" }));
                pad(which, Input::Pad(b, down, kind(which)), &mut out);
            }
        }
        crate::trackpad::set_stick(reports.is_some() && finger.moves_stick(now), steams_pad && reports.is_none());
        if swipe != (0.0, 0.0) {
            crate::steam_kbm::trace(|| format!("{now:.3} right trackpad moved {:.4},{:.4}", swipe.0, swipe.1));
            out.push(Input::Swipe(swipe.0, swipe.1));
        }
        for e in events {
            match e {
                Event::Quit { .. } => self.quit = true,
                // Touchscreen taps, which SDL also sends as a mouse of their
                // own: before Steam's clicks are looked for (it makes none
                // of these).
                Event::MouseButtonDown { which: TOUCH_MOUSE, mouse_btn, x, y, .. } => {
                    if mouse_btn == MouseButton::Left {
                        out.push(Input::Tap(0, x, y));
                    }
                }
                Event::MouseButtonUp { which: TOUCH_MOUSE, mouse_btn, x, y, .. } => {
                    if mouse_btn == MouseButton::Left {
                        out.push(Input::Tap(3, x, y));
                    }
                }
                Event::MouseMotion { which: TOUCH_MOUSE, x, y, .. } => out.push(Input::Tap(1, x, y)),
                Event::MouseButtonDown { mouse_btn: MouseButton::Left, .. } if steam.button(0, true) => {
                    if steams_pad {
                        out.push(Input::PadClick(true));
                    }
                }
                Event::MouseButtonUp { mouse_btn: MouseButton::Left, .. } if steam.button(0, false) => {
                    if steams_pad {
                        out.push(Input::PadClick(false));
                    }
                }
                Event::MouseButtonDown { mouse_btn, .. } if other_button(mouse_btn).is_some_and(|b| steam.button(b.1, true)) => {}
                Event::MouseButtonUp { mouse_btn, .. } if other_button(mouse_btn).is_some_and(|b| steam.button(b.1, false)) => {}
                Event::MouseWheel { y, .. } if y != 0.0 && steam.wheel() => {}
                Event::MouseButtonDown { mouse_btn: MouseButton::Left, x, y, .. } => out.push(Input::Mouse(0, x, y)),
                Event::MouseMotion { mousestate, x, y, xrel, yrel, .. } => {
                    mouse = (mouse.0 + xrel, mouse.1 + yrel);
                    if !self.relative {
                        // A left button the controller holds (its press was
                        // dropped) doesn't make the moves drags.
                        let drag = mousestate.left() && !steam.left_held();
                        out.push(if drag { Input::Mouse(1, x, y) } else { Input::Hover(x, y) });
                    }
                }
                Event::MouseButtonUp { mouse_btn: MouseButton::Left, x, y, .. } => out.push(Input::Mouse(3, x, y)),
                Event::MouseButtonDown { mouse_btn, .. } => out.extend(other_button(mouse_btn).map(|b| Input::MouseButton(b.0, true))),
                Event::MouseButtonUp { mouse_btn, .. } => out.extend(other_button(mouse_btn).map(|b| Input::MouseButton(b.0, false))),
                Event::MouseWheel { y, direction, timestamp, .. } if y != 0.0 => {
                    let flipped = direction == sdl3::mouse::MouseWheelDirection::Flipped;
                    let n = self.wheel.turn(if flipped { -y } else { y }, timestamp as f64 / 1e9);
                    out.extend(n.map(Input::Wheel));
                }
                // Alt+Enter: full screen <-> window (not passed to the game).
                Event::KeyDown { scancode: Some(k @ (Scancode::Return | Scancode::KpEnter)), keymod, .. }
                    if keymod.intersects(Mod::LALTMOD | Mod::RALTMOD) =>
                {
                    if self.alt_enter.is_none() {
                        self.alt_enter = Some(k);
                        toggle = true;
                    }
                }
                Event::KeyUp { scancode: Some(k), .. } if self.alt_enter == Some(k) => self.alt_enter = None,
                Event::KeyDown { scancode: Some(k), repeat: false, .. } if steam.key(k, true) => {}
                Event::KeyUp { scancode: Some(k), .. } if steam.key(k, false) => {}
                Event::KeyDown { scancode: Some(k), repeat: false, keymod, .. } => {
                    out.push(Input::Key(k, true, keymod.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD)))
                }
                Event::KeyUp { scancode: Some(k), keymod, .. } => {
                    out.push(Input::Key(k, false, keymod.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD)))
                }
                Event::Window { win_event: WindowEvent::FocusGained, .. } => out.push(Input::Focus(true)),
                Event::Window { win_event: WindowEvent::FocusLost, .. } => out.push(Input::Focus(false)),
                Event::Window { win_event: e @ (WindowEvent::EnterFullscreen | WindowEvent::LeaveFullscreen), .. } => {
                    let ((w, h), (pw, ph)) = (self.window.size(), self.window.size_in_pixels());
                    let what = if matches!(e, WindowEvent::EnterFullscreen) { "full screen" } else { "windowed" };
                    println!("window: {what}, {w} x {h} ({pw} x {ph} pixels)");
                    // (The Mac's green button too. On Windows full screen is the
                    // port's own window, which SDL doesn't call that.)
                    if cfg!(not(windows)) {
                        self.full = matches!(e, WindowEvent::EnterFullscreen);
                    }
                }
                Event::GamepadAdded { which, .. } => added.push(which),
                Event::GamepadRemoved { which, .. } if pad_ids.contains(&which.raw()) => {
                    if let Some(i) = self.pads.iter().position(|p| p.0 == which.raw()) {
                        println!("controller disconnected: {}", self.pads[i].1.name().unwrap_or_default());
                        self.pads.remove(i);
                    }
                    out.push(Input::PadPlugged(false));
                }
                Event::GamepadButtonDown { button: crate::steam_kbm::PAD_CLICK, which, .. } if wanted(which.raw()) && trackpads.contains(&which.raw()) => pad(which.raw(), Input::PadClick(true), &mut out),
                Event::GamepadButtonUp { button: crate::steam_kbm::PAD_CLICK, which, .. } if wanted(which.raw()) && trackpads.contains(&which.raw()) => pad(which.raw(), Input::PadClick(false), &mut out),
                Event::GamepadButtonDown { button, which, .. } if wanted(which.raw()) => pad(which.raw(), Input::Pad(label(&self.pads, which.raw(), button), true, kind(which.raw())), &mut out),
                Event::GamepadButtonUp { button, which, .. } if wanted(which.raw()) => pad(which.raw(), Input::Pad(label(&self.pads, which.raw(), button), false, kind(which.raw())), &mut out),
                Event::GamepadAxisMotion { axis, value, which, .. } if wanted(which.raw()) => pad(which.raw(), Input::Axis(Axis::from(axis), value), &mut out),
                _ => {}
            }
        }
        if mouse != (0.0, 0.0) {
            let steams = trackpad.takes_mouse(now);
            let relative = self.relative;
            crate::steam_kbm::trace(|| format!("{now:.3} mouse moved {},{}, captured: {relative}{}", mouse.0, mouse.1, if steams { ", by the trackpad" } else { "" }));
            if !steams {
                out.push(Input::MouseDelta(mouse.0, mouse.1));
            }
        }
        if toggle {
            self.toggle_fullscreen();
        }
        if let Some(gc) = &self.controllers {
            for which in added {
                // A controller already open (SDL2 announced one twice when
                // it was plugged in: 0.2.0's log) is not opened again.
                if self.pads.iter().any(|p| p.0 == which.raw()) {
                    continue;
                }
                if let Ok(pad) = gc.open(which) {
                    // The face buttons' printed labels, by place (south, east,
                    // west, north): Nintendo's are B A Y X.
                    use sdl3::gamepad::Button as P;
                    let faces: Vec<String> = [P::South, P::East, P::West, P::North].iter().map(|&b| format!("{:?}", Button::of(&pad, b))).collect();
                    println!(
                        "controller connected: {} (vendor {:04x?}, product {:04x?}: {:?}; face buttons south, east, west, north: {})",
                        pad.name().unwrap_or_default(),
                        pad.vendor_id(),
                        pad.product_id(),
                        pad_device(&pad),
                        faces.join(" ")
                    );
                    crate::steam_kbm::trace(|| format!("controller {} has {} trackpads, Steam's pad: {}", which.raw(), pad.touchpads_count(), is_steams(which.raw(), &pad)));
                    crate::actions::set_device(pad_device(&pad));
                    crate::actions::set_extras(pad_extras(&pad));
                    if [P::RightPaddle1, P::LeftPaddle1].into_iter().any(|b| pad.has_button(b)) {
                        crate::actions::has_paddles();
                    }
                    self.pads.push((which.raw(), pad));
                    out.push(Input::PadPlugged(true));
                }
            }
        }
        out
    }

    /// Shows or hides the system's mouse cursor (the menus draw their own).
    pub fn show_cursor(&self, on: bool) {
        self._sdl.mouse().show_cursor(on);
    }

    /// Captures the mouse (hidden, kept in the window, only its moves
    /// reported) for mouse aim, or lets it go.
    pub fn set_relative(&mut self, on: bool) {
        if self.relative != on {
            self.relative = on;
            self._sdl.mouse().set_relative_mouse_mode(&self.window, on);
            // Let go: the cursor comes back at the centre (else wherever it
            // was when captured, maybe off the picture). Not once another
            // window has the focus: the pointer is the player's again.
            if !on && self.window.has_input_focus() {
                let (w, h) = self.window.size();
                self._sdl.mouse().warp_mouse_in_window(&self.window, w as f32 / 2.0, h as f32 / 2.0);
            }
        }
    }

    /// Shows or hides the system cursor over the window (menus draw the
    /// port's pointer instead).
    pub fn set_cursor(&mut self, on: bool) {
        if self.cursor != on {
            self.cursor = on;
            self._sdl.mouse().show_cursor(on);
        }
    }

    /// Sets the window's (and taskbar's) icon from an RGB24 picture.
    pub fn set_icon_rgb(&mut self, w: u32, h: u32, rgb: &mut [u8]) {
        if let Ok(s) = sdl3::surface::Surface::from_data(rgb, w, h, w * 3, sdl3::pixels::PixelFormat::RGB24) {
            self.window.set_icon(s);
        }
    }

    /// Controllers connected now.
    pub fn pad_count(&self) -> usize {
        self.pads.iter().filter(|p| p.1.connected()).count()
    }

    /// The window's size in the units mouse events use.
    pub fn size(&self) -> (u32, u32) {
        self.window.size()
    }

    /// The window has the keyboard focus (a hidden one never has).
    pub fn focused(&self) -> bool {
        self.window.has_input_focus()
    }

    /// Size of the desktop the window is on, in real pixels.
    pub fn desktop_size(&self) -> (u32, u32) {
        self.window.get_display().and_then(|d| d.get_mode()).map_or((960, 640), |m| real_pixels(m.w, m.h, m.pixel_density))
    }

    /// Where the picture is, in the units mouse events use (see `fit`).
    /// Split-screen: player 1's own part of the window.
    pub fn picture(&self) -> (f32, f32, f32, f32) {
        let (w, h) = self.window.size();
        fit(w, h)
    }

    /// Full screen, or on the way there.
    pub fn fullscreen(&self) -> bool {
        self.full
    }

    pub fn set_fullscreen(&mut self, on: bool) {
        if on != self.full {
            self.toggle_fullscreen();
        }
    }

    /// Full screen (borderless, desktop resolution) <-> a window.
    ///
    /// Windows: a borderless window one pixel taller than the screen, not
    /// SDL's "desktop" full screen: a GL window that covers the screen
    /// exactly is shown by the driver directly, past Windows' compositor, so
    /// screen recorders (Game Bar, Snipping Tool, OBS's display capture) got
    /// about one frame a second (checked: 40 screen grabs in 6 s were all the
    /// same picture during the Capcom logo's fade).
    ///
    /// Elsewhere SDL's own (`SDL_SetWindowFullscreen`), which also puts the
    /// window back where it was. Linux: the desktop (KDE) doesn't take the
    /// borderless window for a full screen one and drew its panel over it.
    #[cfg(not(windows))]
    pub fn toggle_fullscreen(&mut self) {
        // macOS: the system's own full screen (a Space of its own,
        // menu bar and Dock hidden), the one the green button and the Window
        // menu use, so the three share one state: Option+Return undoes the
        // green button and the other way round. The borderless window stayed
        // under the menu bar, and after the green button took it to full
        // screen and back, Option+Return made a "maximized" window instead of
        // the one before.
        // (Asked again while the Mac is still turning, SDL does it after that.)
        match self.window.set_fullscreen(!self.full) {
            Ok(_) => self.full = !self.full,
            Err(e) => println!("window: full screen switch failed: {e}"),
        }
    }

    #[cfg(windows)]
    pub fn toggle_fullscreen(&mut self) {
        if let Some((x, y, w, h)) = self.windowed_rect.take() {
            self.window.set_bordered(true);
            let _ = self.window.set_size(w, h);
            self.window.set_position(sdl3::video::WindowPos::Positioned(x), sdl3::video::WindowPos::Positioned(y));
            self.full = false;
            return;
        }
        let Ok(r) = self.window.get_display().and_then(|d| d.get_bounds()) else {
            println!("window: no display bounds, full screen switch skipped");
            return;
        };
        let (x, y) = self.window.position();
        let (w, h) = self.window.size();
        self.windowed_rect = Some((x, y, w, h));
        self.full = true;
        self.window.set_bordered(false);
        let _ = self.window.set_size(r.width(), r.height() + 1);
        self.window.set_position(sdl3::video::WindowPos::Positioned(r.x()), sdl3::video::WindowPos::Positioned(r.y()));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn picture_keeps_3_2() {
        assert_eq!(super::fit(960, 640), (0.0, 0.0, 960.0, 640.0));
        // 16:9 screen: bars left and right.
        assert_eq!(super::fit(1920, 1080), (150.0, 0.0, 1620.0, 1080.0));
        // 4:3 screen: bars top and bottom.
        let (x, y, w, h) = super::fit(1600, 1200);
        assert_eq!((x, w), (0.0, 1600.0));
        assert!((y - 66.667).abs() < 0.01 && (h - 1066.667).abs() < 0.01);
    }

    #[test]
    fn scale_from_desktop() {
        use crate::gfx::auto_scale;
        assert_eq!(auto_scale(1920, 1080), 4);
        assert_eq!(auto_scale(2560, 1440), 5);
        assert_eq!(auto_scale(3840, 2160), 7);
        assert_eq!(auto_scale(1280, 720), 3);
        assert_eq!(auto_scale(1280, 800), 3);
        assert_eq!(auto_scale(2880, 1800), 6);
    }

    #[test]
    fn desktop_in_real_pixels() {
        use super::real_pixels;
        assert_eq!(real_pixels(1920, 1080, 1.0), (1920, 1080));
        // A Retina screen: the mode is in points.
        assert_eq!(real_pixels(1440, 900, 2.0), (2880, 1800));
        // The Steam Deck's panel, as it is built (portrait) and scaled.
        assert_eq!(real_pixels(800, 1280, 1.0), (1280, 800));
        assert_eq!(real_pixels(1024, 640, 1.25), (1280, 800));
        // No density given.
        assert_eq!(real_pixels(1280, 800, 0.0), (1280, 800));
    }
}

/// The mouse's buttons beside the left one, with steam_kbm.rs's number.
fn other_button(b: sdl3::mouse::MouseButton) -> Option<(Mouse, u8)> {
    use sdl3::mouse::MouseButton as M;
    match b {
        M::Right => Some((Mouse::Right, 1)),
        M::Middle => Some((Mouse::Middle, 2)),
        M::X1 => Some((Mouse::Side1, 3)),
        M::X2 => Some((Mouse::Side2, 4)),
        M::Left | M::Unknown => None,
    }
}

/// Button `b` of controller `which`, by its printed label (SDL3 names face
/// buttons by place, the game's code by label).
fn label(pads: &[(u32, sdl3::gamepad::Gamepad)], which: u32, b: sdl3::gamepad::Button) -> Button {
    pads.iter().find(|p| p.0 == which).map_or(Button::from_place(b), |p| Button::of(&p.1, b))
}

/// Puts a mouse button press / release, a touchscreen tap or a focus change in
/// SDL's own queue (scripted input, input.rs): it takes the way a real one
/// does, `poll_events` included.
pub mod fake {
    use sdl3::sys::events as e;

    /// `phase` 0 down, 1 move, 3 up.
    pub fn press(touch: bool, phase: u32, x: f32, y: f32) {
        let which = sdl3::sys::mouse::SDL_MouseID(if touch { super::TOUCH_MOUSE } else { 1 });
        let down = phase == 0;
        unsafe {
            if phase == 1 {
                let mut ev: e::SDL_Event = std::mem::zeroed();
                ev.motion.r#type = e::SDL_EVENT_MOUSE_MOTION;
                ev.motion.which = which;
                ev.motion.state = sdl3::sys::mouse::SDL_BUTTON_LMASK;
                ev.motion.x = x;
                ev.motion.y = y;
                e::SDL_PushEvent(&mut ev);
                return;
            }
            let mut ev: e::SDL_Event = std::mem::zeroed();
            ev.button.r#type = if down { e::SDL_EVENT_MOUSE_BUTTON_DOWN } else { e::SDL_EVENT_MOUSE_BUTTON_UP };
            ev.button.which = which;
            ev.button.button = 1;
            ev.button.down = down;
            ev.button.clicks = 1;
            ev.button.x = x;
            ev.button.y = y;
            e::SDL_PushEvent(&mut ev);
        }
    }

    /// The place and the left button of the mouse Steam moves.
    static STEAMS: std::sync::Mutex<(f32, f32, bool)> = std::sync::Mutex::new((0.0, 0.0, false));

    /// Steam's mouse goes to a window point.
    pub fn steam_point(x: f32, y: f32) {
        let mut at = STEAMS.lock().unwrap();
        unsafe {
            let mut ev: e::SDL_Event = std::mem::zeroed();
            ev.motion.r#type = e::SDL_EVENT_MOUSE_MOTION;
            ev.motion.which = sdl3::sys::mouse::SDL_MouseID(1);
            if at.2 {
                ev.motion.state = sdl3::sys::mouse::SDL_BUTTON_LMASK;
            }
            (ev.motion.x, ev.motion.y) = (x, y);
            (ev.motion.xrel, ev.motion.yrel) = (x - at.0, y - at.1);
            e::SDL_PushEvent(&mut ev);
        }
        (at.0, at.1) = (x, y);
    }

    /// Steam's mouse's left button, where the mouse is.
    pub fn steam_click(down: bool) {
        let (x, y) = {
            let mut at = STEAMS.lock().unwrap();
            at.2 = down;
            (at.0, at.1)
        };
        press(false, if down { 0 } else { 3 }, x, y);
    }

    /// The virtual Deck's right trackpad is pressed or let go; with Steam's pad,
    /// the right stick, as Steam's gamepad layouts send it.
    pub fn trackpad_press(down: bool) {
        use sdl3::sys::joystick as j;
        unsafe {
            let pad = j::SDL_GetJoystickFromID(j::SDL_JoystickID(super::TEST_PAD.load(std::sync::atomic::Ordering::Relaxed)));
            let steams = super::steams_test_pad();
            let button = if steams { sdl3::gamepad::Button::RightStick } else { crate::steam_kbm::PAD_CLICK };
            if !j::SDL_SetJoystickVirtualButton(pad, button as i32, down) {
                println!("test: no virtual trackpad (RE4_PLUG_DECK=N)");
            }
        }
    }

    /// The mouse moved by `x`, `y`.
    pub fn moved(x: f32, y: f32) {
        unsafe {
            let mut ev: e::SDL_Event = std::mem::zeroed();
            ev.motion.r#type = e::SDL_EVENT_MOUSE_MOTION;
            ev.motion.which = sdl3::sys::mouse::SDL_MouseID(1);
            (ev.motion.xrel, ev.motion.yrel) = (x, y);
            e::SDL_PushEvent(&mut ev);
        }
    }

    /// The mouse wheel turned by `y` notches.
    pub fn wheel(y: f32) {
        unsafe {
            let mut ev: e::SDL_Event = std::mem::zeroed();
            ev.wheel.r#type = e::SDL_EVENT_MOUSE_WHEEL;
            ev.wheel.which = sdl3::sys::mouse::SDL_MouseID(1);
            ev.wheel.y = y;
            e::SDL_PushEvent(&mut ev);
        }
    }

    /// RE4_PLUG_STEAM's controller: the finger, the real right stick, Steam's
    /// button, Steam's menu open, the back buttons (a bit each).
    type Deck = (Option<(f32, f32)>, (f32, f32), bool, bool, u8);
    static DECK: std::sync::Mutex<Deck> = std::sync::Mutex::new((None, (0.0, 0.0), false, false, 0));

    /// What changed on it: the controller's report and the pad Steam makes of
    /// it (its "Gamepad" layout: the finger's place is the right stick's;
    /// RE4_PLUG_LAYOUT=mouse: not, `SteamMouse` moves the mouse).
    fn steams(change: impl FnOnce(&mut Deck)) {
        use sdl3::sys::joystick as j;
        let mut deck = DECK.lock().unwrap();
        change(&mut deck);
        let (finger, stick, button, menu, back) = *deck;
        let part = |v: f32| (v.clamp(-1.0, 1.0) * 32767.0) as i16;
        // (The controller's y is up.)
        crate::steam_finger::script(finger, (part(stick.0), part(-stick.1)), button, back);
        let mouse = std::env::var_os("RE4_PLUG_LAYOUT").is_some_and(|v| v == "mouse");
        let (x, y) = match finger {
            _ if menu => (0.0, 0.0),
            Some((x, y)) if stick == (0.0, 0.0) && !mouse => (x * 2.0 - 1.0, y * 2.0 - 1.0),
            _ => stick,
        };
        unsafe {
            let pad = j::SDL_GetJoystickFromID(j::SDL_JoystickID(super::TEST_PAD.load(std::sync::atomic::Ordering::Relaxed)));
            // (Triggers rest at the low end: a virtual pad's start half way, which
            // would let go of a scripted one at its first move.)
            j::SDL_SetJoystickVirtualAxis(pad, 4, i16::MIN);
            j::SDL_SetJoystickVirtualAxis(pad, 5, i16::MIN);
            j::SDL_SetJoystickVirtualAxis(pad, 2, part(x));
            if !j::SDL_SetJoystickVirtualAxis(pad, 3, part(y)) {
                println!("test: no virtual pad (RE4_PLUG_STEAM=N)");
            }
        }
    }

    /// The real right stick of RE4_PLUG_STEAM's controller.
    pub fn right_stick(x: f32, y: f32) {
        steams(|d| d.1 = (x, y));
    }

    /// A back button of RE4_PLUG_STEAM's controller, in its report only.
    pub fn back_button(n: usize, down: bool) {
        // (A report as it was: the real one sends them all the time.)
        steams(|_| {});
        steams(|d| d.4 = if down { d.4 | 1 << n } else { d.4 & !(1 << n) });
    }

    /// Steam's menu opens (its button is pressed) or closes over the game.
    pub fn steam_menu(open: bool) {
        steams(|d| (d.2, d.3) = (open, open));
        steams(|d| d.2 = false);
    }

    /// A finger on a trackpad of RE4_PLUG_DECK's controller, or the right one
    /// of RE4_PLUG_STEAM's (None: lifted).
    pub fn trackpad(which: i32, at: Option<(f32, f32)>) {
        use sdl3::sys::joystick as j;
        if super::steams_test_pad() {
            return steams(|d| d.0 = at);
        }
        let (x, y) = at.unwrap_or_default();
        unsafe {
            let pad = j::SDL_GetJoystickFromID(j::SDL_JoystickID(super::TEST_PAD.load(std::sync::atomic::Ordering::Relaxed)));
            if !j::SDL_SetJoystickVirtualTouchpad(pad, which, 0, at.is_some(), x, y, 0.0) {
                println!("test: no virtual trackpad (RE4_PLUG_DECK=N)");
            }
        }
    }

    pub fn focus(on: bool) {
        unsafe {
            let mut ev: e::SDL_Event = std::mem::zeroed();
            ev.window.r#type = if on { e::SDL_EVENT_WINDOW_FOCUS_GAINED } else { e::SDL_EVENT_WINDOW_FOCUS_LOST };
            e::SDL_PushEvent(&mut ev);
        }
    }
}

/// RE4_PLUG_PAD=N: a virtual Nintendo Switch Pro Controller (USB ids 057e
/// 2009) is plugged in at event poll N (about frame N), as a controller
/// connected mid-run (test runs without hands on a real one).
/// RE4_UNPLUG_PAD=F: it is unplugged again at presented frame F (input.rs
/// `due_script` calls `unplug_test_pad`).
/// RE4_PLUG_DECK=N: the same, a Steam Deck's (28de 1205, two trackpads);
/// RE4_PLUG_STEAM=N: the pad Steam puts in its place, as SDL reports it in
/// Gaming Mode: the Deck's own ids and name, but no trackpads. The controller
/// behind it sends scripted reports (`fake::trackpad`).
fn plug_test_pad(poll: u64) {
    static AT: std::sync::OnceLock<(Option<u64>, bool, bool)> = std::sync::OnceLock::new();
    let (at, deck, steams) = *AT.get_or_init(|| {
        let at = |name: &str| std::env::var(name).ok()?.parse().ok();
        let deck = at("RE4_PLUG_DECK");
        let steams = at("RE4_PLUG_STEAM");
        (deck.or(steams).or_else(|| at("RE4_PLUG_PAD")), deck.is_some(), steams.is_some())
    });
    if at != Some(poll) {
        return;
    }
    use sdl3::sys::joystick as j;
    let mut d = j::SDL_VirtualJoystickDesc::new();
    d.r#type = j::SDL_JOYSTICK_TYPE_GAMEPAD.0 as u16;
    d.vendor_id = 0x057e;
    d.product_id = 0x2009;
    d.naxes = 6;
    d.nbuttons = 15;
    d.button_mask = (1 << 15) - 1;
    d.axis_mask = (1 << 6) - 1;
    d.name = c"Nintendo Switch Pro Controller".as_ptr();
    let mut pads = [j::SDL_VirtualJoystickTouchpadDesc::default(); 2];
    if deck {
        (d.vendor_id, d.product_id) = (crate::steam_kbm::VALVE, 0x1205);
        d.name = c"Steam Deck Controller".as_ptr();
        pads.iter_mut().for_each(|p| p.nfingers = 1);
        // (Its trackpads' presses are buttons 20, left, and 21.)
        d.nbuttons = 22;
        d.button_mask = (1 << 22) - 1;
        d.ntouchpads = 2;
        d.touchpads = pads.as_ptr();
    }
    if steams && !deck {
        (d.vendor_id, d.product_id) = (crate::steam_kbm::VALVE, 0x1205);
        d.name = c"#SettingsController_SteamController".as_ptr();
    }
    let id = unsafe { j::SDL_AttachVirtualJoystick(&d) };
    println!("test: virtual {} plugged in (joystick {}), poll {poll}", if deck { "Steam Deck Controller" } else if steams { "Steam pad" } else { "Switch Pro Controller" }, id.0);
    TEST_PAD.store(id.0, std::sync::atomic::Ordering::Relaxed);
}

/// The virtual controller is Steam's pad.
fn steams_test_pad() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("RE4_PLUG_STEAM").is_some() && std::env::var_os("RE4_PLUG_DECK").is_none())
}

/// The buttons this controller has that not every one has.
fn pad_extras(p: &sdl3::gamepad::Gamepad) -> u8 {
    use sdl3::gamepad::Button as P;
    crate::actions::extras(|b| {
        let place = match b {
            Button::Paddle1 => P::RightPaddle1,
            Button::Paddle2 => P::LeftPaddle1,
            Button::Paddle3 => P::RightPaddle2,
            Button::Paddle4 => P::LeftPaddle2,
            _ => P::Touchpad,
        };
        p.has_button(place)
    })
}

/// Controller `id` is the pad Steam puts in a Valve controller's place. SDL
/// gives it the real controller's name and ids when Steam started the game
/// (28de 1205 for a Deck's; `SDL_steam_virtual_gamepad.c`), so they don't tell:
/// Steam's handle for it does. The trackpads are never there.
fn is_steams(id: u32, p: &sdl3::gamepad::Gamepad) -> bool {
    p.vendor_id() == Some(crate::steam_kbm::VALVE)
        && p.touchpads_count() == 0
        && (p.product_id() == Some(crate::steam_kbm::STEAMS_PAD)
            || unsafe { sdl3::sys::gamepad::SDL_GetGamepadSteamHandle(p.raw()) } != 0
            || steams_test_pad() && id == TEST_PAD.load(std::sync::atomic::Ordering::Relaxed))
}

/// The virtual controller's joystick id (0: none).
static TEST_PAD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// RE4_UNPLUG_PAD: the frame the virtual controller is unplugged at.
pub fn unplug_frame() -> Option<u64> {
    static AT: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    *AT.get_or_init(|| std::env::var("RE4_UNPLUG_PAD").ok()?.parse().ok())
}

pub fn unplug_test_pad(frame: u64) {
    if unplug_frame().is_none_or(|f| frame < f) {
        return;
    }
    let id = TEST_PAD.swap(0, std::sync::atomic::Ordering::Relaxed);
    if id != 0 {
        use sdl3::sys::joystick as j;
        let ok = unsafe { j::SDL_DetachVirtualJoystick(j::SDL_JoystickID(id)) };
        println!("test: virtual controller unplugged ({ok}), frame {frame}");
    }
}

/// RE4_PAD_TRACE=1: prints every controller button press / release and each
/// stick or trigger crossing half way, as SDL reports them (checks a real
/// controller reaches the game, e.g. one SDL drives through libusb);
/// RE4_PAD_TRACE=2: every stick / trigger move too.
fn pad_trace(e: &sdl3::event::Event, now: f64) {
    use sdl3::event::Event;
    static LEVEL: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    let level = *LEVEL.get_or_init(|| std::env::var("RE4_PAD_TRACE").ok().and_then(|v| v.parse().ok()).unwrap_or(0));
    if level == 0 {
        return;
    }
    thread_local! {
        static ZONE: std::cell::RefCell<std::collections::HashMap<(u32, i32), i8>> = Default::default();
    }
    match e {
        Event::GamepadButtonDown { which, button, .. } => println!("pad: {now:.3} controller {} {button:?} down", which.raw()),
        Event::GamepadButtonUp { which, button, .. } => println!("pad: {now:.3} controller {} {button:?} up", which.raw()),
        Event::GamepadAxisMotion { which, axis, value, .. } => {
            let zone = if *value > 16384 { 1 } else if *value < -16384 { -1 } else { 0 };
            let changed = ZONE.with(|z| z.borrow_mut().insert((which.raw(), *axis as i32), zone) != Some(zone));
            if changed || level >= 2 {
                println!("pad: {now:.3} controller {} {axis:?} {value}", which.raw());
            }
        }
        _ => {}
    }
}

/// What kind of controller this is (actions.rs `Device`).
fn pad_device(p: &sdl3::gamepad::Gamepad) -> crate::actions::Device {
    crate::actions::Device::of(&p.name().unwrap_or_default(), p.vendor_id(), p.product_id())
}


pub use sdl3::keyboard::Scancode;

/// What a key prints without Shift, on the system's keyboard layout.
pub fn prints(k: Scancode) -> Option<char> {
    let code = sdl3::keyboard::Keycode::from_scancode(k, sdl3::keyboard::Mod::NOMOD, false)?;
    char::from_u32(code.to_ll().0)
}

/// What is printed on a key, as SDL tells it to programs: the letter of the
/// layout, the Latin one on a Cyrillic or Greek keyboard, the digits of a French
/// one. (Not through `Keycode`: it doesn't know every letter.)
pub fn printed_on(k: Scancode) -> Option<char> {
    let code = unsafe {
        sdl3::sys::keyboard::SDL_GetKeyFromScancode(sdl3::sys::scancode::SDL_Scancode(k as i32), sdl3::sys::keycode::SDL_KMOD_NONE, true)
    };
    char::from_u32(code.0)
}

/// A controller button, named by the label printed on it (as SDL2 did with
/// SDL_GAMECONTROLLER_USE_BUTTON_LABELS): A confirms on every controller,
/// whichever side of the pad it is on (Nintendo's A is the right one).
/// SDL3 names the face buttons by place, so `of` turns them into labels.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Button {
    A,
    B,
    X,
    Y,
    Back,
    Guide,
    Start,
    LeftStick,
    RightStick,
    LeftShoulder,
    RightShoulder,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
    Misc1,
    Paddle1,
    Paddle2,
    Paddle3,
    Paddle4,
    Touchpad,
}

impl Button {
    /// The button `b` of pad `p`, by its printed label.
    pub(crate) fn of(p: &sdl3::gamepad::Gamepad, b: sdl3::gamepad::Button) -> Button {
        use sdl3::gamepad::{Button as P, ButtonLabel as L};
        if !matches!(b, P::South | P::East | P::West | P::North) {
            return Button::from_place(b);
        }
        match p.button_label_for_gamepad_type(b) {
            L::A | L::Cross => Button::A,
            L::B | L::Circle => Button::B,
            L::X | L::Square => Button::X,
            L::Y | L::Triangle => Button::Y,
            L::Unknown => Button::from_place(b),
        }
    }

    /// By place, Xbox style (South = A).
    fn from_place(b: sdl3::gamepad::Button) -> Button {
        use sdl3::gamepad::Button as P;
        match b {
            P::South => Button::A,
            P::East => Button::B,
            P::West => Button::X,
            P::North => Button::Y,
            P::Back => Button::Back,
            P::Guide => Button::Guide,
            P::Start => Button::Start,
            P::LeftStick => Button::LeftStick,
            P::RightStick => Button::RightStick,
            P::LeftShoulder => Button::LeftShoulder,
            P::RightShoulder => Button::RightShoulder,
            P::DPadUp => Button::DPadUp,
            P::DPadDown => Button::DPadDown,
            P::DPadLeft => Button::DPadLeft,
            P::DPadRight => Button::DPadRight,
            P::RightPaddle1 => Button::Paddle1,
            P::LeftPaddle1 => Button::Paddle2,
            P::RightPaddle2 => Button::Paddle3,
            P::LeftPaddle2 => Button::Paddle4,
            P::Touchpad => Button::Touchpad,
            _ => Button::Misc1,
        }
    }

    /// From the names of SDL's mapping strings (`--key=..:Pad:a`).
    pub fn from_string(s: &str) -> Option<Button> {
        Some(match s {
            "a" => Button::A,
            "b" => Button::B,
            "x" => Button::X,
            "y" => Button::Y,
            "back" => Button::Back,
            "guide" => Button::Guide,
            "start" => Button::Start,
            "leftstick" => Button::LeftStick,
            "rightstick" => Button::RightStick,
            "leftshoulder" => Button::LeftShoulder,
            "rightshoulder" => Button::RightShoulder,
            "dpup" => Button::DPadUp,
            "dpdown" => Button::DPadDown,
            "dpleft" => Button::DPadLeft,
            "dpright" => Button::DPadRight,
            "misc1" => Button::Misc1,
            "paddle1" => Button::Paddle1,
            "paddle2" => Button::Paddle2,
            "paddle3" => Button::Paddle3,
            "paddle4" => Button::Paddle4,
            "touchpad" => Button::Touchpad,
            _ => return None,
        })
    }
}

/// A controller axis (-32768..32767; triggers 0..32767).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Axis {
    LeftX,
    LeftY,
    RightX,
    RightY,
    TriggerLeft,
    TriggerRight,
}

impl From<sdl3::gamepad::Axis> for Axis {
    fn from(a: sdl3::gamepad::Axis) -> Axis {
        use sdl3::gamepad::Axis as P;
        match a {
            P::LeftX => Axis::LeftX,
            P::LeftY => Axis::LeftY,
            P::RightX => Axis::RightX,
            P::RightY => Axis::RightY,
            P::TriggerLeft => Axis::TriggerLeft,
            P::TriggerRight => Axis::TriggerRight,
        }
    }
}

impl Axis {
    /// From the names of SDL's mapping strings (`--key=..:Axis:lefty=-1`).
    pub fn from_string(s: &str) -> Option<Axis> {
        Some(match s {
            "leftx" => Axis::LeftX,
            "lefty" => Axis::LeftY,
            "rightx" => Axis::RightX,
            "righty" => Axis::RightY,
            "lefttrigger" => Axis::TriggerLeft,
            "righttrigger" => Axis::TriggerRight,
            _ => return None,
        })
    }
}

/// A 16-bit audio output: an SDL3 audio stream on the default device, which
/// asks for what it plays next on its own thread.
pub struct AudioOut {
    stream: *mut sdl3::sys::audio::SDL_AudioStream,
    fill: *mut Fill,
    _audio: sdl3::AudioSubsystem,
}

/// Gives the next samples (interleaved), on the sound device's thread.
pub type Fill = Box<dyn FnMut(&mut [i16]) + Send>;

/// SDL asks for `more` bytes.
unsafe extern "C" fn audio_wanted(fill: *mut std::ffi::c_void, stream: *mut sdl3::sys::audio::SDL_AudioStream, more: i32, _total: i32) {
    let fill = &mut *(fill as *mut Fill);
    let mut buf = [0i16; 1024];
    // (Whole stereo frames.)
    let mut left = (more.max(0) as usize).div_ceil(4) * 2;
    while left > 0 {
        let part = &mut buf[..left.min(1024)];
        fill(part);
        sdl3::sys::audio::SDL_PutAudioStreamData(stream, part.as_ptr().cast(), std::mem::size_of_val(part) as i32);
        left -= part.len();
    }
}

impl AudioOut {
    fn open(sdl: &sdl3::Sdl, rate: i32, channels: u8, fill: Fill) -> Result<AudioOut, String> {
        use sdl3::sys::audio as a;
        let audio = sdl.audio().map_err(|e| e.to_string())?;
        let spec = a::SDL_AudioSpec { format: a::SDL_AUDIO_S16, channels: channels as i32, freq: rate };
        let fill = Box::into_raw(Box::new(fill));
        let stream = unsafe { a::SDL_OpenAudioDeviceStream(a::SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, &spec, Some(audio_wanted), fill.cast()) };
        if stream.is_null() {
            drop(unsafe { Box::from_raw(fill) });
            return Err(sdl3::get_error().to_string());
        }
        unsafe { a::SDL_ResumeAudioStreamDevice(stream) };
        Ok(AudioOut { stream, fill, _audio: audio })
    }

    /// Bytes queued and not played yet.
    pub fn size(&self) -> u32 {
        unsafe { sdl3::sys::audio::SDL_GetAudioStreamQueued(self.stream) }.max(0) as u32
    }
}

impl Drop for AudioOut {
    fn drop(&mut self) {
        // SAFETY: SDL doesn't call for more once the stream is gone.
        unsafe {
            sdl3::sys::audio::SDL_DestroyAudioStream(self.stream);
            drop(Box::from_raw(self.fill));
        }
    }
}
