//! The player in gameplay, from the game's own player code
//! (`GM_CtrlMain_Player`), for the port's keyboard / controller input.
//!
//! The HUD (`GM_CtrlLyt_Input`, a static object) turns touches on its buttons
//! into bits: `_HdlInput_*Btn(this, part, msg, data)` ORs a bit into +0x28 on
//! a press (msg 0) and into +0x2c while held (msg 1). The player's step
//! (`Main_Mission`) reads them. The port ORs its own bits in at the start of
//! that step, so keys and buttons act exactly like the HUD's buttons without
//! faking touches. Movement still goes through the virtual stick (input.rs).
//!
//! RE4_PLAYERLOG=1 prints the player's state changes and the bits sent.

use crate::{Cpu, Host};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// `GM_CtrlMain_Player::Main_Mission(this, GM_CtrlMain*)`: the player's step.
const MAIN_MISSION: u32 = 0x8ffb4;
/// `GM_CtrlMain_Player::_Change_State(this, short)`.
const CHANGE_STATE: u32 = 0x89a4c;
/// `GM_CtrlLyt_Input` (`GM_CtrlLyt_Input::Get_Inst()`): +0x28 the bits
/// pressed this step, +0x2c those held.
const LYT_INPUT: u32 = 0x1dc3b4;
const INPUT_TRIG: u32 = LYT_INPUT + 0x28;
const INPUT_HELD: u32 = LYT_INPUT + 0x2c;

/// HUD bits (`_HdlInput_PostBtn` 0x10, `EveBtn` 0x20, `AshBtn` 0x40,
/// `GunBtn` 0x80, `KnifBtn` 0x100, `ScopeBtn` 0x200, `MenuBtn` 0x400; the
/// stick handler `_HdlInput_Pad`: a tap 0x3000, double flicks 0x4000..).
/// The gun button raises the gun, or fires while aiming; "Post" lowers it.
pub const POST: u32 = 0x10;
pub const EVENT: u32 = 0x20;
pub const ASHLEY: u32 = 0x40;
pub const GUN: u32 = 0x80;
pub const KNIFE: u32 = 0x100;
pub const MENU: u32 = 0x400;
/// The scope's zoom button (`_State_AtkAimScope`: each press steps the zoom).
pub const ZOOM: u32 = 0x200;
/// The move stick's double flicks (`_State_AtkAimM` 0x8f5a8 turns them into
/// movements 0x11-0x14 while aiming; `_State_Move` takes back as the turn).
pub const FLICK_FORWARD: u32 = 0x4000;
pub const FLICK_BACK: u32 = 0x8000;
pub const FLICK_LEFT: u32 = 0x10000;
pub const FLICK_RIGHT: u32 = 0x20000;
const FLICKS: u32 = FLICK_FORWARD | FLICK_BACK | FLICK_LEFT | FLICK_RIGHT;

/// `Bio4_DispCtrl` (`GetInstance()`): what covers the whole screen between two
/// screens. +0x08 what it does (0 fading in, 1 fading out, 2 a flash, -1
/// nothing), +0x30 how much of the picture it covers (a byte: `Draw` 0x17550
/// draws it with that opacity; `SetFadeIn` starts at 255, `SetFadeOut` ends
/// there and stays).
const DISP_CTRL: u32 = 0x1db0c0;
/// The menu opens once this many pictures of gameplay have been seen with
/// nothing over them.
const CLEAR_STEPS: u32 = 3;
/// And after this many player steps (3 s) under a cover that never goes: the
/// longest of the game's fades is 1 s.
const COVERED_STEPS: u32 = 60;

/// Player steps in a row since the picture is clear, and since it is covered.
static CLEAR: AtomicU32 = AtomicU32::new(0);
static COVERED: AtomicU32 = AtomicU32::new(0);

/// How much of the picture the game's fade covers now, 0 to 1 (a flash isn't
/// one).
pub fn cover(h: &Host) -> f32 {
    if h.rd32(DISP_CTRL + 0x8) < 2 { h.rd8(DISP_CTRL + 0x30) as f32 / 255.0 } else { 0.0 }
}

/// At each player step: the picture shown before it.
fn count_clear(cover: f32) {
    let (up, zero) = if cover > 0.0 { (&COVERED, &CLEAR) } else { (&CLEAR, &COVERED) };
    up.fetch_add(1, Ordering::Relaxed);
    zero.store(0, Ordering::Relaxed);
}

/// The game's menu may be opened: gameplay is back on screen. The player's
/// step already runs while the picture is still black after the inventory, and
/// a press then opened it again.
pub fn menu_ready() -> bool {
    CLEAR.load(Ordering::Relaxed) >= CLEAR_STEPS || COVERED.load(Ordering::Relaxed) >= COVERED_STEPS
}

/// Player states seen (`_Change_State`): 0 move, 1 raising the gun, 2 aiming,
/// 3 lowering it, 6 firing, 0x10 raising the knife (then 2 with the knife).
const AIM_START: u32 = 1;
const AIM: u32 = 2;
const AIM_END: u32 = 3;
const FIRE: u32 = 6;
const RELOAD: u32 = 7;
const KNIFE_START: u32 = 0x10;
/// Looking through a scope (the rifles: `_State_AtkAimScope` 0x8eecc, case 4
/// of `Main_Mission`'s state switch). It turns with the virtual stick and
/// takes the same bits as aiming (`_Main_AimDefProc`: Post lowers, the gun
/// button fires).
const SCOPE: u32 = 4;

pub fn hooks() -> [u32; 5] {
    [MAIN_MISSION, CHANGE_STATE, SCP_MESS, crate::aim::LOCK_ON, crate::aim::SHOT]
}

/// `GM_CtrlMain_Event::_Frame_ScpMess(GM_CtrlMain*)`: an event's text pages
/// (Next / Skip). Its `this` is kept for the input log (`skip_state`).
const SCP_MESS: u32 = 0x805f4;
static EVENT_OBJ: AtomicU32 = AtomicU32::new(0);

/// The event's own skip state, for the input log: +0x38b skip allowed
/// (`Set_EveSkipFlg`, the Skip button is enabled from it), +0xf9 skip asked
/// (the rest of the pages are skipped), +0x37f the page's state (2: waiting
/// for Next / Skip).
pub fn skip_state(h: &Host) -> String {
    let e = EVENT_OBJ.load(Ordering::Relaxed);
    if e == 0 {
        return "no event text yet".into();
    }
    format!("event {e:#x}: skip allowed {}, skip asked {}, page state {}", h.rd8(e + 0x38b), h.rd8(e + 0xf9), h.rd8(e + 0x37f))
}

fn log() -> bool {
    static L: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *L.get_or_init(|| std::env::var_os("RE4_PLAYERLOG").is_some())
}

/// Bits to press at the next player step.
static PENDING: AtomicU32 = AtomicU32::new(0);
/// Bits held at every player step.
static HELD: AtomicU32 = AtomicU32::new(0);
/// The game's menu is asked for at every player step (the window lost the
/// focus, the controller was unplugged) until it opens: input.rs.
static MENU_ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The player's state (u32::MAX: none seen).
static STATE: AtomicU32 = AtomicU32::new(u32::MAX);
/// Presented frame of the last player step (+1; 0 = never).
static LAST_STEP: AtomicU64 = AtomicU64::new(0);
/// The HUD's gun button is enabled: a weapon is equipped. The player's
/// `Set_InputBtns` (0x89fe0) disables it (`Set_WepBtn` -> `Set_State`) when
/// none is (+0x5c of the player): the move state takes the gun bit without
/// checking, so a gun press with nothing equipped went into an empty aim.
static WEAPON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
/// `GM_CtrlLyt_Input` +0x14: the HUD's gun button (`ActBtn_Gun`); a
/// part's +0x50 is its enabled flag.
const GUN_BUTTON: u32 = LYT_INPUT + 0x14;

/// Called at the entry of a hooked function.
pub fn on_enter(h: &Host, c: &mut Cpu, frame: u64, addr: u32, r: [u32; 4]) {
    match addr {
        SCP_MESS => EVENT_OBJ.store(r[0], Ordering::Relaxed),
        MAIN_MISSION => {
            LAST_STEP.store(frame + 1, Ordering::Relaxed);
            count_clear(cover(h));
            let btn = h.rd32(GUN_BUTTON);
            let weapon = btn == 0 || h.rd8(btn + 0x50) != 0;
            if log() && WEAPON.swap(weapon, Ordering::Relaxed) != weapon {
                println!("player f{frame}: weapon {} (gun button {btn:#x})", if weapon { "equipped" } else { "none" });
            }
            WEAPON.store(weapon, Ordering::Relaxed);
            let held = HELD.load(Ordering::Relaxed);
            if held != 0 {
                h.wr32(INPUT_HELD, h.rd32(INPUT_HELD) | held);
            }
            let mut bits = PENDING.swap(0, Ordering::Relaxed);
            if MENU_ASKED.load(Ordering::Relaxed) {
                bits |= MENU;
            }
            // The game's own double flicks are dropped: W A S D tapped
            // quickly move the virtual stick out and back, which the game
            // took as a flick (a dodge while aiming, a turn). Only the port's
            // flicks (Shift + W A S D, the D-pad, C) count.
            let trig = h.rd32(INPUT_TRIG);
            if trig & FLICKS != 0 || bits != 0 {
                h.wr32(INPUT_TRIG, (trig & !FLICKS) | bits);
            }
            if bits != 0 {
                if log() {
                    println!("player f{frame}: press {bits:#x}");
                }
            }
            crate::aim::step(h, c, frame, r[0], r[1], STATE.load(Ordering::Relaxed));
            test_hp(h, c, frame, r[1]);
            test_item(h, c, frame, r[0], r[1]);
            let dir = ZOOM_STEP.swap(0, Ordering::Relaxed);
            if dir != 0 && STATE.load(Ordering::Relaxed) == SCOPE {
                zoom_step(h, frame, r[0], dir);
            }
        }
        crate::aim::SHOT => crate::aim::fire(h, frame, r[0]),
        CHANGE_STATE => {
            let st = r[1] as u16 as u32;
            if log() && STATE.load(Ordering::Relaxed) != st {
                println!("player f{frame}: state {st:#x}");
            }
            STATE.store(st, Ordering::Relaxed);
        }
        _ => {}
    }
}

/// The scope's zoom (`_State_AtkAimScope` 0x8eecc): the player's +0xa0
/// (s16) is the zoom step, +0x9e the last one; the zoom button adds one and
/// goes back to 0 past the last (then aims for the step's entry of the
/// table at 0x1a239c). The port steps it either way: in (+1) or out (-1).
const ZOOM_LEVEL: u32 = 0xa0;
const ZOOM_LAST: u32 = 0x9e;
const ZOOM_TABLE: u32 = 0x1a239c;
static ZOOM_STEP: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// Asks for one zoom step at the player's next step: +1 in, -1 out (the
/// mouse wheel, the right stick while looking through a scope).
pub fn zoom(dir: i32) {
    ZOOM_STEP.store(dir.signum(), Ordering::Relaxed);
}

/// One zoom step on player `p`: the step before the wanted one is written
/// and the game's own zoom button pressed, so the game moves to it as it
/// does for a tap (its zoom speed included). Nothing past either end.
fn zoom_step(h: &Host, frame: u64, p: u32, dir: i32) {
    let level = h.rd16(p + ZOOM_LEVEL) as i16 as i32;
    let last = h.rd16(p + ZOOM_LAST) as i16 as i32;
    let want = level + dir;
    if last <= 0 || !(0..=last).contains(&level) || !(0..=last).contains(&want) {
        if log() {
            println!("player f{frame}: zoom {dir:+} at step {level} of 0..{last}: nothing");
        }
        return;
    }
    h.wr16(p + ZOOM_LEVEL, (want - 1).rem_euclid(last + 1) as u16);
    h.wr32(INPUT_TRIG, h.rd32(INPUT_TRIG) | ZOOM);
    if log() {
        let table: Vec<f32> = (0..=last as u32).map(|i| f32::from_bits(h.rd32(ZOOM_TABLE + 4 * i))).collect();
        println!("player f{frame}: zoom {dir:+}: step {level} -> {want} of 0..{last} (table {table:?})");
    }
}

/// RE4_TEST_CLEAR=F (tests): from presented frame F the mission counts as
/// cleared, once: `GM_MisConduct::Set_ClrFlgOn(1)` on its one object, the
/// flag `_Check_MisEnd` (0x9d2b0) looks at each step. The results screen
/// follows as after a real clear, and the game saves them: test homes only.
pub fn test_clear(h: &Host, c: &mut crate::Cpu, frame: u64) {
    const MIS_CONDUCT: u32 = 0x539c4;
    const SET_CLEAR: u32 = 0x9cda8;
    static AT: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let Some(at) = *AT.get_or_init(|| std::env::var("RE4_TEST_CLEAR").ok()?.parse().ok()) else { return };
    if frame < at || !in_gameplay(frame) || DONE.swap(true, Ordering::Relaxed) {
        return;
    }
    let mis = crate::guest_call(c, MIS_CONDUCT, &[]);
    crate::guest_call(c, SET_CLEAR, &[mis, 1]);
    println!("test: mission cleared at frame {frame} (flags {:#x})", h.rd32(mis + 8));
}

/// A test switch's list, `F[:N][,F[:N]...]`: presented frames, each with a
/// number (without one: `default`; no default: such an entry is left out, as
/// is one that can't be read).
fn test_list(v: &str, default: Option<i32>) -> Vec<(u64, i32)> {
    let entry = |e: &str| {
        let (f, n) = e.split_once(':').map_or((e, None), |(f, n)| (f, Some(n)));
        Some((f.trim().parse().ok()?, n.map_or(default, |n| n.trim().parse().ok())?))
    };
    v.split(',').filter_map(entry).collect()
}

/// RE4_TEST_ITEM=F[:SET][,F[:SET]...] (tests): at the player's first step
/// from presented frame F on, an item lies at his feet, as an enemy leaves one
/// (`GM_CtrlMain_Field::Set_DropItemEntry`): Action opens "Take ...?". SET is
/// the game's kind of leavings (`_Set_DropItemId` 0x8225c): 1 a Green Herb,
/// 2 a First Aid Spray, 3 (without a SET) a hand grenade, 4 another grenade.
/// No script reaches an item otherwise. Test homes only.
fn test_item(h: &Host, c: &mut Cpu, frame: u64, p: u32, main: u32) {
    const DROP_ITEM: u32 = 0x83798;
    const FIELD: u32 = 0x2c;
    const PLACE: u32 = 0x94;
    const GRENADE: i32 = 3;
    static AT: std::sync::OnceLock<Vec<(u64, i32)>> = std::sync::OnceLock::new();
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let at = AT.get_or_init(|| std::env::var("RE4_TEST_ITEM").map_or(Vec::new(), |v| test_list(&v, Some(GRENADE))));
    let n = NEXT.load(Ordering::Relaxed);
    let Some(&(_, set)) = at.get(n as usize).filter(|e| frame >= e.0) else { return };
    let Some(body) = crate::aim::body(h, p, main) else { return };
    NEXT.store(n + 1, Ordering::Relaxed);
    let done = crate::guest_call(c, DROP_ITEM, &[h.rd32(main + FIELD), main, set as u32, body + PLACE]);
    println!("test: an item (set {set}) at the player's feet, frame {frame} ({done:#x})");
}

/// RE4_TEST_HP=F:N[,F:N...] (tests): at the player's first step from
/// presented frame F on, Leon's health is N, from 1 to his maximum: below it
/// "Take ...?" has its third button for a healing item. Both places the game
/// keeps it in, as `_Frame_ItemGet` (0x80184) after a herb. Test homes only.
fn test_hp(h: &Host, c: &mut Cpu, frame: u64, main: u32) {
    const PARAM: u32 = 0x110e0;
    const SET_HP: u32 = 0x90598;
    const MAX_HP: u32 = 0x90e48;
    const HP: u32 = 0x84;
    const PLAYER: u32 = 0x20;
    const STATUS: u32 = 0x120;
    const STATUS_HP: u32 = 0x220;
    static AT: std::sync::OnceLock<Vec<(u64, i32)>> = std::sync::OnceLock::new();
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let at = AT.get_or_init(|| std::env::var("RE4_TEST_HP").map_or(Vec::new(), |v| test_list(&v, None)));
    let n = NEXT.load(Ordering::Relaxed);
    let Some(&(_, hp)) = at.get(n as usize).filter(|e| frame >= e.0) else { return };
    let status = [0, STATUS].iter().fold(h.rd32(main + PLAYER), |o, off| if o == 0 { 0 } else { h.rd32(o + off) });
    if status == 0 {
        return;
    }
    NEXT.store(n + 1, Ordering::Relaxed);
    let param = crate::guest_call(c, PARAM, &[]);
    let max = crate::guest_call(c, MAX_HP, &[param]) as i16 as i32;
    let (was, hp) = (h.rd16(param + HP) as i16, hp.clamp(1, max.max(1)));
    crate::guest_call(c, SET_HP, &[param, hp as u32]);
    h.wr16(status + STATUS_HP, hp as u16);
    println!("test: Leon's health {was} -> {hp} of {max}, frame {frame}");
}

/// Whether `addr` is one of hooks().
pub fn is_hook(addr: u32) -> bool {
    hooks().contains(&addr)
}

/// Presses these HUD bits at the player's next step.
pub fn press(bits: u32) {
    PENDING.fetch_or(bits, Ordering::Relaxed);
}

/// Forgets the bits no player step has taken: gameplay stopped. (A second
/// press of the menu key as the menu opened waited for the next step, after
/// the menu, and opened it again.)
pub fn forget() {
    PENDING.store(0, Ordering::Relaxed);
}

/// Holds these bits from the player's next step on (0: none).
pub fn hold(bits: u32) {
    HELD.store(bits, Ordering::Relaxed);
}

/// Asks for the game's menu at every player step from now on, or stops.
pub fn ask_menu(on: bool) {
    MENU_ASKED.store(on, Ordering::Relaxed);
}

/// The player is in control: its step ran in the last few presented frames
/// (not in menus, the inventory, or cutscenes), and no cutscene or message
/// window shows its Next / Skip. Some cutscenes keep the player's step
/// running (a chapter's opening one, 2026-12-08): without the second check
/// Esc / B opened the pause menu there instead of skipping.
pub fn in_gameplay(frame: u64) -> bool {
    let last = LAST_STEP.load(Ordering::Relaxed);
    last != 0 && frame < last + 5 && !crate::lyt::cutscene_up()
}

/// The player has the gun (or knife) up: raising it, aiming (a scope too)
/// or firing.
pub fn aiming() -> bool {
    matches!(STATE.load(Ordering::Relaxed), AIM_START | AIM | SCOPE | FIRE)
}

/// The gun or knife is in hand, or on its way up or down: `aiming`, lowering
/// it, reloading, raising the knife.
pub fn weapon_up() -> bool {
    aiming() || matches!(STATE.load(Ordering::Relaxed), AIM_END | RELOAD | KNIFE_START)
}

/// A weapon is equipped (the HUD's gun button is enabled).
pub fn has_weapon() -> bool {
    WEAPON.load(Ordering::Relaxed)
}

/// Looking through a scope.
pub fn scoped() -> bool {
    STATE.load(Ordering::Relaxed) == SCOPE
}

/// The player stands or moves (no gun or knife out, not hit).
pub fn idle() -> bool {
    STATE.load(Ordering::Relaxed) == 0
}

/// The gun or knife is on its way down.
pub fn lowering() -> bool {
    STATE.load(Ordering::Relaxed) == AIM_END
}

/// The gun is up and steady (aiming, not mid-shot): "Post" lowers it now.
pub fn ready_to_lower() -> bool {
    matches!(STATE.load(Ordering::Relaxed), AIM | SCOPE)
}

/// The player can fire (aiming, or between shots).
pub fn can_fire() -> bool {
    matches!(STATE.load(Ordering::Relaxed), AIM | SCOPE | FIRE)
}

/// The player's state, for tests of what looks at it.
#[cfg(test)]
pub fn set_state(s: u32) {
    STATE.store(s, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RE4_TEST_ITEM's and RE4_TEST_HP's lists; a bare frame is a grenade, as
    /// before the sets.
    #[test]
    fn test_switch_lists() {
        assert_eq!(test_list("1230", Some(3)), [(1230, 3)]);
        assert_eq!(test_list("1230:1,1400,1500:2", Some(3)), [(1230, 1), (1400, 3), (1500, 2)]);
        assert_eq!(test_list("1200:300", None), [(1200, 300)]);
        assert_eq!(test_list("1200,x:1,5:y,,7:8", None), [(7, 8)]);
        assert_eq!(test_list("", Some(3)), []);
    }

    #[test]
    fn menu_waits_for_the_picture() {
        let step = |cover| {
            count_clear(cover);
            menu_ready()
        };
        // Black, the fade, then three clear pictures.
        assert!((0..5).all(|_| !step(1.0)));
        assert!(!step(0.4) && !step(0.0) && !step(0.0));
        assert!(step(0.0) && step(0.0));
        // Any new fade: closed again.
        assert!(!step(0.1));
        // A cover that stays doesn't lock the menu for good.
        assert!((2..COVERED_STEPS).all(|_| !step(1.0)));
        assert!(step(1.0));
        assert!(!step(0.0) && !step(0.0) && step(0.0));
    }
}
