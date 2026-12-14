//! The game's window (SDL3), with the small API the GLES layer expects
//! (the same shape as touchHLE's window, see gles/gles1_on_gl2.rs).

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
pub enum Input {
    /// Left mouse button: (phase 0 down / 1 move / 3 up, window x, y).
    Mouse(u32, f32, f32),
    /// Right mouse button down / up.
    RightMouse(bool),
    /// The mouse wheel turned: notches, positive away from the user.
    Wheel(i32),
    /// A key went down or up (key repeats are dropped); shift held.
    Key(Scancode, bool, bool),
    /// A controller button went down or up, and the kind of controller it
    /// is on (input.rs maps some buttons per kind).
    Pad(Button, bool, crate::actions::Device),
    /// A controller axis moved (-32768..32767; triggers 0..32767).
    Axis(Axis, i16),
    /// The mouse moved with no button held (window x, y).
    Hover(f32, f32),
    /// The mouse moved by (x, y) window units (any buttons; also while the
    /// cursor is captured for mouse aim).
    MouseDelta(f32, f32),
    /// A controller was connected (true) or disconnected (false).
    PadPlugged(bool),
    /// The window got (true) or lost (false) the keyboard focus.
    Focus(bool),
}

/// Local Match player number of this window (`--player=N`, default 1).
pub static PLAYER: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
/// The only controller (index in connection order) that drives this window.
pub static ONLY_PAD: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
/// Start in a window instead of full screen (`--windowed`, test runs, Local
/// Match). Alt+Enter switches between the two at any time.
pub static WINDOWED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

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
    /// Full screen: the window's place and size before (restored by
    /// Alt+Enter).
    windowed_rect: Option<(i32, i32, u32, u32)>,
    /// Event polls so far (RE4_PLUG_PAD counts them).
    polls: u64,
    /// Keys and clicks Steam makes from a Valve controller that is also open
    /// as a gamepad (Steam Deck desktop): dropped (steam_kbm.rs).
    steam_kbm: crate::steam_kbm::SteamKbm,
    /// When the window opened (steam_kbm's clock).
    opened: std::time::Instant,
}

impl Window {
    /// A window of `w` x `h` pixels.
    /// A push-style 16-bit audio output (the run loop feeds it).
    pub fn open_audio(&self, rate: i32, channels: u8) -> Result<AudioOut, String> {
        AudioOut::open(&self._sdl, rate, channels)
    }

    pub fn new(title: &str, w: u32, h: u32) -> Result<Window, String> {
        // Controllers keep working while the window is in the background: with
        // two windows on one computer (Local Match), each player's pad drives
        // its own window whichever one has focus.
        sdl3::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
        let sdl = sdl3::init().map_err(|e| e.to_string())?;
        let video_ctx = sdl.video().map_err(|e| e.to_string())?;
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
        let window = builder.build().map_err(|e| e.to_string())?;
        let events = sdl.event_pump().map_err(|e| e.to_string())?;
        let controllers = if child { None } else { sdl.gamepad().ok() };
        let mut w = Window { _sdl: sdl, video_ctx, window, events, controllers, pads: Vec::new(), quit: false, alt_enter: None, windowed_rect: None, relative: false, cursor: true, polls: 0, steam_kbm: crate::steam_kbm::SteamKbm::new(), opened: std::time::Instant::now() };
        if !child && !WINDOWED.get().copied().unwrap_or(false) {
            w.toggle_fullscreen();
        }
        Ok(w)
    }

    pub fn create_gl_context(&self, version: GLVersion) -> Result<GLContext, String> {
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
        // SDL3 names face buttons by place; the game's are by printed label.

        let kind = |which: u32| kinds.iter().find(|k| k.0 == which).map_or_else(crate::actions::device, |k| k.1);
        let pad = |which: u32, e: Input, out: &mut Vec<Input>| {
            let _ = &attached;
            if let Some(&(_, d)) = kinds.iter().find(|k| k.0 == which) {
                crate::actions::set_device(d);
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
            crate::steam_kbm::trace_event(e, now);
            pad_trace(e, now);
        }
        for e in events {
            match e {
                Event::Quit { .. } => self.quit = true,
                Event::MouseButtonDown { mouse_btn: MouseButton::Left, .. } if steam.button(0, true) => {}
                Event::MouseButtonUp { mouse_btn: MouseButton::Left, .. } if steam.button(0, false) => {}
                Event::MouseButtonDown { mouse_btn: MouseButton::Right, .. } if steam.button(1, true) => {}
                Event::MouseButtonUp { mouse_btn: MouseButton::Right, .. } if steam.button(1, false) => {}
                Event::MouseWheel { y, .. } if y != 0.0 && steam.wheel() => {}
                Event::MouseButtonDown { mouse_btn: MouseButton::Left, x, y, .. } => out.push(Input::Mouse(0, x, y)),
                Event::MouseMotion { mousestate, x, y, xrel, yrel, .. } => {
                    out.push(Input::MouseDelta(xrel, yrel));
                    if !self.relative {
                        // A left button the controller holds (its press was
                        // dropped) doesn't make the moves drags.
                        let drag = mousestate.left() && !steam.left_held();
                        out.push(if drag { Input::Mouse(1, x, y) } else { Input::Hover(x, y) });
                    }
                }
                Event::MouseButtonUp { mouse_btn: MouseButton::Left, x, y, .. } => out.push(Input::Mouse(3, x, y)),
                Event::MouseButtonDown { mouse_btn: MouseButton::Right, .. } => out.push(Input::RightMouse(true)),
                Event::MouseButtonUp { mouse_btn: MouseButton::Right, .. } => out.push(Input::RightMouse(false)),
                Event::MouseWheel { y, direction, .. } if y != 0.0 => {
                    let flipped = direction == sdl3::mouse::MouseWheelDirection::Flipped;
                    // Notches (a smooth wheel's part of one counts as one).
                    let n = if y.abs() >= 1.0 { y as i32 } else { y.signum() as i32 };
                    out.push(Input::Wheel(if flipped { -n } else { n }));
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
                }
                Event::GamepadAdded { which, .. } => added.push(which),
                Event::GamepadRemoved { which, .. } if pad_ids.contains(&which.raw()) => {
                    if let Some(i) = self.pads.iter().position(|p| p.0 == which.raw()) {
                        println!("controller disconnected: {}", self.pads[i].1.name().unwrap_or_default());
                        self.pads.remove(i);
                    }
                    out.push(Input::PadPlugged(false));
                }
                Event::GamepadButtonDown { button, which, .. } if wanted(which.raw()) => pad(which.raw(), Input::Pad(label(&self.pads, which.raw(), button), true, kind(which.raw())), &mut out),
                Event::GamepadButtonUp { button, which, .. } if wanted(which.raw()) => pad(which.raw(), Input::Pad(label(&self.pads, which.raw(), button), false, kind(which.raw())), &mut out),
                Event::GamepadAxisMotion { axis, value, which, .. } if wanted(which.raw()) => pad(which.raw(), Input::Axis(Axis::from(axis), value), &mut out),
                _ => {}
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
                    crate::actions::set_device(pad_device(&pad));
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
            // was when captured, maybe off the picture).
            if !on {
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

    /// Size of the desktop the window is on (in pixels).
    pub fn desktop_size(&self) -> (u32, u32) {
        self.window.get_display().and_then(|d| d.get_mode()).map_or((960, 640), |m| (m.w as u32, m.h as u32))
    }

    /// Where the picture is, in the units mouse events use (see `fit`).
    /// Split-screen: player 1's own part of the window.
    pub fn picture(&self) -> (f32, f32, f32, f32) {
        let (w, h) = self.window.size();
        fit(w, h)
    }

    /// Full screen (borderless, desktop resolution) <-> a window.
    ///
    /// Full screen is a borderless window one pixel taller than the screen,
    /// not SDL's "desktop" full screen: a GL window that covers the screen
    /// exactly is shown by the driver directly, past Windows' compositor, so
    /// screen recorders (Game Bar, Snipping Tool, OBS's display capture) got
    /// about one frame a second (checked: 40 screen grabs in 6 s were all the
    /// same picture during the Capcom logo's fade).
    #[cfg_attr(target_os = "macos", allow(unreachable_code))]
    pub fn toggle_fullscreen(&mut self) {
        // macOS: the system's own full screen instead (a Space of its own,
        // menu bar and Dock hidden), the one the green button and the Window
        // menu use, so the three share one state: Option+Return undoes the
        // green button and the other way round. The borderless window stayed
        // under the menu bar, and after the green button took it to full
        // screen and back, Option+Return made a "maximized" window instead of
        // the one before.
        #[cfg(target_os = "macos")]
        {
            let on = self.window.fullscreen_state() != sdl3::video::FullscreenType::Off;
            if let Err(e) = self.window.set_fullscreen(!on) {
                println!("window: full screen switch failed: {e}");
            }
            return;
        }
        if let Some((x, y, w, h)) = self.windowed_rect.take() {
            self.window.set_bordered(true);
            let _ = self.window.set_size(w, h);
            self.window.set_position(sdl3::video::WindowPos::Positioned(x), sdl3::video::WindowPos::Positioned(y));
            return;
        }
        let Ok(r) = self.window.get_display().and_then(|d| d.get_bounds()) else {
            println!("window: no display bounds, full screen switch skipped");
            return;
        };
        let (x, y) = self.window.position();
        let (w, h) = self.window.size();
        self.windowed_rect = Some((x, y, w, h));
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
    }
}

/// Button `b` of controller `which`, by its printed label (SDL3 names face
/// buttons by place, the game's code by label).
fn label(pads: &[(u32, sdl3::gamepad::Gamepad)], which: u32, b: sdl3::gamepad::Button) -> Button {
    pads.iter().find(|p| p.0 == which).map_or(Button::from_place(b), |p| Button::of(&p.1, b))
}

/// RE4_PLUG_PAD=N: a virtual Nintendo Switch Pro Controller (USB ids 057e
/// 2009) is plugged in at event poll N (about frame N), as a controller
/// connected mid-run (test runs without hands on a real one).
fn plug_test_pad(poll: u64) {
    static AT: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    let at = *AT.get_or_init(|| std::env::var("RE4_PLUG_PAD").ok()?.parse().ok());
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
    let id = unsafe { j::SDL_AttachVirtualJoystick(&d) };
    println!("test: virtual Switch Pro Controller plugged in (joystick {}), poll {poll}", id.0);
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

/// A push-style 16-bit audio output: an SDL3 audio stream on the default
/// device (what SDL2's audio queue was).
pub struct AudioOut {
    stream: *mut sdl3::sys::audio::SDL_AudioStream,
    _audio: sdl3::AudioSubsystem,
}

impl AudioOut {
    fn open(sdl: &sdl3::Sdl, rate: i32, channels: u8) -> Result<AudioOut, String> {
        use sdl3::sys::audio as a;
        let audio = sdl.audio().map_err(|e| e.to_string())?;
        let spec = a::SDL_AudioSpec { format: a::SDL_AUDIO_S16, channels: channels as i32, freq: rate };
        let stream = unsafe { a::SDL_OpenAudioDeviceStream(a::SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, &spec, None, std::ptr::null_mut()) };
        if stream.is_null() {
            return Err(sdl3::get_error().to_string());
        }
        unsafe { a::SDL_ResumeAudioStreamDevice(stream) };
        Ok(AudioOut { stream, _audio: audio })
    }

    /// Bytes queued and not played yet.
    pub fn size(&self) -> u32 {
        unsafe { sdl3::sys::audio::SDL_GetAudioStreamQueued(self.stream) }.max(0) as u32
    }

    /// Adds samples (interleaved) to the end of the queue.
    pub fn queue_audio(&self, data: &[i16]) -> bool {
        unsafe { sdl3::sys::audio::SDL_PutAudioStreamData(self.stream, data.as_ptr().cast(), std::mem::size_of_val(data) as i32) }
    }
}

impl Drop for AudioOut {
    fn drop(&mut self) {
        unsafe { sdl3::sys::audio::SDL_DestroyAudioStream(self.stream) };
    }
}
