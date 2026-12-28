//! Mouse aim: the aim goes as far as the mouse moved, however fast it moved.
//!
//! input.rs adds up the mouse's counts while the mouse aims (`add`). At the
//! start of each player step (`GM_CtrlMain_Player::Main_Mission`, 20 a second)
//! `step` uses them all, turning the aim angles the game itself keeps. The
//! virtual stick isn't involved: it turns at a speed, with a top speed.
//!
//! - Gun and knife. `_Set_AimMainRot` (0x8d790) is what the stick goes
//!   through. The yaw is the player object's +0xa4 (65536 a turn, more is
//!   left), set with `GM_ObjBase::Set_TurnY`. The pitch is the character
//!   handler's +0x130 (0 to 65536, 32768 level, more is up): it blends the
//!   pose between aiming down and up (`_Set_AimActBlend`). The weapon is in
//!   the hands of that pose, the laser and the shot leave from the weapon, and
//!   the camera is set from the same two numbers (`_Set_AimingCam`), so they
//!   stay together.
//! - Scope. `_State_AtkAimScope` (0x8eecc) turns the scope camera's pitch
//!   (+0x0, more is down) and yaw (+0x4), and makes the two above from them.
//!
//! RE4_AIMLOG=1 prints the aim at the start of every player step.

use crate::{Cpu, Host};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

/// Degrees the aim turns per mouse count, at the aim speed "Normal" and with
/// no zoom. The one number to tune (0.04: 9000 counts for a full turn, 28.6 cm
/// at 800 DPI).
const DEGREES_PER_COUNT: f32 = 0.04;
/// The same for a Steam Deck's right trackpad: degrees the aim turns for a
/// swipe across the whole pad. The number to tune; the user tried it on the
/// Deck: feels right (2026-12-16).
const DEGREES_PER_SWIPE: f32 = 60.0;

/// The game's angle units in a degree (65536 a turn).
const UNITS: f32 = 65536.0 / 360.0;
/// The gun's pitch: its units per angle unit (the camera's pitch is a third
/// of it, `_Set_AimingCam`), and its end, the game's own limit.
const GUN_PITCH: f32 = 3.0;
const GUN_PITCH_MAX: f32 = 65536.0;
/// The scope's pitch limit up and down (the game's), and the field of view of
/// its first zoom step: the scope turns finer by the ratio, as with the stick.
const SCOPE_PITCH_MAX: f32 = 15984.0;
const SCOPE_FOV: f32 = 45.0;

/// `GM_CtrlMain_Player`: the character handler, the laser, the turn speeds of
/// the five aim speeds (ints, yaw), has a scope, stays in the scope while firing.
const HANDLER: u32 = 0x0;
const TURN_SPEEDS: u32 = 0xc4;
const HAS_SCOPE: u32 = 0x9c;
const FIRES_IN_SCOPE: u32 = 0x9d;
/// The handler: the player object, the pitch.
const OBJECT: u32 = 0x120;
const PITCH: u32 = 0x130;
/// The object: its matrix (the position at +0x30 of it), position, yaw, and a
/// turn under way (`Set_StaTurn`: on, the yaw it started from).
const MATRIX: u32 = 0x4;
const POSITION: u32 = 0x88;
const YAW: u32 = 0xa4;
const TURNING: u32 = 0x1c3;
const TURN_FROM: u32 = 0x1d0;
/// The object's weapon (`GM_Obj_Eqp_Weapon`), and its line (`Set_MuzzleParam`,
/// `Set_MzlShotPos`): direction, muzzle, the point behind it shots start from.
const WEAPON: u32 = 0x37c;
const LINE_DIR: u32 = 0x264;
const LINE_MUZZLE: u32 = 0x270;
const LINE_START: u32 = 0x27c;
/// `GM_CtrlMain`: the cameras; of them, the one that draws (pitch, yaw,
/// position), its mover (where it started: the same three; the way from there
/// to its place) and the scope's (pitch, yaw, field of view).
const CAMERAS: u32 = 0x40;
const CAMERA: u32 = 0x14;
const CAM_PITCH: u32 = 0x10;
const CAM_YAW: u32 = 0x14;
const CAM_AT: u32 = 0x1c;
/// The direction it looks in (`Set_LookAt_Bind`, from its angles).
const CAM_LOOK: u32 = 0x28;
const MOVER: u32 = 0x18;
const MOVE_PITCH: u32 = 0x4;
const MOVE_AT: u32 = 0x10;
const MOVE_LEFT: u32 = 0x2c;
const SCOPE_CAM: u32 = 0x20;
const SCOPE_YAW: u32 = 0x4;
const SCOPE_CAM_FOV: u32 = 0x1c;
/// `Bio4_UserData`: up and down are swapped (the game's option).
const REVERSE: u32 = 0x5d0;

/// `Bio4_UserData::GetInstance()`, `::GetAimRotSpd(char) const`.
const USER_DATA: u32 = 0x9ffc;
const AIM_SPEED: u32 = 0x23048;
/// Its argument: the gun's speed (1 is the knife's).
const FIREARM: u32 = 0;
/// `GM_ObjBase::Set_TurnY(float)`; it leaves the matrix without its position,
/// which `ERP_CalcMtx::Set_Translate` puts back (as `Main_StaTurn` does).
const SET_TURN_Y: u32 = 0xcce90;
const SET_TRANSLATE: u32 = 0x14c44;
/// `GM_CtrlMain_Player::_Set_AimActBlend(float)`, `_Change_State(short)`.
const SET_BLEND: u32 = 0x89b34;
const CHANGE_STATE: u32 = 0x89a4c;

/// `GM_Ctrl_ObjScriptCh::_Set_AimAttack(GM_CtrlMain*)`: a gun's shot, worked
/// out along the weapon's line; the script's +0x270 is who shoots.
pub const SHOT: u32 = 0x70b60;
const SCRIPT_OBJECT: u32 = 0x270;

/// `GM_CtrlMain_Player::_Set_AimMoveTrg(tagVector3D*)`: the game's lock-on.
/// The laser reached an enemy, and the player goes to state 5
/// (`_State_AtkAimMove`), where the game turns the aim to it and nothing else
/// does. Not while the mouse has the aim (`takes_lock_on`).
pub const LOCK_ON: u32 = 0x8a164;

/// Player states: aiming, scope, lock-on, firing (player.rs).
const AIM: u32 = 2;
const SCOPE: u32 = 4;
const LOCKED: u32 = 5;
const FIRE: u32 = 6;

/// Counts not used yet (right, down).
static COUNTS: Mutex<(f32, f32)> = Mutex::new((0.0, 0.0));
/// Player steps until the lock-on may start again: a hand moving slowly skips
/// steps, and the game would take the aim over in each gap.
static MOUSE_HOLDS: AtomicU32 = AtomicU32::new(0);
const HOLD_STEPS: u32 = 10;
/// The mouse's turns the weapon's model doesn't show yet (`fire`).
static UNSEEN: Mutex<Unseen> = Mutex::new(Unseen { obj: 0, left: 0.0, up: 0.0, step: 0.0 });

#[derive(Clone, Copy)]
struct Unseen {
    /// The player's object.
    obj: u32,
    left: f32,
    up: f32,
    /// This step's part of `left`.
    step: f32,
}

/// What an aiming step writes to: the handler, the object, the cameras, the
/// one that draws, its mover, the scope's.
struct Parts {
    handler: u32,
    obj: u32,
    cam: u32,
    mover: u32,
    scope: u32,
}

/// None if any of them isn't there (a level starting or ending): nothing is
/// read or written then.
fn parts(h: &Host, p: u32, main: u32) -> Option<Parts> {
    let at = |a: u32, o: u32| Some(h.rd32(a + o)).filter(|&v| v != 0);
    if p == 0 || main == 0 {
        return None;
    }
    let handler = at(p, HANDLER)?;
    let cameras = at(main, CAMERAS)?;
    Some(Parts {
        handler,
        obj: at(handler, OBJECT)?,
        cam: at(cameras, CAMERA)?,
        mover: at(cameras, MOVER)?,
        scope: at(cameras, SCOPE_CAM)?,
    })
}

/// The player's body: a `GM_ObjBase`.
pub fn body(h: &Host, p: u32, main: u32) -> Option<u32> {
    parts(h, p, main).map(|t| t.obj)
}

/// The mouse moved by these counts while it aims.
pub fn add(dx: f32, dy: f32) {
    let mut c = COUNTS.lock().unwrap();
    c.0 += dx;
    c.1 += dy;
}

/// A finger moved on the trackpad while it aims, in parts of the pad (right,
/// down).
pub fn swipe((x, y): (f32, f32)) {
    const COUNTS_PER_SWIPE: f32 = DEGREES_PER_SWIPE / DEGREES_PER_COUNT;
    add(x * COUNTS_PER_SWIPE, y * COUNTS_PER_SWIPE);
}

/// The right stick turns the aim by this many degrees (right, down) at Normal:
/// the trackpad, when only the stick Steam makes of it is there.
pub fn turn((x, y): (f32, f32)) {
    add(x / DEGREES_PER_COUNT, y / DEGREES_PER_COUNT);
}

/// The mouse doesn't aim (any more): counts not used yet are forgotten.
pub fn clear() {
    *COUNTS.lock().unwrap() = (0.0, 0.0);
}

/// The lock-on may start (`LOCK_ON`'s hook): not while the mouse turns the
/// aim, nor in the half second after.
pub fn takes_lock_on() -> bool {
    let on = MOUSE_HOLDS.load(Ordering::Relaxed) == 0;
    if logging() {
        println!("aim: lock-on {}", if on { "starts" } else { "skipped, the mouse has the aim" });
    }
    on
}

/// Counts as angles (the game's units, left and up): `speed` is the aim
/// speed's part of "Normal", `fov` the scope's field of view.
fn angles((dx, dy): (f32, f32), speed: f32, fov: f32) -> (f32, f32) {
    let k = DEGREES_PER_COUNT * UNITS * speed * fov / SCOPE_FOV;
    (-dx * k, -dy * k)
}

/// A yaw back in -32768..32768, as the game keeps it.
fn wrap(a: f32) -> f32 {
    (a + 32768.0).rem_euclid(65536.0) - 32768.0
}

/// Where a point (x, z) at `from` the player goes when the player turns by
/// `yaw` units.
fn around((x, z): (f32, f32), yaw: f32) -> (f32, f32) {
    let (s, c) = (yaw / UNITS).to_radians().sin_cos();
    (x * c + z * s, z * c - x * s)
}

fn rf(h: &Host, a: u32) -> f32 {
    f32::from_bits(h.rd32(a))
}

fn wf(h: &Host, a: u32, v: f32) {
    h.wr32(a, v.to_bits());
}

/// The Firearm aim speed chosen in the options, as a part of "Normal": the
/// game's own table (1/3, 1/2, 1, 2, 3). For the knife too, so the same move of
/// the hand is the same turn: the knife's own speed (Fast by default, twice
/// Normal) is for the stick, which turns at a speed.
fn speed(h: &Host, c: &mut Cpu, user: u32, p: u32) -> f32 {
    let chosen = crate::guest_call(c, AIM_SPEED, &[user, FIREARM]).min(4);
    let of = |i: u32| h.rd32(p + TURN_SPEEDS + 4 * i) as i32 as f32;
    if of(2) > 0.0 && of(chosen) > 0.0 {
        of(chosen) / of(2)
    } else {
        1.0
    }
}

/// At the start of a player step: `p` the player (`GM_CtrlMain_Player`),
/// `main` the `GM_CtrlMain`, `state` the player's state. Uses the counts so
/// far; outside the aiming states (raising or lowering the weapon, reloading,
/// a dodge, hit, grabbed) the game doesn't let the aim turn, and they are
/// forgotten.
pub fn step(h: &Host, c: &mut Cpu, frame: u64, p: u32, main: u32, state: u32) {
    let parts = parts(h, p, main);
    if logging() {
        if let Some(t) = &parts {
            log(h, frame, p, t, state);
        }
    }
    let counts = std::mem::take(&mut *COUNTS.lock().unwrap());
    let turns = counts != (0.0, 0.0) && matches!(state, AIM | SCOPE | LOCKED | FIRE);
    let holds = if turns { HOLD_STEPS } else { MOUSE_HOLDS.load(Ordering::Relaxed).saturating_sub(1) };
    MOUSE_HOLDS.store(holds, Ordering::Relaxed);
    {
        let mut u = UNSEEN.lock().unwrap();
        *u = Unseen { left: u.step * crate::interp::unseen(u.step / UNITS), up: 0.0, step: 0.0, ..*u };
    }
    let Some(Parts { handler, obj, cam, mover, scope }) = parts else { return };
    if !turns {
        if state == AIM {
            turn_weapon_place(h, obj);
        }
        return;
    }
    // The mouse takes the aim back from the lock-on, as the game ends it.
    if state == LOCKED {
        crate::guest_call(c, CHANGE_STATE, &[p, AIM]);
    }
    let user = crate::guest_call(c, USER_DATA, &[]);
    let speed = speed(h, c, user, p);
    // Through the scope; the step that goes to it; a shot that stays in it.
    let scoped = match state {
        SCOPE => true,
        FIRE => h.rd8(p + FIRES_IN_SCOPE) != 0,
        _ => h.rd8(p + HAS_SCOPE) != 0,
    };
    let fov = if scoped { rf(h, scope + SCOPE_CAM_FOV) } else { SCOPE_FOV };
    let (left, mut up) = angles(counts, speed, fov);
    if h.rd8(user + REVERSE) != 0 {
        up = -up;
    }
    if scoped {
        let was = rf(h, scope);
        let pitch = (was - up).clamp(-SCOPE_PITCH_MAX, SCOPE_PITCH_MAX);
        wf(h, scope, pitch);
        wf(h, scope + SCOPE_YAW, wrap(rf(h, scope + SCOPE_YAW) + left));
        // A shot in this step goes where the camera looks, which the game
        // turns later in the step.
        if state == SCOPE {
            turn_line(h, cam + CAM_LOOK, left, was - pitch);
        }
        return;
    }

    let yaw = wrap(rf(h, obj + YAW) + left);
    crate::guest_call(c, SET_TURN_Y, &[obj, yaw.to_bits()]);
    crate::guest_call(c, SET_TRANSLATE, &[obj + MATRIX, obj + POSITION]);
    if h.rd8(obj + TURNING) != 0 {
        wf(h, obj + TURN_FROM, rf(h, obj + TURN_FROM) + left);
    }
    let was = rf(h, handler + PITCH);
    let pitch = (was + up * GUN_PITCH).clamp(0.0, GUN_PITCH_MAX);
    wf(h, handler + PITCH, pitch);
    crate::guest_call(c, SET_BLEND, &[p, pitch.to_bits()]);

    {
        let mut u = UNSEEN.lock().unwrap();
        *u = Unseen { obj, left: u.left + left, up: (pitch - was) / GUN_PITCH, step: left };
    }
    turn_weapon_place(h, obj);
    turn_camera(h, cam, mover, obj, left, (pitch - was) / GUN_PITCH);
}

/// A shot is worked out (`SHOT`; `script` is the script of the one who
/// shoots), in the same step as a turn. The game takes the shot's line from
/// the weapon, which is where the last frame drew it: without this step's
/// turn, and at 40 and 60 fps without the rest of the last one. A flick and a
/// click at once hit where the flick began. So the weapon's line (muzzle,
/// direction, the shot's start) makes the turn too; the next frame sets it
/// anew. Only the player's shots are turned.
pub fn fire(h: &Host, frame: u64, script: u32) {
    turn_shot(h, script);
    if !logging() {
        return;
    }
    let weapon = h.rd32(h.rd32(script + SCRIPT_OBJECT) + WEAPON);
    if weapon != 0 {
        let (az, el) = direction(std::array::from_fn(|i| rf(h, weapon + LINE_DIR + 4 * i as u32)));
        println!("aim: shot f{frame} {az:.2},{el:.2}");
    }
}

fn turn_shot(h: &Host, script: u32) {
    let mut u = UNSEEN.lock().unwrap();
    let Unseen { obj, left, up, .. } = *u;
    if (left, up) == (0.0, 0.0) || obj == 0 || h.rd32(script + SCRIPT_OBJECT) != obj {
        return;
    }
    let weapon = h.rd32(obj + WEAPON);
    if weapon == 0 {
        return;
    }
    (u.left, u.up) = (0.0, 0.0);
    turn_line(h, weapon + LINE_DIR, left, up);
    let at = (rf(h, obj + POSITION), rf(h, obj + POSITION + 8));
    for a in [weapon + LINE_MUZZLE, weapon + LINE_START] {
        let (x, z) = around((rf(h, a) - at.0, rf(h, a + 8) - at.1), left);
        wf(h, a, at.0 + x);
        wf(h, a + 8, at.1 + z);
    }
}

/// The game puts the camera by the weapon's place (its matrix), also as last
/// drawn: without this the camera went aside at a flick and came back.
fn turn_weapon_place(h: &Host, obj: u32) {
    let u = *UNSEEN.lock().unwrap();
    let weapon = h.rd32(obj + WEAPON);
    if u.obj == obj && u.left != 0.0 && weapon != 0 {
        turn_place(h, weapon + MATRIX + 0x30, obj, u.left);
    }
}

/// Turns the place at `a` (x and z) around the player's.
fn turn_place(h: &Host, a: u32, obj: u32, left: f32) {
    let at = (rf(h, obj + MATRIX + 0x30), rf(h, obj + MATRIX + 0x38));
    let (x, z) = around((rf(h, a) - at.0, rf(h, a + 8) - at.1), left);
    wf(h, a, at.0 + x);
    wf(h, a + 8, at.1 + z);
}

/// Turns the direction at `a`.
fn turn_line(h: &Host, a: u32, left: f32, up: f32) {
    let dir = std::array::from_fn(|i| rf(h, a + 4 * i as u32));
    for (i, v) in turned(dir, left, up).iter().enumerate() {
        wf(h, a + 4 * i as u32, *v);
    }
}

/// A direction turned left and up.
fn turned([x, y, z]: [f32; 3], left: f32, up: f32) -> [f32; 3] {
    let (x, z) = around((x, z), left);
    let flat = x.hypot(z);
    let (s, c) = (up / UNITS).to_radians().sin_cos();
    let k = (flat * c - y * s) / flat.max(1e-6);
    [x * k, y * c + flat * s, z * k]
}

/// Turns the camera with the player, around the player's place. The
/// game's mover (`GM_Hdl_Cam_Behind`) brings the camera to its place over a
/// few steps, so it trailed the laser by 0.3 s: the way it still has to go
/// (the aim's start, the pitch's other height) is turned too, and goes on.
fn turn_camera(h: &Host, cam: u32, mover: u32, obj: u32, left: f32, up: f32) {
    for (angles, place) in [(cam + CAM_PITCH, cam + CAM_AT), (mover + MOVE_PITCH, mover + MOVE_AT)] {
        wf(h, angles, (rf(h, angles) - up).rem_euclid(65536.0));
        wf(h, angles + 4, (rf(h, angles + 4) + left).rem_euclid(65536.0));
        turn_place(h, place, obj, left);
    }
    let (x, z) = around((rf(h, mover + MOVE_LEFT), rf(h, mover + MOVE_LEFT + 8)), left);
    wf(h, mover + MOVE_LEFT, x);
    wf(h, mover + MOVE_LEFT + 8, z);
}

/// A direction's angles, degrees.
fn direction([x, y, z]: [f32; 3]) -> (f32, f32) {
    (x.atan2(z).to_degrees(), y.atan2(x.hypot(z)).to_degrees())
}

fn logging() -> bool {
    static L: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *L.get_or_init(|| std::env::var_os("RE4_AIMLOG").is_some())
}

/// RE4_AIMLOG=1: the aim as the last step left it: yaw and pitch, the laser's
/// direction and the camera's (degrees), the scope, the laser's hit. Shots
/// print their line.
fn log(h: &Host, frame: u64, p: u32, parts: &Parts, state: u32) {
    let &Parts { handler, obj, cam, scope, .. } = parts;
    let (weapon, laser) = (h.rd32(obj + WEAPON), h.rd32(p + 4));
    let v = |a: u32| [rf(h, a), rf(h, a + 4), rf(h, a + 8)];
    let dir = if weapon != 0 { v(weapon + LINE_DIR) } else { [0.0; 3] };
    let counts = *COUNTS.lock().unwrap();
    println!(
        "aim f{frame} state {state:#x} counts {},{} yaw {:.1} pitch {:.1} laser {:.2},{:.2} camera {:.2},{:.2} at {:.1?} scope {:.1},{:.1} fov {:.2} hit {:.1?} {:.0} dot {}",
        counts.0,
        counts.1,
        rf(h, obj + YAW),
        rf(h, handler + PITCH),
        direction(dir).0,
        direction(dir).1,
        wrap(rf(h, cam + CAM_YAW)) / UNITS,
        -wrap(rf(h, cam + CAM_PITCH)) / UNITS,
        v(cam + CAM_AT).map(|a| a / 256.0),
        rf(h, scope + SCOPE_YAW),
        rf(h, scope),
        rf(h, scope + SCOPE_CAM_FOV),
        v(laser + 0x98),
        rf(h, laser + 0x124),
        h.rd8(laser),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const NORMAL: f32 = 1.0;

    /// All counts of a move, whatever the number of steps it takes.
    fn total(steps: u32, dx: f32, dy: f32) -> (f32, f32) {
        let (mut yaw, mut up) = (0.0f32, 0.0f32);
        for _ in 0..steps {
            let a = angles((dx / steps as f32, dy / steps as f32), NORMAL, SCOPE_FOV);
            yaw += a.0;
            up += a.1;
        }
        (yaw, up)
    }

    #[test]
    fn same_move_same_angle() {
        let want = (-9000.0 * DEGREES_PER_COUNT * UNITS, 600.0 * DEGREES_PER_COUNT * UNITS);
        for steps in [1, 2, 7, 20, 60] {
            let t = total(steps, 9000.0, -600.0);
            assert!((t.0 - want.0).abs() < 1.0 && (t.1 - want.1).abs() < 1.0, "{steps} steps: {t:?}, not {want:?}");
        }
    }

    #[test]
    fn right_is_less_yaw_and_up_is_more_pitch() {
        let (left, up) = angles((10.0, -10.0), NORMAL, SCOPE_FOV);
        assert!(left < 0.0 && up > 0.0 && (left + up).abs() < 1e-3);
    }

    #[test]
    fn speed_and_zoom_scale_the_angle() {
        let one = angles((100.0, 0.0), NORMAL, SCOPE_FOV).0;
        assert!((angles((100.0, 0.0), 3.0, SCOPE_FOV).0 / one - 3.0).abs() < 1e-4);
        assert!((angles((100.0, 0.0), NORMAL, 10.0).0 / one - 10.0 / 45.0).abs() < 1e-4);
    }

    #[test]
    fn yaw_wraps_both_ways() {
        assert_eq!(wrap(32768.0), -32768.0);
        assert_eq!(wrap(33000.0), -32536.0);
        assert_eq!(wrap(-33000.0), 32536.0);
        assert_eq!(wrap(-100.0), -100.0);
        assert_eq!(wrap(65536.0 * 3.0 + 5.0), 5.0);
    }

    #[test]
    fn camera_goes_around_the_player() {
        let (x, z) = around((0.0, 100.0), 16384.0);
        assert!((x - 100.0).abs() < 1e-3 && z.abs() < 1e-3);
        let (x, z) = around(around((30.0, -40.0), 5000.0), -5000.0);
        assert!((x - 30.0).abs() < 1e-3 && (z + 40.0).abs() < 1e-3);
    }

    #[test]
    fn shot_turns_with_the_aim() {
        let d = turned([0.0, 0.0, 1.0], 30.0 * UNITS, 10.0 * UNITS);
        assert!((d[0].atan2(d[2]).to_degrees() - 30.0).abs() < 1e-3);
        assert!((d[1].atan2(d[0].hypot(d[2])).to_degrees() - 10.0).abs() < 1e-3);
        assert!((d[0] * d[0] + d[1] * d[1] + d[2] * d[2] - 1.0).abs() < 1e-5);
    }

    /// Counts add up until a step uses them; cleared, none are left.
    #[test]
    fn counts_wait_and_clear() {
        clear();
        add(3.0, -2.0);
        add(4.0, 1.0);
        assert_eq!(std::mem::take(&mut *COUNTS.lock().unwrap()), (7.0, -1.0));
        add(1.0, 1.0);
        clear();
        assert_eq!(*COUNTS.lock().unwrap(), (0.0, 0.0));
        // Half the trackpad to the right, a tenth up.
        swipe((0.5, -0.1));
        let (left, up) = angles(std::mem::take(&mut *COUNTS.lock().unwrap()), NORMAL, SCOPE_FOV);
        assert!((left / UNITS + DEGREES_PER_SWIPE * 0.5).abs() < 1e-3 && (up / UNITS - DEGREES_PER_SWIPE * 0.1).abs() < 1e-3);
    }
}
